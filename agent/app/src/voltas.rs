//! Voltas para a cloud (passo 2.2, parte 4): cada volta fechada é comprimida e guardada numa
//! fila no PC (só com a conta ligada) e enviada logo a seguir, com a sessão do piloto (quando:
//! ver `drivingai_cloud::envio`). Duas threads à parte: nada disto atrasa a telemetria nem a
//! voz. Os extras da volta (canais do carro, rivais, quadro dos concorrentes) vão pelas mesmas
//! threads, sempre depois da volta normal, e uma falha neles não lhe toca.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use drivingai_cloud::envio::{self, AoSair, Largavel, Modo, Sinal, Tempos};
use drivingai_cloud::extras::{self, ResumoExtras};
use drivingai_cloud::voltas::{self, MetaVolta, NovaSessao};
use drivingai_cloud::{Config, Https};
use drivingai_engineer::Condition;
use drivingai_pipeline::{ClosedLap, ExtrasVolta, Game, Quadro, ResumoLicenca};
use drivingai_telemetry_f1::{Formula, SessionKind};
use serde_json::json;

use crate::conta::Conta;

// A cloud não aceita mais microsetores do que isto: falharia sem aviso.
const _: () = assert!(drivingai_core::DEFAULT_MICROSECTORS <= voltas::MAX_MICROSETORES);

/// Ao fechar a app, o que o último envio pode demorar (a janela já não se vê). O que não
/// couber segue no arranque seguinte.
pub const PRAZO_AO_SAIR: Duration = Duration::from_millis(2_500);
/// Voltas enviadas de cada vez (≈ 330 KB cada): o resto segue na volta seguinte.
const POR_VEZ: usize = 30;
/// Voltas à espera de serem guardadas (se a thread se atrasar, as novas perdem-se).
const FILA_MEMORIA: usize = 16;
/// Espaço máximo da fila no disco (as sessões mais antigas saem primeiro).
const MAX_FILA_BYTES: u64 = 500 * 1024 * 1024;
/// Voltas com extras à espera de serem guardadas (a nova segue sem eles).
const MAX_EXTRAS_EM_TRANSITO: usize = 4;
/// Cada pedido dos extras (≈ 10 a 25 KB): curto, para não prender uma volta que chegue.
const PRAZO_EXTRAS: Duration = Duration::from_secs(10);

fn tipo_sessao(k: SessionKind) -> &'static str {
    match k {
        SessionKind::Race => "corrida",
        SessionKind::Qualifying | SessionKind::SprintShootout => "qualificacao",
        SessionKind::TimeTrial => "contra-relogio",
        SessionKind::Practice | SessionKind::Unknown => "treino",
    }
}

pub(crate) fn condicao(c: Condition) -> &'static str {
    match c {
        Condition::DryHot => "seco-quente",
        Condition::Dry => "seco",
        Condition::LightRain => "chuva-fraca",
        Condition::HeavyRain => "chuva-forte",
    }
}

/// A sessão para a cloud. Pista e carro vão com o id do jogo: os nomes atribuem-se na
/// cloud, com a tabela oficial confirmada (nada de nomes inventados aqui).
fn nova_sessao(v: &ClosedLap) -> NovaSessao {
    NovaSessao {
        jogo: v.game.id().into(),
        ano_regras: ano_regras(v.game, v.formula),
        pista: v.track_key.clone().unwrap_or_else(|| "pista:?".into()),
        carro: v.car_key.clone().unwrap_or_else(|| "carro:?".into()),
        tipo_sessao: tipo_sessao(v.session_kind).into(),
        condicoes: condicoes(v.condition, v.track_temp_c, v.official_corners),
    }
}

/// Ano das regras da sessão. F1 25: a app lê o formato de telemetria 2026 (2026 Season Pack);
/// só o carro de 2025 tem as regras de 2025. Nos outros jogos não há "ano das regras" no
/// jogo: fica o ano em curso (UTC).
fn ano_regras(jogo: Game, categoria: Option<Formula>) -> u16 {
    match jogo {
        Game::F1_25 => categoria.map_or(2026, Formula::rules_year),
        _ => ano_atual(),
    }
}

