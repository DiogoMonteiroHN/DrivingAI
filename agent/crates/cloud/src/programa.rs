//! Programa de treino do dia (passo 3.4): a função `meu_programa_do_dia` da conta diz qual é
//! o próximo programa por fazer (os mesmos critérios do site). A app di-lo, parado nas boxes,
//! no início de um treino.

use serde_json::Value;

use crate::preferencias::Falha;
use crate::{Config, Pedido, Transport};

/// Os ids que a função pode devolver (o resto não se diz: nunca se inventa). Travagem, setup
/// A/B e chuva desde a migração 20261220031000; só se dizem com a frase gravada.
pub const PROGRAMAS: [&str; 10] = [
    "reconhecimento",
    "limites",
    "consistencia",
    "qualificacao",
    "simulacao",
    "pneus",
    "travagem",
    "setupAB",
    "chuva",
    "feitos",
];

/// O programa do dia (um de [`PROGRAMAS`]), ou `None` se a conta não devolver nenhum.
pub fn do_dia(cfg: &Config, t: &dyn Transport, token: &str) -> Result<Option<&'static str>, Falha> {
    let r = t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/rest/v1/rpc/meu_programa_do_dia", cfg.url()),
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
    let v: Value =
        serde_json::from_str(&corpo).map_err(|_| Falha::Passageira("resposta estranha".into()))?;
    Ok(v.as_str()
        .and_then(|s| PROGRAMAS.iter().find(|p| **p == s).copied()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Falso {
        resposta: Result<(u16, String), String>,
        url: RefCell<String>,
    }
    impl Transport for Falso {
        fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
            *self.url.borrow_mut() = p.url.into();
            self.resposta.clone()
        }
    }
    fn falso(r: Result<(u16, String), String>) -> Falso {
        Falso {
            resposta: r,
            url: RefCell::new(String::new()),
        }
    }
    fn cfg() -> Config {
        Config::new("https://abc.supabase.co", "anon").unwrap()
    }

    #[test]
    fn le_o_programa_e_ignora_o_resto() {
        let t = falso(Ok((200, r#""consistencia""#.into())));
        assert_eq!(do_dia(&cfg(), &t, "tok").unwrap(), Some("consistencia"));
        let t = falso(Ok((200, r#""setupAB""#.into())));
        assert_eq!(do_dia(&cfg(), &t, "tok").unwrap(), Some("setupAB"));
        assert!(t.url.borrow().ends_with("/rest/v1/rpc/meu_programa_do_dia"));
        assert_eq!(
            do_dia(&cfg(), &falso(Ok((200, "null".into()))), "tok").unwrap(),
            None
        );
        assert_eq!(
            do_dia(&cfg(), &falso(Ok((200, r#""inventado""#.into()))), "tok").unwrap(),
            None
        );
        assert_eq!(
            do_dia(&cfg(), &falso(Ok((200, "7".into()))), "tok").unwrap(),
            None
        );
    }

    #[test]
    fn erros() {
        assert!(matches!(
            do_dia(&cfg(), &falso(Ok((401, String::new()))), "t"),
            Err(Falha::Expirada)
        ));
        assert!(matches!(
            do_dia(&cfg(), &falso(Ok((404, String::new()))), "t"),
            Err(Falha::Recusada(404))
        ));
        assert!(matches!(
            do_dia(&cfg(), &falso(Ok((503, String::new()))), "t"),
            Err(Falha::Passageira(_))
        ));
        assert!(matches!(
            do_dia(&cfg(), &falso(Err("rede".into())), "t"),
            Err(Falha::Passageira(_))
        ));
        assert!(matches!(
            do_dia(&cfg(), &falso(Ok((200, "{".into()))), "t"),
            Err(Falha::Passageira(_))
        ));
    }
}
