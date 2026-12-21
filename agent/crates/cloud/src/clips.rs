//! Envio dos clips para a cloud do piloto (passo 1.14, parte 3), depois da sessão.
//!
//! Três pedidos, que se podem repetir sem duplicar o espaço:
//! 1. `reservar_clip`: o servidor verifica a quota do plano e devolve o id e o caminho
//!    (`<piloto>/<clip>.mp4`). Sem espaço: [`FalhaClip::Cheio`] (nunca se apaga nada).
//! 2. Envio do ficheiro para o bucket privado `clips`, só para esse caminho.
//! 3. `confirmar_clip`: o servidor lê o tamanho real e marca o clip como enviado.

use serde_json::{Value, json};

use crate::preferencias::Falha;
use crate::{Config, Pedido, Transport};

/// Tamanho máximo de um clip (o mesmo do bucket e da base de dados).
pub const MAX_CLIP: usize = 10 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FalhaClip {
    /// O token expirou: renovar e tentar outra vez.
    Expirada,
    /// Rede ou servidor: tentar mais tarde (o clip fica no PC).
    Passageira(String),
    /// O espaço do plano está cheio: o clip fica no PC; o piloto escolhe o que apagar.
    Cheio,
    /// Recusado de vez (clip inválido): não insistir com este ficheiro.
    Recusada(String),
}

impl From<Falha> for FalhaClip {
    fn from(f: Falha) -> Self {
        match f {
            Falha::Expirada => Self::Expirada,
            Falha::Passageira(e) => Self::Passageira(e),
            Falha::Recusada(c) => Self::Recusada(format!("o servidor recusou ({c})")),
        }
    }
}

/// Um clip guardado no PC, pronto a enviar.
#[derive(Debug, Clone, Copy)]
pub struct ClipParaEnviar<'a> {
    /// "volta-recorde", "melhor-curva" ou "desafio-semanal".
    pub momento: &'a str,
    pub mp4: &'a [u8],
    pub duracao_ms: u32,
    /// Quando foi gravado, em RFC 3339 (`2026-12-21T14:05:09Z`).
    pub gravado_em: &'a str,
}

fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.chars().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

/// `<uuid do piloto>/<uuid do clip>.mp4` do próprio piloto: o único caminho aceite.
fn caminho_ok(caminho: &str, piloto: &str, id: &str) -> bool {
    uuid(piloto) && uuid(id) && caminho == format!("{piloto}/{id}.mp4")
}

/// A mensagem de um erro da base de dados (`{"message": "cheio", ...}`).
fn mensagem(corpo: &str) -> Option<String> {
    serde_json::from_str::<Value>(corpo)
        .ok()?
        .get("message")?
        .as_str()
        .map(str::to_string)
}

fn rpc(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    nome: &str,
    corpo: &Value,
) -> Result<String, FalhaClip> {
    match t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/rest/v1/rpc/{nome}", cfg.url()),
        bearer: Some(token),
        apikey: cfg.anon_key(),
        tipo: "application/json",
        cabecalhos: &[],
        corpo: corpo.to_string().as_bytes(),
    }) {
        Ok((200..=299, c)) => Ok(c),
        Ok((401, _)) => Err(FalhaClip::Expirada),
        Ok((400, c)) if mensagem(&c).as_deref() == Some("cheio") => Err(FalhaClip::Cheio),
        // Muitas reservas à espera ou ficheiro ainda por chegar: tentar mais tarde.
        Ok((400, c)) if matches!(mensagem(&c).as_deref(), Some("muitos" | "sem_ficheiro")) => {
            Err(FalhaClip::Passageira(mensagem(&c).unwrap_or_default()))
        }
        Ok((c @ (400 | 403 | 404 | 409 | 422), corpo)) => Err(FalhaClip::Recusada(format!(
            "{nome}: {c} {}",
            mensagem(&corpo).unwrap_or_default()
        ))),
        Ok((c, _)) => Err(FalhaClip::Passageira(format!(
            "{nome}: o servidor respondeu {c}"
        ))),
        Err(e) => Err(FalhaClip::Passageira(e)),
    }
}

