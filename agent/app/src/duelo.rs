//! Duelo em pista (passo 3.12, PLANO §4.20): no início de cada sessão (e quando a condição
//! muda), vai buscar à cloud a volta do colega de equipa mais rápido que partilha no duelo,
//! na mesma pista, carro e condição, e dá-a ao engenheiro como referência. Em pista, o
//! engenheiro diz só pedaços gravados ("Curva 6: o teu colega ganha-te 0,2 segundos.").
//! Numa thread própria: nunca atrasa a telemetria nem a voz.
//!
//! Pede-se uma vez por sessão e condição: uma volta nova do colega a meio da sessão só
//! conta na sessão seguinte (ou quando a condição mudar). Falhas de rede tentam outra vez
//! com espera a crescer (10 s, 20 s, 40 s… até 10 min); respostas recusadas não se repetem.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use drivingai_cloud::duelo;
use drivingai_cloud::preferencias::Falha;
use drivingai_cloud::{Config, Https};
use drivingai_engineer::Condition;

use crate::agent::Agent;
use crate::conta::Conta;

/// De quanto em quanto tempo se vê se começou uma sessão nova ou mudou a condição.
const A_CADA: Duration = Duration::from_secs(10);
/// Espera máxima entre tentativas depois de falhas de rede.
const ESPERA_MAX: Duration = Duration::from_secs(600);
/// Só o F1 25 (a pista vem do id do jogo, como no resto da cloud). O carro é a categoria da
/// sessão (F1, F2…): enquanto o jogo não a disser, não se pede nada.
const JOGO: &str = "f1-25";

pub fn iniciar(log: Arc<drivingai_diag::Log>, conta: Arc<Conta>, agent: Arc<Agent>) {
    let Some(cfg) = Config::from_build() else {
        return;
    };
    let _ = thread::Builder::new().name("duelo".into()).spawn(move || {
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
                log.warn("duelo", "erro interno no duelo em pista");
            }
        }
    });
}

#[derive(Default)]
struct Estado {
    /// A sessão e a condição já tratadas.
    feito: Option<(u32, Condition)>,
    /// Falhas de rede seguidas e quando se pode tentar outra vez.
    falhas: u32,
    proxima: Option<Instant>,
}

impl Estado {
    /// Falha de rede: espera a crescer antes da tentativa seguinte.
    fn falhou(&mut self) {
        self.falhas = self.falhas.saturating_add(1);
        let espera = A_CADA
            .saturating_mul(1 << self.falhas.min(6))
            .min(ESPERA_MAX);
        self.proxima = Some(Instant::now() + espera);
    }
    /// Feito (com ou sem volta): sem esperas.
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
    // Uma vez por sessão e condição (tenta outra vez só se a rede falhar).
    if estado.feito == Some((sessao, condicao)) {
        return;
    }
    let Some(token) = conta.access_token() else {
        return;
    };
    let pista = format!("pista:{pista}");
    let cond = crate::voltas::condicao(condicao);
    let https = Https::default();
    let volta = match duelo::volta_do_colega(cfg, &https, &token, JOGO, &pista, &carro, cond) {
        Ok(v) => v,
        Err(Falha::Expirada) => {
            conta.renovar();
            return;
        }
        Err(Falha::Recusada(c)) => {
            log.warn("duelo", format!("a conta recusou o duelo ({c})"));
            estado.feito((sessao, condicao));
            return;
        }
        Err(Falha::Passageira(_)) => {
            estado.falhou();
            return;
        }
    };
    let Some(v) = volta else {
        estado.feito((sessao, condicao));
        // Sem colega que partilhe (ou sem voltas iguais): sem duelo nesta condição.
        agent.set_duel_reference(sessao, condicao, None);
        return;
    };
    let bytes = match duelo::descarregar(cfg, &https, &token, &v) {
        Ok(b) => b,
        Err(Falha::Expirada) => {
            conta.renovar();
            return;
        }
        Err(Falha::Passageira(_)) => {
            estado.falhou();
            return;
        }
        Err(Falha::Recusada(c)) => {
            log.warn(
                "duelo",
                format!("o ficheiro da volta do colega foi recusado ({c})"),
            );
            estado.feito((sessao, condicao));
            return;
        }
    };
    estado.feito((sessao, condicao));
    // Dados de fora: o lapfile limita e verifica tudo; um ficheiro estragado não se usa.
    match drivingai_lapfile::decode(&bytes) {
        Ok(lap) if lap.usable() => {
            agent.set_duel_reference(sessao, condicao, Some(lap));
            log.info("duelo", "volta do colega pronta para o duelo em pista");
        }
        _ => log.warn("duelo", "a volta do colega não se pôde ler"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn espera_cresce_e_tem_teto() {
        let mut e = Estado::default();
        let antes = Instant::now();
        e.falhou();
        let um = e.proxima.unwrap() - antes;
        assert!(
            um >= Duration::from_secs(20) && um < Duration::from_secs(21),
            "{um:?}"
        );
        for _ in 0..20 {
            e.falhou();
        }
        let teto = e.proxima.unwrap() - Instant::now();
        assert!(
            teto <= ESPERA_MAX && teto > ESPERA_MAX - Duration::from_secs(1),
            "{teto:?}"
        );
        e.feito((1, Condition::default()));
        assert_eq!(e.falhas, 0);
        assert!(e.proxima.is_none());
    }
}
