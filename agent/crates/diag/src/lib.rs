//! Registos leves e relatórios de erros (passo 13, PLANO §4.30).
//!
//! - Só **eventos e erros** (arranque, jogo ligado, sessão, volta, avisos, erros), nunca um
//!   registo por pacote de telemetria.
//! - Ficam numa **memória circular** pequena (últimos ~10 minutos, no máximo ~200 KB): o
//!   mais antigo sai quando entra o novo. Só vão para o disco quando há erro, em ficheiros
//!   de no máximo 1 MB × 3 que rodam sozinhos.
//! - **Modo diagnóstico** (desligado por defeito): regista também o detalhe durante uma
//!   sessão e desliga-se sozinho no fim dela.
//! - O **relatório de erro** leva versão, sistema, o passo onde falhou e o registo dos
//!   últimos minutos, com um identificador anónimo do PC. **Sem dados pessoais:** caminhos
//!   com o nome do utilizador e e-mails são apagados antes de guardar.

use std::collections::VecDeque;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// Tempo guardado na memória circular.
pub const KEEP_FOR: Duration = Duration::from_secs(10 * 60);
/// Tamanho máximo da memória circular (bytes de texto).
pub const MAX_BYTES: usize = 200 * 1024;
/// Tamanho máximo de cada ficheiro de registo em disco, e quantos se guardam.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const MAX_FILES: usize = 3;
/// Tamanho máximo de uma linha (o resto é cortado).
const MAX_LINE: usize = 500;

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
    /// Milissegundos desde 1970 (UTC).
    pub at_ms: u64,
    pub level: Level,
    /// Parte da app ("telemetria", "voz", "ecrã", "app"…).
    pub area: &'static str,
    pub text: String,
}

