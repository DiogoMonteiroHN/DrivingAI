//! O gravador: uma thread com o anel e os pedidos ([`Clipper`]), alimentada pela captura do
//! Windows. Fora do Windows não há captura ([`Gravador::iniciar`] devolve
//! [`Erro::SoWindows`]); os testes usam [`Gravador::sem_captura`] e dão-lhe os pedaços.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::clipper::{Clipper, Resultado};
use crate::janela::SemJanela;
use crate::ring::Segment;
use crate::{Momento, Perfil, TipoMomento};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Erro {
    /// Os clips só existem no Windows.
    SoWindows,
    /// Nenhuma janela de um jogo suportado que se possa gravar (e o que se viu).
    SemJanela(SemJanela),
    /// O Windows recusou a captura ou o codificador.
    Captura(String),
}

impl std::fmt::Display for Erro {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SoWindows => write!(f, "os clips só existem no Windows"),
            Self::SemJanela(s) => write!(f, "{s}"),
            Self::Captura(e) => write!(f, "o Windows recusou a captura: {e}"),
        }
    }
}

impl std::error::Error for Erro {}

pub(crate) enum Cmd {
    Segmento(Segment),
    /// Um pedaço que se perdeu (o Windows não o codificou) e porquê.
    Falha(String),
    Pedido(Momento),
    /// A captura acabou (o jogo fechou ou houve um erro); a mensagem vai para os registos.
    FimCaptura(Option<String>),
    Parar,
}

/// Por onde a captura entrega os pedaços codificados à thread do anel.
#[derive(Clone)]
pub struct FonteSegmentos {
    tx: Sender<Cmd>,
}

impl FonteSegmentos {
    /// Entrega um pedaço. Devolve `false` se o gravador já parou.
    pub fn enviar(&self, seg: Segment) -> bool {
        self.tx.send(Cmd::Segmento(seg)).is_ok()
    }

    /// Diz que um pedaço se perdeu, e porquê (não pára nada: o seguinte pode sair bem).
    pub fn falhou(&self, motivo: String) {
        let _ = self.tx.send(Cmd::Falha(motivo));
    }

    /// Diz que a captura acabou (`None`: a janela do jogo fechou).
    pub fn fim(&self, erro: Option<String>) {
        let _ = self.tx.send(Cmd::FimCaptura(erro));
    }
}

/// O que o gravador devolve à app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evento {
    Clip(Resultado),
    /// A captura parou sozinha (ex.: o jogo fechou). `Some` com o erro, se houve.
    CapturaParou(Option<String>),
}

/// Como vai a gravação: só há vídeo se chegarem pedaços que se leem. Uma captura "a correr"
/// de onde não sai nada não está a gravar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Saude {
    /// Há quanto tempo chegou o último pedaço que se lê (`None`: ainda nenhum).
    pub ultimo_pedaco: Option<Duration>,
    /// A captura acabou sozinha: este gravador já não grava mais nada (deitar fora e
    /// começar outro).
    pub parou: bool,
    /// O último erro (da captura ou de um pedaço perdido), se houve.
    pub falha: Option<String>,
}

#[derive(Debug, Default)]
struct SaudeInterna {
    ultimo: Option<Instant>,
    parou: bool,
    falha: Option<String>,
}

/// Gravador de clips a correr.
pub struct Gravador {
    tx: Sender<Cmd>,
    rx: Receiver<Evento>,
    thread: Option<JoinHandle<()>>,
    inicio: Instant,
    perfil: Perfil,
    saude: Arc<Mutex<SaudeInterna>>,
    #[cfg(windows)]
    captura: Option<crate::windows_capture::Captura>,
}

impl Gravador {
    /// Começa a gravar a janela do jogo (só no Windows).
    pub fn iniciar(perfil: Perfil) -> Result<Self, Erro> {
        Self::iniciar_com(perfil, crate::janela::JOGOS)
    }

