//! Clips dos melhores momentos na app (passo 1.14, parte 2; PLANO §4.27).
//!
//! - **Desligados por defeito.** Só gravam se o piloto os ligar na janela, e só se o PC
//!   deixar (placa com codificador de vídeo; PC fraco: só modo leve).
//! - A captura da janela do jogo só corre com o jogo a enviar telemetria; pára 30 s depois
//!   de deixar de chegar. Se a captura falhar ou parar, volta-se a tentar com calma
//!   (`drivingai_clips::vigia`), e a janela diz sempre o que se passa.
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
use drivingai_clips::momentos::{Detetor, SemClip, VoltaResumo};
use drivingai_clips::pasta::{self, ErroPasta, MAX_PASTA_BYTES};
use drivingai_clips::regras::{self, Elegibilidade, Motivo, Pc};
use drivingai_clips::vigia::{Linhas, Passo, Situacao, Ultimo, Vigia};
use drivingai_clips::{Modo, Perfil};

use drivingai_cloud::clips::{ClipParaEnviar, FalhaClip, Reserva};

use crate::agent::Agent;
use crate::conta::Conta;

/// Sem telemetria durante este tempo, a captura pára (o jogo fechou ou está no menu).
const SEM_JOGO: Duration = Duration::from_secs(30);
/// Os dados do jogo estão a chegar neste momento (fora disto pode estar em pausa, sem
/// imagens novas).
const A_CHEGAR: Duration = Duration::from_secs(2);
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

    /// Para os registos.
    fn resumo(&self) -> String {
        let modo = if self.modo == Modo::Leve {
            "leve"
        } else {
            "normal"
        };
        if self.ligado {
            format!("ligada, modo {modo}")
        } else {
            "desligada".into()
        }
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
    /// O que se passa com a gravação: "espera_jogo", "sem_janela", "a_arrancar", "a_gravar"
    /// (só com vídeo a sair) ou "recusada". `None`: desligados, ou não se podem ligar.
    pub situacao: Option<&'static str>,
    /// O último clip desta sessão, ou porque não o houve (`None`: ainda sem voltas).
    pub ultimo: Option<VistaUltimo>,
    /// Clips na pasta do PC.
    pub guardados: usize,
    /// A pasta está cheia (os clips novos não se guardam).
    pub cheia: bool,
    /// O espaço na cloud está cheio: os clips ficam no PC (nada é apagado sozinho).
    pub cloud_cheia: bool,
}

/// O último clip, ou porque não o houve (ver [`Ultimo`]).
#[derive(Debug, Clone, serde::Serialize)]
pub struct VistaUltimo {
    /// "guardado", ou o motivo: "nao_conta", "primeira", "nao_melhorou", "sem_video", "teto",
    /// "perdido", "cheia".
    pub que: &'static str,
    /// Do clip guardado: o momento e quando (segundos desde 1970).
    pub momento: Option<&'static str>,
    pub quando: Option<u64>,
}

impl From<Ultimo> for VistaUltimo {
    fn from(u: Ultimo) -> Self {
        let (momento, quando) = match u {
            Ultimo::Guardado { tipo, unix_s } => (Some(tipo.slug()), Some(unix_s)),
            _ => (None, None),
        };
        Self {
            que: u.slug(),
            momento,
            quando,
        }
    }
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
    situacao: Situacao,
    ultimo: Option<Ultimo>,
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
            situacao: (e.config.ligado && bloqueio.is_none()).then(|| e.situacao.slug()),
            ultimo: e.ultimo.map(VistaUltimo::from),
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

