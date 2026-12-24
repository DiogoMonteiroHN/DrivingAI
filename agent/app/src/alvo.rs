//! Volta-alvo em pista (passo 3.6 parte 2, PLANO §4.6): no início de cada sessão (e quando a
//! condição muda), vai buscar à cloud a volta-alvo adaptável do piloto para a pista, carro e
//! condição (a mesma do site, "O meu estilo") e dá-a ao engenheiro, que a diz ao sair das
//! boxes e avisa quando é batida (só pedaços gravados). Numa thread própria: nunca atrasa a
//! telemetria nem a voz.
//!
//! Pede-se uma vez por sessão e condição: as voltas desta sessão só contam para o alvo da
//! seguinte. Falhas de rede tentam outra vez com espera a crescer (10 s, 20 s… até 10 min).

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use drivingai_cloud::alvo;
use drivingai_cloud::preferencias::Falha;
use drivingai_cloud::{Config, Https};
use drivingai_engineer::Condition;

use crate::agent::Agent;
use crate::conta::Conta;

const A_CADA: Duration = Duration::from_secs(10);
const ESPERA_MAX: Duration = Duration::from_secs(600);
/// Só o F1 25 (a pista vem do id do jogo, como no resto da cloud). O carro é a categoria da
/// sessão (F1, F2…): enquanto o jogo não a disser, não se pede nada.
const JOGO: &str = "f1-25";

pub fn iniciar(log: Arc<drivingai_diag::Log>, conta: Arc<Conta>, agent: Arc<Agent>) {
    let Some(cfg) = Config::from_build() else {
        return;
    };
    let _ = thread::Builder::new().name("alvo".into()).spawn(move || {
        let mut estado = Estado::default();
        loop {
            thread::sleep(A_CADA);
            if estado.proxima.is_some_and(|p| Instant::now() < p) {
                continue;
            }
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                passo(&cfg, &conta, &agent, &log, &mut estado)
            }));
            if r.is_err() {
                log.warn("alvo", "erro interno na volta-alvo");
            }
        }
    });
}

#[derive(Default)]
struct Estado {
    feito: Option<(u32, Condition)>,
    falhas: u32,
    proxima: Option<Instant>,
}

impl Estado {
    fn falhou(&mut self) {
        self.falhas = self.falhas.saturating_add(1);
        let espera = A_CADA
            .saturating_mul(1 << self.falhas.min(6))
            .min(ESPERA_MAX);
        self.proxima = Some(Instant::now() + espera);
    }
    fn feito(&mut self, s: (u32, Condition)) {
        self.feito = Some(s);
        self.falhas = 0;
        self.proxima = None;
    }
}

fn passo(
    cfg: &Config,
    conta: &Conta,
    agent: &Agent,
    log: &drivingai_diag::Log,
    estado: &mut Estado,
) {
    let Some((sessao, pista, carro, condicao)) = agent.track_now() else {
        return;
    };
    if estado.feito == Some((sessao, condicao)) {
        return;
    }
    let Some(token) = conta.access_token() else {
        return;
    };
    let pista = format!("pista:{pista}");
    let cond = crate::voltas::condicao(condicao);
    match alvo::volta_alvo(cfg, &Https::default(), &token, JOGO, &pista, &carro, cond) {
        Ok(v) => {
            estado.feito((sessao, condicao));
            agent.set_target(sessao, condicao, v.map(|a| a.alvo_ms));
            if v.is_some() {
                log.info("alvo", "volta-alvo pronta para esta sessão");
            }
        }
        Err(Falha::Expirada) => conta.renovar(),
        Err(Falha::Recusada(c)) => {
            log.warn("alvo", format!("a conta recusou a volta-alvo ({c})"));
            estado.feito((sessao, condicao));
        }
        Err(Falha::Passageira(_)) => estado.falhou(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn espera_cresce_e_tem_teto() {
        let mut e = Estado::default();
        e.falhou();
        assert!(e.proxima.is_some() && e.falhas == 1);
        for _ in 0..20 {
            e.falhou();
        }
        let teto = e.proxima.unwrap() - Instant::now();
        assert!(teto <= ESPERA_MAX, "{teto:?}");
        e.feito((1, Condition::default()));
        assert_eq!((e.falhas, e.proxima), (0, None));
    }
}
