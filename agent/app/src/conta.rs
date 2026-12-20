//! A conta do piloto na app (passo 2.2; PLANO §4.35): ligar com um código, como numa TV.
//! A sessão (refresh token) fica no Gestor de Credenciais do Windows; o access token só em
//! memória. Nada disto corre sem cloud configurada na compilação.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use drivingai_cloud::conta::{self, Cofre, ErroRenovar, Verificacao};
use drivingai_cloud::{Config, Https};
use serde::Serialize;

/// O que a janela mostra.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "estado", rename_all = "kebab-case")]
pub enum Vista {
    /// Sem cloud configurada nesta versão.
    Indisponivel,
    Desligada {
        erro: Option<String>,
    },
    /// À espera que o piloto escreva o código no site.
    AEspera {
        codigo: String,
        endereco: String,
    },
    Ligada,
}

struct Estado {
    vista: Vista,
    /// Em memória só; morre com a app.
    access_token: Option<String>,
    /// Muda a cada pedido: uma espera antiga que acorde já não mexe em nada.
    geracao: u64,
}

pub struct Conta {
    cfg: Option<Config>,
    cofre: Box<dyn Cofre>,
    estado: Mutex<Estado>,
    log: Arc<drivingai_diag::Log>,
}

const RENOVAR_A_CADA: Duration = Duration::from_secs(45 * 60);

/// Página do site onde o piloto escreve o código (a língua escolhe-se lá).
pub fn pagina_ligar() -> String {
    let site = option_env!("LAPSMATE_SITE_URL").unwrap_or("https://lapsmate.com");
    format!("{}/pt/ligar", site.trim_end_matches('/'))
}

fn cofre() -> Box<dyn Cofre> {
    #[cfg(windows)]
    {
        Box::new(conta::CofreWindows)
    }
    #[cfg(not(windows))]
    {
        Box::new(conta::CofreMemoria::default())
    }
}