    /// Diz ao piloto o que aconteceu ao último clip.
    fn anotar(&self, u: Ultimo) {
        let mut e = self.lock();
        e.ultimo = Some(u.depois_de(e.ultimo));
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
            situacao: Situacao::EsperaJogo,
            ultimo: None,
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

/// Avisos da gravação nos registos (vão no "Reportar problema"): cada um uma vez por sessão
/// de jogo. Uma captura que falha de minuto a minuto não enche o ficheiro.
#[derive(Default)]
struct Avisos(Vec<String>);

impl Avisos {
    fn avisar(&mut self, log: &drivingai_diag::Log, texto: String) {
        if !self.0.contains(&texto) {
            log.warn("clips", texto.clone());
            self.0.push(texto);
        }
    }
}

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
    let mut opcao = None;
    let mut gravador: Option<Gravador> = None;
    let mut vigia = Vigia::default();
    let mut avisos = Avisos::default();
    // Recebe todas as voltas da sessão, mesmo sem gravar (o recorde é o da sessão).
    let mut detetor = Detetor::new();
    let mut sessao = None;
    let mut linhas = Linhas::default();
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
        linhas.ver(agent.volta_atual(), Instant::now());
        let config = clips.lock().config;
        // Fica nos registos se os clips estavam ligados: sem isto, "não gravou nada" não se
        // distingue de "estavam desligados".
        if opcao != Some(config) {
            opcao = Some(config);
            // O piloto mexeu: tenta-se já, sem esperar pelo fim de uma pausa.
            if gravador.is_none() {
                vigia = Vigia::default();
            }
            log.info("clips", format!("opção dos clips: {}", config.resumo()));
        }
        let modo = regras::modo_efetivo(config.ligado, config.modo, eleg);
        let idade = agent.telemetry_age();
        let jogo = idade.is_some_and(|t| t <= SEM_JOGO);

        // Parar: desligados, modo mudou, ou o jogo parou.
        let parar = gravador
            .as_ref()
            .is_some_and(|g| !jogo || modo != Some(g.perfil().modo));
        if parar && let Some(g) = gravador.take() {
            for ev in g.parar() {
                tratar(clips, conta, log, ev);
            }
            vigia = Vigia::default();
        }
        if !jogo {
            // Na próxima vez que o jogo abrir, começa tudo de novo.
            vigia = Vigia::default();
            avisos = Avisos::default();
        }
        if jogo && let Some(m) = modo {
            let a_chegar = idade.is_some_and(|t| t <= A_CHEGAR);
            let saude = gravador.as_ref().map(Gravador::saude);
            match vigia.passo(Instant::now(), a_chegar, saude.as_ref()) {
                Passo::Nada => {}
                Passo::Comecar => {
                    let r = Gravador::iniciar(Perfil::de(m));
                    vigia.arrancou(Instant::now(), r.as_ref().map(|_| ()));
                    match r {
                        Ok(g) => gravador = Some(g),
                        // Só com nomes de jogos conhecidos, nunca os programas do piloto.
                        Err(e @ Erro::SemJanela(_)) => {
                            avisos.avisar(log, format!("o jogo envia dados, mas {e}"));
                        }
                        Err(e) => avisos.avisar(log, e.to_string()),
                    }
                }
                Passo::Largar(erro) => {
                    match erro {
                        Some(e) => {
                            avisos
                                .avisar(log, format!("a gravação parou, vou voltar a tentar: {e}"));
                        }
                        None => log.info("clips", "a janela do jogo fechou"),
                    }
                    if let Some(g) = gravador.take() {
                        for ev in g.parar() {
                            tratar(clips, conta, log, ev);
                        }
                    }
                }
            }
        }
        let saude = gravador.as_ref().map(Gravador::saude);
        let situacao = if jogo {
            vigia.situacao(saude.as_ref())
        } else {
            Situacao::EsperaJogo
        };
        let antes = std::mem::replace(&mut clips.lock().situacao, situacao);
        if situacao == Situacao::AGravar && antes != situacao {
            log.info("clips", "a gravar a janela do jogo");
        }

        if let Some(Msg::Volta(v, numero)) = &msg {
            if sessao != Some(v.sessao) {
                sessao = Some(v.sessao);
                clips.lock().ultimo = None;
            }
            let agora = Instant::now();
            let fim = linhas.fim(*numero, Duration::from_millis(v.tempo_ms.into()), agora);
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
            if let Some(m) = detetor.sem_clip() {
                clips.anotar(Ultimo::Sem(m));
                if m == SemClip::SemVideo && config.ligado {
                    log.warn("clips", sem_video(gravador.as_ref(), fim));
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

/// Porque uma volta recorde ficou sem vídeo, para os registos.
fn sem_video(gravador: Option<&Gravador>, fim: Option<Instant>) -> String {
    let porque = match (gravador, fim) {
        (None, _) => "não estava a gravar".into(),
        (_, None) => "não sei a que horas passou a meta".into(),
        (Some(g), Some(fim)) => format!(
            "a volta chegou {} s depois da meta e o gravador só gravava há {} s",
            fim.elapsed().as_secs(),
            g.agora_ms() / 1000
        ),
    };
    format!("volta recorde sem clip: {porque}")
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
            let unix_s = agora_unix();
            let tipo = c.momento.tipo;
            match pasta::guardar(&clips.dir, &c.mp4, unix_s, tipo, MAX_PASTA_BYTES) {
                Ok(caminho) => {
                    if let Some(p) = conta.piloto()
                        && pasta::marcar_dono(&caminho, &p).is_err()
                    {
                        log.warn("clips", "clip sem dono guardado: fica só no PC");
                    }
                    clips.anotar(Ultimo::Guardado { tipo, unix_s });
                    log.info(
                        "clips",
                        format!(
                            "clip guardado ({}, {} s)",
                            tipo.slug(),
                            c.duracao_ms() / 1000
                        ),
                    );
                }
                Err(ErroPasta::Cheia { .. }) => {
                    clips.anotar(Ultimo::Cheia);
                    log.warn("clips", "pasta dos clips cheia: o clip não foi guardado");
                }
                Err(e) => {
                    clips.anotar(Ultimo::Perdido);
                    log.warn("clips", format!("clip não guardado: {e}"));
                }
            }
        }
        Evento::Clip(Resultado::Falhou { momento, erro }) => {
            clips.anotar(Ultimo::Perdido);
            log.warn(
                "clips",
                format!("sem clip de {}: {erro}", momento.tipo.slug()),
            );
        }
        // A saúde do gravador diz o mesmo e não se perde (ver `correr`).
        Evento::CapturaParou(_) => {}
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

    /// A janela tem uma frase, nas 4 línguas, para tudo o que esta thread pode dizer: um
    /// código sem frase deixava a linha vazia, sem ninguém dar por isso.
    #[test]
    fn ha_uma_frase_para_cada_situacao_e_cada_motivo() {
        let js = include_str!("../ui/app.js");
        let textos = include_str!("../ui/textos.js");
        let frase = |codigo: &str| {
            let inicio = js
                .find(&format!("{codigo}: \"clips."))
                .or_else(|| js.find(&format!("\"{codigo}\": \"clips.")))
                .unwrap_or_else(|| panic!("app.js não conhece {codigo}"));
            let chave = js[inicio..].split("\"clips.").nth(1).unwrap();
            let chave = format!("\"clips.{}\"", chave.split('"').next().unwrap());
            assert_eq!(textos.matches(&chave).count(), 4, "{codigo}: {chave}");
        };
        for s in [
            Situacao::EsperaJogo,
            Situacao::SemJanela,
            Situacao::AArrancar,
            Situacao::AGravar,
            Situacao::Recusada,
        ] {
            frase(s.slug());
        }
        for m in [
            SemClip::NaoConta,
            SemClip::PrimeiraVolta,
            SemClip::NaoMelhorou,
            SemClip::SemVideo,
            SemClip::Teto,
        ] {
            frase(Ultimo::Sem(m).slug());
        }
        // `Ultimo::Cheia` tem o aviso próprio da pasta cheia.
        frase(Ultimo::Perdido.slug());
        for t in [
            drivingai_clips::TipoMomento::VoltaRecorde,
            drivingai_clips::TipoMomento::MelhorCurva,
            drivingai_clips::TipoMomento::DesafioSemanal,
        ] {
            frase(t.slug());
        }
        for chave in ["guardado", "ainda"] {
            let chave = format!("\"clips.ultimo.{chave}\"");
            assert_eq!(textos.matches(&chave).count(), 4, "{chave}");
        }
    }

    /// O texto do teto diz quantos são.
    #[test]
    fn o_teto_dito_ao_piloto_e_o_do_detetor() {
        let n = drivingai_clips::momentos::MAX_POR_SESSAO.to_string();
        let textos = include_str!("../ui/textos.js");
        let linhas: Vec<_> = textos
            .lines()
            .filter(|l| l.contains("\"clips.ultimo.teto\""))
            .collect();
        assert_eq!(linhas.len(), 4);
        assert!(linhas.iter().all(|l| l.contains(&n)), "{linhas:?}");
    }
}
