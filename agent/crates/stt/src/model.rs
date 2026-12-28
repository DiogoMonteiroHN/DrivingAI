//! O modelo do reconhecimento: qual é, onde se descarrega e como se confere.
//!
//! O ficheiro só é usado se tiver exatamente o tamanho e o SHA-256 esperados (um ficheiro
//! trocado, cortado ou estragado nunca chega à biblioteca que o lê). A descarga é feita uma
//! vez, por HTTPS, para um ficheiro `.parte` que só passa a ser o modelo depois de conferido.
//! São 415 MB: uma descarga interrompida continua de onde ficou.

use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Um ficheiro de modelo conhecido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelFile {
    /// Nome do ficheiro na pasta dos modelos.
    pub file_name: &'static str,
    pub url: &'static str,
    /// SHA-256 em hexadecimal minúsculo.
    pub sha256: &'static str,
    pub bytes: u64,
}

/// Parakeet TDT 0.6b v3 da NVIDIA (CC-BY-4.0), em GGUF e quantizado. Percebe PT, ES e EN.
///
/// Parte do Q4_K_M de `handy-computer/parakeet-tdt-0.6b-v3-gguf` (commit `d8d8c32c`, no Hugging
/// Face), com 48 tabelas do codificador (`conv.pointwise1` e `conv.pointwise2`) regravadas por nós de
/// F16 para Q8_0. As F16 passa-as a biblioteca para F32 ao abrir, em memória própria: eram mais
/// 290 MB. As Q8_0 leem-se do ficheiro como estão. O que se percebe e o tempo de cada frase ficaram
/// iguais.
///
/// É alojado por nós, num release deste repositório. O endereço reencaminha para o armazenamento do
/// GitHub, com uma ligação que caduca: pede-se sempre este, também para continuar uma descarga.
pub const MODEL: ModelFile = ModelFile {
    file_name: "parakeet-tdt-0.6b-v3-Q4_K_M-leve.gguf",
    url: "https://github.com/DiogoMonteiroHN/DrivingAI/releases/download/modelo-voz-1/parakeet-tdt-0.6b-v3-Q4_K_M-leve.gguf",
    sha256: "20e09a817a8bbffdb24acf75595a7634227e8860ff5b4716df139c72940de3ea",
    bytes: 414_646_232,
};

/// O que ficou na pasta dos modelos de versões anteriores e já não serve para nada: o modelo até à
/// 0.2.4 (32 MB), e o de 485 MB que só versões de teste da 0.2.5 descarregaram, inteiro ou a meio.
pub const OLD_FILES: [&str; 3] = [
    "ggml-tiny-q5_1.bin",
    "parakeet-tdt-0.6b-v3-Q4_K_M.gguf",
    "parakeet-tdt-0.6b-v3-Q4_K_M.gguf.parte",
];

/// Espaço que tem de sobrar no disco depois da descarga (o Windows e o jogo também precisam).
const SPARE_BYTES: u64 = 200_000_000;

/// O servidor calado durante isto: a ligação caiu.
const READ_TIMEOUT: Duration = Duration::from_secs(60);

/// Porque é que o modelo não ficou pronto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    /// Sem ligação, ou ligação cortada. O que já desceu fica guardado.
    Network(String),
    /// A ligação está boa, mas o servidor respondeu com um erro ou com outra coisa.
    Server(String),
    /// O servidor pediu para esperar (HTTP 429).
    Busy,
    /// Falta espaço no disco: são precisos `needed` bytes livres.
    NoSpace { needed: u64 },
    /// Não se conseguiu escrever na pasta dos modelos.
    Disk(String),
    /// Desceu tudo, mas não é o ficheiro certo. `resumed`: parte vinha de uma descarga anterior
    /// (o mais provável é ter sido esse bocado a estragar-se).
    Wrong { resumed: bool },
    /// Quem pediu a descarga mandou-a parar. O que já desceu fica guardado.
    Stopped,
}

impl DownloadError {
    /// O id para a janela, que diz o texto na língua dela.
    pub fn id(&self) -> &'static str {
        match self {
            Self::Network(_) => "ligacao",
            Self::Server(_) | Self::Busy => "servidor",
            Self::NoSpace { .. } => "espaco",
            Self::Disk(_) => "disco",
            Self::Wrong { .. } => "ficheiro",
            Self::Stopped => "parada",
        }
    }

    /// Quanto se espera antes de tentar outra vez, com `failures` falhas seguidas (esta conta).
    pub fn retry_after(&self, failures: u32) -> Duration {
        const MINUTES: [u64; 6] = [1, 2, 5, 15, 30, 60];
        let i = (failures.max(1) as usize - 1).min(MINUTES.len() - 1);
        let minutes = match self {
            Self::Busy => MINUTES[i].max(5),
            // O ficheiro do servidor não é o certo: insistir gastava 415 MB de cada vez.
            Self::Wrong { resumed: false } => 6 * 60,
            _ => MINUTES[i],
        };
        Duration::from_secs(minutes * 60)
    }
}