impl Conta {
    pub fn new(log: Arc<drivingai_diag::Log>) -> Arc<Self> {
        let cfg = Config::from_build();
        let vista = match &cfg {
            None => Vista::Indisponivel,
            Some(_) => Vista::Desligada { erro: None },
        };
        let c = Arc::new(Self {
            cfg,
            cofre: cofre(),
            estado: Mutex::new(Estado {
                vista,
                access_token: None,
                geracao: 0,
            }),
            log,
        });
        // Sessão guardada de uma vez anterior: renova-a já (e vê se o PC não foi desligado)
        // e depois a cada 45 min (o access token dura 1 h).
        if c.cfg.is_some() {
            if c.cofre.ler().is_some() {
                c.mudar(|e| e.vista = Vista::Ligada);
            }
            let fraca = Arc::downgrade(&c);
            let _ = thread::Builder::new().name("conta".into()).spawn(move || {
                while let Some(c) = fraca.upgrade() {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.renovar()));
                    drop(c);
                    thread::sleep(RENOVAR_A_CADA);
                }
            });
        }
        c
    }

    fn mudar(&self, f: impl FnOnce(&mut Estado)) {
        f(&mut self.estado.lock().unwrap_or_else(PoisonError::into_inner));
    }

    pub fn vista(&self) -> Vista {
        self.estado
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .vista
            .clone()
    }

    /// Access token atual (para enviar dados em nome do piloto), se a conta estiver ligada.
    #[allow(dead_code)] // usado pelo envio de voltas (próximo passo)
    pub fn access_token(&self) -> Option<String> {
        self.estado
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .access_token
            .clone()
    }

    /// Renova a sessão guardada. "Terminada" (desligada no site): esquece-a.
    pub fn renovar(&self) {
        let (Some(cfg), Some(rt)) = (&self.cfg, self.cofre.ler()) else {
            return;
        };
        match conta::renovar(cfg, &Https::default(), &rt) {
            Ok(s) => {
                if self.cofre.guardar(&s.refresh_token).is_err() {
                    self.log
                        .warn("conta", "não foi possível guardar a sessão renovada");
                }
                self.mudar(|e| {
                    e.access_token = Some(s.access_token);
                    e.vista = Vista::Ligada;
                });
            }
            Err(ErroRenovar::Terminada) => {
                self.cofre.apagar();
                self.log
                    .info("conta", "a sessão terminou (PC desligado da conta?)");
                self.mudar(|e| {
                    e.access_token = None;
                    e.vista = Vista::Desligada {
                        erro: Some("A ligação à conta terminou. Liga outra vez.".into()),
                    };
                });
            }
            // Sem rede: continua ligada; renova-se mais tarde.
            Err(ErroRenovar::Depois(m)) => {
                self.log.info("conta", format!("sessão por renovar: {m}"))
            }
        }
    }

    /// Pede um código e fica à espera (numa thread) que o piloto o confirme no site.
    pub fn ligar(self: &Arc<Self>) -> Result<Vista, String> {
        let cfg = self
            .cfg
            .clone()
            .ok_or("A ligação à conta ainda não está disponível nesta versão.")?;
        let pedido = conta::pedir(&cfg, &Https::default(), env!("CARGO_PKG_VERSION"))
            .map_err(|e| format!("Não foi possível pedir um código: {e}."))?;
        let mut geracao = 0;
        self.mudar(|e| {
            e.geracao += 1;
            geracao = e.geracao;
            e.vista = Vista::AEspera {
                codigo: pedido.user_code.clone(),
                endereco: pagina_ligar(),
            };
        });
        let c = self.clone();
        thread::Builder::new()
            .name("conta-ligar".into())
            .spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    c.esperar(&cfg, pedido, geracao)
                }));
                if r.is_err() {
                    c.mudar(|e| {
                        e.vista = Vista::Desligada {
                            erro: Some("Erro interno ao ligar.".into()),
                        }
                    });
                }
            })
            .map_err(|e| format!("Não foi possível esperar pela confirmação: {e}"))?;
        Ok(self.vista())
    }

    fn esperar(&self, cfg: &Config, p: conta::Pedido, geracao: u64) {
        let https = Https::default();
        let fim = Instant::now() + Duration::from_secs(p.expira_s);
        let mut intervalo = Duration::from_secs(p.intervalo_s);
        let mut falhas = 0;
        while Instant::now() < fim {
            thread::sleep(intervalo);
            // Outro pedido ou "cancelar": esta espera acaba.
            if self
                .estado
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .geracao
                != geracao
            {
                return;
            }
            match conta::verificar(cfg, &https, &p.device_code) {
                Ok(Verificacao::Pendente) => falhas = 0,
                Ok(Verificacao::Devagar) => {
                    intervalo = (intervalo + Duration::from_secs(2)).min(Duration::from_secs(30))
                }
                Ok(Verificacao::Expirado) => break,
                Ok(Verificacao::Ligado(s)) => {
                    let guardada = self.cofre.guardar(&s.refresh_token).is_ok();
                    if !guardada {
                        self.log
                            .warn("conta", "sessão sem cofre: acaba ao fechar a app");
                    }
                    self.log.info("conta", "app ligada à conta");
                    self.mudar(|e| {
                        e.access_token = Some(s.access_token);
                        e.vista = Vista::Ligada;
                    });
                    return;
                }
                Err(_) => {
                    falhas += 1;
                    if falhas >= 10 {
                        break;
                    }
                }
            }
        }
        self.mudar(|e| {
            if e.geracao == geracao {
                e.vista = Vista::Desligada {
                    erro: Some("O código expirou. Pede outro.".into()),
                };
            }
        });
    }

    /// Cancela a espera, ou esquece a sessão neste PC. Para tirar o PC da conta de vez, o
    /// piloto usa "Desligar" na lista de PCs do site.
    pub fn desligar(&self) -> Vista {
        self.cofre.apagar();
        self.mudar(|e| {
            e.geracao += 1;
            e.access_token = None;
            if e.vista != Vista::Indisponivel {
                e.vista = Vista::Desligada { erro: None };
            }
        });
        self.log.info("conta", "conta esquecida neste PC");
        self.vista()
    }
}
