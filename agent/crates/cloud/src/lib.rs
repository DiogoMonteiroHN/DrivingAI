//! Envio para a cloud (passo 13, parte 4; PLANO §4.30): os relatórios de erro que a app
//! guardou no PC (`drivingai_diag::Report::save_pending`) seguem para a função `relatorio`
//! do Supabase.
//!
//! - **Só HTTPS**, sem redirecionamentos, com tempo limite. Sem cloud configurada não faz nada.
//! - A chave pública (anon) é a do Supabase: pode estar na app (a segurança está na RLS e na
//!   função). Nenhum segredo vive aqui.
//! - Recusa definitiva (400, 413): o relatório apaga-se e não se repete.
//! - Erro do servidor com um relatório (5xx): passa ao seguinte; esse tenta-se mais tarde.
//! - Limite (429), função ainda por publicar ou chave errada (404, 401/403) ou sem rede: pára
//!   e tenta mais tarde; os relatórios ficam no PC (no máximo 10, o `diag` apaga os velhos).
//! - Nunca para sempre: um relatório com mais de [`MAX_IDADE_DIAS`] dias apaga-se.
//! - O relatório tem de caber no limite do servidor: tira as linhas mais antigas do registo
//!   até caber.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Tamanho máximo de um relatório enviado (o servidor aceita até 250 000 bytes).
pub const MAX_BYTES: usize = 240_000;
/// Ficheiro de relatório maior do que isto nem se lê (estragado ou não é nosso).
const MAX_FILE: u64 = 1_000_000;
/// Relatórios enviados de cada vez (o resto segue na próxima volta).
pub const MAX_POR_VEZ: usize = 5;
/// Um relatório que não saiu em tantos dias já não serve: apaga-se.
pub const MAX_IDADE_DIAS: u64 = 14;

/// Onde fica a cloud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    url: String,
    anon_key: String,
}

impl Config {
    /// Valida o endereço (só `https://`, nome de servidor válido, porta opcional, sem
    /// caminho nem credenciais) e a chave pública.
    pub fn new(url: &str, anon_key: &str) -> Option<Self> {
        let url = url.trim().trim_end_matches('/');
        let resto = url.strip_prefix("https://")?;
        let (host, porta) = match resto.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (resto, None),
        };
        let porta_ok = porta.is_none_or(|p| {
            !p.is_empty()
                && p.len() <= 5
                && p.bytes().all(|b| b.is_ascii_digit())
                && p.parse::<u16>().is_ok_and(|n| n > 0)
        });
        let rotulos: Vec<&str> = host.split('.').collect();
        let host_ok = host.len() <= 200
            && rotulos.len() >= 2
            && rotulos.iter().all(|r| {
                !r.is_empty()
                    && r.len() <= 63
                    && !r.starts_with('-')
                    && !r.ends_with('-')
                    && r.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            });
        let key_ok = !anon_key.is_empty()
            && anon_key.len() <= 2_000
            && anon_key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
        (host_ok && porta_ok && key_ok).then(|| Self {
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

    pub(crate) fn url(&self) -> &str {
        &self.url
    }

    pub(crate) fn anon_key(&self) -> &str {
        &self.anon_key
    }
}

/// Um pedido HTTP: método, cabeçalhos extra e corpo.
pub struct Pedido<'a> {
    pub metodo: &'a str,
    pub url: &'a str,
    /// Sem `bearer`, vai só a `apikey`.
    pub bearer: Option<&'a str>,
    pub apikey: &'a str,
    pub tipo: &'a str,
    pub cabecalhos: &'a [(&'a str, &'a str)],
    pub corpo: &'a [u8],
}

/// Quem faz o pedido (HTTPS de verdade, ou um falso nos testes).
pub trait Transport {
    /// Faz o pedido; devolve o código HTTP e a resposta (no máximo 64 KB), ou um erro de rede.
    fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String>;

    /// Como [`Transport::enviar`], mas a resposta em bytes, até `max` (som da voz). Por
    /// defeito (transportes de teste) não aplica `max`; o HTTPS verdadeiro aplica.
    fn enviar_bytes(&self, p: &Pedido<'_>, max: u64) -> Result<(u16, Vec<u8>), String> {
        let _ = max;
        self.enviar(p).map(|(s, t)| (s, t.into_bytes()))
    }

