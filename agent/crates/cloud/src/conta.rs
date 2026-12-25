//! Ligar a app à conta do piloto (passo 2.2; PLANO §4.35), como numa TV:
//! 1. [`pedir`]: a cloud dá um código curto (o piloto escreve-o no site) e um código secreto
//!    desta app (só ela o tem).
//! 2. [`verificar`], a cada `intervalo_s`: pendente → ligado (com a sessão da conta).
//! 3. A sessão guarda-se no [`Cofre`] (Gestor de Credenciais do Windows); [`renovar`] troca o
//!    refresh token por um novo antes de o access token expirar.
//!
//! A app nunca vê a palavra-passe. Tudo o que vem da rede é validado antes de se usar.

use crate::{Config, Transport};

/// O que a app mostra ao piloto enquanto espera.
#[derive(Clone, PartialEq, Eq)]
pub struct Pedido {
    /// Secreto: nunca se mostra nem se regista.
    pub device_code: String,
    /// "ABCD-2345": o piloto escreve-o no site.
    pub user_code: String,
    pub expira_s: u64,
    pub intervalo_s: u64,
}

// O código secreto nunca aparece num registo.
impl std::fmt::Debug for Pedido {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Pedido {{ user_code: {}, expira_s: {} }}",
            self.user_code, self.expira_s
        )
    }
}

/// Sessão da conta (o refresh token é o que se guarda no cofre).
#[derive(Clone, PartialEq, Eq)]
pub struct Sessao {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
}

// Nunca escrever os tokens num registo por engano.
impl std::fmt::Debug for Sessao {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Sessao {{ expires_in: {} }}", self.expires_in)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verificacao {
    Pendente,
    /// Perguntou cedo demais: esperar mais.
    Devagar,
    /// Passaram os 10 minutos (ou já foi usado): pedir outro código.
    Expirado,
    Ligado(Sessao),
}

/// Porque é que a sessão não se renovou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErroRenovar {
    /// A conta desligou este PC (ou a sessão acabou): ligar outra vez.
    Terminada,
    /// Sem rede ou servidor em baixo: tentar mais tarde, a sessão continua guardada.
    Depois(String),
}

fn json(texto: &str) -> Option<serde_json::Value> {
    serde_json::from_str(texto).ok()
}

fn texto_ok(
    v: &serde_json::Value,
    campo: &str,
    max: usize,
    ok: impl Fn(char) -> bool,
) -> Option<String> {
    let s = v.get(campo)?.as_str()?;
    (!s.is_empty() && s.len() <= max && s.chars().all(ok)).then(|| s.to_string())
}

fn token(v: &serde_json::Value, campo: &str, max: usize) -> Option<String> {
    texto_ok(v, campo, max, |c| {
        c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')
    })
}

fn sessao(v: &serde_json::Value) -> Option<Sessao> {
    Some(Sessao {
        access_token: token(v, "access_token", 8_192)?,
        // O Gestor de Credenciais do Windows guarda até 1280 caracteres.
        refresh_token: token(v, "refresh_token", 1_024)?,
        expires_in: v
            .get("expires_in")?
            .as_u64()
            .filter(|n| (60..=86_400).contains(n))?,
    })
}

fn endpoint(cfg: &Config) -> String {
    format!("{}/functions/v1/ligar-app", cfg.url())
}

/// Pede um código novo. `versao` é a da app (o piloto vê-a no site).
pub fn pedir(cfg: &Config, t: &dyn Transport, versao: &str) -> Result<Pedido, String> {
    let corpo = serde_json::json!({ "acao": "pedir", "versao": versao }).to_string();
    let (status, texto) = t.post(&endpoint(cfg), Some(cfg.anon_key()), cfg.anon_key(), &corpo)?;
    match status {
        201 => {}
        429 => return Err("demasiados pedidos; tenta daqui a pouco".into()),
        _ => return Err(format!("o servidor respondeu {status}")),
    }
    let v = json(&texto).ok_or("resposta inválida")?;
    let device_code = texto_ok(&v, "device_code", 64, |c| {
        c.is_ascii_hexdigit() && !c.is_ascii_uppercase()
    })
    .filter(|s| s.len() == 64)
    .ok_or("resposta inválida")?;
    let user_code = texto_ok(&v, "user_code", 9, |c| {
        c == '-' || c.is_ascii_uppercase() || ('2'..='9').contains(&c)
    })
    .filter(|s| s.len() == 9 && s.as_bytes()[4] == b'-' && s.matches('-').count() == 1)
    .ok_or("resposta inválida")?;
    let expira_s = v
        .get("expira_s")
        .and_then(|n| n.as_u64())
        .filter(|n| (30..=3_600).contains(n))
        .unwrap_or(600);
    let intervalo_s = v
        .get("intervalo_s")
        .and_then(|n| n.as_u64())
        .filter(|n| (2..=60).contains(n))
        .unwrap_or(5);
    Ok(Pedido {
        device_code,
        user_code,
        expira_s,
        intervalo_s,
    })
}

