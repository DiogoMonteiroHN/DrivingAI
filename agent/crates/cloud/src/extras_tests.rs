//! A fila e o envio dos extras contra um servidor falso que se lembra do que recebeu e responde
//! como o PostgREST e o Storage.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::voltas::tests::{SID, UID, cfg, meta, sessao, token};
use crate::voltas::{
    desfazer_volta, enviar_fila, fechar_sessao, guardar_sessao, guardar_volta, parar_sessao,
    podar_fila,
};

type Res = Result<(u16, String), String>;

#[derive(Default)]
struct Servidor {
    /// Sem o bucket nem as tabelas dos extras (o de antes da migração).
    antigo: Cell<bool>,
    /// O bucket `telemetria` já não aceita mais nada (o limite de espaço).
    cheio: Cell<bool>,
    laps: RefCell<BTreeSet<u16>>,
    ficheiros_laps: RefCell<BTreeSet<u16>>,
    carros: RefCell<BTreeMap<u16, Value>>,
    telemetria: RefCell<BTreeMap<u16, Vec<u8>>>,
    quadro: RefCell<Option<Value>>,
    /// "POST lap_extras 3", "DELETE telemetria 2"…
    pedidos: RefCell<Vec<String>>,
    /// Respostas forçadas: ao pedido com este nome, uma vez. Com `true`, o servidor faz na
    /// mesma o que lhe pediram (perdeu-se só a resposta).
    forcar: RefCell<Vec<(&'static str, Res, bool)>>,
    /// O que acontece no PC enquanto este pedido vai a caminho, uma vez.
    durante: RefCell<Option<Durante>>,
}

type Durante = (&'static str, Box<dyn Fn()>);

fn erro_storage(codigo: &str, texto: &str) -> Res {
    let corpo = json!({ "statusCode": codigo, "error": texto, "message": texto });
    Ok((400, corpo.to_string()))
}

impl Servidor {
    fn fazer(&self, metodo: &str, onde: &str, n: u16, corpo: &[u8]) -> Res {
        let feito = Ok((201, String::new()));
        let ha_volta = self.laps.borrow().contains(&n);
        if self.antigo.get() {
            match onde {
                "lap_extras" | "sessao_concorrentes" => {
                    return Ok((404, r#"{"code":"PGRST205"}"#.into()));
                }
                "telemetria" => return erro_storage("404", "Bucket not found"),
                _ => {}
            }
        }
        match (metodo, onde) {
            ("POST", "sessions") => Ok((201, format!(r#"[{{"id":"{SID}"}}]"#))),
            ("POST", "laps-ficheiro") => match self.ficheiros_laps.borrow_mut().insert(n) {
                true => feito,
                false => erro_storage("409", "Duplicate"),
            },
            ("POST", "laps") => match self.laps.borrow_mut().insert(n) {
                true => Ok((201, format!(r#"[{{"id":"{SID}"}}]"#))),
                false => Ok((409, r#"{"code":"23505"}"#.into())),
            },
            ("DELETE", "laps") => {
                self.laps.borrow_mut().remove(&n);
                self.carros.borrow_mut().remove(&n);
                Ok((204, String::new()))
            }
            ("DELETE", "laps-ficheiro") => {
                self.ficheiros_laps.borrow_mut().remove(&n);
                Ok((200, "{}".into()))
            }
            ("POST", "lap_extras") if !ha_volta => Ok((403, r#"{"code":"42501"}"#.into())),
            ("POST", "lap_extras") => {
                let v: Value = serde_json::from_slice(corpo).unwrap();
                assert_eq!(v["session_id"], SID);
                assert_eq!(v.as_object().unwrap().len(), 3);
                self.carros
                    .borrow_mut()
                    .entry(n)
                    .or_insert(v["carro"].clone());
                feito
            }
            ("POST", "telemetria") if !ha_volta => {
                erro_storage("403", "new row violates row-level security policy")
            }
            // A função da base de dados recusa com um PT429, que o Storage passa assim.
            ("POST", "telemetria") if self.cheio.get() => {
                erro_storage("500", "database error, code: PT429")
            }
            ("POST", "telemetria") => {
                let mut t = self.telemetria.borrow_mut();
                if t.contains_key(&n) {
                    return erro_storage("409", "Duplicate");
                }
                t.insert(n, corpo.to_vec());
                feito
            }
            ("DELETE", "telemetria") => match self.telemetria.borrow_mut().remove(&n) {
                Some(_) => Ok((200, "{}".into())),
                None => erro_storage("404", "Object not found"),
            },
            ("POST", "sessao_concorrentes") => {
                let v: Value = serde_json::from_slice(corpo).unwrap();
                assert_eq!(v["session_id"], SID);
                *self.quadro.borrow_mut() = Some(v["dados"].clone());
                feito
            }
            outro => panic!("pedido que não se esperava: {outro:?}"),
        }
    }

    fn nomes(&self) -> Vec<String> {
        std::mem::take(&mut *self.pedidos.borrow_mut())
    }
}

impl Transport for Servidor {
    fn enviar(&self, p: &Pedido<'_>) -> Res {
        assert!(p.bearer.is_some() && !p.apikey.is_empty());
        let caminho = p.url.strip_prefix("https://abc.supabase.co/").unwrap();
        let do_ficheiro = |c: &str| -> u16 {
            let n = c.strip_prefix(&format!("{UID}/{SID}/")).unwrap();
            n.strip_suffix(".zst").unwrap().parse().unwrap()
        };
        let do_corpo = || {
            let v: Value = serde_json::from_slice(p.corpo).unwrap();
            v["numero"].as_u64().unwrap() as u16
        };
        let cabecalho = |k: &str| p.cabecalhos.iter().find(|c| c.0 == k).map(|c| c.1);
        let (onde, n) = if let Some(c) = caminho.strip_prefix("storage/v1/object/telemetria/") {
            if p.metodo == "POST" {
                assert_eq!(p.tipo, "application/zstd");
                assert_eq!(cabecalho("x-upsert"), Some("false"));
            }
            ("telemetria", do_ficheiro(c))
        } else if let Some(c) = caminho.strip_prefix("storage/v1/object/laps/") {
            ("laps-ficheiro", do_ficheiro(c))
        } else if caminho == "rest/v1/lap_extras?on_conflict=session_id,numero" {
            assert_eq!(
                cabecalho("Prefer"),
                Some("resolution=ignore-duplicates,return=minimal")
            );
            ("lap_extras", do_corpo())
        } else if caminho == "rest/v1/sessao_concorrentes?on_conflict=session_id" {
            assert_eq!(
                cabecalho("Prefer"),
                Some("resolution=merge-duplicates,return=minimal")
            );
            ("sessao_concorrentes", 0)
        } else if caminho == "rest/v1/sessions" {
            ("sessions", 0)
        } else if let Some(q) = caminho.strip_prefix("rest/v1/laps?") {
            let n = match q.split_once("numero=eq.") {
                Some((_, n)) => n.parse().unwrap(),
                None => do_corpo(),
            };
            ("laps", n)
        } else {
            panic!("{caminho}")
        };
        let nome = format!("{} {onde} {n}", p.metodo);
        self.pedidos.borrow_mut().push(nome.clone());
        let durante = self.durante.borrow_mut().take_if(|(q, _)| *q == nome);
        if let Some((_, f)) = durante {
            f();
        }
        let i = self.forcar.borrow().iter().position(|f| f.0 == nome);
        if let Some(i) = i {
            let (_, r, faz) = self.forcar.borrow_mut().remove(i);
            if faz {
                let _ = self.fazer(p.metodo, onde, n, p.corpo);
            }
            return r;
        }
        self.fazer(p.metodo, onde, n, p.corpo)
    }
}

fn nova_fila(nome: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lapsmate-extras-{nome}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn zst(marca: u8) -> Vec<u8> {
    [&ZSTD[..], &[marca; 20]].concat()
}

fn carro(rpm: u32) -> Value {
    json!({ "v": 1, "boxes": false, "rpm_max": rpm })
}

/// Guarda a volta `n` e os extras dela, como a app faz.
fn por(p: &Path, n: u16, marca: u8) {
    guardar_volta(p, &meta(n), &[marca]).unwrap();
    guardar_extras(p, n, Some(&carro(u32::from(marca))), Some(&zst(marca))).unwrap();
}

/// Uma ronda inteira, como na app: as voltas e, se correu tudo, os extras. Com os dados dos
/// outros carros ligados.
fn ronda(fila: &Path, s: &Servidor) -> ResumoExtras {
    ronda_com(fila, s, Concorrentes::Sim)
}

fn ronda_com(fila: &Path, s: &Servidor, concorrentes: Concorrentes) -> ResumoExtras {
    let r = enviar_fila(fila, &cfg(), s, &token(), 30);
    if r.parou || r.sessao_expirada {
        return ResumoExtras::default();
    }
    enviar_extras(fila, &cfg(), s, &token(), concorrentes, &|| false)
}

#[test]
fn a_volta_vai_primeiro_e_os_extras_e_o_quadro_a_seguir() {
    let d = nova_fila("ordem");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    por(&p, 1, 11);
    por(&p, 2, 22);
    let quadro = json!({ "v": 1, "final": false, "carros": [] });
    guardar_concorrentes(&p, &quadro).unwrap();
    let s = Servidor::default();
    let r = ronda(&d, &s);
    // A sessão ainda corre: o quadro espera.
    assert_eq!(
        s.nomes(),
        [
            "POST sessions 0",
            "POST laps-ficheiro 1",
            "POST laps 1",
            "POST laps-ficheiro 2",
            "POST laps 2",
            "POST lap_extras 1",
            "POST telemetria 1",
            "POST lap_extras 2",
            "POST telemetria 2",
        ]
    );
    assert_eq!((r.linhas, r.ficheiros, r.quadros, r.fora), (2, 2, 0, 0));
    assert_eq!(s.carros.borrow()[&2], carro(22));
    assert_eq!(s.telemetria.borrow()[&1], zst(11));
    assert!(por_enviar(&p).is_empty());
    // Parada: vai o quadro, e a pasta fica (o piloto pode voltar).
    parar_sessao(&p).unwrap();
    assert_eq!(ronda(&d, &s).quadros, 1);
    assert_eq!(s.quadro.borrow().as_ref(), Some(&quadro));
    assert!(p.exists());
    // Voltou: o quadro novo espera outra vez pelo fim, e fica o mais recente.
    por(&p, 3, 33);
    let quadro = json!({ "v": 1, "final": true, "carros": [] });
    guardar_concorrentes(&p, &quadro).unwrap();
    assert_eq!(ronda(&d, &s).quadros, 0);
    fechar_sessao(&p).unwrap();
    s.nomes();
    assert_eq!(ronda(&d, &s).quadros, 1);
    assert_eq!(s.nomes(), ["POST sessao_concorrentes 0"]);
    assert_eq!(s.quadro.borrow().as_ref(), Some(&quadro));
    assert!(!p.exists(), "acabada e sem nada por enviar: sai da fila");
}

#[test]
fn um_servidor_antigo_nao_prende_nada_e_os_extras_esperam_por_ele() {
    let d = nova_fila("antigo");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    let s = Servidor::default();
    s.antigo.set(true);
    for n in 1..=3 {
        por(&p, n, n as u8);
        let r = enviar_fila(&d, &cfg(), &s, &token(), 30);
        // A volta normal segue como sempre.
        assert_eq!((r.enviadas, r.recusadas, r.parou), (1, 0, false));
        s.nomes();
        let e = enviar_extras(&d, &cfg(), &s, &token(), Concorrentes::Sim, &|| false);
        // Um só pedido por ronda, e pequeno.
        assert_eq!(s.nomes(), ["POST lap_extras 1"]);
        assert_eq!(e.adiado.as_deref(), Some("o servidor respondeu 404"));
        assert_eq!((e.linhas, e.fora, e.sessao_expirada), (0, 0, false));
    }
    guardar_concorrentes(&p, &json!({ "v": 1 })).unwrap();
    // Um flashback também não prende: não há ficheiro para apagar.
    desfazer_volta(&p, 3).unwrap();
    fechar_sessao(&p).unwrap();
    ronda(&d, &s);
    assert!(!marca_de(&p, 3).exists());
    assert!(p.exists(), "a pasta fica, à espera do servidor novo");
    s.antigo.set(false);
    let r = ronda(&d, &s);
    assert_eq!((r.linhas, r.ficheiros, r.quadros, r.fora), (2, 2, 1, 0));
    assert!(!p.exists());
}

#[test]
fn repetir_nao_duplica_e_uma_falha_so_para_os_extras() {
    let d = nova_fila("repetir");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    por(&p, 1, 1);
    let s = Servidor::default();
    let quota = r#"{"message":"quota"}"#.to_string();
    *s.forcar.borrow_mut() = vec![
        ("POST lap_extras 1", Err("sem ligação".into()), true),
        ("POST lap_extras 1", Ok((402, quota.clone())), false),
        ("POST telemetria 1", Ok((500, String::new())), true),
        ("POST telemetria 1", erro_storage("429", "limite"), false),
    ];
    for esperado in [
        "sem ligação",
        "o servidor respondeu 402",
        "o servidor respondeu 500",
        "o servidor respondeu 429",
    ] {
        let r = ronda(&d, &s);
        assert_eq!(r.adiado.as_deref(), Some(esperado));
        assert_eq!(r.fora, 0);
    }
    let r = ronda(&d, &s);
    // Já lá estava (409): conta como feito.
    assert_eq!((r.linhas, r.ficheiros, r.adiado), (0, 1, None));
    assert_eq!(s.telemetria.borrow().len(), 1);
    assert!(por_enviar(&p).is_empty());
    s.nomes();
    ronda(&d, &s);
    assert!(s.nomes().is_empty(), "não há mais nada para pedir");
}

#[test]
fn com_o_bucket_cheio_as_linhas_e_os_quadros_seguem_na_mesma() {
    let d = nova_fila("cheio");
    let mut pastas = Vec::new();
    for (id, voltas) in [("s1", 1..=8u16), ("s2", 9..=16)] {
        let p = guardar_sessao(&d, id, UID, &sessao()).unwrap();
        for n in voltas {
            por(&p, n, n as u8);
        }
        guardar_concorrentes(&p, &json!({ "v": 1, "sessao": id })).unwrap();
        fechar_sessao(&p).unwrap();
        pastas.push(p);
    }
    let s = Servidor::default();
    s.cheio.set(true);
    assert_eq!(enviar_fila(&d, &cfg(), &s, &token(), 30).enviadas, 16);
    s.nomes();
    let r = enviar_extras(&d, &cfg(), &s, &token(), Concorrentes::Sim, &|| false);
    let pedidos = s.nomes();
    let de = |q: &str| pedidos.iter().filter(|p| p.starts_with(q)).count();
    // Um só ficheiro tentado na ronda toda; as linhas e o quadro da primeira sessão vão.
    assert_eq!(de("POST telemetria"), 1);
    assert_eq!((r.linhas, r.quadros, r.ficheiros), (10, 1, 0));
    assert_eq!((r.fora, r.ha_mais), (0, true));
    assert_eq!(r.adiado.as_deref(), Some("o servidor respondeu 500"));
    // Na segunda ronda acabam, e não fica a pedir outra: só faltam ficheiros.
    let r = enviar_extras(&d, &cfg(), &s, &token(), Concorrentes::Sim, &|| false);
    assert_eq!((r.linhas, r.quadros, r.ha_mais), (6, 1, false));
    assert_eq!(s.carros.borrow().len(), 16);
    s.nomes();
    let r = enviar_extras(&d, &cfg(), &s, &token(), Concorrentes::Sim, &|| false);
    assert_eq!(s.nomes(), ["POST telemetria 1"]);
    assert_eq!((r.fora, r.ha_mais), (0, false));
    // Nada se perdeu: com espaço, seguem todos.
    assert_eq!(
        por_enviar(&pastas[0]).len() + por_enviar(&pastas[1]).len(),
        16
    );
    s.cheio.set(false);
    let r = ronda(&d, &s);
    assert_eq!((r.ficheiros, r.ha_mais), (10, true));
    assert_eq!(ronda(&d, &s).ficheiros, 6);
    assert_eq!(s.telemetria.borrow().len(), 16);
    assert!(!pastas[0].exists() && !pastas[1].exists());
}

#[test]
fn um_ficheiro_velho_que_nao_sai_nao_prende_os_numeros_das_outras_voltas() {
    let d = nova_fila("velho");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    por(&p, 1, 1);
    por(&p, 2, 2);
    let s = Servidor::default();
    ronda(&d, &s);
    desfazer_volta(&p, 2).unwrap();
    por(&p, 2, 22);
    por(&p, 3, 3);
    *s.forcar.borrow_mut() = vec![("DELETE telemetria 2", erro_storage("503", ""), false)];
    let r = ronda(&d, &s);
    // A 2 espera (o ficheiro que lá está é da volta velha); a 3 leva só os números.
    assert_eq!((r.linhas, r.ficheiros, r.desfeitas), (1, 0, 0));
    assert_eq!(s.carros.borrow().keys().collect::<Vec<_>>(), [&1, &3]);
    assert!(marca_de(&p, 2).exists());
    let r = ronda(&d, &s);
    assert_eq!((r.linhas, r.ficheiros, r.desfeitas), (1, 2, 1));
    assert_eq!(s.telemetria.borrow()[&2], zst(22));
}

#[test]
fn sessao_expirada_pede_para_renovar_e_nao_perde_nada() {
    let d = nova_fila("expirada");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    por(&p, 1, 1);
    let s = Servidor::default();
    *s.forcar.borrow_mut() = vec![
        ("POST lap_extras 1", Ok((401, String::new())), false),
        (
            "POST telemetria 1",
            erro_storage("403", "jwt expired"),
            false,
        ),
    ];
    assert!(ronda(&d, &s).sessao_expirada);
    assert!(ronda(&d, &s).sessao_expirada);
    let r = ronda(&d, &s);
    assert_eq!((r.ficheiros, r.sessao_expirada), (1, false));
    assert!(enviar_extras(&d, &cfg(), &s, "a.b.c", Concorrentes::Sim, &|| false).sessao_expirada);
}

#[test]
fn o_que_o_flashback_desfez_sai_do_disco_e_do_servidor() {
    let d = nova_fila("desfeita");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    por(&p, 1, 1);
    por(&p, 2, 2);
    let s = Servidor::default();
    ronda(&d, &s);
    // Uma que já seguiu e outra ainda no disco.
    por(&p, 3, 3);
    desfazer_volta(&p, 2).unwrap();
    desfazer_volta(&p, 3).unwrap();
    assert!(por_enviar(&p).is_empty());
    por(&p, 2, 22);
    s.nomes();
    let r = ronda(&d, &s);
    let pedidos = s.nomes();
    let onde = |q: &str| pedidos.iter().position(|p| p == q).expect(q);
    // Primeiro sai a volta velha, depois o ficheiro velho, e só depois vão os novos.
    assert!(onde("DELETE laps 2") < onde("POST laps 2"));
    assert!(onde("POST laps 2") < onde("DELETE telemetria 2"));
    assert!(onde("DELETE telemetria 2") < onde("POST lap_extras 2"));
    assert_eq!((r.desfeitas, r.linhas, r.ficheiros), (2, 1, 1));
    assert_eq!(s.carros.borrow()[&2], carro(22));
    assert_eq!(s.telemetria.borrow()[&2], zst(22));
    assert!(!s.telemetria.borrow().contains_key(&3));
    assert!(numerados(&p, DESFEITA, "").is_empty());
}

#[test]
fn um_flashback_durante_o_envio_nao_deixa_nada_do_que_se_desfez() {
    for pedido in ["POST lap_extras 1", "POST telemetria 1", "POST laps 1"] {
        let d = nova_fila("durante");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        por(&p, 1, 1);
        let s = Servidor::default();
        let q = p.clone();
        let desfazer = move || {
            desfazer_volta(&q, 1).unwrap();
            por(&q, 1, 99);
        };
        *s.durante.borrow_mut() = Some((pedido, Box::new(desfazer)));
        for _ in 0..3 {
            ronda(&d, &s);
        }
        assert_eq!(s.carros.borrow()[&1], carro(99), "{pedido}");
        assert_eq!(s.telemetria.borrow()[&1], zst(99), "{pedido}");
        assert!(por_enviar(&p).is_empty() && numerados(&p, DESFEITA, "").is_empty());
    }
}

#[test]
fn uma_volta_recusada_leva_os_extras_dela() {
    let d = nova_fila("recusada");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    por(&p, 1, 1);
    por(&p, 2, 2);
    por(&p, 3, 3);
    // Estragada no disco: também não vai.
    fs::write(p.join("volta-3.json"), b"{").unwrap();
    let s = Servidor::default();
    let recusa = Ok((400, r#"{"code":"23514"}"#.into()));
    *s.forcar.borrow_mut() = vec![("POST laps 1", recusa, false)];
    let r = ronda(&d, &s);
    assert_eq!((r.linhas, r.ficheiros, r.fora), (1, 1, 0));
    assert_eq!(s.carros.borrow().keys().collect::<Vec<_>>(), [&2]);
    assert!(por_enviar(&p).is_empty());
    // Uma volta por cima de outra com o mesmo número: os extras velhos não são dela.
    por(&p, 4, 4);
    guardar_volta(&p, &meta(4), b"outra").unwrap();
    assert!(por_enviar(&p).is_empty());
}

#[test]
fn recusas_dos_extras_deitam_fora_so_o_recusado() {
    let d = nova_fila("fora");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    por(&p, 1, 1);
    por(&p, 2, 2);
    guardar_concorrentes(&p, &json!({ "v": 1 })).unwrap();
    fechar_sessao(&p).unwrap();
    let s = Servidor::default();
    *s.forcar.borrow_mut() = vec![
        (
            "POST lap_extras 1",
            Ok((400, r#"{"code":"23514"}"#.into())),
            false,
        ),
        ("POST telemetria 2", erro_storage("413", "too large"), false),
        ("POST sessao_concorrentes 0", Ok((409, "{}".into())), false),
    ];
    let r = ronda(&d, &s);
    assert_eq!((r.linhas, r.ficheiros, r.quadros, r.fora), (1, 1, 0, 3));
    assert_eq!(r.adiado, None);
    assert!(!p.exists());
}

#[test]
fn a_tabela_de_respostas_do_contrato() {
    use Alvo::{Apagar, Ficheiro, Linha, Quadro};
    let ver = |code: u16, corpo: &str| {
        [Linha, Quadro, Ficheiro, Apagar].map(|a| match classificar(Ok((code, corpo.into())), a) {
            Resposta::Feito => 'S',
            Resposta::Fora => 'F',
            Resposta::Guardar(_) => 'G',
            Resposta::Renovar => 'R',
            Resposta::SemRede(_) => 'N',
        })
    };
    assert_eq!(ver(204, ""), ['S'; 4]);
    assert_eq!(ver(429, ""), ['G'; 4]);
    assert_eq!(ver(400, r#"{"message":"limite_envio"}"#), ['G'; 4]);
    assert_eq!(ver(409, "")[..3], ['S', 'F', 'S']);
    assert_eq!(ver(401, ""), ['R'; 4]);
    assert_eq!(ver(400, r#"{"message":"jwt expired"}"#), ['R'; 4]);
    assert_eq!(ver(404, r#"{"code":"PGRST205"}"#), ['G', 'G', 'G', 'S']);
    assert_eq!(ver(400, r#"{"code":"PGRST204"}"#)[..2], ['G'; 2]);
    for code in [402, 408, 500, 503, 540, 302] {
        assert_eq!(ver(code, ""), ['G'; 4], "{code}");
    }
    for code in [400, 403, 413, 415, 422] {
        assert_eq!(ver(code, ""), ['F'; 4], "{code}");
    }
    assert_eq!(
        classificar(Err("sem ligação".into()), Linha),
        Resposta::SemRede("sem ligação".into())
    );
    // O código verdadeiro do Storage vem no corpo, em texto ou em número.
    for corpo in [r#"{"statusCode":"503"}"#, r#"{"statusCode":503}"#] {
        assert_eq!(ver(400, corpo), ['F', 'F', 'G', 'G']);
    }
    assert_eq!(ver(400, r#"{"statusCode":[]}"#), ['F'; 4]);
}

#[test]
fn dez_voltas_por_ronda() {
    let d = nova_fila("dez");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    for n in 1..=12 {
        por(&p, n, n as u8);
    }
    let s = Servidor::default();
    let r = ronda(&d, &s);
    assert_eq!((r.linhas, r.ficheiros, r.ha_mais), (10, 10, true));
    let r = ronda(&d, &s);
    assert_eq!((r.linhas, r.ficheiros, r.ha_mais), (2, 2, false));
}

#[test]
fn a_ronda_para_se_a_app_fecha_ou_se_chega_uma_volta() {
    let d = nova_fila("parar");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    for n in 1..=3 {
        por(&p, n, n as u8);
    }
    let s = Servidor::default();
    assert_eq!(enviar_fila(&d, &cfg(), &s, &token(), 30).enviadas, 3);
    s.nomes();
    let r = enviar_extras(&d, &cfg(), &s, &token(), Concorrentes::Sim, &|| true);
    assert_eq!(r, ResumoExtras::default());
    assert!(s.nomes().is_empty());
    // Uma volta chega durante o segundo pedido: não começa mais nenhum.
    let q = p.clone();
    *s.durante.borrow_mut() = Some(("POST telemetria 1", Box::new(move || por(&q, 4, 4))));
    let r = enviar_extras(&d, &cfg(), &s, &token(), Concorrentes::Sim, &|| false);
    assert_eq!((r.linhas, r.ficheiros, r.adiado), (1, 1, None));
    assert_eq!(s.nomes(), ["POST lap_extras 1", "POST telemetria 1"]);
    let r = ronda(&d, &s);
    assert_eq!((r.linhas, r.ficheiros), (3, 3));
}

#[test]
fn o_que_chega_a_fila_normal_durante_a_ronda_vai_primeiro() {
    type Chega = (&'static str, Box<dyn Fn(&Path)>);
    let casos: [Chega; 4] = [
        // Acabou a sessão: o resumo já lá estava à espera disso.
        ("resumo.json", Box::new(|p| parar_sessao(p).unwrap())),
        (
            "equipa.json",
            Box::new(|p| fs::write(p.join("equipa.json"), b"{}").unwrap()),
        ),
        (
            "curvas-1.json",
            Box::new(|p| fs::write(p.join("curvas-1.json"), b"[]").unwrap()),
        ),
        ("desfeita-2", Box::new(|p| desfazer_volta(p, 2).unwrap())),
    ];
    for (nome, chega) in casos {
        let d = nova_fila("chega");
        let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
        for n in 1..=3 {
            por(&p, n, n as u8);
        }
        let s = Servidor::default();
        enviar_fila(&d, &cfg(), &s, &token(), 30);
        fs::write(p.join("resumo.json"), b"{}").unwrap();
        s.nomes();
        let q = p.clone();
        *s.durante.borrow_mut() = Some(("POST lap_extras 1", Box::new(move || chega(&q))));
        let r = enviar_extras(&d, &cfg(), &s, &token(), Concorrentes::Sim, &|| false);
        assert_eq!(s.nomes(), ["POST lap_extras 1"], "{nome}");
        assert_eq!((r.linhas, r.adiado), (1, None), "{nome}");
        assert!(p.join(nome).is_file());
    }
}

#[test]
fn o_que_a_fila_normal_deixou_para_depois_nao_prende_os_extras() {
    let d = nova_fila("ficou");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    por(&p, 1, 1);
    por(&p, 2, 2);
    let s = Servidor::default();
    enviar_fila(&d, &cfg(), &s, &token(), 30);
    // O resumo passou do limite do dia, a equipa e umas medidas falharam.
    parar_sessao(&p).unwrap();
    for nome in ["resumo.json", "equipa.json", "curvas-1.json"] {
        fs::write(p.join(nome), b"{}").unwrap();
    }
    let r = enviar_extras(&d, &cfg(), &s, &token(), Concorrentes::Sim, &|| false);
    assert_eq!((r.linhas, r.ficheiros, r.adiado), (2, 2, None));
}

#[test]
fn as_sessoes_de_outra_conta_so_com_extras_nao_gastam_a_vez_das_voltas() {
    let d = nova_fila("outra-conta");
    for k in 0..40 {
        let p = guardar_sessao(
            &d,
            &format!("a{k:02}"),
            "00000000-0000-0000-0000-0000000000ff",
            &sessao(),
        )
        .unwrap();
        guardar_extras(&p, 1, Some(&carro(1)), Some(&zst(1))).unwrap();
        fechar_sessao(&p).unwrap();
    }
    let p = guardar_sessao(&d, "b", UID, &sessao()).unwrap();
    guardar_volta(&p, &meta(1), b"x").unwrap();
    let s = Servidor::default();
    let r = enviar_fila(&d, &cfg(), &s, &token(), 30);
    assert_eq!((r.enviadas, r.recusadas, r.parou), (1, 0, false));
    // Nada da outra conta saiu daqui, nem ficou no disco.
    assert_eq!(
        s.nomes(),
        ["POST sessions 0", "POST laps-ficheiro 1", "POST laps 1"]
    );
    assert_eq!(sessoes(&d), [p]);
}

#[test]
fn um_quadro_que_muda_durante_o_envio_volta_a_ir() {
    let d = nova_fila("quadro");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    por(&p, 1, 1);
    guardar_concorrentes(&p, &json!({ "v": 1, "final": false })).unwrap();
    fechar_sessao(&p).unwrap();
    let s = Servidor::default();
    let q = p.clone();
    let novo = json!({ "v": 1, "final": true });
    let n2 = novo.clone();
    let mudar = move || guardar_concorrentes(&q, &n2).unwrap();
    *s.durante.borrow_mut() = Some(("POST sessao_concorrentes 0", Box::new(mudar)));
    ronda(&d, &s);
    assert!(p.exists());
    ronda(&d, &s);
    assert_eq!(s.quadro.borrow().as_ref(), Some(&novo));
    assert!(!p.exists());
}

#[test]
fn so_entra_na_fila_o_que_o_servidor_aceita() {
    let d = nova_fila("entrada");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    let grande = json!({ "x": "a".repeat(MAX_CARRO) });
    assert!(guardar_extras(&p, 1, Some(&grande), None).is_err());
    assert!(guardar_extras(&p, 1, Some(&json!([1])), None).is_err());
    assert!(guardar_extras(&p, 1, None, Some(b"nada")).is_err());
    assert!(guardar_extras(&p, 501, Some(&carro(1)), None).is_err());
    let mut z = ZSTD.to_vec();
    z.resize(MAX_FICHEIRO + 1, 0);
    assert!(guardar_extras(&p, 1, None, Some(&z)).is_err());
    assert!(guardar_concorrentes(&p, &json!("x")).is_err());
    assert!(guardar_concorrentes(&p, &json!({ "x": "a".repeat(MAX_QUADRO) })).is_err());
    assert!(!ha(&p));
    // Sem sessão na fila não se cria nada.
    let fora = d.join("nao-existe");
    assert!(guardar_extras(&fora, 1, Some(&carro(1)), None).is_err());
    assert!(guardar_concorrentes(&fora, &json!({})).is_err());
    assert!(!fora.exists());
}

#[test]
fn ficheiros_estragados_no_disco_saem_sem_se_enviarem() {
    let d = nova_fila("hostil");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    for n in 1..=5 {
        por(&p, n, n as u8);
    }
    let s = Servidor::default();
    enviar_fila(&d, &cfg(), &s, &token(), 30);
    s.nomes();
    fs::write(linha_de(&p, 1), b"{\"v\":").unwrap();
    fs::write(ficheiro_de(&p, 1), vec![0; 100]).unwrap();
    fs::write(linha_de(&p, 2), b"").unwrap();
    fs::write(ficheiro_de(&p, 2), b"").unwrap();
    fs::write(linha_de(&p, 3), vec![b' '; MAX_CARRO + 1]).unwrap();
    fs::write(ficheiro_de(&p, 3), vec![0x28; MAX_FICHEIRO + 1]).unwrap();
    fs::write(linha_de(&p, 4), b"[1]").unwrap();
    fs::write(p.join(QUADRO), b"[]").unwrap();
    fs::write(p.join("extras-x.json"), b"{}").unwrap();
    fs::write(p.join("extras-99999999.zst"), b"").unwrap();
    fs::write(p.join("extras-7.tmp"), b"").unwrap();
    fechar_sessao(&p).unwrap();
    let r = enviar_extras(&d, &cfg(), &s, &token(), Concorrentes::Sim, &|| false);
    assert_eq!(
        s.nomes(),
        [
            "POST telemetria 4",
            "POST lap_extras 5",
            "POST telemetria 5"
        ]
    );
    assert_eq!((r.linhas, r.ficheiros, r.fora), (1, 2, 8));
    // Os nomes estranhos não prendem a pasta.
    assert!(!p.exists());
}

#[test]
fn nunca_vai_nada_de_outra_conta_nem_sem_a_sessao_criada() {
    let d = nova_fila("conta");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    guardar_extras(&p, 1, Some(&carro(1)), Some(&zst(1))).unwrap();
    let s = Servidor::default();
    // Ainda sem o id da sessão na cloud.
    enviar_extras(&d, &cfg(), &s, &token(), Concorrentes::Sim, &|| false);
    assert!(s.nomes().is_empty());
    let doc = json!({
        "sessao": {}, "remota": SID, "piloto": "00000000-0000-0000-0000-0000000000ff",
    });
    fs::write(p.join("sessao.json"), doc.to_string()).unwrap();
    enviar_extras(&d, &cfg(), &s, &token(), Concorrentes::Sim, &|| false);
    assert!(s.nomes().is_empty());
}

#[test]
fn os_extras_saem_do_disco_antes_de_qualquer_volta() {
    let d = nova_fila("podar");
    let mut pastas = Vec::new();
    for id in ["s1", "s2"] {
        let p = guardar_sessao(&d, id, UID, &sessao()).unwrap();
        for n in 1..=2 {
            guardar_volta(&p, &meta(n), &[7; 10_000]).unwrap();
            let mut z = ZSTD.to_vec();
            z.resize(5_000, 1);
            guardar_extras(&p, n, Some(&carro(1)), Some(&z)).unwrap();
        }
        guardar_concorrentes(&p, &json!({ "x": "a".repeat(1_000) })).unwrap();
        pastas.push(p);
    }
    let ha_ficheiros = |p: &Path| numerados(p, PREFIXO, ".zst");
    // O limite dos extras: saem os ficheiros mais antigos, e só eles.
    assert_eq!(podar(&d, 16_000, 0, u64::MAX), 2);
    assert_eq!(ha_ficheiros(&pastas[0]), [0u16; 0]);
    assert_eq!(ha_ficheiros(&pastas[1]), [1, 2]);
    // O limite da fila toda: saem os extras que faltam e nenhuma volta.
    assert_eq!(podar_fila(&d, 45_000), 0);
    for p in &pastas {
        assert_eq!(voltas(p), [1, 2]);
        assert_eq!(ha_ficheiros(p), [0u16; 0]);
    }
    assert!(ha(&pastas[1]), "os últimos a sair são os quadros");
    // Só com as voltas ainda a mais é que sai uma sessão.
    assert_eq!(podar_fila(&d, 25_000), 1);
    assert!(!pastas[0].exists());
    assert_eq!(voltas(&pastas[1]), [1, 2]);
    assert!(!ha(&pastas[1]));
}

#[test]
fn sem_quota_ou_com_tempo_esgotado_a_volta_normal_espera() {
    let d = nova_fila("quota");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    por(&p, 1, 1);
    let s = Servidor::default();
    let nome = "POST laps-ficheiro 1";
    *s.forcar.borrow_mut() = vec![
        (nome, Ok((402, String::new())), false),
        (nome, erro_storage("402", "Payment Required"), false),
        (nome, Ok((408, String::new())), false),
        (nome, erro_storage("408", "timeout"), false),
    ];
    for _ in 0..4 {
        let r = enviar_fila(&d, &cfg(), &s, &token(), 30);
        assert_eq!((r.enviadas, r.recusadas, r.parou), (0, 0, true));
    }
    assert_eq!(enviar_fila(&d, &cfg(), &s, &token(), 30).enviadas, 1);
}

/// Um ficheiro a sério, com o motor do piloto (`rpm`) e `rivais` rivais.
fn ficheiro(volta: u8, rpm: u16, rivais: u8) -> Vec<u8> {
    let (nr, _) = formato::pontos(100, 5, 20).unwrap();
    let f = formato::Ficheiro {
        volta,
        tempo_ms: Some(80_000),
        comprimento_m: 100,
        passo_rapido_m: 5,
        passo_lento_m: 20,
        canais: formato::Canais {
            rpm: if rpm > 0 { vec![rpm; nr] } else { Vec::new() },
            ..Default::default()
        },
        rivais: (0..rivais)
            .map(|i| formato::Rival {
                carro: i + 1,
                volta,
                papeis: formato::PAPEL_FRENTE,
                estado: 0,
                tempo_ms: Some(79_000),
                t: vec![1; nr],
                v: vec![200; nr],
                a: vec![0; nr],
                b: vec![0; nr],
                m: vec![5; nr],
            })
            .collect(),
    };
    formato::comprimir(&f).unwrap()
}

/// Uma sessão acabada, com três voltas (a 2 sem rivais) e o quadro, ainda toda no PC.
fn com_rivais(nome: &str) -> (PathBuf, PathBuf) {
    let d = nova_fila(nome);
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    for (n, rivais) in [(1u16, 2u8), (2, 0), (3, 4)] {
        guardar_volta(&p, &meta(n), &[n as u8]).unwrap();
        let f = ficheiro(n as u8, 9_000 + n, rivais);
        guardar_extras(&p, n, Some(&carro(u32::from(n))), Some(&f)).unwrap();
    }
    guardar_concorrentes(&p, &json!({ "v": 1, "final": true, "carros": [] })).unwrap();
    fechar_sessao(&p).unwrap();
    (d, p)
}

#[test]
fn desligado_o_do_piloto_segue_e_o_dos_outros_carros_nunca_sai_do_pc() {
    let (d, p) = com_rivais("desligado");
    let s = Servidor::default();
    let r = ronda_com(&d, &s, Concorrentes::Nao);
    assert_eq!((r.linhas, r.ficheiros, r.quadros, r.fora), (3, 3, 0, 0));
    assert_eq!(r.sem_concorrentes, 3, "dois ficheiros e o quadro");
    assert!(s.quadro.borrow().is_none());
    assert!(!s.nomes().iter().any(|n| n.contains("concorrentes")));
    for n in 1..=3u8 {
        let t = s.telemetria.borrow();
        let f = formato::ler(&t[&u16::from(n)]).unwrap();
        assert!(f.rivais.is_empty());
        assert_eq!((f.volta, f.tempo_ms), (n, Some(80_000)));
        assert!(f.canais.rpm.iter().all(|&v| v == 9_000 + u16::from(n)));
    }
    assert_eq!(
        s.telemetria.borrow()[&2],
        ficheiro(2, 9_002, 0),
        "sem mexer"
    );
    assert!(!p.exists(), "não sobra nada no PC");
}

#[test]
fn sem_resposta_do_servidor_o_dos_outros_carros_espera_e_o_resto_segue() {
    let (d, p) = com_rivais("por-saber");
    let s = Servidor::default();
    let r = ronda_com(&d, &s, Concorrentes::PorSaber);
    assert_eq!((r.linhas, r.ficheiros, r.quadros, r.fora), (3, 1, 0, 0));
    assert_eq!(por_enviar(&p), [1, 3]);
    assert!(p.join(QUADRO).is_file());
    s.nomes();
    // Outra ronda não pede nada, e nada se perde.
    let r = ronda_com(&d, &s, Concorrentes::PorSaber);
    assert_eq!(r, ResumoExtras::default());
    assert!(s.nomes().is_empty());
    // Afinal quer: vai tudo como estava.
    let r = ronda_com(&d, &s, Concorrentes::Sim);
    assert_eq!((r.ficheiros, r.quadros, r.sem_concorrentes), (2, 1, 0));
    assert_eq!(s.telemetria.borrow()[&3], ficheiro(3, 9_003, 4));
    assert!(!p.exists());
}

#[test]
fn desligado_um_ficheiro_que_nao_se_le_ou_so_com_rivais_fica_de_fora() {
    let d = nova_fila("ilegivel");
    let p = guardar_sessao(&d, "s1", UID, &sessao()).unwrap();
    por(&p, 1, 1);
    guardar_volta(&p, &meta(2), &[2]).unwrap();
    guardar_extras(&p, 2, Some(&carro(2)), Some(&ficheiro(2, 0, 1))).unwrap();
    let s = Servidor::default();
    // Sem resposta esperam os dois.
    assert_eq!(ronda_com(&d, &s, Concorrentes::PorSaber).fora, 0);
    assert_eq!(por_enviar(&p), [1, 2]);
    let r = ronda_com(&d, &s, Concorrentes::Nao);
    assert_eq!((r.ficheiros, r.fora), (0, 2));
    assert_eq!(s.carros.borrow().len(), 2, "os números do piloto foram");
    assert!(s.telemetria.borrow().is_empty() && por_enviar(&p).is_empty());
}

#[test]
fn o_servidor_que_recusa_o_quadro_nao_o_volta_a_receber() {
    // Desligou-se entre a pergunta e o envio: a segunda fechadura é do servidor.
    let (d, p) = com_rivais("recusa");
    let s = Servidor::default();
    let nao = r#"{"code":"42501"}"#.to_string();
    *s.forcar.borrow_mut() = vec![("POST sessao_concorrentes 0", Ok((403, nao)), false)];
    let r = ronda(&d, &s);
    assert_eq!((r.ficheiros, r.quadros, r.fora), (3, 0, 1));
    assert!(!p.exists());
}

#[test]
fn so_um_sim_do_servidor_liga_os_outros_carros() {
    struct Responde(Res);
    impl Transport for Responde {
        fn enviar(&self, p: &Pedido<'_>) -> Res {
            assert_eq!(p.metodo, "POST");
            assert_eq!(
                p.url,
                "https://abc.supabase.co/rest/v1/rpc/extras_concorrentes"
            );
            assert_eq!((p.bearer, p.corpo), (Some("t"), &b"{}"[..]));
            self.0.clone()
        }
    }
    let pergunta = |r: Result<(u16, &str), &str>| {
        let r = r.map(|(c, b)| (c, b.to_string())).map_err(str::to_string);
        concorrentes_ligados(&cfg(), &Responde(r), "t")
    };
    assert_eq!(pergunta(Ok((200, "true"))), Ok(true));
    for nao in [
        (200, "false"),
        (200, "null"),
        (200, r#""true""#),
        (200, "[true]"),
        (200, "1"),
        (404, r#"{"code":"PGRST202"}"#),
        (400, "true"),
        (403, ""),
    ] {
        assert_eq!(pergunta(Ok(nao)), Ok(false), "{nao:?}");
    }
    assert_eq!(pergunta(Ok((401, "")),), Err(Falha::Expirada));
    for falha in [
        Ok((503, "true")),
        Ok((429, "")),
        Ok((200, "<html>")),
        Err("rede"),
    ] {
        assert!(matches!(pergunta(falha), Err(Falha::Passageira(_))));
    }
}
