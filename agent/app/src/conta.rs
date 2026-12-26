//! A conta do piloto na app (passo 2.2; PLANO §4.35): ligar com um código, como numa TV.
//! O refresh token fica no Gestor de Credenciais do Windows e também em memória (uma falha
//! do cofre não perde a sessão); o access token só em memória. Nada disto corre sem cloud
//! configurada na compilação.
//!
//! Regras da renovação (o Supabase gira o refresh token: o antigo deixa de valer):
//! - uma de cada vez (`renovando`);
//! - resposta perdida (rede): repete logo com o mesmo token, dentro do intervalo em que o
//!   Auth ainda o aceita; depois tenta de novo ao fim de 1, 2, 5 e 10 min;
//! - a próxima renovação é aos 75 % da validade do access token, medida pelo relógio do
//!   sistema (conta também o tempo em que o PC esteve suspenso);
//! - "Esquecer" ou "Cancelar" a meio ganham sempre: uma resposta que chega depois é deitada
//!   fora (`geracao`), e a sessão que ela trazia acaba também no servidor.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use drivingai_cloud::conta::{self, Cofre, ErroRenovar, Sessao, Verificacao};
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
    /// Só em memória; morrem com a app.
    access_token: Option<String>,
    refresh_token: Option<String>,
    /// O cofre não aceitou o último refresh token: tenta outra vez na próxima volta.
    por_guardar: bool,
    /// Muda a cada ligar/cancelar/esquecer: uma resposta de antes já não mexe em nada.
    geracao: u64,
    /// Id do piloto (não é segredo; também em disco, para a fila de voltas funcionar sem
    /// rede no arranque).
    piloto: Option<String>,
    /// Quando renovar (relógio do sistema).
    renovar_em: SystemTime,
    /// Falhas seguidas de rede a renovar (para o intervalo entre tentativas).
    falhas: u32,
}

pub struct Conta {
    cfg: Option<Config>,
    cofre: Box<dyn Cofre>,
    estado: Mutex<Estado>,
    /// Só uma renovação de cada vez (o token gira).
    renovando: Mutex<()>,
    log: Arc<drivingai_diag::Log>,
}

/// Intervalos entre tentativas de renovar sem rede.
const ESPERAS_FALHA: [u64; 4] = [60, 120, 300, 600];
/// Sem validade conhecida, renova a cada 45 min.
const RENOVAR_POR_DEFEITO: Duration = Duration::from_secs(45 * 60);

/// Sessões ainda a acabar no servidor (para esperar por elas ao fechar a app).
static A_TERMINAR: AtomicUsize = AtomicUsize::new(0);

/// Ao fechar a app: espera, no máximo até `fim`, que acabem no servidor as sessões que este PC
/// esqueceu.
pub fn esperar_terminar(fim: Instant) {
    while A_TERMINAR.load(Ordering::SeqCst) > 0 && Instant::now() < fim {
        thread::sleep(Duration::from_millis(20));
    }
}

/// Endereço do site (sem "/" no fim).
pub fn site() -> String {
    option_env!("LAPSMATE_SITE_URL")
        .unwrap_or("https://lapsmate.com")
        .trim_end_matches('/')
        .to_string()
}

