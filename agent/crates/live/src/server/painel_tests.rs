//! Painel "Pneus e condições" e avisos no servidor: ficheiros da página, eventos à parte e textos.
use super::*;
use crate::aviso::{FormatoErrado, SemOuvido};
use crate::painel::{Combustivel, Painel};
use std::io::{BufRead, BufReader};

fn start(lan: bool) -> (LiveServer, Arc<LiveHub>) {
    let hub = LiveHub::new();
    let s = LiveServer::start(
        LiveConfig {
            port: 0,
            lan,
            hz: 50,
            ..Default::default()
        },
        hub.clone(),
    )
    .expect("arranca");
    (s, hub)
}

/// Os eventos seguintes do fluxo: (nome, JSON); os do costume não têm nome.
struct Fluxo(BufReader<TcpStream>);

impl Fluxo {
    fn abrir(s: &LiveServer) -> Self {
        let mut c = TcpStream::connect(("127.0.0.1", s.addr().port())).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(
            c,
            "GET /events HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            s.addr().port()
        )
        .unwrap();
        Self(BufReader::new(c))
    }

    fn seguinte(&mut self) -> (String, String) {
        let mut evento = String::new();
        loop {
            let mut l = String::new();
            assert!(self.0.read_line(&mut l).unwrap() > 0, "fluxo fechado");
            let l = l.trim_end();
            if let Some(e) = l.strip_prefix("event: ") {
                evento = e.to_owned();
            } else if let Some(d) = l.strip_prefix("data: ") {
                return (evento, d.to_owned());
            }
        }
    }

    fn so(&mut self, evento: &str) -> String {
        for _ in 0..200 {
            let (e, j) = self.seguinte();
            if e == evento {
                return j;
            }
        }
        panic!("não veio: {evento}");
    }

    fn painel(&mut self) -> String {
        self.so("painel")
    }
}

