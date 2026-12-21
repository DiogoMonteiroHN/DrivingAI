//! Volta-alvo adaptável (passo 3.6 parte 2): a do site ("O meu estilo"), para a pista, carro,
//! jogo e condição da sessão em curso (`minha_volta_alvo`), para o engenheiro a dizer em
//! pista. Só os tempos do próprio piloto.

use serde_json::Value;

use crate::preferencias::Falha;
use crate::{Config, Pedido, Transport};

/// A volta-alvo: o alvo e a melhor volta de onde vem (ms).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoltaAlvo {
    pub alvo_ms: u32,
    pub melhor_ms: u32,
}

/// Um tempo de volta plausível (o mesmo limite da base de dados: até 1 h).
fn tempo(v: &Value, k: &str) -> Option<u32> {
    v.get(k)
        .and_then(Value::as_u64)
        .filter(|&n| n > 0 && n <= 3_600_000)
        .map(|n| n as u32)
}

/// A volta-alvo para esta pista, carro, jogo e condição, ou `None` se ainda não houver voltas
/// válidas nela.
pub fn volta_alvo(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    jogo: &str,
    pista: &str,
    carro: &str,
    condicao: &str,
) -> Result<Option<VoltaAlvo>, Falha> {
    let corpo = serde_json::json!({
        "p_jogo": jogo, "p_pista": pista, "p_carro": carro, "p_condicao": condicao,
    })
    .to_string();
    let r = t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/rest/v1/rpc/minha_volta_alvo", cfg.url()),
        bearer: Some(token),
        apikey: cfg.anon_key(),
        tipo: "application/json",
        cabecalhos: &[],
        corpo: corpo.as_bytes(),
    });
    let texto = match r {
        Ok((200..=299, c)) => c,
        Ok((401, _)) => return Err(Falha::Expirada),
        Ok((c @ (400 | 403 | 404), _)) => return Err(Falha::Recusada(c)),
        Ok((c, _)) => return Err(Falha::Passageira(format!("o servidor respondeu {c}"))),
        Err(e) => return Err(Falha::Passageira(e)),
    };
    let v: Value =
        serde_json::from_str(&texto).map_err(|_| Falha::Passageira("resposta estranha".into()))?;
    let Some(linha) = v.as_array().and_then(|a| a.first()) else {
        return Ok(None);
    };
    // Uma linha estranha (alvo mais lento do que a melhor) não se usa: nunca se inventa.
    match (tempo(linha, "alvo_ms"), tempo(linha, "melhor_ms")) {
        (Some(alvo_ms), Some(melhor_ms)) if alvo_ms <= melhor_ms => {
            Ok(Some(VoltaAlvo { alvo_ms, melhor_ms }))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Falso {
        resposta: Result<(u16, String), String>,
        corpo: RefCell<String>,
    }
    impl Transport for Falso {
        fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
            assert!(p.url.ends_with("/rest/v1/rpc/minha_volta_alvo"));
            *self.corpo.borrow_mut() = String::from_utf8_lossy(p.corpo).into_owned();
            self.resposta.clone()
        }
        fn enviar_bytes(&self, _: &Pedido<'_>, _: u64) -> Result<(u16, Vec<u8>), String> {
            Err("não usado".into())
        }
    }
    fn cfg() -> Config {
        Config::new("https://x.supabase.co", "anon").unwrap()
    }
    fn pede(r: Result<(u16, &str), &str>) -> (Result<Option<VoltaAlvo>, Falha>, String) {
        let t = Falso {
            resposta: r.map(|(c, b)| (c, b.to_string())).map_err(str::to_string),
            corpo: RefCell::new(String::new()),
        };
        let out = volta_alvo(&cfg(), &t, "tok", "f1-25", "pista:5", "f1", "seco");
        (out, t.corpo.into_inner())
    }

    #[test]
    fn le_o_alvo_e_recusa_o_que_e_estranho() {
        let (r, corpo) = pede(Ok((
            200,
            r#"[{"melhor_ms":89000,"ideal_ms":88500,"alvo_ms":88800}]"#,
        )));
        assert_eq!(
            r.unwrap(),
            Some(VoltaAlvo {
                alvo_ms: 88_800,
                melhor_ms: 89_000
            })
        );
        assert!(
            corpo.contains(r#""p_condicao":"seco""#) && corpo.contains(r#""p_pista":"pista:5""#)
        );
        assert_eq!(pede(Ok((200, "[]"))).0.unwrap(), None, "sem voltas");
        for mau in [
            r#"[{"melhor_ms":89000,"alvo_ms":90000}]"#,
            r#"[{"melhor_ms":89000,"alvo_ms":0}]"#,
            r#"[{"melhor_ms":89000,"alvo_ms":"x"}]"#,
            r#"[{"alvo_ms":88000}]"#,
        ] {
            assert_eq!(pede(Ok((200, mau))).0.unwrap(), None, "{mau}");
        }
        assert!(matches!(pede(Ok((401, ""))).0, Err(Falha::Expirada)));
        assert!(matches!(pede(Ok((404, ""))).0, Err(Falha::Recusada(404))));
        assert!(matches!(pede(Ok((503, ""))).0, Err(Falha::Passageira(_))));
        assert!(matches!(pede(Err("rede")).0, Err(Falha::Passageira(_))));
        assert!(matches!(pede(Ok((200, "{"))).0, Err(Falha::Passageira(_))));
    }
}