/// Página do site onde o piloto escreve o código (a língua escolhe-se lá).
pub fn pagina_ligar() -> String {
    format!("{}/pt/ligar", site())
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

/// Ficheiro com o id do piloto da conta ligada (ao lado dos dados da app).
fn ficheiro_piloto() -> std::path::PathBuf {
    crate::data_dir().join("conta-piloto")
}

fn ler_piloto() -> Option<String> {
    let s = std::fs::read_to_string(ficheiro_piloto()).ok()?;
    let s = s.trim();
    drivingai_cloud::voltas::uuid_ok(s).then(|| s.to_string())
}

fn depois_de(s: &Sessao) -> SystemTime {
    SystemTime::now() + Duration::from_secs(s.expires_in * 3 / 4)
}

impl Conta {
    pub fn new(log: Arc<drivingai_diag::Log>) -> Arc<Self> {
        let cfg = Config::from_build();
        let cofre = cofre();
        let guardado = cfg.as_ref().and_then(|_| cofre.ler());
        let vista = match (&cfg, &guardado) {
            (None, _) => Vista::Indisponivel,
            (Some(_), Some(_)) => Vista::Ligada,
            (Some(_), None) => Vista::Desligada { erro: None },
        };
        let c = Arc::new(Self {
            cfg,
            cofre,
            estado: Mutex::new(Estado {
                vista,
                access_token: None,
                piloto: guardado.as_ref().and_then(|_| ler_piloto()),
                refresh_token: guardado,
                por_guardar: false,
                geracao: 0,
                renovar_em: SystemTime::now(),
                falhas: 0,
            }),
            renovando: Mutex::new(()),
            log,
        });
        if c.cfg.is_some() {
            // Dorme em passos de 1 min e compara com o relógio do sistema.
            let fraca = Arc::downgrade(&c);
            let _ = thread::Builder::new().name("conta".into()).spawn(move || {
                while let Some(c) = fraca.upgrade() {
                    let devida = {
                        let e = c.trancar();
                        e.refresh_token.is_some() && SystemTime::now() >= e.renovar_em
                    };
                    if devida {
                        let _ =
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.renovar()));
                    }
                    drop(c);
                    thread::sleep(Duration::from_secs(60));
                }
            });
        }
        c
    }

    fn trancar(&self) -> std::sync::MutexGuard<'_, Estado> {
        self.estado.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn vista(&self) -> Vista {
        self.trancar().vista.clone()
    }

    /// Access token atual (para enviar dados em nome do piloto), se a conta estiver ligada.
    pub fn access_token(&self) -> Option<String> {
        self.trancar().access_token.clone()
    }

    /// Id do piloto da conta ligada (para a fila de voltas), mesmo sem rede.
    pub fn piloto(&self) -> Option<String> {
        let e = self.trancar();
        (e.vista == Vista::Ligada)
            .then(|| e.piloto.clone())
            .flatten()
    }

    /// Acaba com uma sessão que este PC já não usa (numa thread, sem prender ninguém), para o site
    /// não o mostrar como ligado. Se não der, fica lá até o piloto o desligar no site.
    fn terminar_no_servidor(&self, access_token: Option<String>, refresh_token: String) {
        let Some(cfg) = self.cfg.clone() else { return };
        let log = self.log.clone();
        A_TERMINAR.fetch_add(1, Ordering::SeqCst);
        let r = thread::Builder::new()
            .name("conta-terminar".into())
            .spawn(move || {
                let https = Https::default();
                let acabou = (0..3).any(|i| {
                    thread::sleep(Duration::from_secs(i * 2));
                    conta::terminar(&cfg, &https, access_token.as_deref(), &refresh_token)
                });
                if !acabou {
                    log.info(
                        "conta",
                        "sessão por terminar no servidor (sem rede?): tira o PC no site",
                    );
                }
                A_TERMINAR.fetch_sub(1, Ordering::SeqCst);
            });
        if r.is_err() {
            A_TERMINAR.fetch_sub(1, Ordering::SeqCst);
        }
    }

    /// Guarda a sessão nova (memória sempre; cofre se der), se ninguém mudou nada entretanto. Se
    /// mudou, não fica viva no servidor à toa.
    fn aplicar(&self, geracao: u64, s: Sessao) -> bool {
        let mut e = self.trancar();
        if e.geracao != geracao {
            drop(e);
            self.terminar_no_servidor(Some(s.access_token), s.refresh_token);
            return false;
        }
        let guardou = self.cofre.guardar(&s.refresh_token).is_ok();
        if !guardou {
            self.log.warn(
                "conta",
                "o cofre do Windows não guardou a sessão; fica em memória",
            );
        }
        e.por_guardar = !guardou;
        e.renovar_em = depois_de(&s);
        e.falhas = 0;
        if let Some(p) = drivingai_cloud::voltas::piloto_do_token(&s.access_token) {
            if e.piloto.as_deref() != Some(p.as_str()) {
                let _ = std::fs::write(ficheiro_piloto(), &p);
            }
            e.piloto = Some(p);
        }
        e.refresh_token = Some(s.refresh_token);
        e.access_token = Some(s.access_token);
        e.vista = Vista::Ligada;
        true
    }

    /// Renova a sessão. "Terminada" (desligada no site): esquece-a. Sem rede: tenta outra vez
    /// já com o mesmo token (resposta perdida) e depois mais tarde.
    pub fn renovar(&self) {
        let Some(cfg) = &self.cfg else { return };
        let _uma = self
            .renovando
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (geracao, rt) = {
            let e = self.trancar();
            match e.refresh_token.clone() {
                Some(rt) => (e.geracao, rt),
                None => return,
            }
        };
        let https = Https::default();
        let mut r = conta::renovar(cfg, &https, &rt);
        for _ in 0..2 {
            if !matches!(r, Err(ErroRenovar::Depois(_))) {
                break;
            }
            thread::sleep(Duration::from_secs(2));
            r = conta::renovar(cfg, &https, &rt);
        }
        match r {
            Ok(s) => {
                if !self.aplicar(geracao, s) {
                    self.log.info(
                        "conta",
                        "sessão renovada deitada fora (a conta foi esquecida)",
                    );
                }
            }
            Err(ErroRenovar::Terminada) => {
                let mut e = self.trancar();
                if e.geracao == geracao {
                    self.cofre.apagar();
                    let _ = std::fs::remove_file(ficheiro_piloto());
                    e.piloto = None;
                    e.refresh_token = None;
                    e.access_token = None;
                    e.vista = Vista::Desligada {
                        erro: Some("A ligação à conta terminou. Liga outra vez.".into()),
                    };
                    self.log
                        .info("conta", "a sessão terminou (PC desligado da conta?)");
                }
            }
            Err(ErroRenovar::Depois(m)) => {
                let mut e = self.trancar();
                let espera = ESPERAS_FALHA[(e.falhas as usize).min(ESPERAS_FALHA.len() - 1)];
                e.falhas = e.falhas.saturating_add(1);
                e.renovar_em = SystemTime::now() + Duration::from_secs(espera);
                drop(e);
                self.log.info(
                    "conta",
                    format!("sessão por renovar ({m}); tenta daqui a {espera} s"),
                );
            }
        }
        // O cofre falhou antes? Tenta de novo agora.
        let mut e = self.trancar();
        if e.por_guardar
            && let Some(rt) = e.refresh_token.clone()
            && self.cofre.guardar(&rt).is_ok()
        {
            e.por_guardar = false;
        }
        if e.renovar_em <= SystemTime::now() {
            e.renovar_em = SystemTime::now() + RENOVAR_POR_DEFEITO;
        }
    }

    /// Pede um código e fica à espera (numa thread) que o piloto o confirme no site.
    pub fn ligar(self: &Arc<Self>) -> Result<Vista, String> {
        let cfg = self
            .cfg
            .clone()
            .ok_or("A ligação à conta ainda não está disponível nesta versão.")?;
        if !matches!(self.vista(), Vista::Desligada { .. }) {
            return Err("A app já está ligada (ou à espera de um código).".into());
        }
        let pedido = conta::pedir(&cfg, &Https::default(), env!("CARGO_PKG_VERSION"))
            .map_err(|e| format!("Não foi possível pedir um código: {e}."))?;
        let geracao = {
            let mut e = self.trancar();
            if !matches!(e.vista, Vista::Desligada { .. }) {
                return Err("A app já está ligada (ou à espera de um código).".into());
            }
            e.geracao += 1;
            e.vista = Vista::AEspera {
                codigo: pedido.user_code.clone(),
                endereco: pagina_ligar(),
            };
            e.geracao
        };
        let c = self.clone();
        thread::Builder::new()
            .name("conta-ligar".into())
            .spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    c.esperar(&cfg, pedido, geracao)
                }));
                if r.is_err() {
                    c.acabar_espera(geracao, "Erro interno ao ligar. Tenta outra vez.");
                }
            })
            .map_err(|e| format!("Não foi possível esperar pela confirmação: {e}"))?;
        Ok(self.vista())
    }

    fn acabar_espera(&self, geracao: u64, msg: &str) {
        let mut e = self.trancar();
        if e.geracao == geracao {
            e.vista = Vista::Desligada {
                erro: Some(msg.into()),
            };
        }
    }

    fn esperar(&self, cfg: &Config, p: conta::Pedido, geracao: u64) {
        let https = Https::default();
        let normal = Duration::from_secs(p.intervalo_s);
        let mut fim = Instant::now() + Duration::from_secs(p.expira_s);
        let mut intervalo = normal;
        let mut falhas = 0;
        let mut viu_pendente = false;
        while Instant::now() < fim {
            thread::sleep(intervalo);
            if self.trancar().geracao != geracao {
                return;
            }
            match conta::verificar(cfg, &https, &p.device_code) {
                Ok(Verificacao::Pendente) => {
                    falhas = 0;
                    intervalo = normal;
                    // O servidor dá mais 1 min depois de o piloto confirmar.
                    if !viu_pendente {
                        viu_pendente = true;
                        fim += Duration::from_secs(60);
                    }
                }
                Ok(Verificacao::Devagar) => {
                    intervalo = (intervalo + Duration::from_secs(2)).min(Duration::from_secs(30));
                }
                Ok(Verificacao::Expirado) => {
                    return self.acabar_espera(geracao, "O código expirou. Pede outro.");
                }
                Ok(Verificacao::Ligado(s)) => {
                    if self.aplicar(geracao, s) {
                        self.log.info("conta", "app ligada à conta");
                    } else {
                        self.log
                            .info("conta", "ligação confirmada depois de cancelada: ignorada");
                    }
                    return;
                }
                Err(e) if e.contains("resposta inválida") => {
                    // A ligação pode ter ficado gasta no servidor (o PC aparece na lista).
                    return self.acabar_espera(
                        geracao,
                        "A resposta do servidor veio estragada. Se este PC aparecer na lista de PCs do site, desliga-o lá e liga outra vez.",
                    );
                }
                Err(_) => {
                    falhas += 1;
                    if falhas >= 10 {
                        return self.acabar_espera(
                            geracao,
                            "Sem ligação ao servidor. Vê a internet e tenta outra vez.",
                        );
                    }
                }
            }
        }
        self.acabar_espera(geracao, "O código expirou. Pede outro.");
    }

    /// Cancela a espera, ou esquece a sessão neste PC e acaba com ela no servidor (se houver rede).
    /// O PC fica na lista do site como desligado, até o piloto o tirar de lá ou o ligar outra vez.
    pub fn desligar(&self) -> Vista {
        let mut e = self.trancar();
        self.cofre.apagar();
        let _ = std::fs::remove_file(ficheiro_piloto());
        e.piloto = None;
        e.geracao += 1;
        let access_token = e.access_token.take();
        let refresh_token = e.refresh_token.take();
        e.por_guardar = false;
        if e.vista != Vista::Indisponivel {
            e.vista = Vista::Desligada { erro: None };
        }
        drop(e);
        if let Some(rt) = refresh_token {
            self.terminar_no_servidor(access_token, rt);
        }
        self.log.info("conta", "conta esquecida neste PC");
        self.vista()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quem_esquece_a_conta_e_sai_logo_espera_que_a_sessao_acabe_no_servidor() {
        let ha_pouco = Instant::now();
        esperar_terminar(ha_pouco + Duration::from_secs(5));
        assert!(ha_pouco.elapsed() < Duration::from_secs(1), "nada a acabar");
        // Um servidor que não existe: a primeira tentativa falha e a segunda é daí a 2 s.
        let c = Conta {
            cfg: Config::new("https://sem-servidor.invalid", "chave"),
            cofre: Box::new(conta::CofreMemoria::default()),
            estado: Mutex::new(Estado {
                vista: Vista::Desligada { erro: None },
                access_token: None,
                refresh_token: None,
                por_guardar: false,
                geracao: 0,
                piloto: None,
                renovar_em: SystemTime::now(),
                falhas: 0,
            }),
            renovando: Mutex::new(()),
            log: Arc::new(drivingai_diag::Log::new()),
        };
        c.terminar_no_servidor(None, "token".into());
        // Espera por ela, mas nunca para lá do prazo.
        let agora = Instant::now();
        esperar_terminar(agora + Duration::from_millis(200));
        let espera = agora.elapsed();
        assert!(espera >= Duration::from_millis(200), "{espera:?}");
        assert!(espera < Duration::from_millis(1_500), "{espera:?}");
    }
}