/// As condições da sessão: a do início e, se o jogo a diz (F1 25), a temperatura da pista
/// em °C (a biblioteca de setups usa-a ao partilhar; fora de -10..70 não vai). `curvas:
/// "oficiais"` diz que os números das curvas (medidas e mapa) são os oficiais da pista; sem
/// ele são os da app, pela ordem das travagens (todas as sessões até à 0.2.1).
fn condicoes(c0: Condition, pista_c: Option<i8>, curvas_oficiais: bool) -> serde_json::Value {
    let mut c = json!({ "inicio": condicao(c0) });
    if curvas_oficiais {
        c["curvas"] = json!("oficiais");
    }
    if let Some(t) = pista_c.filter(|t| (-10..=70).contains(t)) {
        c["temperatura_pista"] = json!(t);
    }
    c
}

/// Ano em curso (UTC), a partir do relógio do PC (algoritmo de dias civis de H. Hinnant).
/// Relógio absurdo: 2026.
fn ano_atual() -> u16 {
    let dias = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400) as i64;
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + i64::from(mes <= 2);
    u16::try_from(ano)
        .ok()
        .filter(|a| (2026..=2100).contains(a))
        .unwrap_or(2026)
}

/// Voltas entregues à thread da fila e ainda por guardar (para esperar por elas ao sair).
static EM_TRANSITO: AtomicUsize = AtomicUsize::new(0);
/// Destas, as que levam extras.
static EXTRAS_EM_TRANSITO: AtomicUsize = AtomicUsize::new(0);
/// A app vai fechar: não começa mais nenhum pedido dos extras, e o que for a meio larga-se.
static A_FECHAR: AtomicBool = AtomicBool::new(false);

/// O que segue para a thread da fila, por ordem: as voltas de uma sessão e, no fim dela, o
/// resumo final da licença (pode haver contagens depois da última volta fechada).
pub enum Entrega {
    Volta(Box<ClosedLap>),
    Resumo {
        geracao: u32,
        resumo: ResumoLicenca,
    },
    /// Medidas por curva de voltas da sessão que já seguiram (só agora houve com que as medir).
    /// Uma só entrega para todas: a fila em memória é curta.
    Curvas {
        geracao: u32,
        voltas: drivingai_pipeline::MedidasTardias,
    },
    /// O que cada especialista da equipa virtual fez na sessão (3.5).
    Equipa {
        geracao: u32,
        linhas: Vec<drivingai_engineer::TeamSummary>,
    },
    /// O quadro dos concorrentes da sessão, até agora.
    Concorrentes {
        geracao: u32,
        quadro: Box<Quadro>,
    },
    /// Um flashback apagou uma volta que já tinha seguido.
    Desfeita {
        geracao: u32,
        numero: u8,
    },
    /// A sessão conta como acabada: o resumo pode seguir para a cloud.
    Acabou {
        geracao: u32,
    },
}

/// Entrega algo à thread da fila, sem esperar. `false` se a fila parou.
pub fn entregar(tx: &SyncSender<Entrega>, mut v: Entrega) -> bool {
    let espera = EM_TRANSITO.fetch_add(1, Ordering::SeqCst);
    // Com a fila atrasada, os extras cedem o lugar às voltas.
    match &mut v {
        Entrega::Volta(v) if v.extras.is_some() => {
            if EXTRAS_EM_TRANSITO.load(Ordering::SeqCst) < MAX_EXTRAS_EM_TRANSITO {
                EXTRAS_EM_TRANSITO.fetch_add(1, Ordering::SeqCst);
            } else {
                v.extras = None;
            }
        }
        Entrega::Concorrentes { .. } if espera >= FILA_MEMORIA / 2 => {
            EM_TRANSITO.fetch_sub(1, Ordering::SeqCst);
            return true;
        }
        _ => {}
    }
    match tx.try_send(v) {
        Ok(()) => true,
        Err(e) => {
            EM_TRANSITO.fetch_sub(1, Ordering::SeqCst);
            let (mpsc::TrySendError::Full(v) | mpsc::TrySendError::Disconnected(v)) = &e;
            if matches!(v, Entrega::Volta(v) if v.extras.is_some()) {
                EXTRAS_EM_TRANSITO.fetch_sub(1, Ordering::SeqCst);
            }
            !matches!(e, mpsc::TrySendError::Disconnected(_))
        }
    }
}

