//! Clips dos melhores momentos na app (passo 1.14, parte 2; PLANO §4.27).
//!
//! - **Desligados por defeito.** Só gravam se o piloto os ligar na janela, e só se o PC
//!   deixar (placa com codificador de vídeo; PC fraco: só modo leve).
//! - A captura da janela do jogo só corre com o jogo a enviar telemetria; pára 30 s depois
//!   de deixar de chegar.
//! - Cada volta fechada passa pelo detetor de momentos; os clips ficam na pasta
//!   `clips` dos dados da app. Nunca se apaga nada sozinho: com a pasta cheia, deixam de se
//!   guardar clips novos.
//! - Tudo numa thread própria: nunca atrasa a telemetria nem a voz.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use drivingai_clips::clipper::Resultado;
use drivingai_clips::gravador::{Erro, Evento, Gravador};
use drivingai_clips::momentos::{Detetor, VoltaResumo};
use drivingai_clips::pasta::{self, ErroPasta, MAX_PASTA_BYTES};
use drivingai_clips::regras::{self, Elegibilidade, Motivo, Pc};
use drivingai_clips::{Modo, Perfil};

use crate::agent::Agent;

/// Sem telemetria durante este tempo, a captura pára (o jogo fechou ou está no menu).
const SEM_JOGO: Duration = Duration::from_secs(30);
/// Com o jogo aberto mas sem janela encontrada, tenta-se outra vez de tanto em tanto.
const TENTAR_DE_NOVO: Duration = Duration::from_secs(15);
/// Voltas à espera da thread dos clips (se encher, perdem-se: nunca atrasa a telemetria).
const MAX_VOLTAS: usize = 16;

/// O que o piloto escolheu (ficheiro `clips.txt`: `ligado=1` e `modo=leve`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub ligado: bool,
    pub modo: Modo,
}

impl Default for Config {
    fn default() -> Self {
        // Desligados por defeito (decisão do PLANO §4.27).
        Self {
            ligado: false,
            modo: Modo::Normal,
        }
    }
}

impl Config {
    fn ler(texto: &str) -> Self {
        let mut c = Self::default();
        for linha in texto.lines() {
            match linha.trim() {
                "ligado=1" => c.ligado = true,
                "modo=leve" => c.modo = Modo::Leve,
                _ => {}
            }
        }
        c
    }

    fn texto(&self) -> String {
        format!(
            "ligado={}\nmodo={}\n",
            u8::from(self.ligado),
            if self.modo == Modo::Leve {
                "leve"
            } else {
                "normal"
            }
        )
    }
}

/// O que a janela mostra.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Vista {
    pub ligado: bool,
    /// "normal" ou "leve" (o escolhido).
    pub modo: &'static str,
    /// Por que razão não se podem ligar (`None`: podem): "so_windows", "sem_codificador",
    /// "placa_por_verificar", "disco".
    pub bloqueio: Option<&'static str>,
    /// O PC só deixa o modo leve.
    pub so_leve: bool,
    /// A gravar agora (jogo aberto e captura a correr).
    pub a_gravar: bool,
    /// Clips na pasta do PC.
    pub guardados: usize,
    /// A pasta está cheia (os clips novos não se guardam).
    pub cheia: bool,
}

pub struct Clips {
    estado: Mutex<Estado>,
    dir: PathBuf,
    ficheiro: PathBuf,
    voltas: SyncSender<Msg>,
}

struct Estado {
    config: Config,
    eleg: Option<Elegibilidade>,
    a_gravar: bool,
    cheia: bool,
}

enum Msg {
    /// Uma volta fechada e há quanto tempo passou a linha (ms).
    Volta(Box<VoltaResumo>, u64),
    Config,
}

impl Clips {
    pub fn vista(&self) -> Vista {
        let e = self.lock();
        let bloqueio = match e.eleg {
            Some(Elegibilidade::Nao(m)) => Some(motivo(m)),
            None => Some("placa_por_verificar"),
            _ => None,
        };
        Vista {
            ligado: e.config.ligado,
            modo: if e.config.modo == Modo::Leve {
                "leve"
            } else {
                "normal"
            },
            bloqueio,
            so_leve: e.eleg == Some(Elegibilidade::SoLeve),
            a_gravar: e.a_gravar,
            guardados: pasta::listar(&self.dir).len(),
            cheia: e.cheia,
        }
    }