impl std::fmt::Display for DownloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(e) | Self::Server(e) => {
                write!(f, "não descarreguei o modelo de voz: {e}")
            }
            Self::Busy => write!(f, "o servidor do modelo de voz pediu para esperar"),
            Self::NoSpace { needed } => write!(
                f,
                "falta espaço no disco para o modelo de voz: são precisos {} MB livres",
                needed.div_ceil(1_000_000)
            ),
            Self::Disk(e) => write!(f, "não guardei o modelo de voz: {e}"),
            Self::Wrong { .. } => {
                write!(f, "o modelo de voz descarregado não é o certo (SHA-256)")
            }
            Self::Stopped => write!(f, "a descarga do modelo de voz foi parada"),
        }
    }
}

impl std::error::Error for DownloadError {}

/// Um erro a ler ou a escrever o ficheiro no disco.
fn disk(e: std::io::Error, needed: u64) -> DownloadError {
    match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => DownloadError::NoSpace { needed },
        _ => DownloadError::Disk(e.to_string()),
    }
}

/// Onde fica o modelo dentro da pasta dos modelos.
pub fn path_in(dir: &Path, m: &ModelFile) -> PathBuf {
    dir.join(m.file_name)
}

/// Onde fica o que já desceu, até estar completo e conferido.
fn part_in(dir: &Path, m: &ModelFile) -> PathBuf {
    dir.join(format!("{}.parte", m.file_name))
}

/// SHA-256 e tamanho do que já passou.
struct Sum {
    ctx: ring::digest::Context,
    bytes: u64,
}

impl Sum {
    fn new() -> Self {
        Self {
            ctx: ring::digest::Context::new(&ring::digest::SHA256),
            bytes: 0,
        }
    }

    fn update(&mut self, b: &[u8]) {
        self.ctx.update(b);
        self.bytes += b.len() as u64;
    }

    /// Soma um ficheiro inteiro, de onde ele estiver até ao fim.
    fn read_all(&mut self, f: &mut File) -> std::io::Result<()> {
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            match f.read(&mut buf) {
                Ok(0) => return Ok(()),
                Ok(n) => self.update(&buf[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }

    fn is(self, m: &ModelFile) -> bool {
        let hex: String = self
            .ctx
            .finish()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        self.bytes == m.bytes && hex == m.sha256
    }
}

/// O ficheiro existe, tem o tamanho certo e o SHA-256 certo.
pub fn verify(path: &Path, m: &ModelFile) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() != m.bytes {
        return false;
    }
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut sum = Sum::new();
    sum.read_all(&mut f).is_ok() && sum.is(m)
}

/// Um modelo já conferido (SHA-256) nesta execução da app, com o tamanho e a data que tinha.
///
/// Conferir 415 MB leva 0,5 s a 1,5 s: faz-se em cada arranque da app, à parte, e não em cada
/// pergunta. A seguir só se volta a conferir se o tamanho ou a data mudarem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    path: PathBuf,
    model: ModelFile,
    stamp: (u64, SystemTime),
}

impl Verified {
    /// Confere o ficheiro. `None` se não for o certo.
    pub fn check(path: &Path, m: &ModelFile) -> Option<Self> {
        // A data é a de antes de ler: uma mudança a meio também conta como mudança.
        let stamp = stamp(path)?;
        verify(path, m).then(|| Self {
            path: path.to_path_buf(),
            model: *m,
            stamp,
        })
    }

