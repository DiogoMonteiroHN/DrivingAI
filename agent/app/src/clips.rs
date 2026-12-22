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

use std::collections::VecDeque;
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

use drivingai_cloud::clips::{ClipParaEnviar, FalhaClip, Reserva};

use crate::agent::Agent;
use crate::conta::Conta;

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
    /// O espaço na cloud está cheio: os clips ficam no PC (nada é apagado sozinho).
    pub cloud_cheia: bool,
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
    cloud_cheia: bool,
}

enum Msg {
    /// Uma volta fechada e o número dela.
    Volta(Box<VoltaResumo>, u8),
    Config,
}

impl Clips {
    pub fn vista(&self) -> Vista {
        // A pasta lê-se fora do cadeado (o disco pode demorar).
        let lista = pasta::listar(&self.dir);
        let usados: u64 = lista.iter().map(|(_, b)| b).sum();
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
            guardados: lista.len(),
            // Já não cabe mais um clip do tamanho máximo.
            cheia: usados + drivingai_clips::MAX_CLIP_BYTES > MAX_PASTA_BYTES,
            cloud_cheia: e.cloud_cheia,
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
    pub fn volta(&self, v: VoltaResumo, numero: u8) {
        let _ = self.voltas.try_send(Msg::Volta(Box::new(v), numero));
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
pub fn iniciar(
    log: Arc<drivingai_diag::Log>,
    dados: PathBuf,
    agent: Arc<Agent>,
    conta: Arc<Conta>,
) -> Arc<Clips> {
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
            cloud_cheia: false,
        }),
        dir: dados.join("clips"),
        ficheiro,
        voltas: tx,
    });
    let c = clips.clone();
    let (a, l, dona) = (agent.clone(), log.clone(), conta.clone());
    let _ = thread::Builder::new()
        .name("clips-app".into())
        .spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                correr(&c, &a, &dona, &l, rx, &dados)
            }));
            if r.is_err() {
                l.warn("clips", "os clips pararam por um erro interno");
            }
        });
    // O envio para a cloud numa thread à parte: um clip grande numa ligação lenta pode
    // demorar minutos, e a gravação tem de poder arrancar logo que o jogo abre.
    let c = clips.clone();
    let _ = thread::Builder::new()
        .name("clips-envio".into())
        .spawn(move || {
            let mut envio = Envio::default();
            loop {
                thread::sleep(Duration::from_secs(5));
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let ligado = c.lock().config.ligado;
                    // Só depois da sessão (jogo parado), só com os clips ligados.
                    let parado = agent.telemetry_age().is_none_or(|t| t > SEM_JOGO);
                    if ligado && parado {
                        enviar_um(&c, &conta, &log, &mut envio);
                    }
                }));
                if r.is_err() {
                    log.warn("clips", "o envio dos clips parou por um erro interno");
                    return;
                }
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

/// De quanto em quanto tempo se voltam a ler a placa e o disco (a placa pode não ter
/// respondido à primeira; o disco enche e esvazia).
const RELER_PC: Duration = Duration::from_secs(5 * 60);
/// Passagens pela linha lembradas (número da volta que começou e quando).
const MAX_LINHAS: usize = 8;

