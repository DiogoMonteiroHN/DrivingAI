//! Registos leves e relatórios de erros (passo 13, PLANO §4.30).
//!
//! - Só **eventos e erros** (arranque, jogo ligado, sessão, volta, avisos, erros), nunca um
//!   registo por pacote de telemetria.
//! - Ficam numa **memória circular** pequena (últimos ~10 minutos, no máximo ~200 KB de
//!   memória real): o mais antigo sai quando entra o novo. Só vão para o disco quando há
//!   erro, em ficheiros de no máximo 1 MB × 3 que rodam sozinhos.
//! - **Modo diagnóstico** (desligado por defeito): regista também o detalhe durante uma
//!   sessão e desliga-se sozinho no fim dela.
//! - O **relatório de erro** leva versão, sistema, o passo onde falhou e o registo dos
//!   últimos minutos, com um identificador anónimo do PC. **Sem dados pessoais:** nomes de
//!   utilizador e de PC nos caminhos e e-mails são apagados antes de guardar.
//! - Nunca encrava a app: a limpeza é feita fora do bloqueio, um bloqueio "envenenado" é
//!   recuperado, e o registo de um encravamento (panic) nunca espera por um bloqueio.

use std::cell::Cell;
use std::collections::VecDeque;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// Tempo guardado na memória circular.
pub const KEEP_FOR: Duration = Duration::from_secs(10 * 60);
/// Memória máxima da memória circular (bytes reservados, contando cada entrada).
pub const MAX_BYTES: usize = 200 * 1024;
/// Tamanho máximo de cada ficheiro de registo em disco, e quantos se guardam.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const MAX_FILES: usize = 3;
/// Tamanho máximo de uma linha (o resto é cortado, antes de qualquer outro trabalho).
pub const MAX_LINE: usize = 500;
/// Relatórios por enviar guardados no PC (os mais antigos saem).
pub const MAX_PENDING_REPORTS: usize = 10;
/// Relatórios de encravamento por execução da app.
pub const MAX_PANIC_REPORTS: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Level {
    /// Só no modo diagnóstico.
    Debug,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    /// Milissegundos desde 1970 (UTC), só para mostrar.
    pub at_ms: u64,
    /// Relógio que só anda para a frente (ms desde o arranque): decide a idade.
    #[serde(skip)]
    pub mono_ms: u64,
    pub level: Level,
    /// Parte da app ("telemetria", "voz", "ecrã", "app"…).
    pub area: &'static str,
    pub text: String,
}

impl Entry {
    /// Memória que a entrada ocupa (o texto reservado + a própria entrada).
    fn size(&self) -> usize {
        self.text.capacity() + std::mem::size_of::<Entry>()
    }

    fn line(&self) -> String {
        format!(
            "{} {:?} [{}] {}",
            self.at_ms, self.level, self.area, self.text
        )
    }
}

#[derive(Debug, Default)]
struct Ring {
    entries: VecDeque<Entry>,
    bytes: usize,
    diagnostic: bool,
}

/// Registo da app: barato de escrever, seguro entre threads.
#[derive(Debug, Default)]
pub struct Log {
    ring: Mutex<Ring>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn mono_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Corta um texto em `max` bytes sem partir um carácter.
fn cut(mut text: String, max: usize) -> String {
    if text.len() > max {
        let at = (0..=max)
            .rev()
            .find(|i| text.is_char_boundary(*i))
            .unwrap_or(0);
        text.truncate(at);
        text.push('…');
    }
    text.shrink_to_fit();
    text
}

impl Log {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Ring> {
        // Um panic com o bloqueio na mão não desliga o registo para sempre.
        self.ring.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Liga ou desliga o modo diagnóstico (mais detalhe). [`Log::session_ended`] desliga-o.
    pub fn set_diagnostic(&self, on: bool) {
        self.lock().diagnostic = on;
    }

    pub fn diagnostic(&self) -> bool {
        self.lock().diagnostic
    }

    /// Fim da sessão de jogo: o modo diagnóstico desliga-se sozinho.
    pub fn session_ended(&self) {
        self.info("app", "fim da sessão");
        self.set_diagnostic(false);
    }