/// A app vai fechar, a sair ou para instalar uma versão nova: a última volta segue para a fila,
/// as preferências guardam-se e faz-se o último envio. Quem acabou de esquecer a conta espera até
/// 2 s, ao todo, que a sessão acabe no servidor. Demora no máximo 3,3 s.
pub fn ao_sair(agent: &crate::agent::Agent) {
    let fim_da_conta = std::time::Instant::now() + Duration::from_secs(2);
    A_FECHAR.store(true, Ordering::SeqCst);
    agent.flush_laps(true);
    agent.save_prefs_now();
    esperar_fila(Duration::from_millis(800));
    ultimo_envio();
    crate::conta::esperar_terminar(fim_da_conta);
}

/// Ao fechar a app: espera (no máximo `prazo`) que as voltas entregues fiquem guardadas.
fn esperar_fila(prazo: Duration) {
    let fim = std::time::Instant::now() + prazo;
    while EM_TRANSITO.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < fim {
        thread::sleep(Duration::from_millis(20));
    }
}

/// Por onde se acorda a thread do envio.
static ENVIO: OnceLock<Sender<Sinal>> = OnceLock::new();

/// Há algo novo na fila: o envio acorda (e junta o que chegar entretanto).
pub fn acordar_envio() {
    if let Some(tx) = ENVIO.get() {
        let _ = tx.send(Sinal::HaVoltas);
    }
}

/// Ao fechar a app, depois de [`esperar_fila`]: as sessões acabaram; um último envio, com o
/// prazo rígido [`PRAZO_AO_SAIR`] (se a rede falhou da última vez, nem tenta).
fn ultimo_envio() {
    let Some(tx) = ENVIO.get() else { return };
    voltas::fechar_todas(&pasta_fila());
    let (pronto, acabou) = mpsc::channel();
    if tx.send(Sinal::Sair(pronto)).is_ok() {
        let _ = acabou.recv_timeout(PRAZO_AO_SAIR);
    }
}

/// Pasta da fila (dentro dos dados da app).
pub fn pasta_fila() -> PathBuf {
    crate::data_dir().join("voltas")
}

/// Arranca as duas threads; devolve onde o agente manda as voltas fechadas.
pub fn iniciar(log: Arc<drivingai_diag::Log>, conta: Arc<Conta>) -> Option<SyncSender<Entrega>> {
    let cfg = Config::from_build()?;
    let (tx, rx) = mpsc::sync_channel::<Entrega>(FILA_MEMORIA);
    let (l1, c1) = (log.clone(), conta.clone());
    thread::Builder::new()
        .name("voltas-fila".into())
        .spawn(move || {
            let r =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| guardar(&rx, &c1, &l1)));
            if r.is_err() {
                l1.warn("voltas", "a fila de voltas parou por um erro interno");
            }
        })
        .ok()?;
    let l2 = log.clone();
    let (acorda, sinais) = mpsc::channel();
    let _ = ENVIO.set(acorda);
    let _ = thread::Builder::new()
        .name("voltas-envio".into())
        .spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                envio::correr(&sinais, Tempos::default(), |m| enviar(&cfg, &conta, &l2, m))
            }));
            if r.is_err() {
                l2.warn("voltas", "o envio de voltas parou por um erro interno");
            }
        });
    Some(tx)
}

