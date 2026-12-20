//! Preferências do piloto na conta (passo 3.7): seguem o piloto de PC para PC.
//!
//! Na primeira vez com cada conta lê-se sempre a da conta antes de enviar o que quer que
//! seja: se a conta tem preferências, ganham (a menos que as mudanças por enviar deste PC
//! sejam dessa mesma conta); se não tem, enviam-se as deste PC. Depois, cada mudança feita
//! aqui vai para a conta. Trocar de conta recomeça. Numa thread própria: nunca atrasa a
//! telemetria nem a voz.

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
            // A conta com que já se sincronizou nesta execução.
            let mut sincronizado: Option<String> = None;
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
    sincronizado: &mut Option<String>,
) {
    let (Some(uid), Some(token)) = (conta.piloto(), conta.access_token()) else {
        return;
    };
    let https = Https::default();
    let r = if sincronizado.as_deref() == Some(uid.as_str()) {
        if !agent.prefs_pending() {
            return;
        }
        enviar(cfg, &https, &token, agent)
    } else {
        primeira_vez(cfg, &https, &token, &uid, agent)
    };
    match r {
        Ok(()) => *sincronizado = Some(uid),
        Err(Falha::Expirada) => conta.renovar(),
        Err(Falha::Recusada(c)) => {
            // Não insistir com o mesmo texto: fica para a próxima mudança.
            agent.prefs_forget_pending();
            *sincronizado = Some(uid);
            log.warn(
                "preferências",
                format!("a conta recusou as preferências ({c})"),
            );
        }
        Err(Falha::Passageira(_)) => {}
    }
}

fn enviar(cfg: &Config, t: &Https, token: &str, agent: &Agent) -> Result<(), Falha> {
    let texto = agent.prefs_text();
    preferencias::enviar(cfg, t, token, &texto)?;
    agent.prefs_sent(&texto);
    Ok(())
}

fn primeira_vez(
    cfg: &Config,
    t: &Https,
    token: &str,
    uid: &str,
    agent: &Agent,
) -> Result<(), Falha> {
    let da_conta = preferencias::buscar(cfg, t, token)?;
    let mesma_conta = agent.prefs_account().as_deref() == Some(uid);
    match da_conta {
        // Mudanças deste PC, feitas com esta conta: vão para a conta.
        Some(_) if agent.prefs_pending() && mesma_conta => enviar(cfg, t, token, agent)?,
        // A conta já tem preferências: ganham (outro PC, ou outra conta antes neste).
        Some(texto) => {
            agent.prefs_forget_pending();
            if texto != agent.prefs_text() {
                agent.replace_prefs_from_cloud(&texto);
            }
        }
        // A conta ainda não tem: as deste PC (nada se perde).
        None => enviar(cfg, t, token, agent)?,
    }
    agent.set_prefs_account(uid);
    Ok(())
}