impl Entry {
    fn size(&self) -> usize {
        self.text.len() + self.area.len() + 32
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

/// Registo da app: barato de escrever (um `Mutex` e um `push`), seguro entre threads.
#[derive(Debug, Default)]
pub struct Log {
    ring: Mutex<Ring>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

impl Log {
    pub fn new() -> Self {
        Self::default()
    }

    /// Liga ou desliga o modo diagnóstico (mais detalhe). [`Log::session_ended`] desliga-o.
    pub fn set_diagnostic(&self, on: bool) {
        if let Ok(mut r) = self.ring.lock() {
            r.diagnostic = on;
        }
    }

    pub fn diagnostic(&self) -> bool {
        self.ring.lock().map(|r| r.diagnostic).unwrap_or(false)
    }

    /// Fim da sessão de jogo: o modo diagnóstico desliga-se sozinho.
    pub fn session_ended(&self) {
        self.info("app", "fim da sessão");
        self.set_diagnostic(false);
    }

    pub fn debug(&self, area: &'static str, text: impl Into<String>) {
        self.push_at(now_ms(), Level::Debug, area, text.into());
    }
    pub fn info(&self, area: &'static str, text: impl Into<String>) {
        self.push_at(now_ms(), Level::Info, area, text.into());
    }
    pub fn warn(&self, area: &'static str, text: impl Into<String>) {
        self.push_at(now_ms(), Level::Warn, area, text.into());
    }
    pub fn error(&self, area: &'static str, text: impl Into<String>) {
        self.push_at(now_ms(), Level::Error, area, text.into());
    }

    /// Junta uma linha com a hora dada (os testes usam isto).
    pub fn push_at(&self, at_ms: u64, level: Level, area: &'static str, text: String) {
        let Ok(mut r) = self.ring.lock() else {
            return;
        };
        if level == Level::Debug && !r.diagnostic {
            return;
        }
        let mut text = redact(&text);
        if text.len() > MAX_LINE {
            let cut = (0..=MAX_LINE)
                .rev()
                .find(|i| text.is_char_boundary(*i))
                .unwrap_or(0);
            text.truncate(cut);
            text.push('…');
        }
        let e = Entry {
            at_ms,
            level,
            area,
            text,
        };
        r.bytes += e.size();
        r.entries.push_back(e);
        let oldest_ok = at_ms.saturating_sub(KEEP_FOR.as_millis() as u64);
        while let Some(first) = r.entries.front() {
            if r.bytes > MAX_BYTES || first.at_ms < oldest_ok {
                let size = first.size();
                r.entries.pop_front();
                r.bytes = r.bytes.saturating_sub(size);
            } else {
                break;
            }
        }
    }

    /// Cópia do que está na memória (do mais antigo para o mais recente).
    pub fn snapshot(&self) -> Vec<Entry> {
        self.ring
            .lock()
            .map(|r| r.entries.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn bytes(&self) -> usize {
        self.ring.lock().map(|r| r.bytes).unwrap_or(0)
    }

    /// Escreve a memória no disco (só quando há erro): `<pasta>/registo.txt`, que roda
    /// para `registo.1.txt`, `registo.2.txt` (no máximo [`MAX_FILES`] × [`MAX_FILE_BYTES`]).
    pub fn flush_to_disk(&self, dir: &Path) -> io::Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let path = dir.join("registo.txt");
        let mut text = String::new();
        for e in self.snapshot() {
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
        // Uma linha nunca passa de MAX_LINE, e a memória de MAX_BYTES < MAX_FILE_BYTES.
        f.write_all(text.as_bytes())?;
        Ok(path)
    }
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

/// Apaga dados pessoais de uma linha: o nome do utilizador nos caminhos do Windows e de
/// Linux/macOS (`C:\Users\Nome Apelido\…` → `C:\Users\…\…`) e endereços de e-mail.
pub fn redact(text: &str) -> String {
    let mut s = text.to_string();
    for marker in [
        "\\Users\\",
        "\\users\\",
        "\\Documents and Settings\\",
        "/Users/",
        "/home/",
    ] {
        let sep = if marker.contains('\\') { '\\' } else { '/' };
        let mut from = 0;
        while let Some(i) = s[from..].find(marker) {
            let start = from + i + marker.len();
            // O nome vai até ao separador seguinte (pode ter espaços: "Diogo Silva").
            let end = s[start..].find(sep).map_or(s.len(), |j| start + j);
            if end > start {
                s.replace_range(start..end, "…");
            }
            from = (start + '…'.len_utf8()).min(s.len());
        }
    }
    let mut out = String::with_capacity(s.len());
    for w in s.split_inclusive(char::is_whitespace) {
        let (body, tail) = w.split_at(w.trim_end().len());
        out.push_str(&redact_email(body));
        out.push_str(tail);
    }
    out
}

fn redact_email(w: &str) -> String {
    if let Some(at) = w.find('@') {
        let (user, domain) = (&w[..at], &w[at + 1..]);
        if !user.is_empty() && domain.contains('.') {
            return "<e-mail>".into();
        }
    }
    w.to_string()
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
        Self {
            pc_id: pc_id.to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            kind: kind.to_string(),
            area: area.to_string(),
            message: redact(message),
            description: None,
            log: log.snapshot(),
        }
    }

    pub fn with_description(mut self, text: &str) -> Self {
        self.description = Some(redact(text));
        self
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".into())
    }

    /// Guarda o relatório para enviar mais tarde: `<pasta>/relatorio-<ms>.json`.
    pub fn save_pending(&self, dir: &Path) -> io::Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let path = dir.join(format!("relatorio-{}.json", now_ms()));
        fs::write(&path, self.to_json())?;
        Ok(path)
    }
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
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut id = String::with_capacity(32);
    for i in 0..2u8 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(now_ms());
        h.write_u8(i);
        id.push_str(&format!("{:016x}", h.finish()));
    }
    fs::create_dir_all(dir)?;
    fs::write(&path, &id)?;
    Ok(id)
}

/// Se a app rebentar (panic): regista o erro, escreve o registo no disco e guarda um
/// relatório para enviar. Chamar uma vez no arranque.
pub fn install_panic_hook(log: std::sync::Arc<Log>, dir: PathBuf, pc: String) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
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
        log.error("app", format!("encravou: {msg}"));
        let _ = log.flush_to_disk(&dir);
        let _ =
            Report::new(&pc, "encravou", "app", &msg, &log).save_pending(&dir.join("relatorios"));
        previous(info);
    }));
}

#[cfg(test)]
mod tests;
