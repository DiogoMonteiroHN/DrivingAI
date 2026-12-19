//! Servidor HTTP mínimo (só biblioteca padrão) para o ecrã ao vivo.
//!
//! - Por defeito escuta **só em 127.0.0.1** (o próprio PC). O modo "tablet/telemóvel"
//!   (rede local) tem de ser ligado à mão e exige um código de emparelhamento.
//! - Só `GET` de 5 caminhos: `/`, `/app.js`, `/app.css`, `/map` (mapa da pista) e
//!   `/events` (fluxo de dados).
//! - Pedidos grandes, lentos ou estranhos são recusados; número de ecrãs limitado.
//! - Os dados vão por Server-Sent Events a 20–30 atualizações por segundo.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::snapshot::LiveSnapshot;

const INDEX_HTML: &str = include_str!("../assets/index.html");
const APP_JS: &str = include_str!("../assets/app.js");
const APP_CSS: &str = include_str!("../assets/app.css");

/// Tamanho máximo do pedido HTTP (cabeçalhos).
const MAX_REQUEST: usize = 8 * 1024;
/// Tempo máximo para o browser enviar o pedido.
const READ_TIMEOUT: Duration = Duration::from_secs(3);
/// Comentário de "ainda aqui" no fluxo, para o browser não fechar a ligação.
const HEARTBEAT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone)]
pub struct LiveConfig {
    /// Porta (0 = escolhida pelo sistema, útil nos testes).
    pub port: u16,
    /// Rede local (tablet/telemóvel). Desligado por defeito.
    pub lan: bool,
    /// Atualizações por segundo (limitado a 5–60).
    pub hz: u32,
    /// Máximo de ecrãs ligados ao mesmo tempo.
    pub max_clients: usize,
}

impl Default for LiveConfig {
    fn default() -> Self {
        Self {
            port: 20_780,
            lan: false,
            hz: crate::DEFAULT_LIVE_HZ,
            max_clients: 4,
        }
    }
}

/// Onde o agente publica o último instante para os ecrãs.
#[derive(Debug, Default)]
pub struct LiveHub {
    latest: Mutex<(u64, Arc<str>)>,
    map: Mutex<Arc<str>>,
}

impl LiveHub {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            latest: Mutex::new((0, Arc::from("{}"))),
            map: Mutex::new(Arc::from("{\"pts\":[],\"corners\":[]}")),
        })
    }

    /// Publica um novo instante (barato: só guarda o JSON).
    pub fn publish(&self, s: &LiveSnapshot) {
        let json: Arc<str> = Arc::from(s.to_json());
        if let Ok(mut l) = self.latest.lock() {
            l.0 = l.0.wrapping_add(1);
            l.1 = json;
        }
    }

    /// Publica um mapa novo da pista (raro: quando há uma volta de referência nova).
    pub fn publish_map(&self, map: &crate::snapshot::TrackMap) {
        if let Ok(mut m) = self.map.lock() {
            *m = Arc::from(map.to_json());
        }
    }

    fn map_json(&self) -> Arc<str> {
        self.map
            .lock()
            .map(|m| m.clone())
            .unwrap_or_else(|_| Arc::from("{}"))
    }

    fn get(&self) -> (u64, Arc<str>) {
        self.latest
            .lock()
            .map(|l| (l.0, l.1.clone()))
            .unwrap_or((0, Arc::from("{}")))
    }
}