fn guardar(rx: &Receiver<Entrega>, conta: &Conta, log: &drivingai_diag::Log) {
    let fila = pasta_fila();
    // O que está na fila é de antes desta execução: essas sessões já acabaram.
    voltas::fechar_todas(&fila);
    // A sessão em curso (geração do pipeline, piloto, pasta).
    let mut atual: Option<(u32, String, PathBuf)> = None;
    // A sessão que continuou depois de o resumo da licença seguir (para o dizer uma vez).
    let mut truncada: Option<u32> = None;
    while let Ok(e) = rx.recv() {
        // Seja qual for o fim desta volta (guardada, ignorada, erro), deixa de estar em trânsito.
        struct Feita;
        impl Drop for Feita {
            fn drop(&mut self) {
                EM_TRANSITO.fetch_sub(1, Ordering::SeqCst);
            }
        }
        let _feita = Feita;
        // A sessão em curso na fila, se for esta e a conta for a mesma (uma sessão sem voltas
        // não tem pasta).
        let desta = |geracao: u32| {
            atual
                .as_ref()
                .filter(|(g, p_id, _)| {
                    *g == geracao && conta.piloto().as_deref() == Some(p_id.as_str())
                })
                .map(|(_, _, p)| p)
        };
        let mut v = match e {
            Entrega::Volta(v) => v,
            Entrega::Concorrentes { geracao, quadro } => {
                if let Some(p) = desta(geracao) {
                    protegido(log, "quadro dos concorrentes", || match quadro.json() {
                        Some(q) => extras::guardar_concorrentes(p, &q).map_err(|e| e.to_string()),
                        None => Ok(()),
                    });
                }
                continue;
            }
            Entrega::Curvas {
                geracao,
                voltas: medidas,
            } => {
                if let Some(p) = desta(geracao) {
                    for (n, curvas) in &medidas {
                        if let Err(e) = voltas::guardar_curvas(p, u16::from(*n), &metricas(curvas))
                        {
                            log.warn("voltas", format!("medidas da volta {n} não guardadas: {e}"));
                        }
                    }
                    acordar_envio();
                }
                continue;
            }
            Entrega::Desfeita { geracao, numero } => {
                if let Some(p) = desta(geracao) {
                    if let Err(e) = voltas::desfazer_volta(p, u16::from(numero)) {
                        log.warn("voltas", format!("volta {numero} por desfazer: {e}"));
                    }
                    acordar_envio();
                }
                continue;
            }
            Entrega::Acabou { geracao } => {
                if let Some(p) = desta(geracao) {
                    if let Err(e) = voltas::parar_sessao(p) {
                        log.warn("voltas", format!("sessão por fechar: {e}"));
                    }
                    acordar_envio();
                }
                continue;
            }
            Entrega::Equipa { geracao, linhas } => {
                if let Some((g, p_id, p)) = &atual
                    && *g == geracao
                    && conta.piloto().as_deref() == Some(p_id.as_str())
                    && let Err(e) = voltas::guardar_equipa(p, &linhas_equipa(&linhas))
                {
                    log.warn("voltas", format!("equipa da sessão não guardada: {e}"));
                }
                acordar_envio();
                continue;
            }
            Entrega::Resumo { geracao, resumo } => {
                // Só a sessão em curso na fila (uma sessão sem voltas não tem pasta).
                if let Some((g, p_id, p)) = &atual
                    && *g == geracao
                    && conta.piloto().as_deref() == Some(p_id.as_str())
                    && let Err(e) = voltas::guardar_resumo(p, &resumo_sessao(&resumo))
                {
                    log.warn("voltas", format!("resumo da sessão não guardado: {e}"));
                }
                continue;
            }
        };
        let dos_extras = v.extras.take();
        if dos_extras.is_some() {
            EXTRAS_EM_TRANSITO.fetch_sub(1, Ordering::SeqCst);
        }
        // Sem conta ligada não se guarda telemetria no PC (nem enche o disco). A sessão fica
        // presa ao piloto: nunca vai para outra conta que se ligue depois.
        let piloto = conta.piloto();
        let Some(piloto) = piloto else { continue };
        let ficheiro = match drivingai_lapfile::encode(&v.lap) {
            Ok(f) => f,
            Err(e) => {
                log.warn(
                    "voltas",
                    format!("volta {} não se comprimiu: {e}", v.lap.number),
                );
                continue;
            }
        };
        let pasta = match &atual {
            Some((g, p_id, p)) if *g == v.generation && *p_id == piloto => p.clone(),
            _ => {
                // Sessão nova (ou outra conta): a anterior acabou.
                if let Some((_, _, p)) = atual.take() {
                    let _ = voltas::fechar_sessao(&p);
                }
                let ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis());
                let id = format!("{ms:013}-{}", v.generation);
                match voltas::guardar_sessao(&fila, &id, &piloto, &nova_sessao(&v)) {
                    Ok(p) => {
                        atual = Some((v.generation, piloto.clone(), p.clone()));
                        p
                    }
                    Err(e) => {
                        log.warn("voltas", format!("sessão não guardada: {e}"));
                        continue;
                    }
                }
            }
        };
        // Tempo estimado (o jogo não o deu) não vai como se fosse o oficial.
        let tempo_ms = (v.lap.time_ms > 0 && !v.lap.time_estimated).then_some(v.lap.time_ms);
        let meta = MetaVolta {
            numero: u16::from(v.lap.number),
            tempo_ms,
            // Só medidos a sério (sem estimativas nem buracos), e só com tempo oficial.
            microsetores_ms: tempo_ms.and_then(|_| {
                v.lap
                    .measured_microsectors_ms(drivingai_core::DEFAULT_MICROSECTORS)
            }),
            s1_ms: v.setores_ms.map(|s| s[0]),
            s2_ms: v.setores_ms.map(|s| s[1]),
            s3_ms: v.setores_ms.map(|s| s[2]),
            valida: v.lap.valid,
            curvas: metricas(&v.corners),
            mapa: v.map.as_ref().map(|m| voltas::Mapa {
                pontos: m.points.clone(),
                curvas: m.corners.clone(),
            }),
            setup: v.setup.as_ref().and_then(setup_json),
            combustivel_kg: v.consumo.combustivel_kg,
            desgaste_pct: v.consumo.desgaste_pct,
            composto: v.consumo.composto,
            anulada_m: v.lap.invalidated_m,
        };
        if voltas::resumo_ja_seguiu(&pasta) && truncada != Some(v.generation) {
            truncada = Some(v.generation);
            log.warn(
                "voltas",
                "a sessão continuou depois de uma pausa longa: as voltas seguem para a mesma \
                 sessão, mas o resumo da licença já tinha seguido e só conta até à pausa",
            );
        }
        let guardada = voltas::guardar_volta(&pasta, &meta, &ficheiro);
        if let Err(e) = &guardada {
            log.warn(
                "voltas",
                format!("volta {} não guardada: {e}", v.lap.number),
            );
        }
        // Contagens da licença até agora: a última volta da sessão traz o resumo final.
        // Nos três jogos (o iRacing e o ACC traduzem os incidentes para os eventos do F1).
        if let Err(e) = voltas::guardar_resumo(&pasta, &resumo_sessao(&v.licenca)) {
            log.warn("voltas", format!("resumo da sessão não guardado: {e}"));
        }
        acordar_envio();
        // No fim de tudo, com a volta já guardada: o envio só começa daqui a uns segundos.
        if let Some(x) = dos_extras
            && guardada.is_ok()
        {
            protegido(log, "extras da volta", || guardar_extras(&pasta, &x));
        }
    }
}