    /// Detalhe (só no modo diagnóstico): o texto só é criado se for para guardar.
    pub fn debug_with(&self, area: &'static str, text: impl FnOnce() -> String) {
        if self.diagnostic() {
            self.push(Level::Debug, area, text());
        }
    }
    pub fn debug(&self, area: &'static str, text: &str) {
        self.debug_with(area, || text.to_string());
    }
    pub fn info(&self, area: &'static str, text: impl Into<String>) {
        self.push(Level::Info, area, text.into());
    }
    pub fn warn(&self, area: &'static str, text: impl Into<String>) {
        self.push(Level::Warn, area, text.into());
    }
    pub fn error(&self, area: &'static str, text: impl Into<String>) {
        self.push(Level::Error, area, text.into());
    }

    fn push(&self, level: Level, area: &'static str, text: String) {
        let e = make_entry(now_ms(), mono_ms(), level, area, text);
        self.insert(e, false);
    }

    /// Junta uma linha com a hora dada (os testes usam isto; a idade conta por `at_ms`).
    pub fn push_at(&self, at_ms: u64, level: Level, area: &'static str, text: String) {
        let e = make_entry(at_ms, at_ms, level, area, text);
        self.insert(e, false);
    }

    /// Junta uma entrada já limpa. Com `try_only`, desiste se o bloqueio estiver ocupado
    /// (para o registo de um encravamento nunca ficar à espera).
    fn insert(&self, e: Entry, try_only: bool) -> bool {
        let mut r = if try_only {
            match self.ring.try_lock() {
                Ok(g) => g,
                Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
                Err(std::sync::TryLockError::WouldBlock) => return false,
            }
        } else {
            self.lock()
        };
        if e.level == Level::Debug && !r.diagnostic {
            return false;
        }
        let oldest_ok = e.mono_ms.saturating_sub(KEEP_FOR.as_millis() as u64);
        r.bytes += e.size();
        r.entries.push_back(e);
        while let Some(first) = r.entries.front() {
            if r.bytes > MAX_BYTES || first.mono_ms < oldest_ok {
                let size = first.size();
                r.entries.pop_front();
                r.bytes = r.bytes.saturating_sub(size);
            } else {
                break;
            }
        }
        true
    }

    /// Cópia do que está na memória (do mais antigo para o mais recente).
    pub fn snapshot(&self) -> Vec<Entry> {
        self.lock().entries.iter().cloned().collect()
    }

    /// Como [`Log::snapshot`], mas sem esperar: vazio se o bloqueio estiver ocupado.
    fn try_snapshot(&self) -> Vec<Entry> {
        match self.ring.try_lock() {
            Ok(g) => g.entries.iter().cloned().collect(),
            Err(std::sync::TryLockError::Poisoned(p)) => {
                p.into_inner().entries.iter().cloned().collect()
            }
            Err(std::sync::TryLockError::WouldBlock) => Vec::new(),
        }
    }

    /// Memória ocupada pela memória circular (bytes reservados).
    pub fn bytes(&self) -> usize {
        self.lock().bytes
    }