pub struct LiveServer {
    addr: SocketAddr,
    code: Option<String>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl LiveServer {
    /// Arranca o servidor numa thread própria.
    pub fn start(config: LiveConfig, hub: Arc<LiveHub>) -> io::Result<Self> {
        let ip = if config.lan {
            std::net::Ipv4Addr::UNSPECIFIED
        } else {
            std::net::Ipv4Addr::LOCALHOST
        };
        let listener = TcpListener::bind((ip, config.port))?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let code = config.lan.then(pairing_code);
        let stop = Arc::new(AtomicBool::new(false));
        let ctx = Arc::new(Ctx {
            hub,
            code: code.clone(),
            port: addr.port(),
            lan: config.lan,
            interval: Duration::from_millis(1000 / u64::from(config.hz.clamp(5, 60))),
            max_clients: config.max_clients.max(1),
            clients: AtomicUsize::new(0),
            stop: stop.clone(),
        });
        let thread = thread::Builder::new()
            .name("ao-vivo".into())
            .spawn(move || accept_loop(listener, ctx))?;
        Ok(Self {
            addr,
            code,
            stop,
            thread: Some(thread),
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Código de emparelhamento (só no modo rede local).
    pub fn pairing_code(&self) -> Option<&str> {
        self.code.as_deref()
    }

    /// Endereço para abrir no browser (com o código, no modo rede local).
    pub fn url(&self, host: &str) -> String {
        match &self.code {
            Some(c) => format!("http://{host}:{}/?k={c}", self.addr.port()),
            None => format!("http://127.0.0.1:{}/", self.addr.port()),
        }
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for LiveServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct Ctx {
    hub: Arc<LiveHub>,
    code: Option<String>,
    port: u16,
    lan: bool,
    interval: Duration,
    max_clients: usize,
    clients: AtomicUsize,
    stop: Arc<AtomicBool>,
}

fn accept_loop(listener: TcpListener, ctx: Arc<Ctx>) {
    while !ctx.stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let ctx = ctx.clone();
                let _ = thread::Builder::new()
                    .name("ao-vivo-ecra".into())
                    .spawn(move || {
                        let _ = handle(stream, &ctx);
                    });
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(25));
            }
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// Liberta o lugar do ecrã quando a ligação termina.
struct Slot<'a>(&'a AtomicUsize);
impl Drop for Slot<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn handle(mut s: TcpStream, ctx: &Ctx) -> io::Result<()> {
    s.set_nonblocking(false)?;
    s.set_read_timeout(Some(READ_TIMEOUT))?;
    s.set_write_timeout(Some(Duration::from_secs(5)))?;
    let req = match read_request(&mut s) {
        Ok(r) => r,
        Err(status) => return respond(&mut s, status, "text/plain", ""),
    };
    let (method, target, host) = match parse(&req) {
        Some(p) => p,
        None => return respond(&mut s, 400, "text/plain", ""),
    };
    if method != "GET" {
        return respond(&mut s, 405, "text/plain", "");
    }
    // Contra "DNS rebinding": no modo local só aceita pedidos dirigidos ao próprio PC.
    if !ctx.lan && !local_host_ok(&host, ctx.port) {
        return respond(&mut s, 403, "text/plain", "");
    }
    let (path, query) = target.split_once('?').unwrap_or((target.as_str(), ""));
    if let Some(code) = &ctx.code
        && !query_has_code(query, code)
    {
        return respond(
            &mut s,
            401,
            "text/plain; charset=utf-8",
            "Código em falta ou errado.",
        );
    }
    match path {
        "/" => respond(&mut s, 200, "text/html; charset=utf-8", INDEX_HTML),
        "/app.js" => respond(&mut s, 200, "text/javascript; charset=utf-8", APP_JS),
        "/app.css" => respond(&mut s, 200, "text/css; charset=utf-8", APP_CSS),
        "/map" => {
            let map = ctx.hub.map_json();
            respond(&mut s, 200, "application/json", &map)
        }
        "/events" => {
            if ctx.clients.fetch_add(1, Ordering::SeqCst) >= ctx.max_clients {
                ctx.clients.fetch_sub(1, Ordering::SeqCst);
                return respond(&mut s, 503, "text/plain", "");
            }
            let _slot = Slot(&ctx.clients);
            stream_events(&mut s, ctx)
        }
        _ => respond(&mut s, 404, "text/plain", ""),
    }
}

fn read_request(s: &mut TcpStream) -> Result<String, u16> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    let start = Instant::now();
    loop {
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
        if buf.len() >= MAX_REQUEST {
            return Err(431);
        }
        if start.elapsed() > READ_TIMEOUT {
            return Err(408);
        }
        match s.read(&mut chunk) {
            Ok(0) => return Err(400),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(_) => return Err(408),
        }
    }
    String::from_utf8(buf).map_err(|_| 400)
}

fn parse(req: &str) -> Option<(String, String, String)> {
    let mut lines = req.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let target = first.next()?.to_string();
    if !first.next()?.starts_with("HTTP/1.") || target.len() > 512 || !target.starts_with('/') {
        return None;
    }
    let host = lines
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case("host"))
        .map(|(_, v)| v.trim().to_ascii_lowercase())
        .unwrap_or_default();
    Some((method, target, host))
}

fn local_host_ok(host: &str, port: u16) -> bool {
    [
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
        format!("[::1]:{port}"),
    ]
    .iter()
    .any(|h| h == host)
}

fn query_has_code(query: &str, code: &str) -> bool {
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .any(|(k, v)| k == "k" && constant_eq(v.as_bytes(), code.as_bytes()))
}

/// Comparação sem atalhos (não revela por tempos quantos dígitos estão certos).
fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Código de 8 dígitos, a partir da aleatoriedade do sistema (via `RandomState`).
fn pairing_code() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut h = RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
    );
    format!("{:08}", h.finish() % 100_000_000)
}

const SECURITY_HEADERS: &str = "X-Content-Type-Options: nosniff\r\n\
Referrer-Policy: no-referrer\r\n\
X-Frame-Options: DENY\r\n\
Cache-Control: no-store\r\n\
Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n";

fn respond(s: &mut TcpStream, status: u16, ctype: &str, body: &str) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        431 => "Request Header Fields Too Large",
        _ => "Service Unavailable",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\n{SECURITY_HEADERS}Connection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes())?;
    s.write_all(body.as_bytes())?;
    s.flush()
}

fn stream_events(s: &mut TcpStream, ctx: &Ctx) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n{SECURITY_HEADERS}Connection: keep-alive\r\n\r\nretry: 1000\n\n"
    );
    s.write_all(head.as_bytes())?;
    let mut last_version = u64::MAX;
    let mut last_beat = Instant::now();
    while !ctx.stop.load(Ordering::SeqCst) {
        let (v, json) = ctx.hub.get();
        if v != last_version {
            last_version = v;
            s.write_all(b"data: ")?;
            s.write_all(json.as_bytes())?;
            s.write_all(b"\n\n")?;
            s.flush()?;
            last_beat = Instant::now();
        } else if last_beat.elapsed() >= HEARTBEAT {
            s.write_all(b": ok\n\n")?;
            s.flush()?;
            last_beat = Instant::now();
        }
        thread::sleep(ctx.interval);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
