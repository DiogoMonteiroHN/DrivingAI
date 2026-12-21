use super::*;
use std::io::{BufRead, BufReader};

fn start(lan: bool) -> (LiveServer, Arc<LiveHub>) {
    let hub = LiveHub::new();
    let s = LiveServer::start(
        LiveConfig {
            port: 0,
            lan,
            hz: 50,
            max_clients: 2,
            ..Default::default()
        },
        hub.clone(),
    )
    .expect("arranca");
    (s, hub)
}

fn raw(addr: SocketAddr, req: &str) -> String {
    let mut c = TcpStream::connect(("127.0.0.1", addr.port())).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    c.write_all(req.as_bytes()).unwrap();
    let mut out = Vec::new();
    let _ = c.read_to_end(&mut out);
    String::from_utf8_lossy(&out).into_owned()
}

fn get(addr: SocketAddr, path: &str) -> String {
    raw(
        addr,
        &format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            addr.port()
        ),
    )
}

#[test]
fn listens_only_on_localhost_by_default() {
    let (s, _) = start(false);
    assert!(s.addr().ip().is_loopback());
    assert_eq!(s.pairing_code(), None);
}

#[test]
fn serves_page_with_security_headers() {
    let (s, _) = start(false);
    let r = get(s.addr(), "/");
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    assert!(r.contains("Content-Security-Policy: default-src 'none'"));
    assert!(r.contains("X-Frame-Options: DENY"));
    assert!(r.contains("<canvas"));
    assert!(get(s.addr(), "/app.js").contains("EventSource"));
    assert!(get(s.addr(), "/app.css").contains("--bg"));
    assert!(get(s.addr(), "/../etc/passwd").starts_with("HTTP/1.1 404"));
    assert!(get(s.addr(), "/nada").starts_with("HTTP/1.1 404"));
}

#[test]
fn rejects_bad_requests() {
    let (s, _) = start(false);
    let a = s.addr();
    let post = raw(
        a,
        &format!("POST / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", a.port()),
    );
    assert!(post.starts_with("HTTP/1.1 405"));
    // Outro "Host" (ataque de DNS rebinding a partir de uma página da internet).
    let evil = raw(a, "GET / HTTP/1.1\r\nHost: evil.example:80\r\n\r\n");
    assert!(evil.starts_with("HTTP/1.1 403"));
    let huge = raw(
        a,
        &format!(
            "GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX: {}\r\n\r\n",
            a.port(),
            "a".repeat(20_000)
        ),
    );
    assert!(
        huge.starts_with("HTTP/1.1 431"),
        "{}",
        &huge[..huge.len().min(40)]
    );
    assert!(raw(a, "lixo\r\n\r\n").starts_with("HTTP/1.1 400"));
}

#[test]
fn streams_snapshots() {
    let (s, hub) = start(false);
    hub.publish(&LiveSnapshot {
        lap: 3,
        speed_kmh: 250.0,
        radio: "Overtake disponível.".into(),
        ..Default::default()
    });
    let mut c = TcpStream::connect(s.addr()).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    write!(
        c,
        "GET /events HTTP/1.1\r\nHost: localhost:{}\r\n\r\n",
        s.addr().port()
    )
    .unwrap();
    let mut r = BufReader::new(c);
    let mut seen = String::new();
    for _ in 0..30 {
        let mut line = String::new();
        if r.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        seen.push_str(&line);
        if line.starts_with("data: ") {
            break;
        }
    }
    assert!(seen.contains("text/event-stream"));
    assert!(
        seen.contains("\"lap\":3") && seen.contains("Overtake dispon"),
        "{seen}"
    );
}