    /// O caminho, se o ficheiro ainda for o que se conferiu (senão, confere outra vez).
    pub fn path(&mut self) -> Option<&Path> {
        if stamp(&self.path) != Some(self.stamp) {
            *self = Self::check(&self.path, &self.model)?;
        }
        Some(&self.path)
    }
}

fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// De onde vem o ficheiro (separado da rede para se testar).
pub trait Source {
    /// O conteúdo de `m` a partir do byte `from`.
    fn open(&mut self, m: &ModelFile, from: u64) -> Result<Body, DownloadError>;
}

/// O que o servidor mandou.
pub struct Body {
    /// Em que byte começa: o que se pediu, ou 0 se o servidor mandou o ficheiro desde o início.
    pub from: u64,
    pub reader: Box<dyn Read>,
}

/// O que a descarga pergunta e conta a quem a pediu.
pub trait Watch {
    /// Já há `bytes` do ficheiro no disco.
    fn progress(&mut self, bytes: u64);
    /// Bytes livres no disco da pasta (`None`: não se sabe).
    fn free_bytes(&mut self) -> Option<u64>;
    /// Bytes por segundo no máximo (`None`: o que a ligação der).
    fn max_rate(&mut self) -> Option<u64>;
    /// É para parar aqui. Vê-se antes de pedir o ficheiro e a cada bocado que chega.
    fn stop(&mut self) -> bool;
}

/// O modelo em `dir`, já conferido, se lá estiver.
pub fn installed(dir: &Path, m: &ModelFile) -> Option<Verified> {
    Verified::check(&path_in(dir, m), m)
}

/// Descarrega o modelo para `dir`, continuando o que já lá estiver, e confere-o. Só passa a ter
/// o nome final se o tamanho e o SHA-256 estiverem certos. Bloqueia: chamar numa thread à parte.
pub fn download(
    dir: &Path,
    m: &ModelFile,
    source: &mut dyn Source,
    watch: &mut dyn Watch,
) -> Result<Verified, DownloadError> {
    std::fs::create_dir_all(dir).map_err(|e| disk(e, m.bytes))?;
    let part = part_in(dir, m);
    let mut out = open_part(&part).map_err(|e| disk(e, m.bytes))?;
    let mut sum = Sum::new();
    if out.metadata().is_ok_and(|f| f.len() > m.bytes) {
        out.set_len(0).map_err(|e| disk(e, m.bytes))?;
    }
    sum.read_all(&mut out).map_err(|e| disk(e, m.bytes))?;
    let mut resumed = sum.bytes > 0;
    watch.progress(sum.bytes);
    if sum.bytes < m.bytes {
        let needed = m.bytes - sum.bytes + SPARE_BYTES;
        let short = |w: &mut dyn Watch| w.free_bytes().is_some_and(|free| free < needed);
        // O que falta pode ser o que ocupa um modelo antigo: esta versão já não o usa para nada.
        if short(watch) && (!delete_old(dir) || short(watch)) {
            return Err(DownloadError::NoSpace { needed });
        }
        if watch.stop() {
            return Err(DownloadError::Stopped);
        }
        let mut body = source.open(m, sum.bytes)?;
        if body.from != sum.bytes {
            if body.from != 0 {
                return Err(DownloadError::Server(
                    "o servidor mandou outra parte do ficheiro".into(),
                ));
            }
            // O servidor não sabe continuar: começa do início.
            out.set_len(0).map_err(|e| disk(e, needed))?;
            sum = Sum::new();
            resumed = false;
        }
        out.seek(SeekFrom::Start(sum.bytes))
            .map_err(|e| disk(e, needed))?;
        receive(&mut body.reader, &mut out, &mut sum, m, watch)?;
        out.sync_all().map_err(|e| disk(e, needed))?;
    }
    drop(out);
    if sum.is(m) {
        let dest = path_in(dir, m);
        std::fs::rename(&part, &dest).map_err(|e| disk(e, m.bytes))?;
        let stamp =
            stamp(&dest).ok_or_else(|| DownloadError::Disk("o modelo desapareceu".into()))?;
        Ok(Verified {
            path: dest,
            model: *m,
            stamp,
        })
    } else {
        let _ = std::fs::remove_file(&part);
        Err(DownloadError::Wrong { resumed })
    }
}

/// O ficheiro da descarga, só para esta app: outra cópia do LapsMate a abrir ao mesmo tempo não
/// escreve por cima (no Windows, a segunda fica com um erro e tenta mais tarde).
fn open_part(path: &Path) -> std::io::Result<File> {
    let mut o = std::fs::OpenOptions::new();
    o.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut o, 0);
    o.open(path)
}

/// Passa o que o servidor manda para o disco. Se a ligação cair, o que chegou fica.
fn receive(
    body: &mut dyn Read,
    out: &mut File,
    sum: &mut Sum,
    m: &ModelFile,
    watch: &mut dyn Watch,
) -> Result<(), DownloadError> {
    let mut buf = vec![0u8; 64 * 1024];
    while sum.bytes < m.bytes {
        if watch.stop() {
            return Err(DownloadError::Stopped);
        }
        // Nunca se lê mais do que falta: um servidor que mande demais não enche o disco.
        let left = usize::try_from(m.bytes - sum.bytes).unwrap_or(usize::MAX);
        let max = buf.len().min(left);
        let n = match body.read(&mut buf[..max]) {
            Ok(0) => {
                return Err(DownloadError::Network("a ligação cortou-se a meio".into()));
            }
            Ok(n) => n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => {
                return Err(DownloadError::Network(format!(
                    "a ligação cortou-se a meio ({e})"
                )));
            }
        };
        out.write_all(&buf[..n])
            .map_err(|e| disk(e, m.bytes - sum.bytes + SPARE_BYTES))?;
        sum.update(&buf[..n]);
        watch.progress(sum.bytes);
        if let Some(rate) = watch.max_rate() {
            std::thread::sleep(Duration::from_secs_f64(n as f64 / rate.max(1) as f64));
        }
    }
    Ok(())
}

