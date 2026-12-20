//! Envio para a cloud (passo 13, parte 4; PLANO §4.30): os relatórios de erro que a app
//! guardou no PC (`drivingai_diag::Report::save_pending`) seguem para a função `relatorio`
//! do Supabase.
//!
//! - **Só HTTPS**, sem redirecionamentos, com tempo limite. Sem cloud configurada não faz nada.
//! - A chave pública (anon) é a do Supabase: pode estar na app (a segurança está na RLS e na
//!   função). Nenhum segredo vive aqui.
//! - Recusa definitiva (400, 413, 422): o relatório apaga-se e não se repete.
//! - Limite (429), servidor em baixo (5xx), função ainda por publicar (404) ou sem rede: pára
//!   e tenta mais tarde; os relatórios ficam no PC (no máximo 10, o `diag` apaga os velhos).
//! - O relatório tem de caber no limite do servidor: tira as linhas mais antigas do registo
//!   até caber.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Tamanho máximo de um relatório enviado (o servidor aceita até 250 000 bytes).
pub const MAX_BYTES: usize = 240_000;
/// Ficheiro de relatório maior do que isto nem se lê (estragado ou não é nosso).
const MAX_FILE: u64 = 1_000_000;
/// Relatórios enviados de cada vez (o resto segue na próxima volta).
pub const MAX_POR_VEZ: usize = 5;

/// Onde fica a cloud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    url: String,
    anon_key: String,
}

impl Config {
    /// Valida o endereço (só `https://`, sem espaços nem credenciais) e a chave pública.
    pub fn new(url: &str, anon_key: &str) -> Option<Self> {
        let url = url.trim().trim_end_matches('/');
        let host = url.strip_prefix("https://")?;
        let host_ok = !host.is_empty()
            && host.len() <= 200
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'));
        let key_ok = !anon_key.is_empty()
            && anon_key.len() <= 2_000
            && anon_key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
        (host_ok && key_ok).then(|| Self {
            url: url.to_string(),
            anon_key: anon_key.to_string(),
        })
    }

    /// A cloud escolhida na compilação (`LAPSMATE_SUPABASE_URL` e `LAPSMATE_SUPABASE_ANON_KEY`).
    /// Sem elas (ainda não há servidor), `None`: nada é enviado.
    pub fn from_build() -> Option<Self> {
        Self::new(
            option_env!("LAPSMATE_SUPABASE_URL")?,
            option_env!("LAPSMATE_SUPABASE_ANON_KEY")?,
        )
    }

    fn endpoint(&self) -> String {
        format!("{}/functions/v1/relatorio", self.url)
    }
}

/// Quem faz o pedido (HTTPS de verdade, ou um falso nos testes).
pub trait Transport {
    /// POST de JSON; devolve o código HTTP, ou um erro de rede.
    fn post_json(&self, url: &str, bearer: &str, apikey: &str, body: &str) -> Result<u16, String>;
}

/// HTTPS com `ureq` (rustls): 20 s no máximo, sem seguir redirecionamentos.
pub struct Https {
    agent: ureq::Agent,
}

impl Default for Https {
    fn default() -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .max_redirects(0)
            .http_status_as_error(false)
            .https_only(true)
            .user_agent(concat!("LapsMate/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        Self { agent }
    }
}

impl Transport for Https {
    fn post_json(&self, url: &str, bearer: &str, apikey: &str, body: &str) -> Result<u16, String> {
        self.agent
            .post(url)
            .header("Authorization", &format!("Bearer {bearer}"))
            .header("apikey", apikey)
            .header("Content-Type", "application/json")
            .send(body)
            .map(|r| r.status().as_u16())
            // Só o tipo de erro: a mensagem pode trazer o endereço completo.
            .map_err(|e| match e {
                ureq::Error::Timeout(_) => "tempo esgotado".into(),
                ureq::Error::Io(_) | ureq::Error::ConnectionFailed => "sem ligação".into(),
                ureq::Error::HostNotFound => "servidor não encontrado".into(),
                _ => "erro de rede".into(),
            })
    }
}

/// O que aconteceu numa volta de envio.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Resumo {
    pub enviados: usize,
    /// Recusados de vez pelo servidor (ou impossíveis de enviar): apagados.
    pub recusados: usize,
    /// Parou para tentar mais tarde (limite, servidor em baixo ou sem rede).
    pub adiado: Option<String>,
}

/// Relatórios por enviar, do mais antigo para o mais novo.
pub fn pendentes(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("relatorio-") && n.ends_with(".json"))
        })
        .collect();
    // O nome começa pela hora com zeros à esquerda: ordem de nome = ordem de criação.
    v.sort();
    v
}

/// Põe o relatório abaixo de `max` bytes tirando as linhas mais antigas do registo. `None`
/// se não for um relatório (JSON de objeto) ou se nem sem registo couber.
pub fn caber(json: &str, max: usize) -> Option<String> {
    let mut v: serde_json::Value = serde_json::from_str(json).ok()?;
    if !v.is_object() {
        return None;
    }
    let mut s = serde_json::to_string(&v).ok()?;
    while s.len() > max {
        let log = v.get_mut("log")?.as_array_mut()?;
        if log.is_empty() {
            return None;
        }
        // Tira a parte mais antiga, proporcional ao excesso (poucas voltas mesmo com 3000 linhas).
        let excesso = (s.len() - max) as f64 / s.len() as f64;
        let tirar = ((log.len() as f64 * excesso).ceil() as usize).clamp(1, log.len());
        log.drain(..tirar);
        s = serde_json::to_string(&v).ok()?;
    }
    Some(s)
}

/// Envia até `max` relatórios guardados em `dir`. `token` é o da sessão do piloto (só conta
/// nos "reportado pelo piloto"; o servidor ignora-o nos outros); sem sessão vai a chave anon.
pub fn enviar_pendentes(
    dir: &Path,
    cfg: &Config,
    t: &dyn Transport,
    token: Option<&str>,
    max: usize,
) -> Resumo {
    let mut r = Resumo::default();
    for path in pendentes(dir).into_iter().take(max) {
        let corpo = fs::metadata(&path)
            .ok()
            .filter(|m| m.len() <= MAX_FILE)
            .and_then(|_| fs::read_to_string(&path).ok())
            .and_then(|s| caber(&s, MAX_BYTES));
        let Some(corpo) = corpo else {
            let _ = fs::remove_file(&path);
            r.recusados += 1;
            continue;
        };
        let bearer = token.unwrap_or(&cfg.anon_key);
        match t.post_json(&cfg.endpoint(), bearer, &cfg.anon_key, &corpo) {
            Ok(200..=299) => {
                let _ = fs::remove_file(&path);
                r.enviados += 1;
            }
            Ok(400 | 413 | 422) => {
                let _ = fs::remove_file(&path);
                r.recusados += 1;
            }
            Ok(429) => {
                r.adiado = Some("limite de relatórios do servidor".into());
                break;
            }
            Ok(code) => {
                r.adiado = Some(format!("servidor respondeu {code}"));
                break;
            }
            Err(e) => {
                r.adiado = Some(e);
                break;
            }
        }
    }
    r
}

#[cfg(test)]
mod tests;
