//! Duelo em pista (passo 3.12, parte 2): a volta do colega de equipa mais rápido que
//! partilha no duelo, para a pista, carro, jogo e condição da sessão em curso
//! (`duelo_volta_app`). Só o caminho do ficheiro e o tempo; nunca quem é o colega.
//! O ficheiro descarrega-se do Storage com a sessão do piloto (a RLS só deixa ler as voltas
//! dos colegas feitas em equipa).

use serde_json::Value;

use crate::preferencias::Falha;
use crate::{Config, Pedido, Transport};

/// Ficheiro de volta maior do que isto não se descarrega (o mesmo limite do `lapfile`).
pub const MAX_FICHEIRO: u64 = 8 * 1024 * 1024;

/// O ficheiro da volta do colega e o tempo dela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaColega {
    pub ficheiro: String,
    pub tempo_ms: u32,
}

/// `laps/<uuid>/<uuid>/<n>.zst`: o único formato aceite (o mesmo da base de dados), para o
/// caminho nunca sair da pasta das voltas.
fn caminho_ok(f: &str) -> bool {
    let Some(resto) = f.strip_prefix("laps/") else {
        return false;
    };
    let partes: Vec<&str> = resto.split('/').collect();
    let uuid = |s: &str| {
        s.len() == 36
            && s.chars().enumerate().all(|(i, c)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    c == '-'
                } else {
                    c.is_ascii_hexdigit()
                }
            })
    };
    partes.len() == 3
        && uuid(partes[0])
        && uuid(partes[1])
        && partes[2]
            .strip_suffix(".zst")
            .is_some_and(|n| !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()))
}

fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// A volta do colega para esta pista, carro, jogo e condição, ou `None` se não houver (ninguém
/// partilha, o piloto não partilha, ou não há voltas iguais).
pub fn volta_do_colega(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    jogo: &str,
    pista: &str,
    carro: &str,
    condicao: &str,
) -> Result<Option<VoltaColega>, Falha> {
    let corpo = format!(
        "{{\"p_jogo\":{},\"p_pista\":{},\"p_carro\":{},\"p_condicao\":{}}}",
        json_str(jogo),
        json_str(pista),
        json_str(carro),
        json_str(condicao)
    );
    let r = t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/rest/v1/rpc/duelo_volta_app", cfg.url()),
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
    let ficheiro = linha
        .get("ficheiro")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let tempo = linha
        .get("tempo_ms")
        .and_then(Value::as_u64)
        .filter(|&n| n > 0 && n <= 3_600_000);
    // Uma linha estranha não se usa (nunca se inventa uma referência).
    match tempo {
        Some(tempo) if caminho_ok(ficheiro) => Ok(Some(VoltaColega {
            ficheiro: ficheiro.to_string(),
            tempo_ms: tempo as u32,
        })),
        _ => Ok(None),
    }
}

