//! Desafios do piloto (passo 3.8): a função `meus_desafios` da conta (últimos 90 dias):
//! por pista, carro e condição, a margem para a volta ideal e a curva onde mais se perde.
//! Só o próprio lê (RLS). A app usa-os no briefing antes de sair para a pista.

use serde_json::Value;

use crate::preferencias::Falha;
use crate::{Config, Pedido, Transport};

/// Uma linha de `meus_desafios` (o que a app precisa).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desafio {
    pub pista: String,
    pub carro: String,
    pub condicao: String,
    pub voltas: u32,
    /// Quanto falta da melhor volta para a volta ideal (ms).
    pub margem_ms: Option<u32>,
    pub curva: Option<u8>,
    pub curva_perda_ms: Option<u32>,
}

/// No máximo tantas linhas (a função devolve 50).
const MAX_LINHAS: usize = 50;

fn texto(v: &Value, k: &str) -> Option<String> {
    v.get(k)?
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 60)
        .map(str::to_string)
}
fn inteiro(v: &Value, k: &str, max: u64) -> Option<u64> {
    v.get(k)?.as_u64().filter(|&n| n <= max)
}

/// Os desafios da conta. Linhas que não se sabem ler ficam de fora (nunca se inventa).
pub fn buscar(cfg: &Config, t: &dyn Transport, token: &str) -> Result<Vec<Desafio>, Falha> {
    let r = t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/rest/v1/rpc/meus_desafios", cfg.url()),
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
    let Some(linhas) = v.as_array() else {
        return Err(Falha::Passageira("resposta estranha".into()));
    };
    Ok(linhas
        .iter()
        .take(MAX_LINHAS)
        .filter_map(|l| {
            Some(Desafio {
                pista: texto(l, "pista")?,
                carro: texto(l, "carro")?,
                condicao: texto(l, "condicao")?,
                voltas: u32::try_from(inteiro(l, "voltas", 1_000_000)?).ok()?,
                margem_ms: inteiro(l, "margem_ms", 3_600_000).and_then(|n| u32::try_from(n).ok()),
                curva: inteiro(l, "curva", 60).and_then(|n| u8::try_from(n).ok()),
                curva_perda_ms: inteiro(l, "curva_perda_ms", 60_000)
                    .and_then(|n| u32::try_from(n).ok()),
            })
        })
        .collect())
}

/// O desafio desta pista com este carro na condição de agora (as margens do seco não valem
/// para a chuva, nem as da F2 para o F1).
pub fn desta_pista<'a>(
    lista: &'a [Desafio],
    pista: &str,
    carro: &str,
    condicao: &str,
) -> Option<&'a Desafio> {
    lista
        .iter()
        .filter(|d| d.pista == pista && d.carro == carro && d.condicao == condicao)
        .max_by_key(|d| d.voltas)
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
    fn le_as_linhas_e_ignora_as_estranhas() {
        let corpo = r#"[
          {"pista":"pista:5","carro":"f1","condicao":"seco","voltas":40,"melhor_ms":90000,"ideal_ms":89300,"margem_ms":700,"curva":5,"curva_perda_ms":180,"curva_sessao":"x"},
          {"pista":"pista:5","carro":"f1","condicao":"chuva-fraca","voltas":8,"margem_ms":null,"curva":null,"curva_perda_ms":null},
          {"pista":"pista:5","carro":"f2","condicao":"seco","voltas":90,"margem_ms":300},
          {"pista":"","carro":"f1","condicao":"seco","voltas":1},
          {"pista":"pista:9","carro":"f1","condicao":"seco","voltas":-3},
          "lixo"
        ]"#;
        let t = falso(Ok((200, corpo.into())));
        let l = buscar(&cfg(), &t, "tok").unwrap();
        assert!(t.url.borrow().ends_with("/rest/v1/rpc/meus_desafios"));
        assert_eq!(l.len(), 3);
        assert_eq!(l[0].margem_ms, Some(700));
        assert_eq!(l[0].curva, Some(5));
        assert_eq!(l[1].margem_ms, None);
        assert_eq!(desta_pista(&l, "pista:5", "f1", "seco").unwrap().voltas, 40);
        assert_eq!(
            desta_pista(&l, "pista:5", "f2", "seco").unwrap().voltas,
            90,
            "cada carro com o seu"
        );
        assert!(desta_pista(&l, "pista:5", "f1-2025", "seco").is_none());
        assert!(
            desta_pista(&l, "pista:5", "f1", "chuva-forte").is_none(),
            "outra condição: nada (as margens do seco não valem para a chuva)"
        );
        assert!(desta_pista(&l, "pista:1", "f1", "seco").is_none());
    }

    #[test]
    fn classifica_as_respostas() {
        assert_eq!(
            buscar(&cfg(), &falso(Ok((401, String::new()))), "t"),
            Err(Falha::Expirada)
        );
        assert_eq!(
            buscar(&cfg(), &falso(Ok((403, String::new()))), "t"),
            Err(Falha::Recusada(403))
        );
        assert!(matches!(
            buscar(&cfg(), &falso(Ok((500, String::new()))), "t"),
            Err(Falha::Passageira(_))
        ));
        assert!(matches!(
            buscar(&cfg(), &falso(Ok((200, "{}".into()))), "t"),
            Err(Falha::Passageira(_))
        ));
        assert!(matches!(
            buscar(&cfg(), &falso(Err("rede".into())), "t"),
            Err(Falha::Passageira(_))
        ));
    }
}
