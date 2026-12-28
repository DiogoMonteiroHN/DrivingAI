//! Servidor HTTP mínimo (só biblioteca padrão) para o ecrã ao vivo.
//!
//! - Por defeito escuta **só em 127.0.0.1** (o próprio PC). O modo "tablet/telemóvel"
//!   (rede local) tem de ser ligado à mão e exige um código de emparelhamento.
//! - Só `GET` dos ficheiros da página (`/`, `/app.js`, `/painel.js`, `/textos.js`,
//!   `/app.css`, `/painel.css`), de `/map` (mapa da pista) e de `/events` (fluxo de dados).
//! - Pedidos grandes, lentos ou estranhos são recusados; número de ecrãs e de ligações
//!   limitado; pedidos vindos de outros sites recusados; tentativas de código limitadas.
//! - Os dados vão por Server-Sent Events a 20–30 atualizações por segundo; os pneus e as
//!   condições vão no evento `painel`, e os avisos no evento `aviso`, só quando mudam (ver
//!   [`crate::painel`] e [`crate::aviso`]).

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::aviso::{Avisado, Aviso};
use crate::painel::{Painel, Publicado};
use crate::snapshot::LiveSnapshot;

const INDEX_HTML: &str = include_str!("../assets/index.html");
const APP_JS: &str = include_str!("../assets/app.js");
const APP_CSS: &str = include_str!("../assets/app.css");
/// Painel "Pneus e condições".
const PAINEL_JS: &str = include_str!("../assets/painel.js");
const PAINEL_CSS: &str = include_str!("../assets/painel.css");
/// Textos do ecrã nas 4 línguas (gerado por `scripts/textos-app.py`).
const TEXTOS_JS: &str = include_str!("../assets/textos.js");
/// Línguas do ecrã (as da voz); outra qualquer fica em PT-PT.
const LINGUAS: [&str; 4] = ["pt-PT", "pt-BR", "es-ES", "en-GB"];

/// A página na língua pedida: só muda o `lang` do `<html>` (o `app.js` escolhe os textos por
/// ele). Uma língua desconhecida fica em PT-PT.
fn index_html(lingua: &str) -> String {
    let l = LINGUAS
        .iter()
        .find(|x| **x == lingua)
        .copied()
        .unwrap_or("pt-PT");
    INDEX_HTML.replacen("<html lang=\"pt-PT\">", &format!("<html lang=\"{l}\">"), 1)
}

/// Tamanho máximo do pedido HTTP (cabeçalhos).
const MAX_REQUEST: usize = 8 * 1024;
/// Tempo máximo para o browser enviar o pedido.
const READ_TIMEOUT: Duration = Duration::from_secs(3);
/// Comentário de "ainda aqui" no fluxo, para o browser não fechar a ligação.
const HEARTBEAT: Duration = Duration::from_secs(15);
/// Ligações abertas ao mesmo tempo (pedidos + ecrãs); as que passam são fechadas logo.
const MAX_CONNECTIONS: usize = 16;
/// Pilha de cada thread de ligação (pouco: só lê um pedido e escreve respostas).
const CONN_STACK: usize = 64 * 1024;
/// Códigos errados por aparelho, numa janela de `LOCKOUT`, antes de ser bloqueado até ao
/// fim da janela. Com 60 bits de código, 20 por minuto não chegam para adivinhar; e um
/// separador antigo (código de um arranque anterior) a tentar de 30 em 30 s não bloqueia.
const MAX_CODE_FAILS: u32 = 20;
const LOCKOUT: Duration = Duration::from_secs(60);
/// Aparelhos de que se guardam tentativas falhadas (limite de memória).
const MAX_TRACKED_IPS: usize = 256;
/// Comprimento do código de emparelhamento (alfabeto de 32 símbolos: 60 bits).
const CODE_LEN: usize = 12;
/// Alfabeto do código: minúsculas e algarismos sem 0/o e 1/l, para se ler sem enganos.
const CODE_ALPHABET: &[u8; 32] = b"23456789abcdefghijkmnpqrstuvwxyz";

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
    /// Língua dos textos do ecrã (a da voz): "pt-PT", "pt-BR", "es-ES" ou "en-GB".
    pub lingua: String,
}