/// Envia um clip (reserva, ficheiro, confirmação). `piloto` é o id da conta ligada.
pub fn enviar(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    piloto: &str,
    c: &ClipParaEnviar<'_>,
) -> Result<(), FalhaClip> {
    if c.mp4.is_empty() || c.mp4.len() > MAX_CLIP || c.duracao_ms == 0 || c.duracao_ms > 30_000 {
        return Err(FalhaClip::Recusada("clip inválido".into()));
    }
    if !matches!(
        c.momento,
        "volta-recorde" | "melhor-curva" | "desafio-semanal"
    ) || c.gravado_em.len() > 40
    {
        return Err(FalhaClip::Recusada("clip inválido".into()));
    }
    let corpo = rpc(
        cfg,
        t,
        token,
        "reservar_clip",
        &json!({
            "p_momento": c.momento,
            "p_tamanho": c.mp4.len(),
            "p_duracao_ms": c.duracao_ms,
            "p_gravado_em": c.gravado_em,
        }),
    )?;
    let linha = serde_json::from_str::<Value>(&corpo)
        .ok()
        .and_then(|v| v.get(0).cloned())
        .unwrap_or(Value::Null);
    let id = linha
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let caminho = linha
        .get("caminho")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if !caminho_ok(&caminho, piloto, &id) {
        return Err(FalhaClip::Passageira(
            "resposta inesperada da reserva".into(),
        ));
    }
    match t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/storage/v1/object/clips/{caminho}", cfg.url()),
        bearer: Some(token),
        apikey: cfg.anon_key(),
        tipo: "video/mp4",
        cabecalhos: &[("x-upsert", "false")],
        corpo: c.mp4,
    }) {
        // 409: já lá estava (uma tentativa anterior chegou a enviar).
        Ok((200..=299 | 409, _)) => {}
        Ok((401, _)) => return Err(FalhaClip::Expirada),
        Ok((c @ (400 | 403 | 413 | 415), _)) => {
            return Err(FalhaClip::Recusada(format!(
                "o Storage recusou o clip ({c})"
            )));
        }
        Ok((c, _)) => return Err(FalhaClip::Passageira(format!("Storage: {c}"))),
        Err(e) => return Err(FalhaClip::Passageira(e)),
    }
    rpc(cfg, t, token, "confirmar_clip", &json!({ "p_id": id }))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    const P: &str = "0b7c6a1e-1d2f-4c3b-9a8e-112233445566";
    const ID: &str = "a1b2c3d4-0000-4000-8000-abcdefabcdef";

    struct Roteiro {
        respostas: RefCell<Vec<Result<(u16, String), String>>>,
        urls: RefCell<Vec<(String, String)>>,
    }

    impl Roteiro {
        fn new(r: Vec<Result<(u16, &str), &str>>) -> Self {
            Self {
                respostas: RefCell::new(
                    r.into_iter()
                        .map(|x| x.map(|(c, s)| (c, s.to_string())).map_err(str::to_string))
                        .rev()
                        .collect(),
                ),
                urls: RefCell::new(Vec::new()),
            }
        }
    }

    impl Transport for Roteiro {
        fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
            self.urls
                .borrow_mut()
                .push((p.url.to_string(), p.tipo.to_string()));
            self.respostas
                .borrow_mut()
                .pop()
                .unwrap_or(Err("sem resposta".into()))
        }
    }

    fn cfg() -> Config {
        Config::new("https://abc.supabase.co", "chave").unwrap()
    }

    fn clip(mp4: &[u8]) -> ClipParaEnviar<'_> {
        ClipParaEnviar {
            momento: "volta-recorde",
            mp4,
            duracao_ms: 15_000,
            gravado_em: "2026-12-21T14:05:09Z",
        }
    }

    fn reserva() -> String {
        format!(r#"[{{"id":"{ID}","caminho":"{P}/{ID}.mp4"}}]"#)
    }

    #[test]
    fn reserva_envia_e_confirma() {
        let r = reserva();
        let t = Roteiro::new(vec![Ok((200, &r)), Ok((200, "{}")), Ok((200, "true"))]);
        assert_eq!(enviar(&cfg(), &t, "tok", P, &clip(&[1; 100])), Ok(()));
        let u = t.urls.borrow();
        assert!(u[0].0.ends_with("/rest/v1/rpc/reservar_clip"));
        assert_eq!(
            u[1],
            (
                format!("https://abc.supabase.co/storage/v1/object/clips/{P}/{ID}.mp4"),
                "video/mp4".into()
            )
        );
        assert!(u[2].0.ends_with("/rest/v1/rpc/confirmar_clip"));
    }

    #[test]
    fn cheio_nao_envia_nada() {
        let t = Roteiro::new(vec![Ok((400, r#"{"code":"P0001","message":"cheio"}"#))]);
        assert_eq!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100])),
            Err(FalhaClip::Cheio)
        );
        assert_eq!(t.urls.borrow().len(), 1);
    }

    #[test]
    fn caminho_estranho_da_reserva_nao_se_usa() {
        for mau in [
            format!(r#"[{{"id":"{ID}","caminho":"outro/{ID}.mp4"}}]"#),
            format!(r#"[{{"id":"{ID}","caminho":"{P}/../x.mp4"}}]"#),
            "[]".to_string(),
        ] {
            let t = Roteiro::new(vec![Ok((200, &mau))]);
            assert!(matches!(
                enviar(&cfg(), &t, "tok", P, &clip(&[1; 100])),
                Err(FalhaClip::Passageira(_))
            ));
            assert_eq!(t.urls.borrow().len(), 1, "{mau}");
        }
    }

    #[test]
    fn falhas_classificadas() {
        let r = reserva();
        // Já estava no Storage (tentativa anterior): confirma na mesma.
        let t = Roteiro::new(vec![Ok((200, &r)), Ok((409, "")), Ok((200, "true"))]);
        assert_eq!(enviar(&cfg(), &t, "tok", P, &clip(&[1; 100])), Ok(()));
        let t = Roteiro::new(vec![Ok((401, ""))]);
        assert_eq!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100])),
            Err(FalhaClip::Expirada)
        );
        let t = Roteiro::new(vec![Ok((200, &r)), Err("sem rede")]);
        assert!(matches!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100])),
            Err(FalhaClip::Passageira(_))
        ));
        let t = Roteiro::new(vec![Ok((200, &r)), Ok((413, ""))]);
        assert!(matches!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100])),
            Err(FalhaClip::Recusada(_))
        ));
        // Clip grande demais ou vazio: nem se pede.
        let t = Roteiro::new(vec![]);
        assert!(matches!(
            enviar(&cfg(), &t, "tok", P, &clip(&[])),
            Err(FalhaClip::Recusada(_))
        ));
        let grande = vec![0u8; MAX_CLIP + 1];
        assert!(matches!(
            enviar(&cfg(), &t, "tok", P, &clip(&grande)),
            Err(FalhaClip::Recusada(_))
        ));
        assert!(t.urls.borrow().is_empty());
    }
}
