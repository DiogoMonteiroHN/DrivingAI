//! Duelo em pista com um colega de equipa (passo 3.12, parte 2): a app vai buscar a melhor
//! volta de um colega que partilha as voltas no duelo, para a mesma pista, carro, jogo e
//! condição, e o engenheiro compara-a com cada volta do piloto.
//!
//! Só lê pelo que já existe na conta (sem migrações): as equipas do piloto (`team_members`,
//! RLS), os duelos possíveis (`duelo_opcoes`, que só devolve colegas que aceitaram e só a
//! quem também aceitou) e o ficheiro da volta do colega (Storage, RLS dos colegas). Do
//! colega só se guarda a volta; nunca o nome nem o id.

use serde_json::Value;

use crate::preferencias::Falha;
use crate::{Config, Pedido, Transport};

/// Ficheiro de volta maior do que isto não se lê (o site usa o mesmo limite).
pub const MAX_FICHEIRO: u64 = 8 * 1024 * 1024;
/// Equipas lidas no máximo (um piloto está em poucas).
const MAX_EQUIPAS: usize = 10;
/// Linhas lidas de `duelo_opcoes` (a função devolve no máximo 500).
const MAX_OPCOES: usize = 500;

/// Um duelo possível (o que a app precisa de uma linha de `duelo_opcoes`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opcao {
    pub jogo: String,
    pub pista: String,
    pub carro: String,
    pub condicao: String,
    /// Id da volta do colega (uuid).
    pub volta_colega: String,
    pub colega_ms: u32,
}

/// `true` se é um uuid (36 caracteres, hexadecimal e hífenes nos sítios certos).
pub fn uuid_ok(s: &str) -> bool {
    s.len() == 36
        && s.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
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

fn lista(corpo: &str) -> Result<Vec<Value>, Falha> {
    match serde_json::from_str::<Value>(corpo) {
        Ok(Value::Array(v)) => Ok(v),
        _ => Err(Falha::Passageira("resposta estranha".into())),
    }
}

fn get(cfg: &Config, t: &dyn Transport, token: &str, url: &str) -> Result<String, Falha> {
    classificar(t.enviar(&Pedido {
        metodo: "GET",
        url,
        bearer: Some(token),
        apikey: cfg.anon_key(),
        tipo: "application/json",
        cabecalhos: &[],
        corpo: b"",
    }))
}

/// As equipas de que o piloto é membro agora (a RLS só mostra as linhas das suas equipas).
pub fn equipas(cfg: &Config, t: &dyn Transport, token: &str) -> Result<Vec<String>, Falha> {
    let url = format!(
        "{}/rest/v1/team_members?select=team_id&left_at=is.null&limit=200",
        cfg.url()
    );
    let mut out: Vec<String> = Vec::new();
    for l in lista(&get(cfg, t, token, &url)?)? {
        if let Some(id) = l.get("team_id").and_then(Value::as_str)
            && uuid_ok(id)
            && !out.iter().any(|o| o == id)
        {
            out.push(id.to_string());
            if out.len() >= MAX_EQUIPAS {
                break;
            }
        }
    }
    Ok(out)
}

fn texto(v: &Value, k: &str) -> Option<String> {
    v.get(k)?
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 60)
        .map(str::to_string)
}

/// Os duelos possíveis numa equipa. Linhas que não se sabem ler ficam de fora.
pub fn opcoes(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    equipa: &str,
) -> Result<Vec<Opcao>, Falha> {
    if !uuid_ok(equipa) {
        return Err(Falha::Recusada(400));
    }
    let corpo = serde_json::json!({ "team": equipa }).to_string();
    let r = classificar(t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/rest/v1/rpc/duelo_opcoes", cfg.url()),
        bearer: Some(token),
        apikey: cfg.anon_key(),
        tipo: "application/json",
        cabecalhos: &[],
        corpo: corpo.as_bytes(),
    }))?;
    Ok(lista(&r)?
        .iter()
        .take(MAX_OPCOES)
        .filter_map(|l| {
            let volta = texto(l, "volta_colega").filter(|v| uuid_ok(v))?;
            Some(Opcao {
                jogo: texto(l, "jogo")?,
                pista: texto(l, "pista")?,
                carro: texto(l, "carro")?,
                condicao: texto(l, "condicao")?,
                volta_colega: volta,
                colega_ms: u32::try_from(
                    l.get("colega_ms")?
                        .as_u64()
                        .filter(|&n| n > 0 && n < 3_600_000)?,
                )
                .ok()?,
            })
        })
        .collect())
}

/// O colega mais rápido para esta pista, carro, jogo e condição (empate: o primeiro).
pub fn escolher<'a>(
    lista: &'a [Opcao],
    jogo: &str,
    pista: &str,
    carro: &str,
    condicao: &str,
) -> Option<&'a Opcao> {
    lista
        .iter()
        .filter(|o| {
            o.jogo == jogo && o.pista == pista && o.carro == carro && o.condicao == condicao
        })
        .min_by_key(|o| o.colega_ms)
}

/// Caminho do ficheiro no Storage (`laps/<piloto>/<sessão>/<n>.zst`) já sem o `laps/`, se
/// for seguro pô-lo num endereço.
fn caminho_ok(c: &str) -> Option<&str> {
    let c = c.strip_prefix("laps/")?;
    (!c.is_empty()
        && c.len() <= 200
        && !c.contains("..")
        && !c.starts_with('/')
        && c.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b)))
    .then_some(c)
}