/// Pergunta se o piloto já confirmou.
pub fn verificar(
    cfg: &Config,
    t: &dyn Transport,
    device_code: &str,
) -> Result<Verificacao, String> {
    let corpo = serde_json::json!({ "acao": "verificar", "device_code": device_code }).to_string();
    let (status, texto) = t.post(&endpoint(cfg), Some(cfg.anon_key()), cfg.anon_key(), &corpo)?;
    match status {
        202 => Ok(Verificacao::Pendente),
        429 => Ok(Verificacao::Devagar),
        410 => Ok(Verificacao::Expirado),
        200 => json(&texto)
            .as_ref()
            .and_then(sessao)
            .map(Verificacao::Ligado)
            .ok_or_else(|| "resposta inválida".into()),
        // 503: a sessão não se criou; a ligação continua válida, pergunta-se outra vez.
        503 => Ok(Verificacao::Devagar),
        _ => Err(format!("o servidor respondeu {status}")),
    }
}

/// Troca o refresh token por uma sessão nova (o Supabase gira-o: o antigo deixa de valer).
pub fn renovar(
    cfg: &Config,
    t: &dyn Transport,
    refresh_token: &str,
) -> Result<Sessao, ErroRenovar> {
    let url = format!("{}/auth/v1/token?grant_type=refresh_token", cfg.url());
    let corpo = serde_json::json!({ "refresh_token": refresh_token }).to_string();
    // Só a apikey (o endpoint do Auth não precisa de Bearer; as chaves novas nem são JWT).
    match t.post(&url, None, cfg.anon_key(), &corpo) {
        Ok((200, texto)) => json(&texto)
            .as_ref()
            .and_then(sessao)
            .ok_or_else(|| ErroRenovar::Depois("resposta inválida".into())),
        // Token revogado ("Desligar" no site), expirado ou de outra conta.
        Ok((400 | 401 | 403, _)) => Err(ErroRenovar::Terminada),
        Ok((code, _)) => Err(ErroRenovar::Depois(format!("o servidor respondeu {code}"))),
        Err(e) => Err(ErroRenovar::Depois(e)),
    }
}

/// Acaba com a sessão deste PC no servidor (só com ela), para "Os meus PCs" no site não o mostrar
/// como ligado. O access token pode faltar ou já ter expirado: renova-se e tenta-se com o novo.
/// `true` se acabou (ou já tinha acabado).
pub fn terminar(
    cfg: &Config,
    t: &dyn Transport,
    access_token: Option<&str>,
    refresh_token: &str,
) -> bool {
    let url = format!("{}/auth/v1/logout?scope=local", cfg.url());
    let sair = |a: &str| {
        matches!(
            t.post(&url, Some(a), cfg.anon_key(), "{}"),
            Ok((200 | 204, _))
        )
    };
    access_token.is_some_and(sair)
        || match renovar(cfg, t, refresh_token) {
            Ok(s) => sair(&s.access_token),
            Err(ErroRenovar::Terminada) => true,
            Err(ErroRenovar::Depois(_)) => false,
        }
}

/// Onde fica o refresh token da conta.
pub trait Cofre: Send + Sync {
    fn ler(&self) -> Option<String>;
    fn guardar(&self, refresh_token: &str) -> Result<(), String>;
    fn apagar(&self);
}

/// Gestor de Credenciais do Windows (protegido pela conta do Windows; nunca num ficheiro).
#[cfg(windows)]
pub struct CofreWindows;

#[cfg(windows)]
impl CofreWindows {
    fn entrada() -> Option<keyring::Entry> {
        keyring::Entry::new("LapsMate", "sessao-da-conta").ok()
    }
}

