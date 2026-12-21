//! Desafio semanal (passo 4.9) para o briefing por voz: o desafio desta semana (pista, carro,
//! jogo, condição), se o piloto entrou e o lugar dele na classificação. Só lê pelo que já
//! existe na conta: `desafio_semanal_atual`, a tabela `desafios_semanais` (RLS: só os que já
//! começaram), `desafio_participantes` (RLS: só o próprio) e `classificacao_desafio_semanal`
//! (nunca se guarda o nome de outros pilotos: só o tempo do primeiro).

use serde_json::{Value, json};

use crate::preferencias::Falha;
use crate::{Config, Pedido, Transport};

/// O desafio desta semana e a situação do piloto nele.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Semanal {
    pub jogo: String,
    pub pista: String,
    pub carro: String,
    pub condicao: String,
    pub entrou: bool,
    /// (lugar, quantos têm volta, melhor tempo em ms) do piloto.
    pub meu: Option<(u32, u32, u32)>,
    /// Tempo do primeiro (ms).
    pub primeiro_ms: Option<u32>,
}

fn classificar(r: Result<(u16, String), String>) -> Result<String, Falha> {
    match r {
        Ok((200..=299, c)) => Ok(c),
        Ok((401, _)) => Err(Falha::Expirada),
        Ok((c @ (400 | 403 | 404), _)) => Err(Falha::Recusada(c)),
        Ok((c, _)) => Err(Falha::Passageira(format!("o servidor respondeu {c}"))),
        Err(e) => Err(Falha::Passageira(e)),
    }
}

fn pedido(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    metodo: &str,
    caminho: &str,
    corpo: &str,
) -> Result<Value, Falha> {
    let c = classificar(t.enviar(&Pedido {
        metodo,
        url: &format!("{}/rest/v1/{caminho}", cfg.url()),
        bearer: Some(token),
        apikey: cfg.anon_key(),
        tipo: "application/json",
        cabecalhos: &[],
        corpo: corpo.as_bytes(),
    }))?;
    serde_json::from_str(&c).map_err(|_| Falha::Passageira("resposta estranha".into()))
}

fn texto(v: &Value, k: &str) -> Option<String> {
    v.get(k)?
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 60)
        .map(str::to_string)
}

fn numero(v: &Value, k: &str, max: u64) -> Option<u32> {
    v.get(k)?
        .as_u64()
        .filter(|&n| n <= max)
        .and_then(|n| u32::try_from(n).ok())
}