/// O ficheiro (comprimido) da volta do colega. A RLS só deixa ler as voltas dos colegas
/// feitas em equipa; `id` tem de vir de [`opcoes`].
pub fn ficheiro_volta(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    id: &str,
) -> Result<Vec<u8>, Falha> {
    if !uuid_ok(id) {
        return Err(Falha::Recusada(400));
    }
    let url = format!(
        "{}/rest/v1/laps?select=ficheiro_storage&id=eq.{id}",
        cfg.url()
    );
    let linhas = lista(&get(cfg, t, token, &url)?)?;
    let Some(caminho) = linhas
        .first()
        .and_then(|l| l.get("ficheiro_storage"))
        .and_then(Value::as_str)
        .and_then(caminho_ok)
    else {
        return Err(Falha::Recusada(404));
    };
    let r = t.enviar_bytes(
        &Pedido {
            metodo: "GET",
            url: &format!("{}/storage/v1/object/laps/{caminho}", cfg.url()),
            bearer: Some(token),
            apikey: cfg.anon_key(),
            tipo: "application/json",
            cabecalhos: &[],
            corpo: b"",
        },
        MAX_FICHEIRO,
    );
    match r {
        Ok((200..=299, b)) if !b.is_empty() && b.len() as u64 <= MAX_FICHEIRO => Ok(b),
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

    const EQ: &str = "11111111-2222-3333-4444-555555555555";
    const VOLTA: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";

    /// Responde por partes do endereço e guarda os pedidos.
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
    fn teams_options_and_the_fastest_mate() {
        let t = Falso {
            respostas: vec![
                (
                    "team_members",
                    200,
                    r#"[{"team_id":"11111111-2222-3333-4444-555555555555"},{"team_id":"11111111-2222-3333-4444-555555555555"},{"team_id":"x"}]"#,
                ),
                (
                    "duelo_opcoes",
                    200,
                    r#"[
                      {"jogo":"f1-25","pista":"pista:3","carro":"f1","condicao":"seco","colega":"Rui","minha_volta":"aaaaaaaa-bbbb-cccc-dddd-000000000000","meu_ms":91000,"volta_colega":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee","colega_ms":90500},
                      {"jogo":"f1-25","pista":"pista:3","carro":"f1","condicao":"seco","colega":"Ana","minha_volta":"aaaaaaaa-bbbb-cccc-dddd-000000000000","meu_ms":91000,"volta_colega":"aaaaaaaa-bbbb-cccc-dddd-ffffffffffff","colega_ms":90100},
                      {"jogo":"f1-25","pista":"pista:3","carro":"f1","condicao":"chuva-fraca","colega":"Ana","volta_colega":"aaaaaaaa-bbbb-cccc-dddd-111111111111","colega_ms":99000},
                      {"jogo":"f1-25","pista":"pista:3","carro":"f1","condicao":"seco","volta_colega":"../x","colega_ms":80000}
                    ]"#,
                ),
            ],
            pedidos: RefCell::default(),
        };
        let eq = equipas(&cfg(), &t, "tok").unwrap();
        assert_eq!(eq, [EQ]);
        let o = opcoes(&cfg(), &t, "tok", EQ).unwrap();
        assert_eq!(o.len(), 3, "a linha com o id estragado fica de fora");
        let e = escolher(&o, "f1-25", "pista:3", "f1", "seco").unwrap();
        assert_eq!(e.volta_colega, "aaaaaaaa-bbbb-cccc-dddd-ffffffffffff");
        assert_eq!(e.colega_ms, 90_100);
        assert!(escolher(&o, "f1-25", "pista:3", "f1", "chuva-forte").is_none());
        let p = t.pedidos.borrow();
        assert_eq!(p[0].0, "GET");
        assert!(
            p[0].1
                .ends_with("/rest/v1/team_members?select=team_id&left_at=is.null&limit=200")
        );
        assert_eq!(p[1].0, "POST");
        assert!(opcoes(&cfg(), &t, "tok", "não é um id").is_err());
    }

    #[test]
    fn the_lap_file_only_from_a_safe_path() {
        let t = Falso {
            respostas: vec![
                (
                    "rest/v1/laps",
                    200,
                    r#"[{"ficheiro_storage":"laps/u1/s1/3.zst"}]"#,
                ),
                ("storage/v1/object/laps/u1/s1/3.zst", 200, "ZSTD"),
            ],
            pedidos: RefCell::default(),
        };
        assert_eq!(ficheiro_volta(&cfg(), &t, "tok", VOLTA).unwrap(), b"ZSTD");
        assert!(
            t.pedidos.borrow()[1]
                .1
                .ends_with("/storage/v1/object/laps/u1/s1/3.zst")
        );
        for mau in [
            r#"[{"ficheiro_storage":"laps/../outro/1.zst"}]"#,
            r#"[{"ficheiro_storage":"outro/u1/1.zst"}]"#,
            r#"[{"ficheiro_storage":"laps/u1/s1/1.zst?x=1"}]"#,
            r#"[{"ficheiro_storage":null}]"#,
            r#"[]"#,
        ] {
            let t = Falso {
                respostas: vec![("rest/v1/laps", 200, mau)],
                pedidos: RefCell::default(),
            };
            assert_eq!(
                ficheiro_volta(&cfg(), &t, "tok", VOLTA),
                Err(Falha::Recusada(404)),
                "{mau}"
            );
            assert_eq!(t.pedidos.borrow().len(), 1, "não vai ao Storage");
        }
        assert!(ficheiro_volta(&cfg(), &t, "tok", "1; drop").is_err());
        let t = Falso {
            respostas: vec![("rest/v1/laps", 401, "")],
            pedidos: RefCell::default(),
        };
        assert_eq!(
            ficheiro_volta(&cfg(), &t, "tok", VOLTA),
            Err(Falha::Expirada)
        );
    }
}