fn com_combustivel(decimos: i16) -> Painel {
    Painel {
        combustivel: Some(Combustivel {
            voltas_d: Some(decimos),
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn painel_vai_a_parte_e_so_quando_muda() {
    let (s, hub) = start(false);
    let mut f = Fluxo::abrir(&s);
    // Quem se liga recebe logo o estado de agora: sem dados do jogo, vazio.
    assert_eq!(f.painel(), "{}");
    hub.publish_painel(&com_combustivel(13));
    assert_eq!(f.painel(), r#"{"comb":{"voltas":1.3}}"#);
    // Sem mudanças, só passam os dados do costume, sem o painel lá dentro.
    for i in 0..10 {
        hub.publish(&LiveSnapshot {
            lap: i,
            ..Default::default()
        });
        hub.painel_vivo();
        std::thread::sleep(Duration::from_millis(30));
    }
    let mut normais = 0;
    while normais < 5 {
        let (evento, json) = f.seguinte();
        assert_ne!(evento, "painel", "repetido: {json}");
        assert!(!json.contains("\"comb\""), "{json}");
        normais += 1;
    }
    // Mudou: vai outra vez. Um segundo ecrã recebe logo o último.
    hub.publish_painel(&com_combustivel(-4));
    assert_eq!(f.painel(), r#"{"comb":{"voltas":-0.4}}"#);
    assert_eq!(Fluxo::abrir(&s).painel(), r#"{"comb":{"voltas":-0.4}}"#);
}

/// Os avisos chegam sem pacotes do jogo, uma vez por mudança, e quem se liga depois recebe o de agora.
#[test]
fn os_avisos_vao_a_parte_e_so_quando_mudam() {
    let (s, hub) = start(false);
    let mut f = Fluxo::abrir(&s);
    assert_eq!(f.so("aviso"), "{}");
    let falta = |falta| Aviso {
        sem_ouvido: Some(SemOuvido {
            id: "descarregar",
            falta,
            mb: 0,
        }),
        formato: None,
    };
    hub.publish_aviso(falta(60));
    let sessenta = r#"{"ouvido":{"id":"descarregar","falta":60,"mb":0}}"#;
    assert_eq!(f.so("aviso"), sessenta);
    assert_eq!(Fluxo::abrir(&s).so("aviso"), sessenta);
    // O mesmo não se repete; a percentagem anda com a descarga.
    hub.publish_aviso(falta(60));
    hub.publish_aviso(falta(59));
    assert!(f.so("aviso").contains("\"falta\":59"));
    hub.publish_aviso(Aviso {
        sem_ouvido: None,
        formato: Some(FormatoErrado {
            id: "jogoAntigo",
            curto: "jogoAntigoCurto",
            formato: 2024,
            jogo: 24,
        }),
    });
    assert_eq!(
        f.so("aviso"),
        r#"{"formato":{"id":"jogoAntigo","curto":"jogoAntigoCurto","formato":2024,"jogo":24}}"#
    );
    hub.publish_aviso(Aviso::default());
    assert_eq!(f.so("aviso"), "{}");
}

/// A página escreve o aviso por cima do rádio. Com o jogo no formato errado, não diz que está ligado.
#[test]
fn a_pagina_escreve_os_avisos() {
    let onde = |t: &str| INDEX_HTML.find(t).unwrap_or_else(|| panic!("falta {t}"));
    assert!(onde("<footer>") < onde("id=\"aviso\"") && onde("id=\"aviso\"") < onde("id=\"radio\""));
    for uso in [
        "addEventListener(\"aviso\"",
        "\"aviso.ouvido.\" + a.ouvido.id",
        "a.ouvido.falta",
        "a.ouvido.mb",
        "\"aviso.\" + a.formato.id",
        "a.formato.formato",
        "a.formato.jogo",
        "formatoErrado ? T(\"aviso.\" + formatoErrado",
    ] {
        assert!(APP_JS.contains(uso), "{uso}");
    }
    assert!(!APP_JS.contains("innerHTML"));
    for k in [
        "formato",
        "formatoCalado",
        "formatoCurto",
        "jogoAntigo",
        "jogoAntigoCurto",
        "ouvido.descarregar",
    ] {
        let n = TEXTOS_JS.matches(&format!("\"aviso.{k}\": \"")).count();
        assert_eq!(n, 4, "aviso.{k}");
    }
}

#[test]
fn ficheiros_do_painel_vem_com_a_pagina() {
    // Pela rede local, os ficheiros da página não pedem código (não têm dados).
    let (s, _) = start(true);
    for (path, tipo) in [("/painel.js", "javascript"), ("/painel.css", "text/css")] {
        let mut c = TcpStream::connect(("127.0.0.1", s.addr().port())).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(c, "GET {path} HTTP/1.1\r\nHost: 192.168.1.10\r\n\r\n").unwrap();
        let mut r = String::new();
        let _ = c.read_to_string(&mut r);
        assert!(r.starts_with("HTTP/1.1 200"), "{path}: {r}");
        assert!(r.contains(tipo), "{path}");
    }
    let onde = |t: &str| INDEX_HTML.find(t).unwrap_or_else(|| panic!("falta {t}"));
    // painel.js precisa dos textos e tem de existir quando app.js se liga.
    assert!(onde("src=\"textos.js\"") < onde("src=\"painel.js\""));
    assert!(onde("src=\"painel.js\"") < onde("src=\"app.js\""));
    assert!(onde("href=\"app.css\"") < onde("href=\"painel.css\""));
    // A política de segurança não deixa passar estilos nem código dentro da página, e o que
    // vem do agente só entra como texto.
    assert!(!INDEX_HTML.contains(" style=") && !INDEX_HTML.contains("<style"));
    assert!(!PAINEL_JS.contains("innerHTML") && !PAINEL_JS.contains("insertAdjacentHTML"));
    // Sem efeitos que gastem a placa gráfica de quem está a jogar.
    for efeito in ["animation", "transition", "box-shadow", "filter:"] {
        assert!(!PAINEL_CSS.contains(efeito), "{efeito}");
    }
}

/// Um aviso que aparece e desaparece não pode mexer os números: o lugar dele está na página,
/// com a palavra já escrita, e só muda se se vê ou não.
#[test]
fn os_avisos_dos_pneus_tem_lugar_reservado() {
    for (aviso, quantos) in [("gasto", 4), ("quente", 4), ("frios", 1)] {
        let com_texto: Vec<&str> = INDEX_HTML
            .split("<span ")
            .filter(|t| t.contains(&format!("data-t=\"painel.{aviso}\"")))
            .collect();
        assert_eq!(com_texto.len(), quantos, "{aviso}");
        for t in com_texto {
            let abre = &t[..t.find('>').unwrap()];
            assert!(abre.contains("class=\"aviso"), "{abre}");
            // "hidden" tira o lugar; a visibilidade não.
            assert!(!abre.contains("hidden"), "{abre}");
        }
    }
    for regra in [
        ".nome .aviso{visibility:hidden}",
        ".aviso.apagado{visibility:hidden}",
    ] {
        assert!(PAINEL_CSS.contains(regra), "{regra}");
    }
}

/// O ecrã usa o que o agente manda para dizer o que o número mede e o que falta.
#[test]
fn a_pagina_le_a_margem_e_os_jogos_sem_pneus() {
    let json = Painel {
        combustivel: Some(Combustivel {
            voltas_d: Some(13),
            margem: true,
            ..Default::default()
        }),
        sem_pneus: true,
        ..Default::default()
    }
    .to_json();
    for (chave, uso) in [("margem", "c.margem"), ("semPneus", "s.semPneus")] {
        assert!(json.contains(&format!("\"{chave}\":1")), "{json}");
        assert!(PAINEL_JS.contains(uso), "{uso}");
    }
}

#[test]
fn todos_os_textos_do_painel_existem_nas_4_linguas() {
    let mut chaves: Vec<String> = INDEX_HTML
        .split("data-t=\"painel.")
        .skip(1)
        .map(|r| r[..r.find('"').unwrap()].to_owned())
        .collect();
    assert!(chaves.len() > 20, "{chaves:?}");
    // Os que o painel.js pede pelo nome: T("…"). Os que acabam em "." levam o código do jogo.
    let pedidos: Vec<&str> = PAINEL_JS
        .split("T(\"")
        .skip(1)
        .map(|r| &r[..r.find('"').unwrap()])
        .collect();
    assert!(pedidos.contains(&"dano.") && pedidos.contains(&"composto."));
    chaves.extend(
        pedidos
            .iter()
            .filter(|k| !k.ends_with('.'))
            .map(|k| k.to_string()),
    );
    for (prefixo, codigos) in [
        (
            "composto",
            "superMacio macio medio duro seco intermedio chuva",
        ),
        (
            "ceu",
            "limpo poucasNuvens nublado chuvaFraca chuvaForte tempestade",
        ),
        ("piso", "seca humida molhada muitoMolhada"),
        ("ers", "nenhum medio voltaRapida boost"),
        (
            "dano",
            "motorAvaria drs ers asaEsq asaDir asaTras fundo difusor lateral caixa motor travoes bolhas",
        ),
    ] {
        chaves.extend(codigos.split(' ').map(|c| format!("{prefixo}.{c}")));
    }
    for k in chaves {
        let n = TEXTOS_JS.matches(&format!("\"painel.{k}\": \"")).count();
        assert_eq!(n, LINGUAS.len(), "painel.{k}");
        assert!(
            !TEXTOS_JS.contains(&format!("\"painel.{k}\": \"\"")),
            "{k} vazio"
        );
    }
}