    /// POST de JSON.
    fn post(
        &self,
        url: &str,
        bearer: Option<&str>,
        apikey: &str,
        body: &str,
    ) -> Result<(u16, String), String> {
        self.enviar(&Pedido {
            metodo: "POST",
            url,
            bearer,
            apikey,
            tipo: "application/json",
            cabecalhos: &[],
            corpo: body.as_bytes(),
        })
    }

    /// POST de JSON; só o código HTTP.
    fn post_json(&self, url: &str, bearer: &str, apikey: &str, body: &str) -> Result<u16, String> {
        self.post(url, Some(bearer), apikey, body).map(|(s, _)| s)
    }
}

/// Resposta maior do que isto não se lê (as respostas da cloud são pequenas).
const MAX_RESPOSTA: u64 = 65_536;

/// HTTPS com `ureq` (rustls + ring): certificados do sistema, proxy do Windows, 20 s no
/// máximo, sem seguir redirecionamentos.
pub struct Https {
    agent: ureq::Agent,
    /// Prazo máximo de cada pedido (por defeito 20 s mais 1 s por 50 KB enviados).
    max: Option<Duration>,
}

/// Criptografia do TLS: ring. O rustls marca-o "obsoleto" só por não ter algoritmos
/// pós-quânticos; o aws-lc (que os tem) precisa de NASM e CMake para compilar no Windows.
/// Para relatórios de erro, TLS 1.3/1.2 clássico chega. Rever quando o ring os tiver.
#[allow(deprecated)]
fn cripto() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

static VERSAO: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// A versão da app, para o `User-Agent` (este crate tem outra). Só a primeira chamada conta.
pub fn definir_versao(v: &'static str) {
    let _ = VERSAO.set(v);
}

fn versao() -> &'static str {
    VERSAO.get().copied().unwrap_or(env!("CARGO_PKG_VERSION"))
}

impl Default for Https {
    fn default() -> Self {
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(cripto()))
            .build();
        let agent = ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(Duration::from_secs(20)))
            .max_redirects(0)
            .http_status_as_error(false)
            .https_only(true)
            .user_agent(format!("LapsMate/{}", versao()))
            .build()
            .into();
        Self { agent, max: None }
    }
}

impl Https {
    /// Com um prazo curto para cada pedido (ex.: a voz, que não pode prender a thread do som).
    pub fn com_prazo(max: Duration) -> Self {
        Self {
            max: Some(max),
            ..Self::default()
        }
    }

    /// Envia e devolve a resposta por ler.
    fn pedir(&self, p: &Pedido<'_>) -> Result<ureq::http::Response<ureq::Body>, String> {
        if p.metodo == "DELETE" {
            return self.pedir_sem_corpo(p, self.agent.delete(p.url));
        }
        // 20 s, mais 1 s por cada 50 KB (uma volta grande numa ligação lenta também passa).
        let normal = Duration::from_secs(20 + (p.corpo.len() as u64) / 50_000);
        let prazo = self.max.map_or(normal, |m| m.min(normal));
        let mut pedido = match p.metodo {
            "POST" => self.agent.post(p.url),
            "PATCH" => self.agent.patch(p.url),
            "PUT" => self.agent.put(p.url),
            _ => return Err("método não suportado".into()),
        }
        .config()
        .timeout_global(Some(prazo))
        .build()
        .header("apikey", p.apikey)
        .header("Content-Type", p.tipo);
        if let Some(b) = p.bearer {
            pedido = pedido.header("Authorization", &format!("Bearer {b}"));
        }
        for (k, v) in p.cabecalhos {
            pedido = pedido.header(*k, *v);
        }
        pedido
            .send(p.corpo)
            // Só o tipo de erro: a mensagem pode trazer o endereço completo.
            .map_err(|e| match e {
                ureq::Error::Timeout(_) => "tempo esgotado".to_string(),
                ureq::Error::Io(_) | ureq::Error::ConnectionFailed => "sem ligação".into(),
                ureq::Error::HostNotFound => "servidor não encontrado".into(),
                _ => "erro de rede".into(),
            })
    }
}

