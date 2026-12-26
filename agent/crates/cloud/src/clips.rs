//! Envio dos clips para a cloud do piloto (passo 1.14, parte 3), depois da sessão.
//!
//! O piloto não pode escrever no bucket: tudo passa pela função `clips` do servidor.
//! 1. `reservar`: o servidor verifica a quota do plano e devolve o id, o caminho
//!    (`<piloto>/<clip>.mp4`) e um link de envio curto. Sem espaço: [`FalhaClip::Cheio`]
//!    (nunca se apaga nada).
//! 2. O ficheiro vai pelo link (só para esse caminho).
//! 3. `confirmar`: o servidor verifica o ficheiro (≤ 10 MB, video/mp4) e marca-o como
//!    enviado (se não cumprir, apaga-o).
//!
//! A reserva fica guardada no PC: uma nova tentativa confirma ou pede outro link para a
//! mesma reserva, sem duplicar.

use serde_json::{Value, json};

use crate::preferencias::Falha;
use crate::{Config, Pedido, Transport};

/// Tamanho máximo de um clip (o mesmo do bucket e da base de dados).
pub const MAX_CLIP: usize = 10 * 1024 * 1024;

/// Os momentos que o servidor aceita (os mesmos da função `clips` e da base de dados).
pub const MOMENTOS: [&str; 5] = [
    "chegada",
    "ultrapassagem",
    "desafio-semanal",
    "volta-recorde",
    "melhor-curva",
];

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
    /// A reserva guardada já não serve (prazo, ou já não existe): fazer outra.
    Reserva,
    /// A reserva existe mas o ficheiro ainda não chegou ao Storage.
    SemFicheiro,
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
    /// Um dos [`MOMENTOS`].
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

/// Pede à função `clips` do servidor (a única que escreve no bucket).
fn funcao(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    corpo: &Value,
) -> Result<(u16, Value), FalhaClip> {
    match t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/functions/v1/clips", cfg.url()),
        bearer: Some(token),
        apikey: cfg.anon_key(),
        tipo: "application/json",
        cabecalhos: &[],
        corpo: corpo.to_string().as_bytes(),
    }) {
        Ok((401, _)) => Err(FalhaClip::Expirada),
        Ok((s, c)) => Ok((s, serde_json::from_str(&c).unwrap_or(Value::Null))),
        Err(e) => Err(FalhaClip::Passageira(e)),
    }
}

fn texto<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

/// Erros comuns da função: limite, servidor em baixo, recusas.
fn outro(acao: &str, s: u16, v: &Value) -> FalhaClip {
    match s {
        429 | 500..=599 => FalhaClip::Passageira(format!("{acao}: {s} {}", texto(v, "erro"))),
        _ => FalhaClip::Recusada(format!("{acao}: {s} {}", texto(v, "erro"))),
    }
}

/// O caminho do link de envio (`/storage/v1/object/upload/sign/clips/<caminho>?token=…`)
/// tirado da resposta; só se aceita um link para o próprio caminho reservado, e vai sempre
/// para o endereço da cloud configurado na app (nunca para outro sítio).
fn caminho_do_link(url: &str, caminho: &str) -> Option<String> {
    let prefixo = format!("/storage/v1/object/upload/sign/clips/{caminho}?token=");
    let i = url.find("/storage/v1/")?;
    let resto = &url[i..];
    let token = resto.strip_prefix(&prefixo)?;
    let ok = !token.is_empty()
        && token.len() <= 4096
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'%' | b'='));
    ok.then(|| resto.to_string())
}

fn validar(c: &ClipParaEnviar<'_>) -> Result<(), FalhaClip> {
    if c.mp4.is_empty() || c.mp4.len() > MAX_CLIP || c.duracao_ms == 0 || c.duracao_ms > 30_000 {
        return Err(FalhaClip::Recusada("clip inválido".into()));
    }
    if !MOMENTOS.contains(&c.momento) || c.gravado_em.len() > 40 {
        return Err(FalhaClip::Recusada("clip inválido".into()));
    }
    Ok(())
}