    pub fn definir(&self, ligado: bool, modo: Modo) -> Result<Vista, String> {
        let config = Config { ligado, modo };
        {
            let mut e = self.lock();
            e.config = config;
        }
        if let Some(d) = self.ficheiro.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(&self.ficheiro, config.texto()).map_err(|e| e.to_string())?;
        let _ = self.voltas.try_send(Msg::Config);
        Ok(self.vista())
    }

    /// A pasta dos clips neste PC.
    pub fn pasta(&self) -> PathBuf {
        self.dir.clone()
    }

    /// Entrega uma volta fechada (nunca espera; fila cheia: perde-se).
    pub fn volta(&self, v: VoltaResumo, fechou_ha_ms: u64) {
        let _ = self.voltas.try_send(Msg::Volta(Box::new(v), fechou_ha_ms));
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Estado> {
        self.estado.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn motivo(m: Motivo) -> &'static str {
    match m {
        Motivo::SoWindows => "so_windows",
        Motivo::SemCodificador => "sem_codificador",
        Motivo::PlacaPorVerificar => "placa_por_verificar",
        Motivo::Disco => "disco",
    }
}

/// Lê as escolhas, começa a thread e devolve o objeto que a janela e o agente usam.
pub fn iniciar(log: Arc<drivingai_diag::Log>, dados: PathBuf, agent: Arc<Agent>) -> Arc<Clips> {
    let ficheiro = dados.join("clips.txt");
    let config = std::fs::read_to_string(&ficheiro)
        .map(|t| Config::ler(&t))
        .unwrap_or_default();
    let (tx, rx) = mpsc::sync_channel::<Msg>(MAX_VOLTAS);
    let clips = Arc::new(Clips {
        estado: Mutex::new(Estado {
            config,
            eleg: None,
            a_gravar: false,
            cheia: false,
        }),
        dir: dados.join("clips"),
        ficheiro,
        voltas: tx,
    });
    let c = clips.clone();
    let _ = thread::Builder::new()
        .name("clips-app".into())
        .spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                correr(&c, &agent, &log, rx, &dados)
            }));
            if r.is_err() {
                log.warn("clips", "os clips pararam por um erro interno");
            }
        });
    clips
}

/// O que se sabe do PC para as regras (lê a placa uma vez; demora alguns segundos).
fn ler_pc(dados: &std::path::Path) -> Pc {
    let gpus = drivingai_syscheck::gpu::read_gpus();
    let com_codificador: Vec<_> = gpus
        .iter()
        .flatten()
        .filter(|g| !g.is_virtual() && g.encoder() != drivingai_syscheck::gpu::Encoder::None)
        .collect();
    let (nucleos, ram_gb, disco_livre_gb) = drivingai_syscheck::pc_basico(dados);
    Pc {
        windows: cfg!(windows),
        codificador: gpus.as_ref().map(|_| !com_codificador.is_empty()),
        vram_gb: com_codificador
            .iter()
            .filter_map(|g| g.vram_bytes)
            .max()
            .map(|b| b as f64 / (1024.0 * 1024.0 * 1024.0)),
        nucleos,
        ram_gb,
        disco_livre_gb,
    }
}