impl Default for LiveConfig {
    fn default() -> Self {
        Self {
            port: 20_780,
            lan: false,
            hz: crate::DEFAULT_LIVE_HZ,
            max_clients: 4,
            lingua: "pt-PT".into(),
        }
    }
}

/// Onde o agente publica o último instante para os ecrãs.
#[derive(Debug, Default)]
pub struct LiveHub {
    latest: Mutex<(u64, Arc<str>)>,
    map: Mutex<Arc<str>>,
    painel: Mutex<Publicado>,
    aviso: Mutex<Avisado>,
}

impl LiveHub {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            latest: Mutex::new((0, Arc::from("{}"))),
            map: Mutex::new(Arc::from("{\"pts\":[],\"corners\":[]}")),
            painel: Mutex::new(Publicado::default()),
            aviso: Mutex::new(Avisado::default()),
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

    /// Publica os pneus e as condições (só quando mudam).
    pub fn publish_painel(&self, p: &Painel) {
        if let Ok(mut m) = self.painel.lock() {
            m.publicar(p, Instant::now());
        }
    }

    /// Nada mudou no painel, mas o jogo continua a mandar dados (senão fica vazio passado
    /// [`crate::painel::SEM_SINAL`]).
    pub fn painel_vivo(&self) {
        if let Ok(mut m) = self.painel.lock() {
            m.vivo(Instant::now());
        }
    }

    /// (versão, JSON) do painel que os ecrãs recebem agora.
    pub fn painel_json(&self) -> (u64, Arc<str>) {
        self.painel
            .lock()
            .map(|m| m.ler(Instant::now()))
            .unwrap_or((0, Arc::from("{}")))
    }

    /// Diz ao ecrã o que há para avisar (nada: apaga o que lá estava). Pode repetir-se: só segue
    /// quando muda.
    pub fn publish_aviso(&self, a: Aviso) {
        if let Ok(mut m) = self.aviso.lock() {
            m.publicar(a);
        }
    }

    /// (versão, JSON) do aviso que os ecrãs recebem agora.
    pub fn aviso_json(&self) -> (u64, Arc<str>) {
        self.aviso
            .lock()
            .map(|m| m.ler())
            .unwrap_or((0, Arc::from("{}")))
    }

    /// O mapa publicado, em JSON (o que o ecrã recebe em `/map`).
    pub fn map_json(&self) -> Arc<str> {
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
            index_html: index_html(&config.lingua),
            code: code.clone(),
            port: addr.port(),
            lan: config.lan,
            interval: Duration::from_millis(1000 / u64::from(config.hz.clamp(5, 60))),
            max_clients: config.max_clients.max(1),
            clients: AtomicUsize::new(0),
            connections: AtomicUsize::new(0),
            fails: Mutex::new(HashMap::new()),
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
    /// A página já com a língua do ecrã.
    index_html: String,
    code: Option<String>,
    port: u16,
    lan: bool,
    interval: Duration,
    max_clients: usize,
    clients: AtomicUsize,
    /// Ligações a ser tratadas agora (todas as threads de ligação).
    connections: AtomicUsize,
    /// Códigos errados por aparelho: (quantos, início da janela).
    fails: Mutex<HashMap<IpAddr, (u32, Instant)>>,
    stop: Arc<AtomicBool>,
}

impl Ctx {
    /// Está bloqueado por ter errado o código demasiadas vezes?
    fn locked_out(&self, ip: IpAddr) -> bool {
        let Ok(mut f) = self.fails.lock() else {
            return true;
        };
        match f.get(&ip) {
            Some(&(_, since)) if since.elapsed() >= LOCKOUT => {
                f.remove(&ip);
                false
            }
            Some(&(n, _)) => n >= MAX_CODE_FAILS,
            None => false,
        }
    }