/// Apaga de `dir` o que ficou de versões anteriores ([`OLD_FILES`]), com o novo já conferido. Só se apaga antes
/// disso se faltar espaço para ele ([`download`]). Devolve se apagou algum.
pub fn remove_old(dir: &Path, _new: &Verified) -> bool {
    delete_old(dir)
}

/// Só esses ficheiros, pelo nome exato.
fn delete_old(dir: &Path) -> bool {
    let mut removed = false;
    for name in OLD_FILES {
        let old = dir.join(name);
        removed |= old.is_file() && std::fs::remove_file(old).is_ok();
    }
    removed
}

/// O servidor a sério, por HTTPS.
pub struct Https {
    agent: ureq::Agent,
}

/// Criptografia do TLS: ring, como em `drivingai-cloud` (o aws-lc precisa de NASM e CMake
/// no Windows).
#[allow(deprecated)]
fn crypto() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

impl Default for Https {
    fn default() -> Self {
        Self::new()
    }
}

impl Https {
    pub fn new() -> Self {
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(crypto()))
            .build();
        let agent = ureq::Agent::config_builder()
            .tls_config(tls)
            // Sem limite para o total: uma ligação lenta demora o que demorar. O que não pode é
            // ficar parada.
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_per_read(Some(READ_TIMEOUT))
            // O GitHub reencaminha para o armazenamento dele. Todos os passos têm de ser HTTPS, e o que
            // chega só serve se tiver a soma certa.
            .max_redirects(5)
            .https_only(true)
            // Os erros HTTP tratam-se aqui, pelo número.
            .http_status_as_error(false)
            .user_agent(concat!("LapsMate/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        Self { agent }
    }
}

impl Source for Https {
    fn open(&mut self, m: &ModelFile, from: u64) -> Result<Body, DownloadError> {
        let mut req = self.agent.get(m.url);
        if from > 0 {
            req = req.header("Range", format!("bytes={from}-"));
        }
        let resp = req
            .call()
            .map_err(|e| DownloadError::Network(e.to_string()))?;
        let header = |name: &str| resp.headers().get(name).and_then(|v| v.to_str().ok());
        let start = body_start(
            resp.status().as_u16(),
            header("content-range"),
            header("content-length"),
            from,
            m.bytes,
        )?;
        match start {
            Some(from) => Ok(Body {
                from,
                reader: Box::new(resp.into_body().into_reader()),
            }),
            // Não aceita continuar daqui: pede-se tudo outra vez.
            None => self.open(m, 0),
        }
    }
}

/// Em que byte começa o que o servidor mandou (ver [`Body::from`]), conferindo que é mesmo o
/// ficheiro que se pediu. `None`: recusou continuar e é preciso pedir tudo.
fn body_start(
    status: u16,
    content_range: Option<&str>,
    content_length: Option<&str>,
    from: u64,
    total: u64,
) -> Result<Option<u64>, DownloadError> {
    let bad = |what: String| Err(DownloadError::Server(what));
    match status {
        // O ficheiro inteiro (mesmo que se tenha pedido só o resto). Tem de dizer o tamanho certo: uma página
        // de um hotel ou de um filtro da rede também responde 200, e não pode apagar o que já desceu.
        200 => match content_length.map(str::parse::<u64>) {
            Some(Ok(n)) if n == total => Ok(Some(0)),
            _ => bad(format!(
                "o servidor mandou outra coisa ({} bytes)",
                content_length.unwrap_or("não diz quantos")
            )),
        },
        // Só o resto: tem de ser exatamente "bytes <from>-<último>/<total>".
        206 if from > 0
            && content_range == Some(&format!("bytes {from}-{}/{total}", total - 1)) =>
        {
            Ok(Some(from))
        }
        206 => bad("o servidor mandou outra parte do ficheiro".into()),
        416 if from > 0 => Ok(None),
        429 => Err(DownloadError::Busy),
        s => bad(format!("o servidor respondeu {s}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &[u8] = b"modelo de teste";

    fn tiny(content: &[u8]) -> ModelFile {
        let d = ring::digest::digest(&ring::digest::SHA256, content);
        let hex: String = d.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        ModelFile {
            file_name: "teste.bin",
            url: "https://exemplo.invalid/teste.bin",
            sha256: Box::leak(hex.into_boxed_str()),
            bytes: content.len() as u64,
        }
    }

    fn dir(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("drivingai-stt-{}-{nome}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// O GitHub Actions descarrega este mesmo modelo para os testes.
    #[test]
    fn the_workflow_downloads_this_model() {
        let yml = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.github/workflows/windows.yml");
        let yml = std::fs::read_to_string(yml).unwrap();
        assert!(yml.contains(MODEL.url));
        let key = format!("key: stt-modelo-{}", MODEL.sha256);
        assert!(yml.lines().any(|l| l.trim() == key));
        assert!(yml.contains(&format!("-ne '{}'", MODEL.sha256)));
        // Guarda-se na cache logo depois de conferido: um teste vermelho não o faz descarregar outra vez.
        let at = |t: &str| yml.find(t).unwrap_or_else(|| panic!("falta {t}"));
        assert!(at(MODEL.sha256) > at("actions/cache/restore@v4"));
        assert!(at("-ne '") < at("actions/cache/save@v4"));
        assert!(at("actions/cache/save@v4") < at("run: cargo test --workspace"));
    }

    /// Um servidor de faz de conta: manda `content` a partir do que se pedir, até `cut` bytes.
    struct Server {
        content: Vec<u8>,
        cut: usize,
        /// Sabe continuar (206) ou manda sempre tudo (200).
        ranges: bool,
        asked: Vec<u64>,
    }

    impl Server {
        fn new(content: &[u8]) -> Self {
            Self {
                content: content.to_vec(),
                cut: usize::MAX,
                ranges: true,
                asked: Vec::new(),
            }
        }
    }

    impl Source for Server {
        fn open(&mut self, _: &ModelFile, from: u64) -> Result<Body, DownloadError> {
            self.asked.push(from);
            let from = if self.ranges { from } else { 0 };
            let rest = &self.content[from as usize..];
            Ok(Body {
                from,
                reader: Box::new(std::io::Cursor::new(
                    rest[..rest.len().min(self.cut)].to_vec(),
                )),
            })
        }
    }

    #[derive(Default)]
    struct Seen {
        progress: Vec<u64>,
        free: Option<u64>,
        /// Manda parar quando já há estes bytes.
        stop_at: Option<u64>,
    }

    impl Watch for Seen {
        fn progress(&mut self, bytes: u64) {
            self.progress.push(bytes);
        }
        fn free_bytes(&mut self) -> Option<u64> {
            self.free
        }
        fn max_rate(&mut self) -> Option<u64> {
            None
        }
        fn stop(&mut self) -> bool {
            let has = self.progress.last().copied().unwrap_or(0);
            self.stop_at.is_some_and(|b| has >= b)
        }
    }

    fn get(d: &Path, m: &ModelFile, s: &mut Server) -> Result<Verified, DownloadError> {
        download(d, m, s, &mut Seen::default())
    }

    #[test]
    fn a_good_download_is_installed_and_verified() {
        let m = tiny(TEXT);
        let d = dir("bom");
        assert_eq!(installed(&d, &m), None);
        let mut seen = Seen::default();
        let v = download(&d, &m, &mut Server::new(TEXT), &mut seen).unwrap();
        assert_eq!(seen.progress, [0, m.bytes]);
        assert_eq!(v.path, path_in(&d, &m));
        assert_eq!(installed(&d, &m), Some(v));
        assert!(!part_in(&d, &m).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_cut_download_continues_where_it_stopped() {
        let m = tiny(TEXT);
        let d = dir("cortado");
        let mut s = Server::new(TEXT);
        s.cut = 6;
        assert!(matches!(
            get(&d, &m, &mut s),
            Err(DownloadError::Network(_))
        ));
        // O que chegou fica guardado, mas ainda não é o modelo.
        assert!(!path_in(&d, &m).exists());
        assert_eq!(std::fs::read(part_in(&d, &m)).unwrap(), TEXT[..6]);
        let mut seen = Seen::default();
        assert!(download(&d, &m, &mut s, &mut seen).is_err());
        assert_eq!(seen.progress, [6, 12]);
        get(&d, &m, &mut s).unwrap();
        assert_eq!(s.asked, [0, 6, 12]);
        assert!(verify(&path_in(&d, &m), &m));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_server_that_cannot_continue_sends_it_all_again() {
        let m = tiny(TEXT);
        let d = dir("semrange");
        let mut s = Server::new(TEXT);
        s.cut = 6;
        assert!(get(&d, &m, &mut s).is_err());
        s.cut = usize::MAX;
        s.ranges = false;
        get(&d, &m, &mut s).unwrap();
        assert_eq!(s.asked, [0, 6]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_complete_part_needs_no_network() {
        let m = tiny(TEXT);
        let d = dir("completo");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(part_in(&d, &m), TEXT).unwrap();
        let mut s = Server::new(TEXT);
        get(&d, &m, &mut s).unwrap();
        assert!(s.asked.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_wrong_file_is_thrown_away() {
        let m = tiny(TEXT);
        let d = dir("mau");
        let wrong = Err(DownloadError::Wrong { resumed: false });
        assert_eq!(get(&d, &m, &mut Server::new(b"modelo de TESTE")), wrong);
        assert!(!path_in(&d, &m).exists() && !part_in(&d, &m).exists());
        // Um bocado guardado que se estragou: deita-se fora e recomeça-se.
        std::fs::write(part_in(&d, &m), b"MODELO").unwrap();
        let mut s = Server::new(TEXT);
        assert_eq!(
            get(&d, &m, &mut s),
            Err(DownloadError::Wrong { resumed: true })
        );
        get(&d, &m, &mut s).unwrap();
        // Um bocado maior do que o modelo não é dele.
        std::fs::remove_file(path_in(&d, &m)).unwrap();
        std::fs::write(part_in(&d, &m), [b'x'; 100]).unwrap();
        get(&d, &m, &mut s).unwrap();
        assert_eq!(s.asked, [6, 0, 0]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_server_that_sends_too_much_does_not_fill_the_disk() {
        let m = tiny(TEXT);
        let d = dir("demais");
        let mut s = Server::new(&[TEXT, &[0; 1000]].concat());
        get(&d, &m, &mut s).unwrap();
        assert_eq!(std::fs::metadata(path_in(&d, &m)).unwrap().len(), m.bytes);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn without_space_nothing_is_asked() {
        let m = tiny(TEXT);
        let d = dir("espaco");
        let mut s = Server::new(TEXT);
        let needed = m.bytes + SPARE_BYTES;
        let mut seen = Seen {
            free: Some(needed - 1),
            ..Seen::default()
        };
        let e = download(&d, &m, &mut s, &mut seen).unwrap_err();
        assert_eq!(e, DownloadError::NoSpace { needed });
        assert!(e.to_string().contains("201 MB"), "{e}");
        assert!(s.asked.is_empty());
        seen.free = Some(needed);
        download(&d, &m, &mut s, &mut seen).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        // O disco a encher a meio diz o mesmo.
        let cheio = std::io::Error::from(ErrorKind::StorageFull);
        assert_eq!(disk(cheio, 7), DownloadError::NoSpace { needed: 7 });
    }

    /// Quanto ocupa o modelo de testes, que já não serve.
    const OLD_BYTES: u64 = 485_000_000;

    /// O disco de quem ainda o tem: esse espaço só fica livre se se apagar.
    struct FullDisk {
        dir: PathBuf,
        /// Bytes livres sem ele.
        free: u64,
        asked: u32,
    }

    impl Watch for FullDisk {
        fn progress(&mut self, _: u64) {}
        fn free_bytes(&mut self) -> Option<u64> {
            self.asked += 1;
            let old = OLD_FILES.iter().filter(|n| self.dir.join(n).exists());
            Some(self.free - OLD_BYTES * old.count() as u64)
        }
        fn max_rate(&mut self) -> Option<u64> {
            None
        }
        fn stop(&mut self) -> bool {
            false
        }
    }

    /// O que falta de espaço pode ser o modelo antigo, que já não serve: apaga-se, e só isso, em vez de se pedir ao
    /// piloto que arranje espaço.
    #[test]
    fn an_old_model_gives_its_space_to_the_new_one() {
        let m = tiny(TEXT);
        let d = dir("espacoantigo");
        std::fs::create_dir_all(&d).unwrap();
        let (old, other) = (
            d.join("parakeet-tdt-0.6b-v3-Q4_K_M.gguf"),
            d.join("outro.gguf"),
        );
        std::fs::write(&old, b"x").unwrap();
        std::fs::write(&other, b"x").unwrap();
        let needed = m.bytes + SPARE_BYTES;
        let mut s = Server::new(TEXT);
        let disk = |free| FullDisk {
            dir: d.clone(),
            free,
            asked: 0,
        };
        // Há espaço para os dois: só se apaga depois de o novo estar conferido.
        download(&d, &m, &mut s, &mut disk(needed + OLD_BYTES)).unwrap();
        assert!(old.exists());
        std::fs::remove_file(path_in(&d, &m)).unwrap();
        // Não há, mas apagar o antigo chega.
        let mut full = disk(needed + OLD_BYTES - 1);
        download(&d, &m, &mut s, &mut full).unwrap();
        assert!(!old.exists() && other.exists());
        assert_eq!(full.asked, 2);
        // Sem nada nosso para apagar, falta mesmo espaço.
        std::fs::remove_file(path_in(&d, &m)).unwrap();
        let e = download(&d, &m, &mut s, &mut disk(needed - 1)).unwrap_err();
        assert_eq!(e, DownloadError::NoSpace { needed });
        assert!(other.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_changed_file_does_not_verify() {
        let m = tiny(TEXT);
        let d = dir("mudado");
        let mut v = get(&d, &m, &mut Server::new(TEXT)).unwrap();
        let p = path_in(&d, &m);
        assert_eq!(v.path(), Some(p.as_path()));
        // Outra data e o mesmo conteúdo: volta a conferir e serve.
        let f = File::options().write(true).open(&p).unwrap();
        f.set_modified(SystemTime::UNIX_EPOCH).unwrap();
        drop(f);
        assert_eq!(v.path(), Some(p.as_path()));
        std::fs::write(&p, b"modelo de tesTe").unwrap();
        assert_eq!(v.path(), None);
        assert!(!verify(&d.join("nao-existe.bin"), &m));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_what_old_versions_left_is_removed() {
        let m = tiny(TEXT);
        let d = dir("antigo");
        let v = get(&d, &m, &mut Server::new(TEXT)).unwrap();
        assert!(!remove_old(&d, &v));
        let others = ["ggml-tiny-q5_1.bin.txt", "outro.bin", "outro.gguf.parte"];
        // Os nomes com que as versões anteriores os deixaram.
        let old = [
            "ggml-tiny-q5_1.bin",
            "parakeet-tdt-0.6b-v3-Q4_K_M.gguf",
            "parakeet-tdt-0.6b-v3-Q4_K_M.gguf.parte",
        ];
        for n in old.into_iter().chain(others) {
            std::fs::write(d.join(n), b"x").unwrap();
        }
        assert!(remove_old(&d, &v));
        // O de agora, inteiro ou a meio, nunca está na lista.
        let part = format!("{}.parte", MODEL.file_name);
        assert!(!OLD_FILES.contains(&MODEL.file_name) && !OLD_FILES.contains(&part.as_str()));
        let mut left: Vec<_> = std::fs::read_dir(&d)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, [others[0], others[1], others[2], m.file_name]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_servers_answer_is_checked() {
        let start = |status, range, len, from| body_start(status, range, len, from, 100);
        // Desde o início.
        assert_eq!(start(200, None, Some("100"), 0), Ok(Some(0)));
        // Sem o tamanho certo não é o ficheiro: pode ser a página de entrada de uma rede Wi-Fi.
        for len in [None, Some("99"), Some("101"), Some("x"), Some("")] {
            for from in [0, 40] {
                let r = start(200, None, len, from);
                assert!(matches!(r, Err(DownloadError::Server(_))), "{len:?} {r:?}");
            }
        }
        // O resto: só se for mesmo o que se pediu, do ficheiro com este tamanho.
        assert_eq!(
            start(206, Some("bytes 40-99/100"), Some("60"), 40),
            Ok(Some(40))
        );
        for range in [
            None,
            Some("bytes 41-99/100"),
            Some("bytes 40-98/100"),
            Some("bytes 40-99/101"),
            Some("bytes 40-99/*"),
        ] {
            assert!(start(206, range, None, 40).is_err(), "{range:?}");
        }
        assert!(start(206, Some("bytes 0-99/100"), None, 0).is_err());
        // Pediu-se o resto e veio tudo, ou o servidor não aceita continuar.
        assert_eq!(start(200, None, Some("100"), 40), Ok(Some(0)));
        assert_eq!(start(416, Some("bytes */100"), None, 40), Ok(None));
        assert!(start(416, None, None, 0).is_err());
        assert_eq!(start(429, None, None, 0), Err(DownloadError::Busy));
        // Não é da internet do piloto, e a janela diz isso.
        assert_eq!(DownloadError::Busy.id(), "servidor");
        assert_eq!(DownloadError::Network(String::new()).id(), "ligacao");
        for s in [204, 301, 403, 404, 500, 503] {
            assert_eq!(
                start(s, None, None, 40).unwrap_err().id(),
                "servidor",
                "{s}"
            );
        }
    }

    #[test]
    fn a_stopped_download_keeps_what_it_has() {
        let m = tiny(TEXT);
        let d = dir("parada");
        // Parada antes de começar: não se pede nada.
        let mut s = Server::new(TEXT);
        let mut seen = Seen {
            stop_at: Some(0),
            ..Seen::default()
        };
        let parada = Err(DownloadError::Stopped);
        assert_eq!(download(&d, &m, &mut s, &mut seen), parada);
        assert!(s.asked.is_empty());
        // A meio: fica o que já desceu, e a seguir continua daí.
        s.cut = 6;
        seen.stop_at = Some(6);
        assert_eq!(download(&d, &m, &mut s, &mut seen), parada);
        assert_eq!(std::fs::read(part_in(&d, &m)).unwrap(), TEXT[..6]);
        s.cut = usize::MAX;
        get(&d, &m, &mut s).unwrap();
        assert_eq!(s.asked, [0, 6]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn each_failure_waits_longer() {
        let min = |e: &DownloadError, n| e.retry_after(n).as_secs() / 60;
        let rede = DownloadError::Network(String::new());
        let waits: Vec<_> = (1..=8).map(|n| min(&rede, n)).collect();
        assert_eq!(waits, [1, 2, 5, 15, 30, 60, 60, 60]);
        assert_eq!(min(&rede, 0), 1);
        assert_eq!(min(&DownloadError::Busy, 1), 5);
        assert_eq!(min(&DownloadError::Wrong { resumed: true }, 1), 1);
        assert_eq!(min(&DownloadError::Wrong { resumed: false }, 1), 360);
    }

    #[test]
    fn the_model_is_pinned() {
        assert_eq!(MODEL.sha256.len(), 64);
        let (release, file) = MODEL.url.rsplit_once('/').unwrap();
        assert_eq!(file, MODEL.file_name);
        // Preso a um release numerado, nunca ao mais recente: esse é o da app.
        let number = release
            .strip_prefix(
                "https://github.com/DiogoMonteiroHN/DrivingAI/releases/download/modelo-voz-",
            )
            .unwrap();
        assert!(!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()));
    }

    /// Com o GitHub a sério (`cargo test -p drivingai-stt -- --ignored`): um ficheiro pequeno de um
    /// release nosso, parado a meio e continuado. Prova o reencaminhamento, o `Range` depois dele e a
    /// soma no fim, sem descarregar o modelo.
    #[test]
    #[ignore = "precisa de internet"]
    fn a_release_file_is_followed_stopped_and_continued() {
        let m = ModelFile {
            file_name: "latest.json",
            url: "https://github.com/DiogoMonteiroHN/DrivingAI/releases/download/app-v0.2.4/latest.json",
            sha256: "527c9049d41a67cb9c3070852581ca2acc2466a4305a5457601c9edbe332fb40",
            bytes: 2199,
        };
        let d = dir("release");
        // O que já tinha descido antes de parar: os primeiros 1000 bytes.
        let mut all = Vec::new();
        let mut body = Https::new().open(&m, 0).unwrap();
        assert_eq!(body.from, 0);
        body.reader.read_to_end(&mut all).unwrap();
        assert_eq!(all.len() as u64, m.bytes);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(part_in(&d, &m), &all[..1000]).unwrap();
        // Continua daí, com um pedido novo, e confere.
        let mut seen = Seen::default();
        download(&d, &m, &mut Https::new(), &mut seen).unwrap();
        assert_eq!(seen.progress.first(), Some(&1000));
        assert_eq!(seen.progress.last(), Some(&m.bytes));
        assert_eq!(std::fs::read(path_in(&d, &m)).unwrap(), all);
        // Um release que não existe é um erro do servidor, e a janela não manda ver a internet.
        let none = ModelFile {
            url: "https://github.com/DiogoMonteiroHN/DrivingAI/releases/download/app-v0.0.0/latest.json",
            ..m
        };
        let e = Https::new().open(&none, 0).err().unwrap();
        assert_eq!(e.id(), "servidor", "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Com o servidor a sério (`cargo test -p drivingai-stt -- --ignored`): os últimos bytes do
    /// modelo, a continuar uma descarga. Só pede 1000 bytes.
    #[test]
    #[ignore = "precisa de internet"]
    fn the_real_server_continues_a_download() {
        let from = MODEL.bytes - 1000;
        let mut body = Https::new().open(&MODEL, from).unwrap();
        assert_eq!(body.from, from);
        let mut end = Vec::new();
        body.reader.read_to_end(&mut end).unwrap();
        assert_eq!(end.len(), 1000);
    }
}
