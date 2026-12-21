//! Duelo em pista (passo 3.12, PLANO §4.20): no início de cada sessão (e quando a condição
//! muda), vai buscar à cloud a volta do colega de equipa mais rápido que partilha no duelo,
//! na mesma pista, carro e condição, e dá-a ao engenheiro como referência. Em pista, o
//! engenheiro diz só pedaços gravados ("Curva 6: o teu colega ganha-te 0,2 segundos.").
//! Numa thread própria: nunca atrasa a telemetria nem a voz.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use drivingai_cloud::duelo;
use drivingai_cloud::preferencias::Falha;
use drivingai_cloud::{Config, Https};
use drivingai_engineer::Condition;

use crate::agent::Agent;
use crate::conta::Conta;

/// De quanto em quanto tempo se vê se começou uma sessão nova ou mudou a condição.
const A_CADA: Duration = Duration::from_secs(10);
/// Só o F1 25 (a pista vem do id do jogo, como no resto da cloud) e o seu carro.
const JOGO: &str = "f1-25";
const CARRO: &str = "f1";

pub fn iniciar(log: Arc<drivingai_diag::Log>, conta: Arc<Conta>, agent: Arc<Agent>) {
    let Some(cfg) = Config::from_build() else {
        return;
    };
    let _ = thread::Builder::new().name("duelo".into()).spawn(move || {
        let mut feito: Option<(u32, Condition)> = None;
        loop {
            thread::sleep(A_CADA);
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                passo(&cfg, &conta, &agent, &log, &mut feito)
            }));
            if r.is_err() {
                log.warn("duelo", "erro interno no duelo em pista");
            }
        }
    });
}

fn passo(
    cfg: &Config,
    conta: &Conta,
    agent: &Agent,
    log: &drivingai_diag::Log,
    feito: &mut Option<(u32, Condition)>,
) {
    let Some((sessao, pista, condicao)) = agent.track_now() else {
        return;
    };
    // Uma vez por sessão e condição (tenta outra vez só se a rede falhar).
    if *feito == Some((sessao, condicao)) {
        return;
    }
    let Some(token) = conta.access_token() else {
        return;
    };
    let pista = format!("pista:{pista}");
    let cond = crate::voltas::condicao(condicao);
    let https = Https::default();
    let volta = match duelo::volta_do_colega(cfg, &https, &token, JOGO, &pista, CARRO, cond) {
        Ok(v) => v,
        Err(Falha::Expirada) => {
            conta.renovar();
            return;
        }
        Err(Falha::Recusada(c)) => {
            log.warn("duelo", format!("a conta recusou o duelo ({c})"));
            *feito = Some((sessao, condicao));
            return;
        }
        Err(Falha::Passageira(_)) => return,
    };
    *feito = Some((sessao, condicao));
    let Some(v) = volta else {
        // Sem colega que partilhe (ou sem voltas iguais): sem duelo nesta condição.
        agent.set_duel_reference(sessao, condicao, None);
        return;
    };
    let bytes = match duelo::descarregar(cfg, &https, &token, &v) {
        Ok(b) => b,
        Err(Falha::Passageira(_)) | Err(Falha::Expirada) => {
            // Tenta outra vez daqui a pouco.
            *feito = None;
            return;
        }
        Err(Falha::Recusada(c)) => {
            log.warn(
                "duelo",
                format!("o ficheiro da volta do colega foi recusado ({c})"),
            );
            return;
        }
    };
    // Dados de fora: o lapfile limita e verifica tudo; um ficheiro estragado não se usa.
    match drivingai_lapfile::decode(&bytes) {
        Ok(lap) if lap.usable() => {
            agent.set_duel_reference(sessao, condicao, Some(lap));
            log.info("duelo", "volta do colega pronta para o duelo em pista");
        }
        _ => log.warn("duelo", "a volta do colega não se pôde ler"),
    }
}
