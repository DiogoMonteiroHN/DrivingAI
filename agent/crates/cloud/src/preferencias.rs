//! Preferências do piloto na conta (tabela `driver_prefs`): o mesmo texto que a app guarda
//! no PC (`DriverPrefs::to_text`). Só o próprio lê e escreve (RLS).

use serde_json::{Value, json};

use crate::{Config, Pedido, Transport};

/// O mesmo limite e os mesmos caracteres que a tabela.
pub const MAX_TEXTO: usize = 4096;

pub fn texto_ok(t: &str) -> bool {
    t.len() <= MAX_TEXTO
        && t.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_=,\n-".contains(&b))
}

/// O que correu mal (para a app decidir se tenta outra vez).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Falha {
    /// O token expirou: renovar e tentar outra vez.
    Expirada,
    /// Rede ou servidor: tentar mais tarde.
    Passageira(String),
    /// Recusado de vez (texto inválido, RLS): não insistir com o mesmo texto.
    Recusada(u16),
}

fn classificar(r: Result<(u16, String), String>) -> Result<String, Falha> {
    match r {
        Ok((200..=299, corpo)) => Ok(corpo),
        Ok((401, _)) => Err(Falha::Expirada),
        Ok((c @ (400 | 403 | 409 | 413 | 422), _)) => Err(Falha::Recusada(c)),
        Ok((c, _)) => Err(Falha::Passageira(format!("o servidor respondeu {c}"))),
        Err(e) => Err(Falha::Passageira(e)),
    }
}

/// Guarda o texto na conta (cria ou substitui).
pub fn enviar(cfg: &Config, t: &dyn Transport, token: &str, texto: &str) -> Result<(), Falha> {
    if !texto_ok(texto) {
        return Err(Falha::Recusada(0));
    }
    let corpo = json!({ "texto": texto }).to_string();
    classificar(t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/rest/v1/driver_prefs?on_conflict=user_id", cfg.url()),
        bearer: Some(token),
        apikey: cfg.anon_key(),
        tipo: "application/json",
        cabecalhos: &[("Prefer", "resolution=merge-duplicates,return=minimal")],
        corpo: corpo.as_bytes(),
    }))
    .map(|_| ())
}

/// O texto guardado na conta (`None` se ainda não há). Um texto fora do formato conta como
/// "não há" (a app nunca aplica o que não sabe ler).
pub fn buscar(cfg: &Config, t: &dyn Transport, token: &str) -> Result<Option<String>, Falha> {
    let corpo = classificar(t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/rest/v1/rpc/minhas_preferencias", cfg.url()),
        bearer: Some(token),
        apikey: cfg.anon_key(),
        tipo: "application/json",
        cabecalhos: &[],
        corpo: b"{}",
    }))?;
    let v: Value =
        serde_json::from_str(&corpo).map_err(|_| Falha::Passageira("resposta estranha".into()))?;
    Ok(v.as_str().filter(|t| texto_ok(t)).map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Falso {
        resposta: Result<(u16, String), String>,
        visto: RefCell<Vec<(String, String, String)>>,
    }
    impl Transport for Falso {
        fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
            self.visto.borrow_mut().push((
                p.metodo.into(),
                p.url.into(),
                String::from_utf8_lossy(p.corpo).into(),
            ));
            self.resposta.clone()
        }
    }
    fn falso(r: Result<(u16, String), String>) -> Falso {
        Falso {
            resposta: r,
            visto: RefCell::new(vec![]),
        }
    }
    fn cfg() -> Config {
        Config::new("https://abc.supabase.co", "anon").unwrap()
    }

    #[test]
    fn envia_com_upsert_e_classifica_as_respostas() {
        let t = falso(Ok((201, String::new())));
        assert_eq!(
            enviar(&cfg(), &t, "tok", "versao=1\nvoz_volume=60\n"),
            Ok(())
        );
        let v = t.visto.borrow();
        assert_eq!(v[0].0, "POST");
        assert!(
            v[0].1
                .ends_with("/rest/v1/driver_prefs?on_conflict=user_id")
        );
        assert!(v[0].2.contains("voz_volume=60"));
        assert_eq!(
            enviar(&cfg(), &falso(Ok((401, String::new()))), "t", "a"),
            Err(Falha::Expirada)
        );
        assert_eq!(
            enviar(&cfg(), &falso(Ok((400, String::new()))), "t", "a"),
            Err(Falha::Recusada(400))
        );
        assert!(matches!(
            enviar(&cfg(), &falso(Err("rede".into())), "t", "a"),
            Err(Falha::Passageira(_))
        ));
        // Texto fora do formato nem sai do PC.
        let t = falso(Ok((201, String::new())));
        assert_eq!(enviar(&cfg(), &t, "t", "<script>"), Err(Falha::Recusada(0)));
        assert!(t.visto.borrow().is_empty());
    }

    #[test]
    fn busca_e_ignora_o_que_nao_sabe_ler() {
        let ok = falso(Ok((200, r#""versao=1\nquando=antes\n""#.into())));
        assert_eq!(
            buscar(&cfg(), &ok, "t"),
            Ok(Some("versao=1\nquando=antes\n".into()))
        );
        assert_eq!(
            buscar(&cfg(), &falso(Ok((200, "null".into()))), "t"),
            Ok(None)
        );
        let mau = falso(Ok((200, r#""<b>""#.into())));
        assert_eq!(buscar(&cfg(), &mau, "t"), Ok(None));
        assert!(matches!(
            buscar(&cfg(), &falso(Ok((200, "lixo".into()))), "t"),
            Err(Falha::Passageira(_))
        ));
        assert_eq!(
            buscar(&cfg(), &falso(Ok((401, String::new()))), "t"),
            Err(Falha::Expirada)
        );
    }
}