/// O desafio desta semana, ou `None` se não há nenhum a correr.
pub fn buscar(cfg: &Config, t: &dyn Transport, token: &str) -> Result<Option<Semanal>, Falha> {
    // O id (número) ou null.
    let id = match pedido(cfg, t, token, "POST", "rpc/desafio_semanal_atual", "{}")? {
        Value::Null => return Ok(None),
        v => v
            .as_u64()
            .filter(|&n| n > 0)
            .ok_or_else(|| Falha::Passageira("resposta estranha".into()))?,
    };
    let linhas = pedido(
        cfg,
        t,
        token,
        "GET",
        &format!("desafios_semanais?select=jogo,pista,carro,condicao&id=eq.{id}"),
        "",
    )?;
    let Some(d) = linhas.as_array().and_then(|a| a.first()) else {
        return Ok(None);
    };
    let (Some(jogo), Some(pista), Some(carro), Some(condicao)) = (
        texto(d, "jogo"),
        texto(d, "pista"),
        texto(d, "carro"),
        texto(d, "condicao"),
    ) else {
        return Err(Falha::Passageira("resposta estranha".into()));
    };
    let entrou = pedido(
        cfg,
        t,
        token,
        "GET",
        &format!("desafio_participantes?select=desafio_id&desafio_id=eq.{id}"),
        "",
    )?
    .as_array()
    .is_some_and(|a| !a.is_empty());
    let class = pedido(
        cfg,
        t,
        token,
        "POST",
        // Só o primeiro e o próprio, e só as colunas precisas: nunca os nomes dos outros.
        "rpc/classificacao_desafio_semanal?select=posicao,melhor_ms,eu,total&or=(posicao.eq.1,eu.is.true)",
        &json!({ "p_desafio": id }).to_string(),
    )?;
    let linhas = class.as_array().map(Vec::as_slice).unwrap_or_default();
    let primeiro_ms = linhas
        .iter()
        .find(|l| numero(l, "posicao", 1_000_000) == Some(1))
        .and_then(|l| numero(l, "melhor_ms", 3_600_000));
    let meu = linhas
        .iter()
        .find(|l| l.get("eu").and_then(Value::as_bool) == Some(true))
        .and_then(|l| {
            Some((
                numero(l, "posicao", 1_000_000).filter(|&p| p > 0)?,
                numero(l, "total", 1_000_000)?,
                numero(l, "melhor_ms", 3_600_000)?,
            ))
        });
    Ok(Some(Semanal {
        jogo,
        pista,
        carro,
        condicao,
        entrou,
        meu,
        primeiro_ms,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Falso {
        respostas: Vec<(&'static str, u16, &'static str)>,
        pedidos: RefCell<Vec<(String, String)>>,
    }
    impl Transport for Falso {
        fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
            self.pedidos
                .borrow_mut()
                .push((p.metodo.to_string(), p.url.to_string()));
            self.respostas
                .iter()
                .find(|(u, _, _)| p.url.contains(u))
                .map(|(_, c, b)| (*c, b.to_string()))
                .ok_or_else(|| "sem ligação".into())
        }
    }
    fn cfg() -> Config {
        Config::new("https://abc.supabase.co", "anon").unwrap()
    }

    #[test]
    fn reads_the_challenge_and_my_place() {
        let t = Falso {
            respostas: vec![
                ("rpc/desafio_semanal_atual", 200, "7"),
                (
                    "desafios_semanais",
                    200,
                    r#"[{"jogo":"f1-25","pista":"pista:3","carro":"f1","condicao":"seco"}]"#,
                ),
                ("desafio_participantes", 200, r#"[{"desafio_id":7}]"#),
                (
                    "classificacao_desafio_semanal",
                    200,
                    r#"[{"posicao":1,"nome_publico":"Ana","melhor_ms":82100,"eu":false,"total":12},
                        {"posicao":3,"nome_publico":"Eu","melhor_ms":83456,"eu":true,"total":12}]"#,
                ),
            ],
            pedidos: RefCell::default(),
        };
        let s = buscar(&cfg(), &t, "tok").unwrap().unwrap();
        assert_eq!(
            s,
            Semanal {
                jogo: "f1-25".into(),
                pista: "pista:3".into(),
                carro: "f1".into(),
                condicao: "seco".into(),
                entrou: true,
                meu: Some((3, 12, 83_456)),
                primeiro_ms: Some(82_100),
            }
        );
        let p = t.pedidos.borrow();
        assert!(
            p[1].1
                .ends_with("desafios_semanais?select=jogo,pista,carro,condicao&id=eq.7")
        );
        assert_eq!(p[1].0, "GET");
        assert!(
            p[2].1
                .ends_with("desafio_participantes?select=desafio_id&desafio_id=eq.7")
        );
        assert!(p[3].1.ends_with(
            "rpc/classificacao_desafio_semanal?select=posicao,melhor_ms,eu,total&or=(posicao.eq.1,eu.is.true)"
        ));
    }

    #[test]
    fn no_challenge_not_entered_and_errors() {
        let t = Falso {
            respostas: vec![("rpc/desafio_semanal_atual", 200, "null")],
            pedidos: RefCell::default(),
        };
        assert_eq!(buscar(&cfg(), &t, "tok"), Ok(None));
        let t = Falso {
            respostas: vec![
                ("rpc/desafio_semanal_atual", 200, "7"),
                (
                    "desafios_semanais",
                    200,
                    r#"[{"jogo":"f1-25","pista":"pista:3","carro":"f1","condicao":"seco"}]"#,
                ),
                ("desafio_participantes", 200, "[]"),
                ("classificacao_desafio_semanal", 200, "[]"),
            ],
            pedidos: RefCell::default(),
        };
        let s = buscar(&cfg(), &t, "tok").unwrap().unwrap();
        assert!(!s.entrou && s.meu.is_none() && s.primeiro_ms.is_none());
        let t = Falso {
            respostas: vec![("rpc/desafio_semanal_atual", 401, "")],
            pedidos: RefCell::default(),
        };
        assert_eq!(buscar(&cfg(), &t, "tok"), Err(Falha::Expirada));
        let t = Falso {
            respostas: vec![("rpc/desafio_semanal_atual", 200, "\"7; drop\"")],
            pedidos: RefCell::default(),
        };
        assert!(matches!(
            buscar(&cfg(), &t, "tok"),
            Err(Falha::Passageira(_))
        ));
    }
}