    /// Escreve a memória no disco (só quando há erro): `<pasta>/registo.txt`, que roda
    /// para `registo.1.txt`, `registo.2.txt` (no máximo [`MAX_FILES`] × [`MAX_FILE_BYTES`]).
    pub fn flush_to_disk(&self, dir: &Path) -> io::Result<PathBuf> {
        write_log(dir, &self.snapshot())
    }
}

fn make_entry(at_ms: u64, mono_ms: u64, level: Level, area: &'static str, text: String) -> Entry {
    // Corta primeiro (a limpeza trabalha sobre pouco texto), limpa fora do bloqueio.
    let text = cut(text, MAX_LINE * 2);
    let text = cut(redact(&text), MAX_LINE);
    Entry {
        at_ms,
        mono_ms,
        level,
        area,
        text,
    }
}

fn write_log(dir: &Path, entries: &[Entry]) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join("registo.txt");
    let mut text = String::new();
    for e in entries {
        text.push_str(&e.line());
        text.push('\n');
    }
    let current = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if current + text.len() as u64 > MAX_FILE_BYTES {
        rotate(dir)?;
    }
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;
    f.write_all(text.as_bytes())?;
    Ok(path)
}

fn rotate(dir: &Path) -> io::Result<()> {
    let name = |i: usize| {
        if i == 0 {
            dir.join("registo.txt")
        } else {
            dir.join(format!("registo.{i}.txt"))
        }
    };
    let last = name(MAX_FILES - 1);
    if last.exists() {
        fs::remove_file(&last)?;
    }
    for i in (0..MAX_FILES - 1).rev() {
        let from = name(i);
        if from.exists() {
            fs::rename(&from, name(i + 1))?;
        }
    }
    Ok(())
}

/// É separador de caminho.
fn is_sep(c: char) -> bool {
    c == '\\' || c == '/'
}

/// Fim de um nome dentro de um caminho (para além dos separadores).
fn is_stop(c: char) -> bool {
    matches!(
        c,
        '"' | '\'' | ';' | ':' | ',' | '|' | '<' | '>' | '\n' | '\r' | '\t'
    )
}

/// Pastas cujo nome a seguir é o do utilizador.
const HOME_DIRS: [&str; 3] = ["users", "home", "documents and settings"];

/// Apaga dados pessoais de uma linha:
/// - o nome do utilizador nos caminhos (`C:\Users\Nome Apelido\…`, `c:/users/…`,
///   `"C:\\Users\\…"`, `/home/…`, `/Users/…`, maiúsculas ou minúsculas);
/// - o nome do PC nos caminhos de rede (`\\PC-DO-DIOGO\…`, `\\?\UNC\PC\…`, `path=\\PC`);
/// - endereços de e-mail;
/// - endereços IP públicos (os da rede de casa ficam).
///
/// Endereços web (`https://…/home/…`) ficam como estão. Nunca rebenta: trabalha por
/// caracteres, não por posições de bytes.
pub fn redact(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = chars.iter().map(|c| c.to_ascii_lowercase()).collect();
    let n = chars.len();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < n {
        // Caminho de rede: dois ou mais `\` no início de uma palavra → nome do PC.
        let word_start = i == 0
            || chars[i - 1].is_whitespace()
            || matches!(chars[i - 1], '"' | '\'' | '(' | '=' | '[' | '<');
        if word_start && chars[i] == '\\' && chars.get(i + 1) == Some(&'\\') {
            let mut j = i;
            while j < n && is_sep(chars[j]) {
                out.push(chars[j]);
                j += 1;
            }
            // `\\?\UNC\SERVIDOR\…`: o servidor vem depois de `?\UNC\`.
            if j + 4 < n
                && matches!(chars[j], '?' | '.')
                && is_sep(chars[j + 1])
                && lower[j + 2..j + 5] == ['u', 'n', 'c']
                && chars.get(j + 5).is_some_and(|c| is_sep(*c))
            {
                for c in &chars[j..j + 5] {
                    out.push(*c);
                }
                j += 5;
                while j < n && is_sep(chars[j]) {
                    out.push(chars[j]);
                    j += 1;
                }
                let mut k = j;
                while k < n && !is_sep(chars[k]) && !is_stop(chars[k]) && !chars[k].is_whitespace()
                {
                    k += 1;
                }
                if k > j {
                    out.push('…');
                }
                i = k;
                continue;
            }
            // `\\?\C:\…` e `\\.\…` não são nomes de PC.
            if j < n && !matches!(chars[j], '?' | '.') {
                let mut k = j;
                while k < n && !is_sep(chars[k]) && !is_stop(chars[k]) && !chars[k].is_whitespace()
                {
                    k += 1;
                }
                if k > j {
                    out.push('…');
                }
                i = k;
            } else {
                i = j;
            }
            continue;
        }
        // Separador(es) + pasta de utilizadores + separador(es) → apaga o nome a seguir.
        if is_sep(chars[i])
            && !in_url(&chars, i)
            && let Some(after) = home_dir_at(&lower, i)
        {
            for c in &chars[i..after] {
                out.push(*c);
            }
            let end = name_end(&chars, after);
            if end > after {
                out.push('…');
            }
            i = end;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    // E-mails, palavra a palavra.
    let mut res = String::with_capacity(out.len());
    for w in out.split_inclusive(char::is_whitespace) {
        let (body, tail) = w.split_at(w.trim_end().len());
        res.push_str(&redact_email(body));
        res.push_str(tail);
    }
    redact_ips(&res)
}

/// Endereços IP públicos → `<ip>`. Os da rede de casa (192.168.x, 10.x, 127.x, fe80::…)
/// ficam: são os da telemetria e não identificam ninguém.
fn redact_ips(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < n {
        let boundary =
            i == 0 || !(chars[i - 1].is_alphanumeric() || matches!(chars[i - 1], '.' | ':'));
        let starts =
            chars[i].is_ascii_hexdigit() || (chars[i] == ':' && chars.get(i + 1) == Some(&':'));
        if boundary && starts {
            // Sequência mais longa de dígitos, pontos e dois pontos.
            let mut k = i;
            while k < n && (chars[k].is_ascii_hexdigit() || matches!(chars[k], '.' | ':')) {
                k += 1;
            }
            // Não pode continuar em letras (palavra normal).
            let clean_end = k == n || !chars[k].is_alphanumeric();
            if clean_end {
                let run: String = chars[i..k].iter().collect();
                if let Some(len) = public_ip_prefix(&run) {
                    out.push_str("<ip>");
                    for c in &chars[i + len..k] {
                        out.push(*c);
                    }
                    i = k;
                    continue;
                }
            }
            for c in &chars[i..k] {
                out.push(*c);
            }
            i = k.max(i + 1);
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Se `run` começa com um IP público, devolve o seu comprimento (em caracteres ASCII).
fn public_ip_prefix(run: &str) -> Option<usize> {
    // IPv4 dentro de IPv6 (`::ffff:85.240.1.2`, como o Rust escreve num socket duplo).
    if run.len() > 7 && run[..7].eq_ignore_ascii_case("::ffff:") && run[7..].contains('.') {
        return public_ip_prefix(&run[7..]).map(|n| n + 7);
    }
    // IPv4: quatro números até 255; pode vir seguido de ":porta".
    let v4_len = run.find(':').unwrap_or(run.len());
    let v4 = run[..v4_len].trim_end_matches('.');
    let parts: Vec<&str> = v4.split('.').collect();
    if parts.len() == 4
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()))
    {
        let p: Vec<u16> = parts.iter().filter_map(|x| x.parse().ok()).collect();
        if p.len() == 4 && p.iter().all(|x| *x <= 255) {
            let private = matches!(p[0], 0 | 10 | 127 | 224..)
                || (p[0] == 172 && (16..=31).contains(&p[1]))
                || (p[0] == 192 && p[1] == 168)
                || (p[0] == 169 && p[1] == 254)
                || (p[0] == 100 && (64..=127).contains(&p[1]));
            return if private { None } else { Some(v4.len()) };
        }
        return None;
    }
    // IPv6: grupos hexadecimais com "::" ou oito grupos; sem pontos.
    if run.contains('.') {
        return None;
    }
    let run = run.trim_end_matches(':');
    let groups: Vec<&str> = run.split(':').collect();
    let compressed = run.contains("::");
    let valid = groups.iter().all(|g| g.len() <= 4)
        && ((compressed && groups.len() <= 8 && run.matches("::").count() == 1)
            || (!compressed && groups.len() == 8 && groups.iter().all(|g| !g.is_empty())));
    if !valid || groups.iter().filter(|g| !g.is_empty()).count() < 2 {
        return None;
    }
    let first = groups[0].to_ascii_lowercase();
    let local = first.starts_with("fe8")
        || first.starts_with("fe9")
        || first.starts_with("fea")
        || first.starts_with("feb")
        || first.starts_with("fc")
        || first.starts_with("fd");
    if local { None } else { Some(run.len()) }
}

/// Se em `i` começa "<sep>+users<sep>+" (ou outra pasta de [`HOME_DIRS`]), devolve onde
/// começa o nome.
fn home_dir_at(lower: &[char], i: usize) -> Option<usize> {
    let mut j = i;
    while j < lower.len() && is_sep(lower[j]) {
        j += 1;
    }
    for dir in HOME_DIRS {
        let d: Vec<char> = dir.chars().collect();
        if lower.get(j..j + d.len()) == Some(&d[..]) {
            let mut k = j + d.len();
            if k < lower.len() && is_sep(lower[k]) {
                while k < lower.len() && is_sep(lower[k]) {
                    k += 1;
                }
                return Some(k);
            }
        }
    }
    None
}

/// Fim do nome que começa em `start`: o separador seguinte, ou uma pontuação de fim. Se
/// não houver separador (só palavras soltas), o nome é só a primeira palavra; com separador, é
/// tudo até ele, tenha as palavras que tiver (antes apagar a mais do que deixar parte do nome).
fn name_end(chars: &[char], start: usize) -> usize {
    let mut k = start;
    while k < chars.len() && !is_sep(chars[k]) && !is_stop(chars[k]) {
        k += 1;
    }
    let candidate = &chars[start..k];
    let words = candidate.iter().filter(|c| c.is_whitespace()).count() + 1;
    let ends_in_path = k < chars.len() && is_sep(chars[k]);
    if words > 1 && !ends_in_path {
        // "C:\Users\Diogo e voz em D:\…" → só "Diogo".
        start
            + candidate
                .iter()
                .position(|c| c.is_whitespace())
                .unwrap_or(candidate.len())
    } else {
        k
    }
}

/// A posição `i` está dentro de um endereço web (`…://…` na mesma palavra).
fn in_url(chars: &[char], i: usize) -> bool {
    let start = chars[..i]
        .iter()
        .rposition(|c| c.is_whitespace() || *c == '"')
        .map_or(0, |p| p + 1);
    let word: String = chars[start..i].iter().collect();
    word.contains("://")
}

fn redact_email(w: &str) -> String {
    let lead = w.len() - w.trim_start_matches(|c: char| !c.is_alphanumeric()).len();
    let trail = w.len() - w.trim_end_matches(|c: char| !c.is_alphanumeric()).len();
    if lead + trail >= w.len() {
        return w.to_string();
    }
    let core = &w[lead..w.len() - trail];
    if let Some((user, domain)) = core.split_once('@') {
        let tld = domain.rsplit('.').next().unwrap_or("");
        let looks_like_email = !user.is_empty()
            && domain.contains('.')
            && tld.len() >= 2
            && tld.chars().all(|c| c.is_ascii_alphabetic());
        if looks_like_email {
            return format!("{}<e-mail>{}", &w[..lead], &w[w.len() - trail..]);
        }
    }
    w.to_string()
}

static APP_VERSION: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// A versão da app, para os relatórios (este crate tem outra). Só a primeira chamada conta.
pub fn set_app_version(v: &'static str) {
    let _ = APP_VERSION.set(v);
}

fn app_version() -> &'static str {
    APP_VERSION
        .get()
        .copied()
        .unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// Relatório de erro para o Super Admin (PLANO §4.30). Sem dados pessoais.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// Identificador anónimo do PC (aleatório, guardado no PC; ver [`pc_id`]).
    pub pc_id: String,
    pub app_version: String,
    pub os: String,
    /// "erro", "encravou", "fechou sozinha", "reportado pelo piloto".
    pub kind: String,
    /// Onde falhou (ex.: "voz", "telemetria F1 25").
    pub area: String,
    pub message: String,
    /// Texto escrito pelo piloto no "Reportar problema" (sem dados pessoais: é limpo).
    pub description: Option<String>,
    pub log: Vec<Entry>,
}

impl Report {
    pub fn new(pc_id: &str, kind: &str, area: &str, message: &str, log: &Log) -> Self {
        Self::with_log(pc_id, kind, area, message, log.snapshot())
    }

    fn with_log(pc_id: &str, kind: &str, area: &str, message: &str, log: Vec<Entry>) -> Self {
        Self {
            pc_id: pc_id.to_string(),
            app_version: app_version().to_string(),
            os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            kind: kind.to_string(),
            area: area.to_string(),
            message: cut(
                redact(&cut(message.to_string(), MAX_LINE * 4)),
                MAX_LINE * 2,
            ),
            description: None,
            log,
        }
    }

    pub fn with_description(mut self, text: &str) -> Self {
        self.description = Some(cut(redact(&cut(text.to_string(), 8_000)), 4_000));
        self
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".into())
    }

    /// Guarda o relatório para enviar mais tarde: `<pasta>/relatorio-<ms>-<n>.json`.
    /// Ficam no máximo [`MAX_PENDING_REPORTS`] (os mais antigos saem).
    pub fn save_pending(&self, dir: &Path) -> io::Result<PathBuf> {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        fs::create_dir_all(dir)?;
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("relatorio-{:013}-{n:04}.json", now_ms()));
        // Escreve noutro nome e troca: quem envia nunca lê um relatório a meio.
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, self.to_json())?;
        fs::rename(&tmp, &path)?;
        prune_reports(dir)?;
        Ok(path)
    }
}

fn prune_reports(dir: &Path) -> io::Result<()> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("relatorio-") && n.ends_with(".json"))
        })
        .collect();
    if files.len() <= MAX_PENDING_REPORTS {
        return Ok(());
    }
    // O nome começa pela hora com zeros à esquerda: ordem de nome = ordem de criação.
    files.sort();
    for old in &files[..files.len() - MAX_PENDING_REPORTS] {
        let _ = fs::remove_file(old);
    }
    Ok(())
}