/// Uma reserva feita no servidor: o id do clip e o caminho no bucket. A app guarda-a junto
/// do ficheiro, para uma nova tentativa usar a mesma (sem gastar outra reserva).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reserva {
    pub id: String,
    pub caminho: String,
}

impl Reserva {
    /// Texto para guardar no PC (`<id>\n<caminho>`).
    pub fn texto(&self) -> String {
        format!("{}\n{}\n", self.id, self.caminho)
    }

    /// Lê o texto guardado; `None` se não for uma reserva deste piloto.
    pub fn ler(texto: &str, piloto: &str) -> Option<Self> {
        let mut l = texto.lines();
        let (id, caminho) = (l.next()?.trim(), l.next()?.trim());
        caminho_ok(caminho, piloto, id).then(|| Self {
            id: id.into(),
            caminho: caminho.into(),
        })
    }
}

/// Passo 1: reserva o lugar (o servidor verifica a quota) e recebe o link de envio.
pub fn reservar(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    piloto: &str,
    c: &ClipParaEnviar<'_>,
) -> Result<(Reserva, String), FalhaClip> {
    validar(c)?;
    let corpo = json!({
        "acao": "reservar",
        "momento": c.momento,
        "tamanho": c.mp4.len(),
        "duracao_ms": c.duracao_ms,
        "gravado_em": c.gravado_em,
    });
    match funcao(cfg, t, token, &corpo)? {
        (200, v) => {
            let (id, caminho) = (texto(&v, "id"), texto(&v, "caminho"));
            let link = caminho_do_link(texto(&v, "url"), caminho);
            match (caminho_ok(caminho, piloto, id), link) {
                (true, Some(link)) => Ok((
                    Reserva {
                        id: id.into(),
                        caminho: caminho.into(),
                    },
                    link,
                )),
                _ => Err(FalhaClip::Passageira(
                    "resposta inesperada da reserva".into(),
                )),
            }
        }
        (409, _) => Err(FalhaClip::Cheio),
        (s, v) => Err(outro("reservar", s, &v)),
    }
}

/// Um link de envio novo para uma reserva guardada (só na primeira hora da reserva).
pub fn link(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    r: &Reserva,
) -> Result<String, FalhaClip> {
    match funcao(cfg, t, token, &json!({ "acao": "link", "id": r.id }))? {
        (200, v) => caminho_do_link(texto(&v, "url"), &r.caminho)
            .ok_or_else(|| FalhaClip::Passageira("resposta inesperada do link".into())),
        (410 | 404, _) => Err(FalhaClip::Reserva),
        (s, v) => Err(outro("link", s, &v)),
    }
}

/// Passo 2: o ficheiro pelo link de envio. "Já existe" (409) conta como feito; 400/403 o
/// link já não serve ([`FalhaClip::Reserva`]).
pub fn enviar_ficheiro(
    cfg: &Config,
    t: &dyn Transport,
    link: &str,
    mp4: &[u8],
) -> Result<(), FalhaClip> {
    if mp4.is_empty()
        || mp4.len() > MAX_CLIP
        || !link.starts_with("/storage/v1/object/upload/sign/clips/")
    {
        return Err(FalhaClip::Recusada("clip inválido".into()));
    }
    match t.enviar(&Pedido {
        metodo: "PUT",
        url: &format!("{}{link}", cfg.url()),
        bearer: None,
        apikey: cfg.anon_key(),
        tipo: "video/mp4",
        cabecalhos: &[("x-upsert", "false")],
        corpo: mp4,
    }) {
        Ok((200..=299 | 409, _)) => Ok(()),
        Ok((400 | 401 | 403, _)) => Err(FalhaClip::Reserva),
        Ok((c @ (413 | 415), _)) => Err(FalhaClip::Recusada(format!(
            "o Storage recusou o clip ({c})"
        ))),
        Ok((c, _)) => Err(FalhaClip::Passageira(format!("Storage: {c}"))),
        Err(e) => Err(FalhaClip::Passageira(e)),
    }
}