    fn code_failed(&self, ip: IpAddr) {
        if let Ok(mut f) = self.fails.lock() {
            if f.len() >= MAX_TRACKED_IPS && !f.contains_key(&ip) {
                f.retain(|_, (_, since)| since.elapsed() < LOCKOUT);
                // Ainda cheio: esquece o registo mais antigo para dar lugar a este.
                if f.len() >= MAX_TRACKED_IPS
                    && let Some(oldest) = f.iter().min_by_key(|(_, (_, t))| *t).map(|(k, _)| *k)
                {
                    f.remove(&oldest);
                }
            }
            let e = f.entry(ip).or_insert((0, Instant::now()));
            if e.1.elapsed() >= LOCKOUT {
                *e = (0, Instant::now());
            }
            e.0 = e.0.saturating_add(1);
        }
    }
}

fn accept_loop(listener: TcpListener, ctx: Arc<Ctx>) {
    while !ctx.stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, peer)) => {
                if ctx.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                    ctx.connections.fetch_sub(1, Ordering::SeqCst);
                    drop(stream);
                    continue;
                }
                let ctx2 = ctx.clone();
                let spawned = thread::Builder::new()
                    .name("ao-vivo-ecra".into())
                    .stack_size(CONN_STACK)
                    .spawn(move || {
                        let _conn = Slot(&ctx2.connections);
                        let _ = handle(stream, peer.ip(), &ctx2);
                    });
                if spawned.is_err() {
                    ctx.connections.fetch_sub(1, Ordering::SeqCst);
                }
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

