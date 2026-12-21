//! Briefing do desafio semanal (passo 4.9): parado na garagem ou nas boxes, com a voz calada,
//! quando a pista e a condição da sessão (F1 25) são as do desafio da semana, o engenheiro diz
//! em que lugar está o piloto e o tempo a bater. Uma vez por sessão do jogo. Pela voz da
//! conversa (não é tempo real). Numa thread própria: nunca atrasa a telemetria nem a voz.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use drivingai_cloud::desafio_semanal::{self, Semanal};
use drivingai_cloud::preferencias::Falha;
use drivingai_cloud::{Config, Https};

use crate::agent::Agent;
use crate::conta::Conta;

/// De quanto em quanto tempo se vê se começou uma sessão nova.
const A_CADA: Duration = Duration::from_secs(10);
/// O desafio e a classificação guardam-se este tempo (a classificação muda devagar).
const VALIDADE: Duration = Duration::from_secs(5 * 60);

pub fn iniciar(log: Arc<drivingai_diag::Log>, conta: Arc<Conta>, agent: Arc<Agent>) {
    let Some(cfg) = Config::from_build() else {
        return;
    };
    let _ = thread::Builder::new()
        .name("desafio-semanal".into())
        .spawn(move || {
            let mut estado = Estado::default();
            loop {
                thread::sleep(A_CADA);
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    passo(&cfg, &conta, &agent, &log, &mut estado)
                }));
                if r.is_err() {
                    log.warn(
                        "desafio semanal",
                        "erro interno no briefing do desafio semanal",
                    );
                }
            }
        });
}

#[derive(Default)]
struct Estado {
    /// A sessão do jogo que já teve briefing (ou que não é a do desafio).
    feita: Option<u32>,
    /// O desafio lido, de que conta e quando.
    lido: Option<(String, Instant, Option<Semanal>)>,
}

fn passo(
    cfg: &Config,
    conta: &Conta,
    agent: &Agent,
    log: &drivingai_diag::Log,
    estado: &mut Estado,
) {
    let Some((sessao, pista, condicao)) = agent.track_now() else {
        return;
    };
    if estado.feita == Some(sessao) {
        return;
    }
    // Só parado na garagem ou nas boxes, com a voz calada (o briefing do desafio da pista
    // e o programa do dia, se os houver, já terão sido ditos ou esperam a vez).
    if !agent.quiet_for_briefing() {
        return;
    }
    let (Some(uid), Some(token)) = (conta.piloto(), conta.access_token()) else {
        return;
    };
    let fresco = estado
        .lido
        .as_ref()
        .is_some_and(|(u, quando, _)| *u == uid && quando.elapsed() < VALIDADE);
    if !fresco {
        match desafio_semanal::buscar(cfg, &Https::default(), &token) {
            Ok(s) => estado.lido = Some((uid, Instant::now(), s)),
            Err(Falha::Expirada) => {
                conta.renovar();
                return;
            }
            Err(Falha::Recusada(c)) => {
                log.warn(
                    "desafio semanal",
                    format!("a conta recusou o desafio ({c})"),
                );
                estado.feita = Some(sessao);
                return;
            }
            // Rede: tenta outra vez daqui a pouco.
            Err(Falha::Passageira(_)) => return,
        }
    }
    let Some((_, _, Some(d))) = &estado.lido else {
        // Sem desafio esta semana: nada a dizer nesta sessão.
        estado.feita = Some(sessao);
        return;
    };
    // Só no F1 25 (o único jogo de que a app sabe a pista aqui), com o carro e a condição
    // do desafio: noutras condições as voltas não contam.
    if d.jogo != "f1-25"
        || d.carro != "f1"
        || d.pista != format!("pista:{pista}")
        || d.condicao != crate::voltas::condicao(condicao)
    {
        estado.feita = Some(sessao);
        return;
    }
    let s = drivingai_engineer::weekly::WeeklyStanding {
        entered: d.entrou,
        mine: d.meu,
        leader_ms: d.primeiro_ms,
    };
    let Some(texto) = drivingai_engineer::weekly::weekly_briefing(s, agent.lingua()) else {
        estado.feita = Some(sessao);
        return;
    };
    // Se a voz da conversa estava ocupada (outro briefing ao mesmo tempo) ou o piloto já
    // saiu, tenta na próxima volta desta thread; o agente só diz se ainda for o momento.
    if agent.say_conversation(sessao, &texto) {
        estado.feita = Some(sessao);
        log.info("desafio semanal", "briefing do desafio semanal");
    }
}
