//! Briefing do desafio semanal (passo 4.9): parado na garagem ou nas boxes, com a voz calada,
//! quando a pista e a condição da sessão (F1 25) são as do desafio da semana, o engenheiro diz
//! em que lugar está o piloto e o tempo a bater. Uma vez por sessão do jogo; nunca em corrida
//! (seria numa paragem nas boxes). Pela voz da conversa (não é tempo real). Corre na thread
//! dos desafios ([`crate::desafios`]), depois do briefing do desafio da pista e antes do
//! programa do dia: um de cada vez, sem se atropelarem.

use std::time::{Duration, Instant};

use drivingai_cloud::desafio_semanal::{self, Semanal};
use drivingai_cloud::preferencias::Falha;
use drivingai_cloud::{Config, Https};
use drivingai_engineer::Condition;

use crate::agent::Agent;
use crate::conta::Conta;

/// O desafio e a classificação guardam-se este tempo (a classificação muda devagar).
const VALIDADE: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
pub struct Estado {
    /// A sessão do jogo que já teve briefing (ou que não é a do desafio).
    feita: Option<u32>,
    /// O desafio lido, de que conta e quando.
    lido: Option<(String, Instant, Option<Semanal>)>,
}

/// A sessão conta para o desafio: só no F1 25 (o único jogo de que a app sabe a pista aqui),
/// com o carro (a categoria: F1, F2…) e a condição do desafio. Noutras, as voltas não contam.
fn e_o_desafio(d: &Semanal, pista: i8, carro: &str, condicao: Condition) -> bool {
    d.jogo == "f1-25"
        && d.carro == carro
        && d.pista == format!("pista:{pista}")
        && d.condicao == crate::voltas::condicao(condicao)
}

/// Faz o briefing desta sessão, se for o caso. `true` quando já está tratado (dito ou não se
/// aplica); `false` enquanto ainda pode vir a dizer-se (voz ocupada, rede, piloto em pista).
pub fn semanal(
    cfg: &Config,
    conta: &Conta,
    agent: &Agent,
    log: &drivingai_diag::Log,
    estado: &mut Estado,
    (sessao, pista, carro, condicao): (u32, i8, &str, Condition),
) -> bool {
    if estado.feita == Some(sessao) {
        return true;
    }
    if agent.is_race() || agent.detail_minimal() {
        estado.feita = Some(sessao);
        return true;
    }

    // Só parado na garagem ou nas boxes, com a voz calada (o briefing do desafio da pista
    // e o programa do dia, se os houver, já terão sido ditos ou esperam a vez).
    if !agent.quiet_for_briefing() {
        return false;
    }
    let (Some(uid), Some(token)) = (conta.piloto(), conta.access_token()) else {
        return false;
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
                return false;
            }
            Err(Falha::Recusada(c)) => {
                log.warn(
                    "desafio semanal",
                    format!("a conta recusou o desafio ({c})"),
                );
                estado.feita = Some(sessao);
                return true;
            }
            // Rede: tenta outra vez daqui a pouco.
            Err(Falha::Passageira(_)) => return false,
        }
    }
    let Some((_, _, Some(d))) = &estado.lido else {
        // Sem desafio esta semana: nada a dizer nesta sessão.
        estado.feita = Some(sessao);
        return true;
    };
    if !e_o_desafio(d, pista, carro, condicao) {
        estado.feita = Some(sessao);
        return true;
    }
    let s = drivingai_engineer::weekly::WeeklyStanding {
        entered: d.entrou,
        mine: d.meu,
        leader_ms: d.primeiro_ms,
    };
    let Some(texto) = drivingai_engineer::weekly::weekly_briefing(s, agent.lingua()) else {
        estado.feita = Some(sessao);
        return true;
    };
    // Se a voz da conversa estava ocupada (outro briefing ao mesmo tempo) ou o piloto já
    // saiu, tenta na próxima volta desta thread; o agente só diz se ainda for o momento.
    if agent.say_conversation(sessao, &texto) {
        estado.feita = Some(sessao);
        log.info("desafio semanal", "briefing do desafio semanal");
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_o_carro_do_desafio_conta() {
        let mut d = Semanal {
            jogo: "f1-25".into(),
            pista: "pista:3".into(),
            carro: "f1".into(),
            condicao: "seco".into(),
            entrou: true,
            meu: None,
            primeiro_ms: None,
        };
        assert!(e_o_desafio(&d, 3, "f1", Condition::Dry));
        assert!(!e_o_desafio(&d, 3, "f2", Condition::Dry), "F2 no de F1");
        assert!(!e_o_desafio(&d, 3, "f1-2025", Condition::Dry));
        assert!(!e_o_desafio(&d, 4, "f1", Condition::Dry));
        assert!(!e_o_desafio(&d, 3, "f1", Condition::HeavyRain));
        // Um desafio de F2 vale para quem anda de F2.
        d.carro = "f2".into();
        assert!(e_o_desafio(&d, 3, "f2", Condition::Dry));
    }
}