/// Um passo dos extras: um erro, ou mesmo um *panic*, fica no registo e não chega à volta.
fn protegido(log: &drivingai_diag::Log, o_que: &str, f: impl FnOnce() -> Result<(), String>) {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    if let Err(e) = r.unwrap_or_else(|_| Err("erro interno".into())) {
        log.warn("extras", format!("{o_que} por guardar: {e}"));
    }
}

/// Comprime os extras de uma volta e põe-nos na fila, ao lado dela.
fn guardar_extras(pasta: &Path, x: &ExtrasVolta) -> Result<(), String> {
    let ficheiro = match &x.ficheiro {
        Some(f) => Some(drivingai_extras::formato::comprimir(f).map_err(|e| e.to_string())?),
        None => None,
    };
    let carro = x.carro.json();
    if ficheiro.is_none() && carro.is_none() {
        return Ok(());
    }
    extras::guardar_extras(
        pasta,
        u16::from(x.numero),
        carro.as_ref(),
        ficheiro.as_deref(),
    )
    .map_err(|e| e.to_string())
}

/// As medidas por curva do motor, com os nomes das colunas da cloud.
fn metricas(curvas: &[drivingai_engineer::CornerMetric]) -> Vec<voltas::MetricaCurva> {
    curvas
        .iter()
        .map(|c| voltas::MetricaCurva {
            curva: c.corner,
            travagem_m: c.brake_m,
            vmin_kmh: c.min_speed_kmh,
            aceleracao_m: c.throttle_m,
            delta_ms: c.delta_ms,
        })
        .collect()
}