/// Descarrega o ficheiro da volta (comprimido; quem chama lê-o com o `lapfile`).
pub fn descarregar(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    v: &VoltaColega,
) -> Result<Vec<u8>, Falha> {
    if !caminho_ok(&v.ficheiro) {
        return Err(Falha::Recusada(400));
    }
    let r = t.enviar_bytes(
        &Pedido {
            metodo: "GET",
            url: &format!("{}/storage/v1/object/{}", cfg.url(), v.ficheiro),
            bearer: Some(token),
            apikey: cfg.anon_key(),
            tipo: "application/octet-stream",
            cabecalhos: &[],
            corpo: &[],
        },
        MAX_FICHEIRO,
    );
    match r {
        Ok((200..=299, b)) if !b.is_empty() && b.len() as u64 <= MAX_FICHEIRO => Ok(b),
        // Vazio ou maior do que o limite: não se tenta outra vez (seria sempre igual).
        Ok((200..=299, _)) => Err(Falha::Recusada(413)),
        Ok((401, _)) => Err(Falha::Expirada),
        Ok((c @ (400 | 403 | 404), _)) => Err(Falha::Recusada(c)),
        Ok((c, _)) => Err(Falha::Passageira(format!("o servidor respondeu {c}"))),
        Err(e) => Err(Falha::Passageira(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Falso {
        respostas: RefCell<Vec<(u16, Vec<u8>)>>,
        pedidos: RefCell<Vec<(String, String, Vec<u8>)>>,
    }
    impl Falso {
        fn novo(r: Vec<(u16, &[u8])>) -> Self {
            Self {
                respostas: RefCell::new(
                    r.into_iter().rev().map(|(c, b)| (c, b.to_vec())).collect(),
                ),
                pedidos: RefCell::new(Vec::new()),
            }
        }
    }
    impl Transport for Falso {
        fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
            self.enviar_bytes(p, u64::MAX)
                .map(|(c, b)| (c, String::from_utf8_lossy(&b).into_owned()))
        }
        fn enviar_bytes(&self, p: &Pedido<'_>, _max: u64) -> Result<(u16, Vec<u8>), String> {
            self.pedidos
                .borrow_mut()
                .push((p.metodo.into(), p.url.into(), p.corpo.to_vec()));
            self.respostas
                .borrow_mut()
                .pop()
                .ok_or_else(|| "sem resposta".into())
        }
    }

    const F: &str =
        "laps/00000000-0000-0000-0000-0000000004a2/00000000-0000-0000-0000-0000000042c4/1.zst";

    fn cfg() -> Config {
        Config::new("https://abc.supabase.co", "chave").unwrap()
    }

    #[test]
    fn pede_a_volta_e_descarrega_o_ficheiro() {
        let linha = format!("[{{\"ficheiro\":\"{F}\",\"tempo_ms\":91000}}]");
        let t = Falso::novo(vec![(200, linha.as_bytes()), (200, b"zst")]);
        let v = volta_do_colega(&cfg(), &t, "tok", "f1-25", "pista:5", "f1", "seco")
            .unwrap()
            .unwrap();
        assert_eq!(v.tempo_ms, 91000);
        assert_eq!(descarregar(&cfg(), &t, "tok", &v).unwrap(), b"zst");
        let p = t.pedidos.borrow();
        assert_eq!(p[0].0, "POST");
        assert!(p[0].1.ends_with("/rest/v1/rpc/duelo_volta_app"));
        assert!(String::from_utf8_lossy(&p[0].2).contains("\"p_pista\":\"pista:5\""));
        assert_eq!(p[1].0, "GET");
        assert_eq!(
            p[1].1,
            format!("https://abc.supabase.co/storage/v1/object/{F}")
        );
    }

    #[test]
    fn sem_colega_ou_linha_estranha_nao_ha_volta() {
        let t = Falso::novo(vec![(200, b"[]")]);
        assert_eq!(
            volta_do_colega(&cfg(), &t, "tok", "f1-25", "pista:5", "f1", "seco").unwrap(),
            None
        );
        // Caminho fora da pasta das voltas: não se usa.
        let t = Falso::novo(vec![(
            200,
            b"[{\"ficheiro\":\"laps/../../x\",\"tempo_ms\":9}]",
        )]);
        assert_eq!(
            volta_do_colega(&cfg(), &t, "tok", "f1-25", "pista:5", "f1", "seco").unwrap(),
            None
        );
        let t = Falso::novo(vec![(401, b"")]);
        assert_eq!(
            volta_do_colega(&cfg(), &t, "tok", "f1-25", "pista:5", "f1", "seco"),
            Err(Falha::Expirada)
        );
    }

    #[test]
    fn caminhos() {
        assert!(caminho_ok(F));
        assert!(!caminho_ok("laps/x/y/1.zst"));
        assert!(!caminho_ok(&F.replace("1.zst", "1234.zst")));
        assert!(!caminho_ok(&F.replace("laps/", "clips/")));
        assert!(!caminho_ok(&format!("{F}/x")));
    }
}