#[test]
fn limits_the_number_of_screens() {
    let (s, _) = start(false);
    let open = |s: &LiveServer| {
        let mut c = TcpStream::connect(s.addr()).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(
            c,
            "GET /events HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            s.addr().port()
        )
        .unwrap();
        let mut b = [0u8; 12];
        c.read_exact(&mut b).unwrap();
        (c, String::from_utf8_lossy(&b).into_owned())
    };
    let (_a, ra) = open(&s);
    let (_b, rb) = open(&s);
    assert!(ra.contains("200") && rb.contains("200"));
    let (_c, rc) = open(&s);
    assert!(rc.contains("503"), "{rc}");
}

#[test]
fn lan_mode_needs_the_pairing_code() {
    let (s, _) = start(true);
    let code = s.pairing_code().expect("código").to_string();
    assert_eq!(code.len(), CODE_LEN);
    assert!(code.bytes().all(|c| CODE_ALPHABET.contains(&c)));
    assert!(s.url("192.168.1.10").ends_with(&format!("/?k={code}")));
    let a = s.addr();
    let no = raw(a, "GET / HTTP/1.1\r\nHost: 192.168.1.10\r\n\r\n");
    assert!(no.starts_with("HTTP/1.1 401"));
    let wrong = raw(
        a,
        "GET /?k=zzzzzzzzzzzz HTTP/1.1\r\nHost: 192.168.1.10\r\n\r\n",
    );
    assert!(wrong.starts_with("HTTP/1.1 401"));
    let ok = raw(
        a,
        &format!("GET /?k={code} HTTP/1.1\r\nHost: 192.168.1.10\r\n\r\n"),
    );
    assert!(ok.starts_with("HTTP/1.1 200"));
}

#[test]
fn stops_cleanly() {
    let (s, _) = start(false);
    let a = s.addr();
    s.stop();
    std::thread::sleep(Duration::from_millis(100));
    assert!(TcpStream::connect(a).is_err() || get(a, "/").is_empty());
}

#[test]
fn serves_the_track_map() {
    let (s, hub) = start(false);
    assert!(get(s.addr(), "/map").contains("{\"pts\":[],\"corners\":[]}"));
    hub.publish_map(&crate::snapshot::TrackMap {
        points: vec![(0.0, 0.0), (10.0, 5.5)],
        corners: vec![(1, 10.0, 5.5)],
        real: Vec::new(),
    });
    let r = get(s.addr(), "/map");
    assert!(r.contains("application/json"));
    assert!(
        r.contains("{\"pts\":[[0,0],[10,5.5]],\"corners\":[[1,10,5.5]]}"),
        "{r}"
    );
}

#[test]
fn lan_page_loads_its_files_without_the_code() {
    // O browser abre `/?k=CODE`, mas pede `app.js` e `app.css` sem o `?k=`.
    let (s, _) = start(true);
    let a = s.addr();
    for path in ["/app.js", "/app.css"] {
        let r = raw(
            a,
            &format!("GET {path} HTTP/1.1\r\nHost: 192.168.1.10\r\n\r\n"),
        );
        assert!(r.starts_with("HTTP/1.1 200"), "{path}: {r}");
    }
    // Os ficheiros referidos pela página são mesmo estes.
    assert!(INDEX_HTML.contains("href=\"app.css\"") && INDEX_HTML.contains("src=\"app.js\""));
    // Os dados continuam a precisar do código.
    for path in ["/map", "/events"] {
        let r = raw(
            a,
            &format!("GET {path} HTTP/1.1\r\nHost: 192.168.1.10\r\n\r\n"),
        );
        assert!(r.starts_with("HTTP/1.1 401"), "{path}: {r}");
    }
}