fn handle(mut s: TcpStream, peer: IpAddr, ctx: &Ctx) -> io::Result<()> {
    s.set_nonblocking(false)?;
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(READ_TIMEOUT))?;
    s.set_write_timeout(Some(Duration::from_secs(5)))?;
    let req = match read_request(&mut s) {
        Ok(r) => r,
        Err(status) => return respond(&mut s, status, "text/plain", ""),
    };
    let Some(req) = parse(&req) else {
        return respond(&mut s, 400, "text/plain", "");
    };
    let Request {
        method,
        target,
        host,
        cross_site,
        navigate,
    } = req;
    if method != "GET" {
        return respond(&mut s, 405, "text/plain", "");
    }
    // Contra "DNS rebinding": no modo local só aceita pedidos dirigidos ao próprio PC.
    if !ctx.lan && !local_host_ok(&host, ctx.port) {
        return respond(&mut s, 403, "text/plain", "");
    }
    let (path, query) = target.split_once('?').unwrap_or((target.as_str(), ""));
    // Páginas de outros sites abertas no mesmo browser não usam este servidor. Abrir a
    // página por um link (ex.: mandado a si próprio por mensagem) é permitido: a página não
    // pode ser embutida noutro site (X-Frame-Options, frame-ancestors).
    if cross_site && !(navigate && path == "/") {
        return respond(&mut s, 403, "text/plain", "");
    }
    if !matches!(
        path,
        "/" | "/app.js"
            | "/app.css"
            | "/painel.js"
            | "/painel.css"
            | "/textos.js"
            | "/map"
            | "/events"
    ) {
        // Antes do código: um pedido do browser como `/favicon.ico` não conta como tentativa.
        return respond(&mut s, 404, "text/plain", "");
    }
    // Os ficheiros estáticos não têm dados: o browser pede-os sem o `?k=` da página.
    let is_static = matches!(
        path,
        "/app.js" | "/app.css" | "/painel.js" | "/painel.css" | "/textos.js"
    );
    if let Some(code) = &ctx.code
        && !is_static
    {
        if ctx.locked_out(peer) {
            return respond(
                &mut s,
                429,
                "text/plain; charset=utf-8",
                "Demasiadas tentativas. Espera um minuto.",
            );
        }
        if !query_has_code(query, code) {
            // Só conta como tentativa um código errado (não a falta dele).
            if query_has_key(query) {
                ctx.code_failed(peer);
            }
            return respond(
                &mut s,
                401,
                "text/plain; charset=utf-8",
                "Código em falta ou errado.",
            );
        }
    }
    match path {
        "/" => respond(&mut s, 200, "text/html; charset=utf-8", &ctx.index_html),
        "/textos.js" => respond(&mut s, 200, "text/javascript; charset=utf-8", TEXTOS_JS),
        "/app.js" => respond(&mut s, 200, "text/javascript; charset=utf-8", APP_JS),
        "/app.css" => respond(&mut s, 200, "text/css; charset=utf-8", APP_CSS),
        "/painel.js" => respond(&mut s, 200, "text/javascript; charset=utf-8", PAINEL_JS),
        "/painel.css" => respond(&mut s, 200, "text/css; charset=utf-8", PAINEL_CSS),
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

struct Request {
    method: String,
    target: String,
    host: String,
    /// O pedido vem de uma página de outro site (`Origin` diferente ou
    /// `Sec-Fetch-Site: cross-site`).
    cross_site: bool,
    /// É a abertura de uma página (`Sec-Fetch-Mode: navigate`), não um pedido de dados.
    navigate: bool,
}

fn parse(req: &str) -> Option<Request> {
    let mut lines = req.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let target = first.next()?.to_string();
    if !first.next()?.starts_with("HTTP/1.") || target.len() > 512 || !target.starts_with('/') {
        return None;
    }
    let mut host = String::new();
    let mut origin = None;
    let mut fetch_site = None;
    let mut fetch_mode = None;
    for (k, v) in lines.filter_map(|l| l.split_once(':')) {
        let v = v.trim().to_ascii_lowercase();
        if k.eq_ignore_ascii_case("host") {
            host = v;
        } else if k.eq_ignore_ascii_case("origin") {
            origin = Some(v);
        } else if k.eq_ignore_ascii_case("sec-fetch-site") {
            fetch_site = Some(v);
        } else if k.eq_ignore_ascii_case("sec-fetch-mode") {
            fetch_mode = Some(v);
        }
    }
    let cross_site = fetch_site.as_deref() == Some("cross-site")
        || origin.is_some_and(|o| o != format!("http://{host}"));
    Some(Request {
        method,
        target,
        host,
        cross_site,
        navigate: fetch_mode.as_deref() == Some("navigate"),
    })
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

fn query_has_key(query: &str) -> bool {
    query.split('&').any(|kv| kv == "k" || kv.starts_with("k="))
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

/// Código de 12 símbolos (60 bits), a partir da aleatoriedade do sistema: cada
/// `RandomState` novo tem chaves tiradas do sistema operativo (com a hora à mistura).
fn pairing_code() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut bits: u128 = 0;
    for i in 0..2u8 {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(now);
        h.write_u8(i);
        bits = (bits << 64) | u128::from(h.finish());
    }
    (0..CODE_LEN)
        .map(|i| char::from(CODE_ALPHABET[((bits >> (5 * i)) & 31) as usize]))
        .collect()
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
        429 => "Too Many Requests",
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
    let mut last_painel = u64::MAX;
    let mut last_aviso = u64::MAX;
    let mut last_beat = Instant::now();
    let mut msg = Vec::with_capacity(4096);
    while !ctx.stop.load(Ordering::SeqCst) {
        let (v, json) = ctx.hub.get();
        if v != last_version {
            last_version = v;
            // Uma só escrita por mensagem (com TCP_NODELAY): sem atrasos de Nagle.
            msg.clear();
            msg.extend_from_slice(b"data: ");
            msg.extend_from_slice(json.as_bytes());
            msg.extend_from_slice(b"\n\n");
            s.write_all(&msg)?;
            s.flush()?;
            last_beat = Instant::now();
        } else if last_beat.elapsed() >= HEARTBEAT {
            s.write_all(b": ok\n\n")?;
            s.flush()?;
            last_beat = Instant::now();
        }
        // Pneus e condições, e os avisos: uma vez ao ligar e depois só quando mudam.
        for (evento, (v, json), last) in [
            ("painel", ctx.hub.painel_json(), &mut last_painel),
            ("aviso", ctx.hub.aviso_json(), &mut last_aviso),
        ] {
            if v == *last {
                continue;
            }
            *last = v;
            msg.clear();
            msg.extend_from_slice(format!("event: {evento}\ndata: ").as_bytes());
            msg.extend_from_slice(json.as_bytes());
            msg.extend_from_slice(b"\n\n");
            s.write_all(&msg)?;
            s.flush()?;
            last_beat = Instant::now();
        }
        thread::sleep(ctx.interval);
    }
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod painel_tests;