    /// O mesmo, à procura de uma janela de um destes programas. A app usa sempre
    /// [`crate::janela::JOGOS`]; só o teste no Windows troca a lista (pela janela dele).
    pub(crate) fn iniciar_com(perfil: Perfil, jogos: &[&'static str]) -> Result<Self, Erro> {
        #[cfg(windows)]
        {
            let (mut g, fonte) = Self::sem_captura(perfil)?;
            let captura = crate::windows_capture::Captura::iniciar(perfil, jogos, fonte, g.inicio)?;
            g.captura = Some(captura);
            Ok(g)
        }
        #[cfg(not(windows))]
        {
            let _ = (perfil, jogos);
            Err(Erro::SoWindows)
        }
    }

    /// Um gravador sem captura: quem chama entrega os pedaços pela [`FonteSegmentos`].
    pub fn sem_captura(perfil: Perfil) -> Result<(Self, FonteSegmentos), Erro> {
        let (tx, rx_cmd) = mpsc::channel::<Cmd>();
        let (tx_ev, rx) = mpsc::sync_channel::<Evento>(MAX_EVENTOS);
        let inicio = Instant::now();
        let saude = Arc::new(Mutex::new(SaudeInterna::default()));
        let s = saude.clone();
        let thread = std::thread::Builder::new()
            .name("clips".into())
            .spawn(move || correr(Clipper::new(perfil), rx_cmd, tx_ev, inicio, &s))
            .map_err(|e| Erro::Captura(e.to_string()))?;
        let g = Self {
            tx: tx.clone(),
            rx,
            thread: Some(thread),
            inicio,
            perfil,
            saude,
            #[cfg(windows)]
            captura: None,
        };
        Ok((g, FonteSegmentos { tx }))
    }

    pub fn perfil(&self) -> Perfil {
        self.perfil
    }

    /// Milissegundos desde que o gravador começou (o relógio dos momentos).
    pub fn agora_ms(&self) -> u64 {
        u64::try_from(self.inicio.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// Pede um clip de um momento que acabou de acontecer.
    pub fn momento_agora(&self, tipo: TipoMomento) {
        self.momento(Momento {
            tipo,
            quando_ms: self.agora_ms(),
        });
    }

    /// Pede um clip de um momento (no relógio do gravador).
    pub fn momento(&self, momento: Momento) {
        let _ = self.tx.send(Cmd::Pedido(momento));
    }

    /// Como vai a gravação neste momento.
    pub fn saude(&self) -> Saude {
        let s = self.saude.lock().unwrap_or_else(PoisonError::into_inner);
        Saude {
            ultimo_pedaco: s.ultimo.map(|t| t.elapsed()),
            parou: s.parou,
            falha: s.falha.clone(),
        }
    }

    /// Clips prontos e outros eventos desde a última chamada (não espera).
    pub fn eventos(&self) -> Vec<Evento> {
        self.rx.try_iter().collect()
    }

    /// Pára a captura, fecha os pedidos à espera com o vídeo que houver e devolve os
    /// últimos eventos.
    pub fn parar(mut self) -> Vec<Evento> {
        #[cfg(windows)]
        if let Some(c) = self.captura.take() {
            c.parar();
        }
        let _ = self.tx.send(Cmd::Parar);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.rx.try_iter().collect()
    }
}

impl Drop for Gravador {
    fn drop(&mut self) {
        #[cfg(windows)]
        if let Some(c) = self.captura.take() {
            c.parar();
        }
        let _ = self.tx.send(Cmd::Parar);
    }
}

/// Eventos por ler guardados (cada clip tem até 10 MB): se a app não os lê, os seguintes
/// perdem-se em vez de encherem a memória.
pub const MAX_EVENTOS: usize = 8;

/// Um pedido cujo vídeo de depois do momento não chegou passado este tempo (jogo em pausa,
/// ecrã parado: o Windows não manda imagens) fecha com o que houver.
pub const ESPERA_MAX_MS: u64 = 15_000;

fn correr(
    mut clipper: Clipper,
    rx: Receiver<Cmd>,
    tx: SyncSender<Evento>,
    inicio: Instant,
    saude: &Mutex<SaudeInterna>,
) {
    let enviar = |ev: Evento| {
        // Cheio: perde-se este evento (a app não está a ler).
        let _ = tx.try_send(ev);
    };
    // Fica fora da fila de eventos: um fim da captura nunca se pode perder.
    let anotar = |f: &dyn Fn(&mut SaudeInterna)| {
        f(&mut saude.lock().unwrap_or_else(PoisonError::into_inner));
    };
    loop {
        let cmd = match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(cmd) => cmd,
            Err(RecvTimeoutError::Timeout) => {
                let agora = u64::try_from(inicio.elapsed().as_millis()).unwrap_or(u64::MAX);
                for r in clipper.expirar(agora, ESPERA_MAX_MS) {
                    enviar(Evento::Clip(r));
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        // Também aqui: com mensagens sempre a chegar, o prazo acima nunca dispararia.
        let agora = u64::try_from(inicio.elapsed().as_millis()).unwrap_or(u64::MAX);
        for r in clipper.expirar(agora, ESPERA_MAX_MS) {
            enviar(Evento::Clip(r));
        }
        match cmd {
            // Só conta como vídeo o que se consegue ler: um MP4 que o Windows escreveu de uma
            // forma que não percebemos não dá clip, e tem de se saber.
            Cmd::Segmento(seg) => match crate::join::probe(&seg.mp4) {
                Ok(_) => {
                    anotar(&|s| s.ultimo = Some(Instant::now()));
                    for r in clipper.push(seg) {
                        enviar(Evento::Clip(r));
                    }
                }
                Err(e) => anotar(&|s| s.falha = Some(e.to_string())),
            },
            Cmd::Falha(motivo) => anotar(&|s| s.falha = Some(motivo.clone())),
            Cmd::Pedido(m) => {
                clipper.pedir(m);
            }
            Cmd::FimCaptura(erro) => {
                for r in clipper.flush() {
                    enviar(Evento::Clip(r));
                }
                clipper.clear();
                anotar(&|s| {
                    s.parou = true;
                    // Sem erro (a janela fechou), um pedaço perdido antes já não interessa.
                    s.falha = erro.clone();
                });
                enviar(Evento::CapturaParou(erro));
            }
            Cmd::Parar => {
                for r in clipper.flush() {
                    enviar(Evento::Clip(r));
                }
                break;
            }
        }
    }
}

/// Deixa passar no máximo uma imagem a cada `intervalo_ms` (o jogo pode dar 144 imagens/s;
/// os clips são a 30).
#[derive(Debug, Clone, Copy)]
pub struct Ritmo {
    intervalo_us: u64,
    proxima_us: Option<u64>,
}

impl Ritmo {
    pub fn new(fps: u32) -> Self {
        Self {
            intervalo_us: 1_000_000 / u64::from(fps.max(1)),
            proxima_us: None,
        }
    }

    /// A imagem do instante `t_us` entra no vídeo?
    pub fn deixa(&mut self, t_us: u64) -> bool {
        match self.proxima_us {
            Some(p) if t_us < p => false,
            Some(p) => {
                // Mantém a cadência certa; se houve um buraco grande, recomeça daqui.
                let seguinte = p + self.intervalo_us;
                self.proxima_us = Some(if t_us >= seguinte {
                    t_us + self.intervalo_us
                } else {
                    seguinte
                });
                true
            }
            None => {
                self.proxima_us = Some(t_us + self.intervalo_us);
                true
            }
        }
    }

    pub fn reiniciar(&mut self) {
        self.proxima_us = None;
    }
}