#[cfg(windows)]
impl Cofre for CofreWindows {
    fn ler(&self) -> Option<String> {
        Self::entrada()?
            .get_password()
            .ok()
            .filter(|s| s.len() <= 8_192)
    }
    fn guardar(&self, refresh_token: &str) -> Result<(), String> {
        Self::entrada()
            .ok_or("cofre indisponível")?
            .set_password(refresh_token)
            .map_err(|_| "não foi possível guardar a sessão no Windows".into())
    }
    fn apagar(&self) {
        if let Some(e) = Self::entrada() {
            let _ = e.delete_credential();
        }
    }
}

/// Cofre em memória (testes, e sistemas sem cofre: a sessão acaba ao fechar a app).
#[derive(Default)]
pub struct CofreMemoria(std::sync::Mutex<Option<String>>);

impl Cofre for CofreMemoria {
    fn ler(&self) -> Option<String> {
        self.0.lock().ok()?.clone()
    }
    fn guardar(&self, refresh_token: &str) -> Result<(), String> {
        *self.0.lock().map_err(|_| "cofre indisponível")? = Some(refresh_token.to_string());
        Ok(())
    }
    fn apagar(&self) {
        if let Ok(mut g) = self.0.lock() {
            *g = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Resposta(
        RefCell<Vec<Result<(u16, String), String>>>,
        RefCell<Vec<(String, String)>>,
        RefCell<Vec<Option<String>>>,
    );
    impl Resposta {
        fn new(r: Vec<Result<(u16, String), String>>) -> Self {
            Self(RefCell::new(r), RefCell::default(), RefCell::default())
        }
    }
    impl Transport for Resposta {
        fn enviar(&self, p: &crate::Pedido<'_>) -> Result<(u16, String), String> {
            let (url, body) = (p.url, std::str::from_utf8(p.corpo).unwrap_or(""));
            self.1.borrow_mut().push((url.into(), body.into()));
            self.2.borrow_mut().push(p.bearer.map(Into::into));
            self.0.borrow_mut().remove(0)
        }
    }

    fn cfg() -> Config {
        Config::new("https://abc.supabase.co", "chave").unwrap()
    }
    const DC: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn pedir_valida_a_resposta() {
        let ok = format!(
            r#"{{"ok":true,"device_code":"{DC}","user_code":"ABCD-2345","expira_s":600,"intervalo_s":5}}"#
        );
        let t = Resposta::new(vec![Ok((201, ok))]);
        let p = pedir(&cfg(), &t, "0.1.0").unwrap();
        assert_eq!(p.user_code, "ABCD-2345");
        assert!(
            !format!("{p:?}").contains(DC),
            "código secreto nunca no Debug"
        );
        assert_eq!(p.intervalo_s, 5);
        assert!(t.1.borrow()[0].0.ends_with("/functions/v1/ligar-app"));
        assert!(t.1.borrow()[0].1.contains(r#""versao":"0.1.0""#));
        for mau in [
            format!(r#"{{"device_code":"{DC}","user_code":"abcd-2345"}}"#),
            format!(r#"{{"device_code":"{DC}","user_code":"AB<D-2345"}}"#),
            format!(r#"{{"device_code":"{DC}","user_code":"ABCD12345"}}"#),
            r#"{"device_code":"xyz","user_code":"ABCD-2345"}"#.to_string(),
            "não é json".to_string(),
        ] {
            let t = Resposta::new(vec![Ok((201, mau.clone()))]);
            assert!(pedir(&cfg(), &t, "0.1.0").is_err(), "{mau}");
        }
        // Intervalos absurdos ficam nos valores por defeito.
        let estranho = format!(
            r#"{{"device_code":"{DC}","user_code":"ABCD-2345","expira_s":0,"intervalo_s":0}}"#
        );
        let p = pedir(&cfg(), &Resposta::new(vec![Ok((201, estranho))]), "1").unwrap();
        assert_eq!((p.expira_s, p.intervalo_s), (600, 5));
        assert!(
            pedir(&cfg(), &Resposta::new(vec![Ok((429, String::new()))]), "1")
                .unwrap_err()
                .contains("demasiados")
        );
    }

    #[test]
    fn verificar_estados() {
        let casos = [
            (202, Verificacao::Pendente),
            (429, Verificacao::Devagar),
            (410, Verificacao::Expirado),
            (503, Verificacao::Devagar),
        ];
        for (status, esperado) in casos {
            let t = Resposta::new(vec![Ok((status, String::new()))]);
            assert_eq!(verificar(&cfg(), &t, DC).unwrap(), esperado, "{status}");
        }
        let ligado =
            r#"{"estado":"ligado","access_token":"a.b.c","refresh_token":"r1","expires_in":3600}"#;
        let t = Resposta::new(vec![Ok((200, ligado.into()))]);
        let Verificacao::Ligado(s) = verificar(&cfg(), &t, DC).unwrap() else {
            panic!()
        };
        assert_eq!(s.refresh_token, "r1");
        assert!(!format!("{s:?}").contains("r1"), "tokens nunca no Debug");
        let grande = format!(
            r#"{{"access_token":"a","refresh_token":"{}","expires_in":3600}}"#,
            "r".repeat(1_100)
        );
        assert!(
            verificar(&cfg(), &Resposta::new(vec![Ok((200, grande))]), DC).is_err(),
            "refresh token maior do que o cofre"
        );
        // Tokens com caracteres estranhos ou prazos absurdos: recusados.
        for mau in [
            r#"{"access_token":"a b","refresh_token":"r","expires_in":3600}"#,
            r#"{"access_token":"a","refresh_token":"r\n","expires_in":3600}"#,
            r#"{"access_token":"a","refresh_token":"r","expires_in":5}"#,
        ] {
            assert!(
                verificar(&cfg(), &Resposta::new(vec![Ok((200, mau.into()))]), DC).is_err(),
                "{mau}"
            );
        }
        assert!(verificar(&cfg(), &Resposta::new(vec![Err("sem ligação".into())]), DC).is_err());
    }

    #[test]
    fn renovar_distingue_terminada_de_depois() {
        let novo = r#"{"access_token":"a","refresh_token":"r2","expires_in":3600}"#;
        let t = Resposta::new(vec![Ok((200, novo.into()))]);
        assert_eq!(renovar(&cfg(), &t, "r1").unwrap().refresh_token, "r2");
        assert!(
            t.1.borrow()[0]
                .0
                .ends_with("/auth/v1/token?grant_type=refresh_token")
        );
        assert_eq!(
            renovar(&cfg(), &Resposta::new(vec![Ok((400, String::new()))]), "r1").unwrap_err(),
            ErroRenovar::Terminada
        );
        assert!(matches!(
            renovar(&cfg(), &Resposta::new(vec![Ok((503, String::new()))]), "r1"),
            Err(ErroRenovar::Depois(_))
        ));
        assert!(matches!(
            renovar(&cfg(), &Resposta::new(vec![Err("x".into())]), "r1"),
            Err(ErroRenovar::Depois(_))
        ));
    }

    #[test]
    fn terminar_acaba_com_a_sessao_deste_pc() {
        let novo = r#"{"access_token":"a2","refresh_token":"r2","expires_in":3600}"#;
        let r = |s: u16, t: &str| Ok((s, t.to_string()));
        // Com o access token vivo, um pedido chega; só esta sessão, e o token nunca vai no endereço.
        let t = Resposta::new(vec![r(204, "")]);
        assert!(terminar(&cfg(), &t, Some("a1"), "r1"));
        assert!(t.1.borrow()[0].0.ends_with("/auth/v1/logout?scope=local"));
        assert_eq!(*t.2.borrow(), [Some("a1".to_string())]);
        // Expirado, ou sem ele (a app acabou de abrir): renova e sai com o novo.
        for (respostas, access) in [
            (vec![r(403, ""), r(200, novo), r(204, "")], Some("a1")),
            (vec![r(200, novo), r(204, "")], None),
        ] {
            let t = Resposta::new(respostas);
            assert!(terminar(&cfg(), &t, access, "r1"));
            assert_eq!(t.2.borrow().last().unwrap().as_deref(), Some("a2"));
        }
        // Já tinha acabado no servidor.
        let t = Resposta::new(vec![r(403, ""), r(400, "")]);
        assert!(terminar(&cfg(), &t, Some("a1"), "r1"));
        // Sem rede: não se sabe.
        let t = Resposta::new(vec![Err("x".into()), Err("x".into())]);
        assert!(!terminar(&cfg(), &t, Some("a1"), "r1"));
    }

    #[test]
    fn cofre_em_memoria() {
        let c = CofreMemoria::default();
        assert_eq!(c.ler(), None);
        c.guardar("r1").unwrap();
        assert_eq!(c.ler().as_deref(), Some("r1"));
        c.apagar();
        assert_eq!(c.ler(), None);
    }
}