/// O setup do jogo para a cloud: nomes curtos e números (a mesma regra da base de dados).
/// Valores impossíveis (NaN, infinito) deitam o setup fora (é um extra).
fn setup_json(c: &drivingai_telemetry_f1::CarSetup) -> Option<serde_json::Value> {
    let f = |x: f32| -> Option<f64> {
        x.is_finite()
            .then(|| (f64::from(x) * 100.0).round() / 100.0)
    };
    let [te, td, fe, fd] = c.tyre_pressure_psi;
    let v = json!({
        "asa_frente": c.front_wing,
        "asa_tras": c.rear_wing,
        "diferencial_acelerar": c.on_throttle,
        "diferencial_sem_acelerar": c.off_throttle,
        "camber_frente": f(c.front_camber)?,
        "camber_tras": f(c.rear_camber)?,
        "convergencia_frente": f(c.front_toe)?,
        "convergencia_tras": f(c.rear_toe)?,
        "suspensao_frente": c.front_suspension,
        "suspensao_tras": c.rear_suspension,
        "barra_frente": c.front_anti_roll_bar,
        "barra_tras": c.rear_anti_roll_bar,
        "altura_frente": c.front_suspension_height,
        "altura_tras": c.rear_suspension_height,
        "pressao_travoes": c.brake_pressure,
        "reparticao_travoes": c.brake_bias,
        "travao_motor": c.engine_braking,
        "pneus_psi": { "te": f(te)?, "td": f(td)?, "fe": f(fe)?, "fd": f(fd)? },
        "lastro": c.ballast,
        // ⚠️ Por confirmar num registo real: se é o combustível do setup ou o do carro agora.
        "combustivel": f(c.fuel_load)?,
    });
    voltas::setup_ok(&v).then_some(v)
}

fn resumo_sessao(r: &drivingai_pipeline::ResumoLicenca) -> voltas::ResumoSessao {
    voltas::ResumoSessao {
        km: r.km,
        incidentes: r.incidentes,
        contactos: r.contactos,
        saidas_pista: r.saidas_pista,
        acidentes_causados: r.acidentes_causados,
        penalizacoes: r.penalizacoes,
        voltas_apagadas: r.voltas_apagadas,
        adversarios: r.adversarios,
        terminou: r.terminou,
    }
}

/// Envia o que houver na fila. Devolve se correu bem (senão o próximo envio espera mais).
fn enviar(cfg: &Config, conta: &Conta, log: &drivingai_diag::Log, modo: Modo) -> bool {
    let fila = pasta_fila();
    // Sem conta ligada não há para onde enviar (e não é uma falha).
    if !fila.exists() || conta.vista() != crate::conta::Vista::Ligada {
        return true;
    }
    if modo == Modo::Sair {
        // Sem renovar a sessão: um token trocado a meio do fecho podia perder a conta.
        let Some(token) = conta.access_token() else {
            return false;
        };
        let (https, inicio) = (Https::com_prazo(PRAZO_AO_SAIR), Instant::now());
        let t = AoSair {
            transporte: &https,
            acabou: &|| inicio.elapsed() >= PRAZO_AO_SAIR,
        };
        let r = voltas::enviar_fila(&fila, cfg, &t, &token, POR_VEZ);
        registar(log, &r);
        return !r.parou && !r.sessao_expirada;
    }
    let podadas = voltas::podar_fila(&fila, MAX_FILA_BYTES);
    if podadas > 0 {
        log.info(
            "voltas",
            format!("{podadas} sessões antigas saíram da fila (espaço ou idade)"),
        );
    }
    let https = Https::default();
    for tentativa in 0..2 {
        let Some(token) = conta.access_token() else {
            conta.renovar();
            continue;
        };
        let r = voltas::enviar_fila(&fila, cfg, &https, &token, POR_VEZ);
        registar(log, &r);
        if r.sessao_expirada && tentativa == 0 {
            conta.renovar();
            continue;
        }
        let correu_bem = !r.parou && !r.sessao_expirada;
        // Com a fila normal toda entregue é que é a vez dos extras. O que lhes acontecer não
        // muda a resposta: o ritmo do envio é o das voltas.
        if correu_bem && r.enviadas + r.recusadas + r.curvas_tarde < POR_VEZ {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                enviar_extras(&fila, cfg, conta, log);
            }));
            if r.is_err() {
                log.warn("extras", "o envio dos extras parou por um erro interno");
            }
        }
        return correu_bem;
    }
    // Sem sessão, mesmo depois de a renovar.
    false
}

/// Uma ronda dos extras. Não devolve nada: só fica no registo.
fn enviar_extras(fila: &Path, cfg: &Config, conta: &Conta, log: &drivingai_diag::Log) {
    let a_fechar = || A_FECHAR.load(Ordering::SeqCst);
    // Um pedido que vá a meio quando a app fecha larga-se: o prazo de quem fecha é o da última
    // volta.
    let t = Largavel {
        transporte: Arc::new(Https::com_prazo(PRAZO_EXTRAS)),
        a_fechar: &a_fechar,
    };
    for tentativa in 0..2 {
        let Some(token) = conta.access_token() else {
            return;
        };
        let concorrentes = crate::concorrentes::agora(conta);
        let r = extras::enviar_extras(fila, cfg, &t, &token, concorrentes, &a_fechar);
        registar_extras(log, &r);
        // Ao fechar não se renova (ver `enviar`).
        if r.sessao_expirada && tentativa == 0 && !a_fechar() {
            conta.renovar();
            continue;
        }
        if r.ha_mais {
            acordar_envio();
        }
        return;
    }
}

