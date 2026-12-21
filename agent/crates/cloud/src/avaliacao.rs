//! Avaliação após 30 dias (passo 4.10, PLANO §4.26): o mesmo pedido do painel do site, na
//! janela da app. A app só pergunta à conta se é altura de pedir (`avaliacao_por_pedir`) e,
//! com "Agora não", adia 3 dias (`adiar_avaliacao`). A avaliação em si escreve-se no site
//! (estrelas, frase e a autorização à parte para o site), nunca na app.

use serde_json::Value;

use crate::preferencias::Falha;
use crate::{Config, Pedido, Transport};

fn chamar(cfg: &Config, t: &dyn Transport, token: &str, funcao: &str) -> Result<bool, Falha> {
    let r = t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/rest/v1/rpc/{funcao}", cfg.url()),
        bearer: Some(token),
        apikey: cfg.anon_key(),
        tipo: "application/json",
        cabecalhos: &[],
        corpo: b"{}",
    });
    let corpo = match r {
        Ok((200..=299, c)) => c,
        Ok((401, _)) => return Err(Falha::Expirada),
        Ok((c @ (400 | 403 | 404), _)) => return Err(Falha::Recusada(c)),
        Ok((c, _)) => return Err(Falha::Passageira(format!("o servidor respondeu {c}"))),
        Err(e) => return Err(Falha::Passageira(e)),
    };
    // A função devolve só true ou false; outra coisa é estranha (nunca se adivinha).
    match serde_json::from_str::<Value>(&corpo) {
        Ok(Value::Bool(b)) => Ok(b),
        _ => Err(Falha::Passageira("resposta estranha".into())),
    }
}

/// É altura de pedir a avaliação? (30 dias depois da primeira sessão, ainda sem avaliação e
/// sem "Agora não" nos últimos 3 dias.)
pub fn por_pedir(cfg: &Config, t: &dyn Transport, token: &str) -> Result<bool, Falha> {
    chamar(cfg, t, token, "avaliacao_por_pedir")
}

/// "Agora não": volta a pedir daqui a 3 dias (no site e na app). Não muda mais nada.
pub fn adiar(cfg: &Config, t: &dyn Transport, token: &str) -> Result<bool, Falha> {
    chamar(cfg, t, token, "adiar_avaliacao")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Falso {
        resposta: Result<(u16, String), String>,
        url: RefCell<String>,
        corpo: RefCell<Vec<u8>>,
    }
    impl Transport for Falso {
        fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
            *self.url.borrow_mut() = p.url.into();
            *self.corpo.borrow_mut() = p.corpo.to_vec();
            self.resposta.clone()
        }
    }
    fn falso(r: Result<(u16, String), String>) -> Falso {
        Falso {
            resposta: r,
            url: RefCell::new(String::new()),
            corpo: RefCell::new(Vec::new()),
        }
    }
    fn cfg() -> Config {
        Config::new("https://abc.supabase.co", "anon").unwrap()
    }

    #[test]
    fn pergunta_e_adia() {
        let t = falso(Ok((200, "true".into())));
        assert_eq!(por_pedir(&cfg(), &t, "tok"), Ok(true));
        assert!(t.url.borrow().ends_with("/rest/v1/rpc/avaliacao_por_pedir"));
        assert_eq!(*t.corpo.borrow(), b"{}");
        let t = falso(Ok((200, "false".into())));
        assert_eq!(por_pedir(&cfg(), &t, "tok"), Ok(false));
        let t = falso(Ok((200, "true".into())));
        assert_eq!(adiar(&cfg(), &t, "tok"), Ok(true));
        assert!(t.url.borrow().ends_with("/rest/v1/rpc/adiar_avaliacao"));
    }

    #[test]
    fn classifica_as_respostas() {
        assert_eq!(
            por_pedir(&cfg(), &falso(Ok((401, String::new()))), "t"),
            Err(Falha::Expirada)
        );
        assert_eq!(
            adiar(&cfg(), &falso(Ok((403, String::new()))), "t"),
            Err(Falha::Recusada(403))
        );
        for r in [
            Ok((500, String::new())),
            Ok((200, "null".into())),
            Ok((200, "\"true\"".into())),
            Ok((200, "[true]".into())),
            Err("rede".into()),
        ] {
            assert!(matches!(
                por_pedir(&cfg(), &falso(r), "t"),
                Err(Falha::Passageira(_))
            ));
        }
    }
}