fn correr(
    clips: &Clips,
    agent: &Agent,
    conta: &Conta,
    log: &drivingai_diag::Log,
    rx: Receiver<Msg>,
    dados: &std::path::Path,
) {
    pasta::limpar_parciais(&clips.dir);
    let mut eleg = regras::elegibilidade(&ler_pc(dados));
    let mut lido = Instant::now();
    clips.lock().eleg = Some(eleg);
    if let Elegibilidade::Nao(m) = eleg {
        log.info(
            "clips",
            format!("clips indisponíveis neste PC ({})", motivo(m)),
        );
    }
    let mut gravador: Option<Gravador> = None;
    // Recebe todas as voltas da sessão, mesmo sem gravar (o recorde é o da sessão).
    let mut detetor = Detetor::new();
    let mut ultima_tentativa: Option<Instant> = None;
    // Quando começou cada volta, no relógio real (o da volta do jogo pára nas pausas).
    let mut linhas: VecDeque<(u8, Instant)> = VecDeque::new();
    loop {
        let msg = match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(m) => Some(m),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if lido.elapsed() >= RELER_PC {
            lido = Instant::now();
            let nova = regras::elegibilidade(&ler_pc(dados));
            if nova != eleg {
                log.info("clips", format!("clips neste PC: {nova:?}"));
                eleg = nova;
                clips.lock().eleg = Some(eleg);
            }
        }
        match agent.volta_atual() {
            Some(n) if linhas.back().is_none_or(|(v, _)| *v != n) => {
                linhas.push_back((n, Instant::now()));
                if linhas.len() > MAX_LINHAS {
                    linhas.pop_front();
                }
            }
            Some(_) => {}
            // Sem jogo: as passagens antigas já não servem.
            None => linhas.clear(),
        }
        let config = clips.lock().config;
        let modo = regras::modo_efetivo(config.ligado, config.modo, eleg);
        let jogo = agent.telemetry_age().is_some_and(|t| t <= SEM_JOGO);

        // Parar: desligados, modo mudou, ou o jogo parou.
        let parar = gravador
            .as_ref()
            .is_some_and(|g| !jogo || modo != Some(g.perfil().modo));
        if parar && let Some(g) = gravador.take() {
            for ev in g.parar() {
                tratar(clips, conta, log, ev);
            }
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

        if let Some(Msg::Volta(v, numero)) = &msg {
            // A volta N acabou quando começou a N+1 (a volta só chega à app ~800 m depois).
            let fim = linhas
                .iter()
                .rev()
                .find(|(n, _)| *n == numero.wrapping_add(1))
                .map(|(_, t)| *t);
            match (&gravador, fim) {
                (Some(g), Some(fim)) => {
                    let p = g.perfil();
                    let agora = g.agora_ms();
                    let atras = u64::try_from(fim.elapsed().as_millis()).unwrap_or(u64::MAX);
                    let fechou = agora.saturating_sub(atras);
                    let aceita = |m: &drivingai_clips::Momento| {
                        // O "antes" ainda no anel, e o gravador já gravava nessa altura.
                        agora.saturating_sub(m.quando_ms) <= p.max_atras_ms()
                            && m.quando_ms >= p.antes_ms
                            && (p.modo == Modo::Normal || m.tipo.no_modo_leve())
                    };
                    let max_curva = p.max_atras_ms().saturating_sub(atras);
                    for m in detetor.volta(v, fechou, max_curva, aceita) {
                        g.momento(m);
                    }
                }
                // Sem gravar, ou sem saber quando passou a linha: conta para a melhor volta
                // da sessão, mas não pede clips.
                _ => {
                    let _ = detetor.volta(v, 0, 0, |_| false);
                }
            }
        }
        if let Some(g) = &gravador {
            for ev in g.eventos() {
                tratar(clips, conta, log, ev);
            }
        }
    }
    if let Some(g) = gravador.take() {
        for ev in g.parar() {
            tratar(clips, conta, log, ev);
        }
    }
}

/// Estado do envio para a cloud entre voltas da thread.
#[derive(Default)]
struct Envio {
    /// Não tentar antes disto (erro de rede, espaço cheio, entre clips).
    pausa_ate: Option<Instant>,
    /// Clips recusados de vez nesta execução (ficam no PC; não se insiste).
    recusados: std::collections::HashSet<String>,
}

/// Envia o clip mais antigo do piloto ligado (um de cada vez; depois de enviado sai do PC).
fn enviar_um(clips: &Clips, conta: &Conta, log: &drivingai_diag::Log, envio: &mut Envio) {
    if envio.pausa_ate.is_some_and(|t| Instant::now() < t) {
        return;
    }
    let Some(cfg) = drivingai_cloud::Config::from_build() else {
        return;
    };
    let (Some(piloto), Some(token)) = (conta.piloto(), conta.access_token()) else {
        return;
    };
    let Some((nome, _)) = pasta::listar(&clips.dir).into_iter().find(|(n, _)| {
        // Só os dele: num PC partilhado, os de outra conta (ou de nenhuma) ficam no PC.
        !envio.recusados.contains(n) && pasta::e_do_piloto(&clips.dir, n, &piloto)
    }) else {
        return;
    };
    let pausa = |d: u64| Some(Instant::now() + Duration::from_secs(d));
    let caminho = clips.dir.join(&nome);
    let Ok(mp4) = std::fs::read(&caminho) else {
        envio.recusados.insert(nome);
        return;
    };
    let tipo = drivingai_clips::nome::tipo_do_ficheiro(&nome);
    let gravado = drivingai_clips::nome::gravado_em(&nome);
    let duracao = drivingai_clips::join::probe(&mp4).ok().map(|(ms, _)| ms);
    let (Some(tipo), Some(gravado), Some(duracao)) = (tipo, gravado, duracao) else {
        log.warn("clips", "clip ilegível no PC: fica na pasta, não se envia");
        envio.recusados.insert(nome);
        return;
    };
    let clip = ClipParaEnviar {
        momento: tipo.slug(),
        mp4: &mp4,
        duracao_ms: u32::try_from(duracao.clamp(1, 30_000)).unwrap_or(30_000),
        gravado_em: &gravado,
    };
    // A reserva de uma tentativa anterior (para não gastar outra nem duplicar o clip).
    let ficheiro_reserva = clips.dir.join(format!("{nome}.reserva"));
    let guardada = std::fs::read_to_string(&ficheiro_reserva)
        .ok()
        .and_then(|t| Reserva::ler(&t, &piloto));
    let mut guardar = |r: Option<&Reserva>| match r {
        Some(r) => std::fs::write(&ficheiro_reserva, r.texto()).is_ok(),
        None => {
            let _ = std::fs::remove_file(&ficheiro_reserva);
            true
        }
    };
    let https = drivingai_cloud::Https::default();
    match drivingai_cloud::clips::enviar(
        &cfg,
        &https,
        &token,
        &piloto,
        &clip,
        guardada,
        &mut guardar,
    ) {
        Ok(()) => {
            // Já está na cloud: sai do PC (com a reserva ao lado). Se o Windows não deixar
            // apagar (ex.: aberto num leitor), a reserva fica: a próxima tentativa só confirma
            // e volta a tentar apagar, nunca envia outra vez.
            if pasta::apagar(&clips.dir, &nome).is_err() {
                envio.pausa_ate = pausa(60);
            } else {
                envio.pausa_ate = pausa(2);
            }
            clips.lock().cloud_cheia = false;
            log.info("clips", "clip enviado para a cloud");
        }
        Err(FalhaClip::Cheio) => {
            clips.lock().cloud_cheia = true;
            log.info("clips", "espaço dos clips na cloud cheio: ficam no PC");
            envio.pausa_ate = pausa(30 * 60);
        }
        Err(FalhaClip::Expirada) => {
            conta.renovar();
            envio.pausa_ate = pausa(30);
        }
        Err(FalhaClip::Passageira(e)) => {
            log.info("clips", format!("envio do clip adiado: {e}"));
            envio.pausa_ate = pausa(5 * 60);
        }
        Err(FalhaClip::Recusada(e)) => {
            log.warn(
                "clips",
                format!("clip recusado pela cloud: {e} (fica no PC)"),
            );
            envio.recusados.insert(nome);
        }
        // Já tratadas dentro de `enviar` (não chegam aqui); por segurança, tenta mais tarde.
        Err(FalhaClip::Reserva | FalhaClip::SemFicheiro) => {
            envio.pausa_ate = pausa(60);
        }
    }
}

fn tratar(clips: &Clips, conta: &Conta, log: &drivingai_diag::Log, ev: Evento) {
    match ev {
        Evento::Clip(Resultado::Pronto(c)) => {
            match pasta::guardar(
                &clips.dir,
                &c.mp4,
                agora_unix(),
                c.momento.tipo,
                MAX_PASTA_BYTES,
            ) {
                Ok(caminho) => {
                    if let Some(p) = conta.piloto()
                        && pasta::marcar_dono(&caminho, &p).is_err()
                    {
                        log.warn("clips", "clip sem dono guardado: fica só no PC");
                    }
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
