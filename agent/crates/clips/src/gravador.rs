//! O gravador: uma thread com o anel e os pedidos ([`Clipper`]), alimentada pela captura do
//! Windows. Fora do Windows não há captura ([`Gravador::iniciar`] devolve
//! [`Erro::SoWindows`]); os testes usam [`Gravador::sem_captura`] e dão-lhe os pedaços.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::clipper::{Clipper, Resultado};
use crate::ring::Segment;
use crate::{Momento, Perfil, TipoMomento};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Erro {
    /// Os clips só existem no Windows.
    SoWindows,
    /// O jogo não está aberto (nenhuma janela de um jogo suportado).
    SemJanela,
    /// O Windows recusou a captura ou o codificador.
    Captura(String),
}

impl std::fmt::Display for Erro {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SoWindows => write!(f, "os clips só existem no Windows"),
            Self::SemJanela => write!(f, "não encontrei a janela do jogo"),
            Self::Captura(e) => write!(f, "o Windows recusou a captura: {e}"),
        }
    }
}

impl std::error::Error for Erro {}

pub(crate) enum Cmd {
    Segmento(Segment),
    Pedido(Momento),
    /// A captura acabou (o jogo fechou ou houve um erro); a mensagem vai para os registos.
    #[cfg_attr(not(windows), allow(dead_code))]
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

    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn fim(&self, erro: Option<String>) {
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

/// Gravador de clips a correr.
pub struct Gravador {
    tx: Sender<Cmd>,
    rx: Receiver<Evento>,
    thread: Option<JoinHandle<()>>,
    inicio: Instant,
    perfil: Perfil,
    #[cfg(windows)]
    captura: Option<crate::windows_capture::Captura>,
}

impl Gravador {
    /// Começa a gravar a janela do jogo (só no Windows).
    pub fn iniciar(perfil: Perfil) -> Result<Self, Erro> {
        #[cfg(windows)]
        {
            let (mut g, fonte) = Self::sem_captura(perfil)?;
            let captura = crate::windows_capture::Captura::iniciar(perfil, fonte, g.inicio)?;
            g.captura = Some(captura);
            Ok(g)
        }
        #[cfg(not(windows))]
        {
            let _ = perfil;
            Err(Erro::SoWindows)
        }
    }

    /// Um gravador sem captura: quem chama entrega os pedaços pela [`FonteSegmentos`].
    pub fn sem_captura(perfil: Perfil) -> Result<(Self, FonteSegmentos), Erro> {
        let (tx, rx_cmd) = mpsc::channel::<Cmd>();
        let (tx_ev, rx) = mpsc::sync_channel::<Evento>(MAX_EVENTOS);
        let inicio = Instant::now();
        let thread = std::thread::Builder::new()
            .name("clips".into())
            .spawn(move || correr(Clipper::new(perfil), rx_cmd, tx_ev, inicio))
            .map_err(|e| Erro::Captura(e.to_string()))?;
        let g = Self {
            tx: tx.clone(),
            rx,
            thread: Some(thread),
            inicio,
            perfil,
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

fn correr(mut clipper: Clipper, rx: Receiver<Cmd>, tx: SyncSender<Evento>, inicio: Instant) {
    let enviar = |ev: Evento| {
        // Cheio: perde-se este evento (a app não está a ler).
        let _ = tx.try_send(ev);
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
            Cmd::Segmento(seg) => {
                for r in clipper.push(seg) {
                    enviar(Evento::Clip(r));
                }
            }
            Cmd::Pedido(m) => {
                clipper.pedir(m);
            }
            Cmd::FimCaptura(erro) => {
                for r in clipper.flush() {
                    enviar(Evento::Clip(r));
                }
                clipper.clear();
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