#[test]
fn wrong_codes_are_limited() {
    let (s, _) = start(true);
    let a = s.addr();
    let code = s.pairing_code().unwrap().to_string();
    // Pedidos sem código (ex.: o favicon do browser) não contam como tentativas.
    for _ in 0..MAX_CODE_FAILS + 5 {
        let r = raw(a, "GET /favicon.ico HTTP/1.1\r\nHost: 192.168.1.10\r\n\r\n");
        assert!(r.starts_with("HTTP/1.1 404"), "{r}");
        let r = raw(a, "GET /events HTTP/1.1\r\nHost: 192.168.1.10\r\n\r\n");
        assert!(r.starts_with("HTTP/1.1 401"), "{r}");
    }
    let r = raw(
        a,
        &format!("GET /map?k={code} HTTP/1.1\r\nHost: 192.168.1.10\r\n\r\n"),
    );
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    for _ in 0..MAX_CODE_FAILS {
        let r = raw(a, "GET /?k=errado HTTP/1.1\r\nHost: 192.168.1.10\r\n\r\n");
        assert!(r.starts_with("HTTP/1.1 401"), "{r}");
    }
    // Bloqueado: nem o código certo passa durante um minuto.
    let r = raw(
        a,
        &format!("GET /?k={code} HTTP/1.1\r\nHost: 192.168.1.10\r\n\r\n"),
    );
    assert!(r.starts_with("HTTP/1.1 429"), "{r}");
}

#[test]
fn refuses_requests_from_other_sites() {
    let (s, _) = start(false);
    let a = s.addr();
    let p = a.port();
    let evil = raw(
        a,
        &format!(
            "GET /events HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\nOrigin: https://mau.example\r\n\r\n"
        ),
    );
    assert!(evil.starts_with("HTTP/1.1 403"), "{evil}");
    let cross = raw(
        a,
        &format!("GET /map HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\nSec-Fetch-Site: cross-site\r\n\r\n"),
    );
    assert!(cross.starts_with("HTTP/1.1 403"), "{cross}");
    // Abrir a página por um link vindo de outro site (ex.: uma mensagem) é permitido…
    let link = raw(
        a,
        &format!(
            "GET / HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\nSec-Fetch-Site: cross-site\r\nSec-Fetch-Mode: navigate\r\n\r\n"
        ),
    );
    assert!(link.starts_with("HTTP/1.1 200"), "{link}");
    // …mas não pedir os dados a partir de outro site, nem como "navegação".
    let data = raw(
        a,
        &format!(
            "GET /events HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\nSec-Fetch-Site: cross-site\r\nSec-Fetch-Mode: navigate\r\n\r\n"
        ),
    );
    assert!(data.starts_with("HTTP/1.1 403"), "{data}");
    let same = raw(
        a,
        &format!(
            "GET /map HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\nOrigin: http://127.0.0.1:{p}\r\nSec-Fetch-Site: same-origin\r\n\r\n"
        ),
    );
    assert!(same.starts_with("HTTP/1.1 200"), "{same}");
}

#[test]
fn limits_open_connections() {
    let (s, _) = start(false);
    let a = s.addr();
    // Ligações que não enviam nada ocupam todos os lugares…
    let idle: Vec<TcpStream> = (0..MAX_CONNECTIONS)
        .map(|_| TcpStream::connect(a).unwrap())
        .collect();
    std::thread::sleep(Duration::from_millis(200));
    // …e a seguinte é fechada logo, sem resposta.
    assert!(get(a, "/").is_empty());
    drop(idle);
    std::thread::sleep(Duration::from_millis(300));
    assert!(get(a, "/").starts_with("HTTP/1.1 200"));
}

#[test]
fn ecra_na_lingua_da_voz() {
    // A página leva o `lang` pedido; uma língua desconhecida fica em PT-PT.
    assert!(super::index_html("en-GB").contains("<html lang=\"en-GB\">"));
    assert!(super::index_html("es-ES").contains("<html lang=\"es-ES\">"));
    assert!(super::index_html("fr-FR").contains("<html lang=\"pt-PT\">"));
    assert!(super::index_html("en-GB\"><script>").contains("<html lang=\"pt-PT\">"));
    // Os textos das 4 línguas vêm com o agente (sem rede).
    for l in super::LINGUAS {
        assert!(super::TEXTOS_JS.contains(&format!("\"{l}\"")), "{l}");
    }
}
