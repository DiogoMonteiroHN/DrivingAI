//! Voltas para a cloud (passo 2.2, parte 4): cada volta fechada é comprimida e guardada numa
//! fila no PC (só com a conta ligada) e enviada a cada 2 min, com a sessão do piloto.
//! Duas threads à parte: nada disto atrasa a telemetria nem a voz.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use drivingai_cloud::voltas::{self, MetaVolta, NovaSessao};
use drivingai_cloud::{Config, Https};
use drivingai_engineer::Condition;
use drivingai_pipeline::ClosedLap;
use drivingai_telemetry_f1::SessionKind;
use serde_json::json;

use crate::conta::{Conta, Vista};

/// Entre voltas de envio.
const ENVIO_A_CADA: Duration = Duration::from_secs(120);
/// Voltas enviadas de cada vez (≈ 330 KB cada): o resto segue na volta seguinte.
const POR_VEZ: usize = 30;
/// Voltas à espera de serem guardadas (se a thread se atrasar, as novas perdem-se).
const FILA_MEMORIA: usize = 16;
/// Espaço máximo da fila no disco (as sessões mais antigas saem primeiro).
const MAX_FILA_BYTES: u64 = 500 * 1024 * 1024;

fn tipo_sessao(k: SessionKind) -> &'static str {
    match k {
        SessionKind::Race => "corrida",
        SessionKind::Qualifying | SessionKind::SprintShootout => "qualificacao",
        SessionKind::TimeTrial => "contra-relogio",
        SessionKind::Practice | SessionKind::Unknown => "treino",
    }
}

fn condicao(c: Condition) -> &'static str {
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
        jogo: "f1-25".into(),
        // A app lê o formato de telemetria 2026 (2026 Season Pack).
        ano_regras: 2026,
        pista: v
            .track_id
            .map_or_else(|| "pista:?".into(), |id| format!("pista:{id}")),
        carro: "f1".into(),
        tipo_sessao: tipo_sessao(v.session_kind).into(),
        condicoes: json!({ "inicio": condicao(v.condition) }),
    }
}

/// Pasta da fila (dentro dos dados da app).
pub fn pasta_fila() -> PathBuf {
    crate::data_dir().join("voltas")
}

/// Arranca as duas threads; devolve onde o agente manda as voltas fechadas.
pub fn iniciar(log: Arc<drivingai_diag::Log>, conta: Arc<Conta>) -> Option<SyncSender<ClosedLap>> {
    let cfg = Config::from_build()?;
    let (tx, rx) = mpsc::sync_channel::<ClosedLap>(FILA_MEMORIA);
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
    let _ = thread::Builder::new()
        .name("voltas-envio".into())
        .spawn(move || {
            loop {
                thread::sleep(ENVIO_A_CADA);
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    enviar(&cfg, &conta, &l2)
                }));
                if r.is_err() {
                    l2.warn("voltas", "o envio de voltas parou por um erro interno");
                    return;
                }
            }
        });
    Some(tx)
}

fn guardar(rx: &Receiver<ClosedLap>, conta: &Conta, log: &drivingai_diag::Log) {
    let fila = pasta_fila();
    // O que está na fila é de antes desta execução: essas sessões já acabaram.
    voltas::fechar_todas(&fila);
    // A sessão em curso (geração do pipeline, piloto, pasta).
    let mut atual: Option<(u32, String, PathBuf)> = None;
    while let Ok(v) = rx.recv() {
        // Sem conta ligada não se guarda telemetria no PC (nem enche o disco). A sessão fica
        // presa ao piloto: nunca vai para outra conta que se ligue depois.
        let piloto = (conta.vista() == Vista::Ligada)
            .then(|| conta.access_token())
            .flatten()
            .and_then(|t| voltas::piloto_do_token(&t));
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
        let meta = MetaVolta {
            numero: u16::from(v.lap.number),
            // Tempo estimado (o jogo não o deu) não vai como se fosse o oficial.
            tempo_ms: (v.lap.time_ms > 0 && !v.lap.time_estimated).then_some(v.lap.time_ms),
            s1_ms: None,
            s2_ms: None,
            s3_ms: None,
            valida: v.lap.valid,
        };
        if let Err(e) = voltas::guardar_volta(&pasta, &meta, &ficheiro) {
            log.warn(
                "voltas",
                format!("volta {} não guardada: {e}", v.lap.number),
            );
        }
    }
}

fn enviar(cfg: &Config, conta: &Conta, log: &drivingai_diag::Log) {
    let fila = pasta_fila();
    if !fila.exists() {
        return;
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
        if r.enviadas + r.recusadas > 0 || r.adiado.is_some() {
            log.info(
                "voltas",
                format!(
                    "voltas: {} enviadas, {} recusadas{}",
                    r.enviadas,
                    r.recusadas,
                    r.adiado
                        .as_deref()
                        .map(|m| format!("; fica para depois ({m})"))
                        .unwrap_or_default()
                ),
            );
        }
        if r.sessao_expirada && tentativa == 0 {
            conta.renovar();
            continue;
        }
        return;
    }
}
