//! Os dados dos **outros** carros (o traçado dos rivais no ficheiro da volta e o quadro dos
//! concorrentes): quem os liga é o servidor, com `extras_concorrentes()`, sem ser preciso uma
//! versão nova da app. Contrato: `docs/formatos/EXTRAS-DA-VOLTA.md`.
//!
//! Desligados até o servidor dizer que sim a este piloto. Pergunta-se ao arrancar e de 10 em 10
//! minutos, numa thread própria; uma falha de rede não muda a última resposta. Sem conta ligada,
//! ou com outra conta, a resposta esquece-se. O motor, a caixa, os pneus e os travões do piloto
//! não dependem disto.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use drivingai_cloud::extras::{Concorrentes, concorrentes_ligados};
use drivingai_cloud::preferencias::Falha;
use drivingai_cloud::{Config, Https};

use crate::agent::Agent;
use crate::conta::Conta;

const A_CADA: Duration = Duration::from_secs(10);
/// De quanto em quanto tempo se pergunta outra vez (e a maior espera depois de falhas).
const PERGUNTA_CADA: Duration = Duration::from_secs(600);

static ESTADO: Mutex<Estado> = Mutex::new(Estado::novo());

/// O que se sabe para a conta ligada agora.
pub fn agora(conta: &Conta) -> Concorrentes {
    let e = ESTADO.lock().unwrap_or_else(PoisonError::into_inner);
    e.para(conta.piloto().as_deref())
}

pub fn iniciar(log: Arc<drivingai_diag::Log>, conta: Arc<Conta>, agent: Arc<Agent>) {
    let Some(cfg) = Config::from_build() else {
        return;
    };
    let _ = thread::Builder::new()
        .name("concorrentes".into())
        .spawn(move || {
            loop {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    passo(&cfg, &conta, &agent, &log)
                }));
                if r.is_err() {
                    log.warn("extras", "erro interno a perguntar pelos outros carros");
                }
                thread::sleep(A_CADA);
            }
        });
}

/// A última resposta do servidor, de quem é e quando se pergunta outra vez.
#[derive(Debug, Default)]
struct Estado {
    piloto: Option<String>,
    resposta: Option<bool>,
    falhas: u32,
    proxima: Option<Instant>,
}

impl Estado {
    const fn novo() -> Self {
        Self {
            piloto: None,
            resposta: None,
            falhas: 0,
            proxima: None,
        }
    }

    fn para(&self, piloto: Option<&str>) -> Concorrentes {
        match self.resposta {
            Some(sim) if piloto.is_some() && piloto == self.piloto.as_deref() => {
                if sim {
                    Concorrentes::Sim
                } else {
                    Concorrentes::Nao
                }
            }
            _ => Concorrentes::PorSaber,
        }
    }

    /// A conta ligada agora. Outra conta (ou nenhuma) esquece a resposta da anterior. Devolve se é
    /// altura de perguntar.
    fn conta(&mut self, piloto: Option<&str>, agora: Instant) -> bool {
        if self.piloto.as_deref() != piloto {
            *self = Self {
                piloto: piloto.map(str::to_string),
                ..Self::novo()
            };
        }
        piloto.is_some() && self.proxima.is_none_or(|p| agora >= p)
    }

    /// Chegou a resposta à pergunta de `piloto`. Se entretanto mudou a conta, não conta.
    fn responder(&mut self, piloto: &str, r: Result<bool, Falha>, agora: Instant) {
        if self.piloto.as_deref() != Some(piloto) {
            return;
        }
        let espera = match r {
            Ok(sim) => {
                self.resposta = Some(sim);
                self.falhas = 0;
                PERGUNTA_CADA
            }
            Err(_) => {
                self.falhas = self.falhas.saturating_add(1);
                A_CADA
                    .saturating_mul(1 << self.falhas.min(6))
                    .min(PERGUNTA_CADA)
            }
        };
        self.proxima = Some(agora + espera);
    }
}

fn passo(cfg: &Config, conta: &Conta, agent: &Agent, log: &drivingai_diag::Log) {
    let estado = || ESTADO.lock().unwrap_or_else(PoisonError::into_inner);
    let piloto = conta.piloto();
    let antes = estado().para(piloto.as_deref());
    let e_a_hora = estado().conta(piloto.as_deref(), Instant::now());
    if e_a_hora
        && let Some(piloto) = &piloto
        && let Some(token) = conta.access_token()
    {
        let r = concorrentes_ligados(cfg, &Https::default(), &token);
        if r == Err(Falha::Expirada) {
            conta.renovar();
        }
        estado().responder(piloto, r, Instant::now());
    }
    let depois = estado().para(conta.piloto().as_deref());
    // Sempre, e não só quando muda: a gravação nunca fica com a resposta de outra conta.
    agent.set_rivals(depois == Concorrentes::Sim);
    if depois != antes {
        log.info(
            "extras",
            match depois {
                Concorrentes::Sim => "dados dos outros carros: ligados pelo servidor",
                Concorrentes::Nao => "dados dos outros carros: desligados pelo servidor",
                Concorrentes::PorSaber => "dados dos outros carros: desligados (por saber)",
            },
        );
        // O que estava no disco à espera da resposta já pode seguir (ou sair).
        crate::voltas::acordar_envio();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REDE: Result<bool, Falha> = Err(Falha::Expirada);

    #[test]
    fn so_liga_com_um_sim_e_uma_falha_nao_muda_a_resposta() {
        let (mut e, t0) = (Estado::novo(), Instant::now());
        assert_eq!(e.para(Some("a")), Concorrentes::PorSaber);
        assert!(e.conta(Some("a"), t0), "pergunta logo ao arrancar");
        e.responder("a", REDE, t0);
        assert_eq!(e.para(Some("a")), Concorrentes::PorSaber);
        assert!(!e.conta(Some("a"), t0 + Duration::from_secs(19)));
        assert!(e.conta(Some("a"), t0 + Duration::from_secs(20)));
        e.responder("a", Ok(true), t0);
        assert_eq!(e.para(Some("a")), Concorrentes::Sim);
        assert!(!e.conta(Some("a"), t0 + Duration::from_secs(599)));
        assert!(e.conta(Some("a"), t0 + Duration::from_secs(600)));
        e.responder("a", REDE, t0);
        assert_eq!(e.para(Some("a")), Concorrentes::Sim);
        e.responder("a", Ok(false), t0);
        assert_eq!(e.para(Some("a")), Concorrentes::Nao);
        // As falhas seguidas esperam cada vez mais, até 10 minutos.
        for _ in 0..40 {
            e.responder("a", REDE, t0);
        }
        assert_eq!(e.proxima, Some(t0 + PERGUNTA_CADA));
    }

    #[test]
    fn a_resposta_e_da_conta_que_perguntou() {
        let (mut e, t0) = (Estado::novo(), Instant::now());
        assert!(!e.conta(None, t0), "sem conta não se pergunta");
        e.conta(Some("a"), t0);
        e.responder("a", Ok(true), t0);
        // Antes mesmo de a thread dar pela troca.
        assert_eq!(e.para(Some("b")), Concorrentes::PorSaber);
        assert_eq!(e.para(None), Concorrentes::PorSaber);
        assert!(e.conta(Some("b"), t0), "outra conta: pergunta já");
        // A resposta à pergunta da conta anterior chegou tarde.
        e.responder("a", Ok(true), t0);
        assert_eq!(e.para(Some("b")), Concorrentes::PorSaber);
        assert!(e.conta(Some("a"), t0), "voltou: tem de perguntar outra vez");
        assert_eq!(e.para(Some("a")), Concorrentes::PorSaber);
    }
}