/// O que os extras fizeram, no registo. O mesmo motivo de espera (um servidor antigo responde o
/// mesmo a cada ronda) só se escreve uma vez.
fn registar_extras(log: &drivingai_diag::Log, r: &ResumoExtras) {
    static ULTIMO: Mutex<Option<String>> = Mutex::new(None);
    let mut ultimo = ULTIMO.lock().unwrap_or_else(PoisonError::into_inner);
    let fez = r.linhas + r.ficheiros + r.quadros + r.desfeitas + r.fora + r.sem_concorrentes > 0;
    if !fez && (r.adiado.is_none() || *ultimo == r.adiado) {
        return;
    }
    ultimo.clone_from(&r.adiado);
    log.info(
        "extras",
        format!(
            "extras das voltas: {} linhas, {} ficheiros e {} quadros enviados; {} desfeitos, {} \
             recusados; {} sem os outros carros{}",
            r.linhas,
            r.ficheiros,
            r.quadros,
            r.desfeitas,
            r.fora,
            r.sem_concorrentes,
            r.adiado
                .as_deref()
                .map(|m| format!("; o resto fica para depois ({m})"))
                .unwrap_or_default()
        ),
    );
}

fn registar(log: &drivingai_diag::Log, r: &voltas::ResumoVoltas) {
    if r.enviadas
        + r.recusadas
        + r.curvas_tarde
        + r.curvas_falhadas
        + r.resumos
        + r.resumos_recusados
        > 0
        || r.adiado.is_some()
    {
        log.info(
            "voltas",
            format!(
                "voltas: {} enviadas, {} recusadas, {} com as medidas por curva enviadas \
                 depois, {} sem elas; resumos da licença: {} aceites, {} recusados{}",
                r.enviadas,
                r.recusadas,
                r.curvas_tarde,
                r.curvas_falhadas,
                r.resumos,
                r.resumos_recusados,
                r.adiado
                    .as_deref()
                    .map(|m| format!("; fica para depois ({m})"))
                    .unwrap_or_default()
            ),
        );
    }
}

/// O resumo de cada especialista para a cloud: as frases passam a ids dos pedaços de voz (o
/// site mostra-as na língua de quem vê); uma frase sem pedaços fica vazia.
fn linhas_equipa(linhas: &[drivingai_engineer::TeamSummary]) -> Vec<voltas::LinhaEquipa> {
    let pedacos = |t: &str| drivingai_engineer::speech::pieces(t).unwrap_or_default();
    linhas
        .iter()
        .map(|l| voltas::LinhaEquipa {
            id: l.who.id().to_string(),
            observacoes: l.observed,
            ditas: l.said.min(l.observed),
            ultima: pedacos(&l.last),
            importante: l.important.as_deref().map(pedacos).unwrap_or_default(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sessao_diz_se_os_numeros_das_curvas_sao_os_oficiais() {
        assert_eq!(
            condicoes(Condition::Dry, Some(30), true),
            json!({ "inicio": "seco", "curvas": "oficiais", "temperatura_pista": 30 })
        );
        // Sem tabela da pista (ou noutro jogo): nada, como nas sessões antigas.
        assert_eq!(
            condicoes(Condition::LightRain, None, false),
            json!({ "inicio": "chuva-fraca" })
        );
    }

    #[test]
    fn ano_das_regras_segue_o_carro() {
        assert_eq!(ano_regras(Game::F1_25, Some(Formula::F1_2026)), 2026);
        assert_eq!(ano_regras(Game::F1_25, Some(Formula::F1_2025)), 2025);
        assert_eq!(ano_regras(Game::F1_25, Some(Formula::F2)), 2026);
        assert_eq!(ano_regras(Game::F1_25, None), 2026);
        assert_eq!(ano_regras(Game::Acc, None), ano_atual());
    }
}

#[cfg(test)]
#[path = "extras_tests.rs"]
mod extras_tests;