/// Passo 3: confirma (o servidor verifica o ficheiro). Repetir não faz mal.
pub fn confirmar(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    r: &Reserva,
) -> Result<(), FalhaClip> {
    match funcao(cfg, t, token, &json!({ "acao": "confirmar", "id": r.id }))? {
        (200, _) => Ok(()),
        (409, _) => Err(FalhaClip::SemFicheiro),
        (404, _) => Err(FalhaClip::Reserva),
        (422, _) => Err(FalhaClip::Recusada("o servidor recusou o ficheiro".into())),
        (s, v) => Err(outro("confirmar", s, &v)),
    }
}

/// Envia um clip de uma ponta à outra. Com a reserva guardada (se houver) confirma, ou
/// envia o que falta pelo mesmo caminho; sem ela, reserva primeiro. `guardar` escreve (ou
/// apaga, com `None`) a reserva no PC e diz se conseguiu: sem a reserva guardada não se
/// envia (uma confirmação perdida daria um clip em duplicado).
pub fn enviar(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    piloto: &str,
    c: &ClipParaEnviar<'_>,
    guardada: Option<Reserva>,
    guardar: &mut dyn FnMut(Option<&Reserva>) -> bool,
) -> Result<(), FalhaClip> {
    validar(c)?;
    if let Some(r) = guardada {
        match confirmar(cfg, t, token, &r) {
            Ok(()) => return Ok(()),
            Err(FalhaClip::SemFicheiro) => match link(cfg, t, token, &r) {
                Ok(l) => {
                    return match enviar_ficheiro(cfg, t, &l, c.mp4) {
                        Ok(()) => confirmar(cfg, t, token, &r),
                        Err(FalhaClip::Reserva) => {
                            Err(FalhaClip::Passageira("link recusado".into()))
                        }
                        Err(e) => Err(e),
                    };
                }
                // A reserva passou do prazo: esquece-a; a próxima tentativa reserva outra.
                Err(FalhaClip::Reserva) => {
                    guardar(None);
                    return Err(FalhaClip::Passageira("reserva fora do prazo".into()));
                }
                Err(e) => return Err(e),
            },
            Err(FalhaClip::Reserva) => {
                guardar(None);
            }
            Err(e) => return Err(e),
        }
    }
    let (r, l) = reservar(cfg, t, token, piloto, c)?;
    if !guardar(Some(&r)) {
        return Err(FalhaClip::Passageira(
            "não consegui guardar a reserva no PC".into(),
        ));
    }
    match enviar_ficheiro(cfg, t, &l, c.mp4) {
        Ok(()) => confirmar(cfg, t, token, &r),
        Err(FalhaClip::Reserva) => Err(FalhaClip::Passageira("link recusado".into())),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    const P: &str = "0b7c6a1e-1d2f-4c3b-9a8e-112233445566";
    const ID: &str = "a1b2c3d4-0000-4000-8000-abcdefabcdef";

    struct Roteiro {
        respostas: RefCell<Vec<Result<(u16, String), String>>>,
        pedidos: RefCell<Vec<(String, String, String)>>,
    }

    impl Roteiro {
        fn new(r: Vec<Result<(u16, String), &str>>) -> Self {
            Self {
                respostas: RefCell::new(
                    r.into_iter()
                        .map(|x| x.map_err(str::to_string))
                        .rev()
                        .collect(),
                ),
                pedidos: RefCell::new(Vec::new()),
            }
        }
        fn urls(&self) -> Vec<String> {
            self.pedidos.borrow().iter().map(|p| p.1.clone()).collect()
        }
    }

    impl Transport for Roteiro {
        fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
            self.pedidos.borrow_mut().push((
                p.metodo.to_string(),
                p.url.to_string(),
                String::from_utf8_lossy(if p.tipo == "video/mp4" {
                    b"<mp4>"
                } else {
                    p.corpo
                })
                .into_owned(),
            ));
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

    fn url() -> String {
        format!(
            "https://interno:8000/storage/v1/object/upload/sign/clips/{P}/{ID}.mp4?token=abc.def"
        )
    }

    fn reserva() -> Result<(u16, String), &'static str> {
        Ok((
            200,
            format!(
                r#"{{"id":"{ID}","caminho":"{P}/{ID}.mp4","url":"{}"}}"#,
                url()
            ),
        ))
    }

    fn ok(c: &str) -> Result<(u16, String), &'static str> {
        Ok((200, c.to_string()))
    }

    fn s(status: u16, c: &str) -> Result<(u16, String), &'static str> {
        Ok((status, c.to_string()))
    }

    fn guardada() -> Reserva {
        Reserva {
            id: ID.into(),
            caminho: format!("{P}/{ID}.mp4"),
        }
    }

    fn sempre() -> impl FnMut(Option<&Reserva>) -> bool {
        |_| true
    }

    #[test]
    fn reserva_envia_pelo_link_e_confirma() {
        let t = Roteiro::new(vec![reserva(), ok("{}"), ok(r#"{"ok":true}"#)]);
        let mut guardadas = Vec::new();
        let mut g = |x: Option<&Reserva>| {
            guardadas.push(x.cloned());
            true
        };
        assert_eq!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100]), None, &mut g),
            Ok(())
        );
        let p = t.pedidos.borrow();
        assert_eq!(p[0].1, "https://abc.supabase.co/functions/v1/clips");
        assert!(p[0].2.contains(r#""acao":"reservar""#));
        // O ficheiro vai para o endereço da app, não para o que veio na resposta.
        assert_eq!(p[1].0, "PUT");
        assert_eq!(
            p[1].1,
            format!(
                "https://abc.supabase.co/storage/v1/object/upload/sign/clips/{P}/{ID}.mp4?token=abc.def"
            )
        );
        assert!(p[2].2.contains(r#""acao":"confirmar""#));
        assert_eq!(guardadas, vec![Some(guardada())]);
    }

    #[test]
    fn sem_guardar_a_reserva_nao_envia() {
        let t = Roteiro::new(vec![reserva()]);
        let mut g = |_: Option<&Reserva>| false;
        assert!(matches!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100]), None, &mut g),
            Err(FalhaClip::Passageira(_))
        ));
        assert_eq!(t.urls().len(), 1);
    }

    #[test]
    fn nova_tentativa_usa_a_mesma_reserva() {
        // A confirmação tinha-se perdido: só confirma.
        let t = Roteiro::new(vec![ok("{}")]);
        assert_eq!(
            enviar(
                &cfg(),
                &t,
                "tok",
                P,
                &clip(&[1; 100]),
                Some(guardada()),
                &mut sempre()
            ),
            Ok(())
        );
        assert_eq!(t.urls().len(), 1);
        // O ficheiro não chegou: link novo para a mesma reserva, envia e confirma.
        let link = format!(r#"{{"url":"{}"}}"#, url());
        let t = Roteiro::new(vec![
            s(409, r#"{"erro":"sem_ficheiro"}"#),
            ok(&link),
            ok("{}"),
            ok("{}"),
        ]);
        assert_eq!(
            enviar(
                &cfg(),
                &t,
                "tok",
                P,
                &clip(&[1; 100]),
                Some(guardada()),
                &mut sempre()
            ),
            Ok(())
        );
        assert_eq!(t.urls().len(), 4);
        // Reserva fora do prazo: esquece-a (a próxima tentativa reserva outra).
        let t = Roteiro::new(vec![s(409, ""), s(410, r#"{"erro":"reserva"}"#)]);
        let mut esquecidas = 0;
        let mut g = |x: Option<&Reserva>| {
            esquecidas += usize::from(x.is_none());
            true
        };
        assert!(matches!(
            enviar(
                &cfg(),
                &t,
                "tok",
                P,
                &clip(&[1; 100]),
                Some(guardada()),
                &mut g
            ),
            Err(FalhaClip::Passageira(_))
        ));
        assert_eq!(esquecidas, 1);
        // A reserva já não existe: esquece-a e reserva outra logo.
        let t = Roteiro::new(vec![s(404, ""), reserva(), ok("{}"), ok("{}")]);
        assert_eq!(
            enviar(
                &cfg(),
                &t,
                "tok",
                P,
                &clip(&[1; 100]),
                Some(guardada()),
                &mut sempre()
            ),
            Ok(())
        );
        assert_eq!(t.urls().len(), 4);
    }

    #[test]
    fn link_so_para_o_proprio_caminho() {
        for mau in [
            format!(
                r#"{{"id":"{ID}","caminho":"{P}/{ID}.mp4","url":"https://x/storage/v1/object/upload/sign/clips/{P}/outro.mp4?token=a"}}"#
            ),
            format!(
                r#"{{"id":"{ID}","caminho":"{P}/{ID}.mp4","url":"https://x/storage/v1/object/upload/sign/clips/{P}/{ID}.mp4?token=a&x=<"}}"#
            ),
            format!(
                r#"{{"id":"{ID}","caminho":"outro/{ID}.mp4","url":"{}"}}"#,
                url()
            ),
            format!(r#"{{"id":"{ID}","caminho":"{P}/{ID}.mp4"}}"#),
            "{}".to_string(),
        ] {
            let t = Roteiro::new(vec![Ok((200, mau.clone()))]);
            assert!(
                matches!(
                    enviar(&cfg(), &t, "tok", P, &clip(&[1; 100]), None, &mut sempre()),
                    Err(FalhaClip::Passageira(_))
                ),
                "{mau}"
            );
            assert_eq!(t.urls().len(), 1, "{mau}");
        }
    }

    #[test]
    fn reserva_guardada_so_se_for_do_piloto() {
        let r = guardada();
        assert_eq!(Reserva::ler(&r.texto(), P), Some(r));
        assert_eq!(Reserva::ler(&format!("{ID}\noutro/{ID}.mp4"), P), None);
        assert_eq!(Reserva::ler("lixo", P), None);
    }

    #[test]
    fn falhas_classificadas() {
        let t = Roteiro::new(vec![s(409, r#"{"erro":"cheio"}"#)]);
        assert_eq!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100]), None, &mut sempre()),
            Err(FalhaClip::Cheio)
        );
        let t = Roteiro::new(vec![s(401, "")]);
        assert_eq!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100]), None, &mut sempre()),
            Err(FalhaClip::Expirada)
        );
        let t = Roteiro::new(vec![s(429, r#"{"erro":"muitos"}"#)]);
        assert!(matches!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100]), None, &mut sempre()),
            Err(FalhaClip::Passageira(_))
        ));
        let t = Roteiro::new(vec![reserva(), Err("sem rede")]);
        assert!(matches!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100]), None, &mut sempre()),
            Err(FalhaClip::Passageira(_))
        ));
        let t = Roteiro::new(vec![reserva(), s(413, "")]);
        assert!(matches!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100]), None, &mut sempre()),
            Err(FalhaClip::Recusada(_))
        ));
        // O servidor recusou o ficheiro (grande ou outro tipo): recusa de vez.
        let t = Roteiro::new(vec![reserva(), ok("{}"), s(422, r#"{"erro":"invalido"}"#)]);
        assert!(matches!(
            enviar(&cfg(), &t, "tok", P, &clip(&[1; 100]), None, &mut sempre()),
            Err(FalhaClip::Recusada(_))
        ));
        // Clip grande demais ou vazio: nem se pede.
        let t = Roteiro::new(vec![]);
        assert!(matches!(
            enviar(&cfg(), &t, "tok", P, &clip(&[]), None, &mut sempre()),
            Err(FalhaClip::Recusada(_))
        ));
        let grande = vec![0u8; MAX_CLIP + 1];
        assert!(matches!(
            enviar(&cfg(), &t, "tok", P, &clip(&grande), None, &mut sempre()),
            Err(FalhaClip::Recusada(_))
        ));
        assert!(t.urls().is_empty());
    }
}