impl Https {
    /// GET (descarregar ficheiros, ex.: a volta do colega no duelo) e DELETE: sem corpo e sem
    /// dizer o tipo dele (o servidor não fica à espera de um JSON que não vem).
    fn pedir_sem_corpo(
        &self,
        p: &Pedido<'_>,
        pedido: ureq::RequestBuilder<ureq::typestate::WithoutBody>,
    ) -> Result<ureq::http::Response<ureq::Body>, String> {
        let prazo = self
            .max
            .map_or(Duration::from_secs(20), |m| m.min(Duration::from_secs(20)));
        let mut pedido = pedido
            .config()
            .timeout_global(Some(prazo))
            .build()
            .header("apikey", p.apikey);
        if let Some(b) = p.bearer {
            pedido = pedido.header("Authorization", &format!("Bearer {b}"));
        }
        pedido.call().map_err(|e| match e {
            ureq::Error::Timeout(_) => "tempo esgotado".to_string(),
            ureq::Error::Io(_) | ureq::Error::ConnectionFailed => "sem ligação".into(),
            ureq::Error::HostNotFound => "servidor não encontrado".into(),
            _ => "erro de rede".into(),
        })
    }
}

impl Transport for Https {
    fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
        let mut r = self.pedir(p)?;
        let status = r.status().as_u16();
        // Corpo ilegível ou grande demais: fica vazio (quem chama trata como resposta inválida).
        let texto = r
            .body_mut()
            .with_config()
            .limit(MAX_RESPOSTA)
            .read_to_string()
            .unwrap_or_default();
        Ok((status, texto))
    }

    fn enviar_bytes(&self, p: &Pedido<'_>, max: u64) -> Result<(u16, Vec<u8>), String> {
        let mut r = if p.metodo == "GET" {
            self.pedir_sem_corpo(p, self.agent.get(p.url))?
        } else {
            self.pedir(p)?
        };
        let status = r.status().as_u16();
        let bytes = r
            .body_mut()
            .with_config()
            .limit(max)
            .read_to_vec()
            .unwrap_or_default();
        Ok((status, bytes))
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

/// Hora (ms desde 1970) em que o relatório foi guardado, lida do nome
/// (`relatorio-<ms>-<n>.json`).
fn guardado_em_ms(path: &Path) -> Option<u64> {
    let nome = path.file_name()?.to_str()?;
    nome.strip_prefix("relatorio-")?
        .split('-')
        .next()?
        .parse()
        .ok()
}

fn velho(path: &Path, agora_ms: u64) -> bool {
    guardado_em_ms(path)
        .is_some_and(|t| agora_ms.saturating_sub(t) > MAX_IDADE_DIAS * 24 * 3600 * 1000)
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
    let agora_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut tentados = 0;
    for path in pendentes(dir) {
        if tentados >= max {
            break;
        }
        // Velho demais ou impossível de enviar: apaga (nunca fica para sempre).
        let corpo = if velho(&path, agora_ms) {
            None
        } else {
            fs::metadata(&path)
                .ok()
                .filter(|m| m.len() <= MAX_FILE)
                .and_then(|_| fs::read_to_string(&path).ok())
                .and_then(|s| caber(&s, MAX_BYTES))
        };
        let Some(corpo) = corpo else {
            let _ = fs::remove_file(&path);
            r.recusados += 1;
            continue;
        };
        tentados += 1;
        let bearer = token.unwrap_or(&cfg.anon_key);
        match t.post_json(&cfg.endpoint(), bearer, &cfg.anon_key, &corpo) {
            Ok(200..=299) => {
                let _ = fs::remove_file(&path);
                r.enviados += 1;
            }
            Ok(400 | 413) => {
                let _ = fs::remove_file(&path);
                r.recusados += 1;
            }
            // Este relatório deu erro no servidor: fica para depois, segue o próximo.
            Ok(code @ 500..=599) => {
                r.adiado = Some(format!("servidor respondeu {code}"));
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

pub mod alvo;
pub mod avaliacao;
pub mod clips;
pub mod conta;
pub mod desafio_semanal;
pub mod desafios;
pub mod duelo;
pub mod envio;
pub mod extras;
/// Línguas ativas (geradas de `agent/voice/locales.yaml` por `scripts/linguas-app.py`).
pub mod linguas;
pub mod preferencias;
pub mod programa;
pub mod voltas;
pub mod voz;

#[cfg(test)]
mod tests;