fn agora_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn correr(
    clips: &Clips,
    agent: &Agent,
    log: &drivingai_diag::Log,
    rx: Receiver<Msg>,
    dados: &std::path::Path,
) {
    let eleg = regras::elegibilidade(&ler_pc(dados));
    clips.lock().eleg = Some(eleg);
    if let Elegibilidade::Nao(m) = eleg {
        log.info(
            "clips",
            format!("clips indisponíveis neste PC ({})", motivo(m)),
        );
    }
    let mut gravador: Option<Gravador> = None;
    let mut detetor = Detetor::new();
    let mut ultima_tentativa: Option<Instant> = None;
    loop {
        let msg = match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(m) => Some(m),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let config = clips.lock().config;
        let modo = regras::modo_efetivo(config.ligado, config.modo, eleg);
        let jogo = agent.telemetry_age().is_some_and(|t| t <= SEM_JOGO);

        // Parar: desligados, modo mudou, ou o jogo parou.
        let parar = gravador
            .as_ref()
            .is_some_and(|g| !jogo || modo != Some(g.perfil().modo));
        if parar && let Some(g) = gravador.take() {
            for ev in g.parar() {
                tratar(clips, log, ev);
            }
            detetor = Detetor::new();
        }
        // Arrancar: ligados, jogo a enviar, e não se tentou há pouco.
        if gravador.is_none()
            && jogo
            && let Some(m) = modo
            && ultima_tentativa.is_none_or(|t| t.elapsed() >= TENTAR_DE_NOVO)
        {
            ultima_tentativa = Some(Instant::now());
            match Gravador::iniciar(Perfil::de(m)) {
                Ok(g) => {
                    log.info("clips", "a gravar a janela do jogo");
                    gravador = Some(g);
                }
                Err(Erro::SemJanela) => {}
                Err(e) => log.warn("clips", e.to_string()),
            }
        }
        clips.lock().a_gravar = gravador.is_some();

        if let (Some(Msg::Volta(v, fechou_ha)), Some(g)) = (&msg, &gravador) {
            let agora = g.agora_ms();
            let fechou = agora.saturating_sub(*fechou_ha);
            let max_atras = g.perfil().max_atras_ms().saturating_sub(*fechou_ha);
            for m in detetor.volta(v, fechou, max_atras) {
                g.momento(m);
            }
        }
        if let Some(g) = &gravador {
            for ev in g.eventos() {
                tratar(clips, log, ev);
            }
        }
    }
    if let Some(g) = gravador.take() {
        for ev in g.parar() {
            tratar(clips, log, ev);
        }
    }
}

fn tratar(clips: &Clips, log: &drivingai_diag::Log, ev: Evento) {
    match ev {
        Evento::Clip(Resultado::Pronto(c)) => {
            match pasta::guardar(
                &clips.dir,
                &c.mp4,
                agora_unix(),
                c.momento.tipo,
                MAX_PASTA_BYTES,
            ) {
                Ok(_) => {
                    clips.lock().cheia = false;
                    log.info(
                        "clips",
                        format!(
                            "clip guardado ({}, {} s)",
                            c.momento.tipo.slug(),
                            c.duracao_ms() / 1000
                        ),
                    );
                }
                Err(ErroPasta::Cheia { .. }) => {
                    clips.lock().cheia = true;
                    log.warn("clips", "pasta dos clips cheia: o clip não foi guardado");
                }
                Err(e) => log.warn("clips", format!("clip não guardado: {e}")),
            }
        }
        Evento::Clip(Resultado::Falhou { momento, erro }) => {
            log.info(
                "clips",
                format!("sem clip de {}: {erro}", momento.tipo.slug()),
            );
        }
        Evento::CapturaParou(Some(e)) => log.warn("clips", format!("a captura parou: {e}")),
        Evento::CapturaParou(None) => {}
    }
}

/// Resumo de uma volta fechada para o detetor de momentos.
pub fn resumo(v: &drivingai_pipeline::ClosedLap) -> VoltaResumo {
    use drivingai_clips::momentos::CurvaResumo;
    let lap = &v.lap;
    let conta =
        lap.valid && lap.is_complete() && !lap.pit && lap.flashbacks == 0 && !lap.time_estimated;
    VoltaResumo {
        sessao: v.generation,
        condicao: format!("{:?}", v.condition),
        conta,
        tempo_ms: lap.time_ms,
        curvas: v
            .corners
            .iter()
            .map(|c| CurvaResumo {
                curva: c.corner,
                delta_ms: c.delta_ms,
                saida_antes_do_fim_ms: lap
                    .time_at(c.throttle_m)
                    .filter(|t| t.is_finite() && *t >= 0.0)
                    .map(|t| lap.time_ms.saturating_sub(t as u32)),
            })
            .collect(),
        // ⚠️ Em preparação: a app ainda não sabe o desafio semanal desta semana.
        desafio: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desligados_por_defeito_e_ficheiro_estranho_nao_liga() {
        assert_eq!(Config::ler(""), Config::default());
        assert!(!Config::default().ligado);
        assert!(!Config::ler("ligado=sim\nmodo=ultra").ligado);
        let c = Config {
            ligado: true,
            modo: Modo::Leve,
        };
        assert_eq!(Config::ler(&c.texto()), c);
    }
}