/// Identificador aleatório (32 algarismos hexadecimais), sem nada do PC nem do utilizador.
pub fn random_id() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut id = String::with_capacity(32);
    for i in 0..2u8 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(now_ms());
        h.write_u8(i);
        id.push_str(&format!("{:016x}", h.finish()));
    }
    id
}

/// Identificador anónimo do PC: lido de `<pasta>/pc-id`, ou criado (aleatório) na primeira
/// vez. Não deriva de nada do PC nem do utilizador.
pub fn pc_id(dir: &Path) -> io::Result<String> {
    let path = dir.join("pc-id");
    if let Ok(s) = fs::read_to_string(&path) {
        let s = s.trim();
        if s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(s.to_string());
        }
    }
    let id = random_id();
    fs::create_dir_all(dir)?;
    // Escreve noutro ficheiro e troca: uma queda a meio não deixa um id estragado.
    let tmp = dir.join("pc-id.tmp");
    fs::write(&tmp, &id)?;
    fs::rename(&tmp, &path)?;
    Ok(id)
}

thread_local! {
    static IN_HOOK: Cell<bool> = const { Cell::new(false) };
}

/// Se a app rebentar (panic): regista o erro, escreve o registo no disco e guarda um
/// relatório para enviar (no máximo [`MAX_PANIC_REPORTS`] por execução). Nunca espera por
/// um bloqueio e nunca entra em ciclo. Chamar uma vez no arranque.
pub fn install_panic_hook(log: std::sync::Arc<Log>, dir: PathBuf, pc: String) {
    static REPORTS: AtomicU32 = AtomicU32::new(0);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let reentrant = IN_HOOK.with(|f| f.replace(true));
        if !reentrant {
            let where_ = info
                .location()
                .map(|l| format!("{}:{}", l.file(), l.line()))
                .unwrap_or_default();
            let what = info
                .payload()
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| info.payload().downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "erro desconhecido".into());
            let msg = format!("{what} ({where_})");
            let e = make_entry(
                now_ms(),
                mono_ms(),
                Level::Error,
                "app",
                format!("encravou: {msg}"),
            );
            log.insert(e, true);
            if REPORTS.fetch_add(1, Ordering::Relaxed) < MAX_PANIC_REPORTS {
                let entries = log.try_snapshot();
                let _ = write_log(&dir, &entries);
                let _ = Report::with_log(&pc, "encravou", "app", &msg, entries)
                    .save_pending(&dir.join("relatorios"));
            }
            IN_HOOK.with(|f| f.set(false));
        }
        previous(info);
    }));

    #[test]
    fn reports_say_the_app_version() {
        set_app_version("9.8.7");
        set_app_version("1.1.1");
        let r = Report::new("pc", "erro", "app", "x", &Log::new());
        assert_eq!(r.app_version, "9.8.7");
    }
}
