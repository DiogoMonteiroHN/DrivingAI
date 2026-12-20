//! Preferências do piloto na conta (passo 3.7): seguem o piloto de PC para PC.
//!
//! Ao arrancar (com a conta ligada): se há mudanças deste PC por enviar, enviam-se; senão
//! aplicam-se as da conta. Depois, cada mudança feita aqui vai para a conta. Numa thread
//! própria: nunca atrasa a telemetria nem a voz.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use drivingai_cloud::preferencias::{self, Falha};
use drivingai_cloud::{Config, Https};

use crate::agent::Agent;
use crate::conta::Conta;

/// De quanto em quanto tempo se vê se há algo a enviar (ou a receber, até à primeira vez).
const A_CADA: Duration = Duration::from_secs(30);

pub fn iniciar(log: Arc<drivingai_diag::Log>, conta: Arc<Conta>, agent: Arc<Agent>) {
    let Some(cfg) = Config::from_build() else {
        return;
    };
    let _ = thread::Builder::new()
        .name("preferencias".into())
        .spawn(move || {
            let mut sincronizado = false;
            loop {
                thread::sleep(A_CADA);
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    passo(&cfg, &conta, &agent, &log, &mut sincronizado)
                }));
                if r.is_err() {
                    log.warn("preferências", "a sincronização parou por um erro interno");
                    return;
                }
            }
        });
}

fn passo(
    cfg: &Config,
    conta: &Conta,
    agent: &Agent,
    log: &drivingai_diag::Log,
    sincronizado: &mut bool,
) {
    let Some(token) = conta.access_token() else {
        return;
    };
    let https = Https::default();
    let r = if agent.prefs_pending() {
        preferencias::enviar(cfg, &https, &token, &agent.prefs_text()).map(|()| {
            agent.prefs_sent();
        })
    } else if !*sincronizado {
        preferencias::buscar(cfg, &https, &token).map(|da_conta| {
            if let Some(t) = da_conta
                && t != agent.prefs_text()
            {
                agent.replace_prefs_from_cloud(&t);
            }
        })
    } else {
        return;
    };
    match r {
        Ok(()) => *sincronizado = true,
        Err(Falha::Expirada) => conta.renovar(),
        Err(Falha::Recusada(c)) => {
            // Não insistir com o mesmo texto: fica para a próxima mudança.
            agent.prefs_sent();
            *sincronizado = true;
            log.warn("preferências", format!("a conta recusou ({c})"));
        }
        Err(Falha::Passageira(_)) => {}
    }
}
