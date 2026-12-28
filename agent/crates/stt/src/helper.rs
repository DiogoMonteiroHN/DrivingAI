//! O reconhecimento num processo à parte.
//!
//! A biblioteca que lê o modelo é C++. Um erro dela (falta de memória, uma verificação interna
//! que falha) acaba com o processo onde corre, e em Rust não há como o apanhar. Por isso corre
//! noutro processo, que é a própria app arrancada outra vez com um argumento:
//!
//! - se ele acabar mal, o engenheiro continua e o piloto só ouve "Não percebi, podes repetir?";
//! - corre com a prioridade normal e numa só thread. Com prioridade abaixo do normal, um jogo que ocupe o
//!   processador todo podia deixá-lo sem vez durante segundos, e a resposta chegava tarde demais. Ainda não
//!   se mediu nenhuma das duas num PC com Windows e um jogo a correr;
//! - quando sai, a memória do modelo (cerca de 110 MB, mais o ficheiro) volta toda para o PC.
//!
//! Fala-se com ele pela entrada e pela saída dele (nada de rede, nada no disco). Acaba sozinho
//! quando a app fecha: a entrada fecha-se com ela.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use crate::{MAX_SECS, Recognizer, SAMPLE_RATE};

const LOAD: u8 = b'L';
const WARM_UP: u8 = b'A';
const TRANSCRIBE: u8 = b'T';
const OK: u8 = b'K';
const ERROR: u8 = b'E';

/// O maior pedido que se aceita: a fala mais comprida, com folga.
const MAX_REQUEST: usize = (MAX_SECS as usize + 1) * SAMPLE_RATE as usize * 4;
/// A maior resposta que se aceita (o texto de uma pergunta tem umas dezenas de letras).
const MAX_REPLY: usize = 64 * 1024;

/// Carregar o modelo leva meio segundo; de um disco antigo, alguns segundos.
const LOAD_TIMEOUT: Duration = Duration::from_secs(60);

fn write_frame(out: &mut dyn Write, kind: u8, parts: &[&[u8]]) -> std::io::Result<()> {
    let len: usize = parts.iter().map(|p| p.len()).sum();
    let len = u32::try_from(len).map_err(|_| std::io::ErrorKind::InvalidInput)?;
    out.write_all(&[kind])?;
    out.write_all(&len.to_le_bytes())?;
    for p in parts {
        out.write_all(p)?;
    }
    out.flush()
}

fn read_frame(input: &mut dyn Read, max: usize) -> std::io::Result<(u8, Vec<u8>)> {
    let mut head = [0u8; 5];
    input.read_exact(&mut head)?;
    let len = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if len > max {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mut body = vec![0u8; len];
    input.read_exact(&mut body)?;
    Ok((head[0], body))
}

/// O lado do processo à parte: responde aos pedidos até a entrada se fechar.
pub fn serve() {
    let (mut input, mut out) = (std::io::stdin().lock(), std::io::stdout().lock());
    serve_on(&mut input, &mut out);
}

fn serve_on(input: &mut dyn Read, out: &mut dyn Write) {
    let mut rec: Option<Recognizer> = None;
    while let Ok((kind, body)) = read_frame(input, MAX_REQUEST) {
        let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            handle(&mut rec, kind, &body)
        }))
        .unwrap_or_else(|_| Err("erro interno".into()));
        let sent = match answer {
            Ok(text) => write_frame(out, OK, &[text.as_bytes()]),
            Err(e) => write_frame(out, ERROR, &[e.as_bytes()]),
        };
        if sent.is_err() {
            return;
        }
    }
}

fn handle(rec: &mut Option<Recognizer>, kind: u8, body: &[u8]) -> Result<String, String> {
    if kind == LOAD {
        let path = std::str::from_utf8(body).map_err(|e| e.to_string())?;
        *rec = Some(Recognizer::load_verified(Path::new(path)).map_err(|e| e.to_string())?);
        return Ok(String::new());
    }
    let rec = rec.as_ref().ok_or("modelo de voz por carregar")?;
    match kind {
        WARM_UP => rec.warm_up().map(|()| String::new()),
        TRANSCRIBE => {
            let (len, rest) = body.split_first().ok_or("pedido vazio")?;
            let (code, sound) = rest
                .split_at_checked(usize::from(*len))
                .ok_or("pedido cortado")?;
            let samples: Vec<f32> = sound
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect();
            rec.transcribe(&samples, &String::from_utf8_lossy(code))
        }
        _ => return Err("pedido desconhecido".into()),
    }
    .map_err(|e| e.to_string())
}

/// Como se arranca o processo à parte.
#[derive(Debug, Clone)]
pub struct Launch {
    pub exe: PathBuf,
    pub args: Vec<OsString>,
}

/// O lado da app: o processo à parte, ligado.
pub struct Helper {
    child: Child,
    input: ChildStdin,
    replies: mpsc::Receiver<(u8, Vec<u8>)>,
}

/// Porque é que não houve resposta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelperError {
    /// Respondeu com um erro (continua a funcionar).
    Said(String),
    /// Já tinha acabado quando se lhe pediu: nem chegou a ler o pedido.
    Ended,
    /// Leu o pedido e acabou, ou deixou de responder: é preciso arrancar outro.
    Gone(&'static str),
}

impl std::fmt::Display for HelperError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Said(e) => f.write_str(e),
            Self::Ended => f.write_str("o processo do reconhecimento de voz já tinha acabado"),
            Self::Gone(e) => write!(f, "o processo do reconhecimento de voz {e}"),
        }
    }
}

impl Helper {
    /// Arranca o processo e carrega o modelo em `path` (já conferido).
    pub fn start(launch: &Launch, path: &Path) -> Result<Self, HelperError> {
        let path = path
            .to_str()
            .ok_or_else(|| HelperError::Said("caminho com caracteres inválidos".into()))?;
        let mut cmd = Command::new(&launch.exe);
        cmd.args(&launch.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // O que a biblioteca escrever não vai para lado nenhum.
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            // Diz-se a prioridade: sem ela, o Windows dava-lhe a da app, se a da app for mais baixa.
            const NORMAL_PRIORITY_CLASS: u32 = 0x20;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            std::os::windows::process::CommandExt::creation_flags(
                &mut cmd,
                NORMAL_PRIORITY_CLASS | CREATE_NO_WINDOW,
            );
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| HelperError::Said(format!("o reconhecimento de voz não arrancou: {e}")))?;
        let (Some(input), Some(mut output)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(HelperError::Gone("não arrancou"));
        };
        // Lê-se noutra thread para se poder desistir de uma resposta que não chega. Acaba com o
        // processo.
        let (tx, replies) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("respostas do reconhecimento".into())
            .spawn(move || {
                while let Ok(r) = read_frame(&mut output, MAX_REPLY) {
                    if tx.send(r).is_err() {
                        return;
                    }
                }
            });
        let mut h = Self {
            child,
            input,
            replies,
        };
        h.ask(LOAD, &[path.as_bytes()], LOAD_TIMEOUT)?;
        Ok(h)
    }

    /// O número do processo.
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// O processo já acabou sozinho (outro programa fechou-o, por exemplo).
    pub fn ended(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    /// Faz uma conta com silêncio, para o modelo vir todo do disco antes da primeira pergunta.
    pub fn warm_up(&mut self) -> Result<(), HelperError> {
        self.ask(WARM_UP, &[], LOAD_TIMEOUT).map(drop)
    }

    /// O texto do que se disse (ver [`Recognizer::transcribe`]). Espera pela resposta até `timeout`.
    pub fn transcribe(
        &mut self,
        samples: &[f32],
        code: &str,
        timeout: Duration,
    ) -> Result<String, HelperError> {
        let samples = &samples[..samples.len().min((MAX_SECS * SAMPLE_RATE) as usize)];
        let sound: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let code = &code.as_bytes()[..code.len().min(usize::from(u8::MAX))];
        self.ask(TRANSCRIBE, &[&[code.len() as u8], code, &sound], timeout)
    }

    fn ask(&mut self, kind: u8, parts: &[&[u8]], timeout: Duration) -> Result<String, HelperError> {
        write_frame(&mut self.input, kind, parts).map_err(|_| HelperError::Ended)?;
        let (status, body) = self.replies.recv_timeout(timeout).map_err(|e| {
            HelperError::Gone(match e {
                mpsc::RecvTimeoutError::Timeout => "não respondeu a tempo",
                mpsc::RecvTimeoutError::Disconnected => "acabou",
            })
        })?;
        let text = String::from_utf8_lossy(&body).into_owned();
        match status {
            OK => Ok(text),
            _ => Err(HelperError::Said(text)),
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_go_and_come_back() {
        let mut b = Vec::new();
        write_frame(&mut b, TRANSCRIBE, &[b"ab", b"", b"c"]).unwrap();
        assert_eq!(b, [b'T', 3, 0, 0, 0, b'a', b'b', b'c']);
        assert_eq!(
            read_frame(&mut &b[..], 3).unwrap(),
            (TRANSCRIBE, b"abc".to_vec())
        );
        // Maior do que se aceita, cortado ou vazio: erro, sem reservar memória para isso.
        assert!(read_frame(&mut &b[..], 2).is_err());
        assert!(read_frame(&mut &b[..7], 3).is_err());
        assert!(read_frame(&mut &b[..0], 3).is_err());
        assert!(read_frame(&mut &[b'T', 255, 255, 255, 255][..], MAX_REQUEST).is_err());
    }

    #[test]
    fn strange_requests_get_an_error_and_it_goes_on() {
        let mut input = Vec::new();
        for (kind, body) in [
            (TRANSCRIBE, &b""[..]),
            (WARM_UP, b""),
            (b'?', b""),
            (LOAD, b"\xff"),
            (LOAD, b"/nao/existe.gguf"),
        ] {
            write_frame(&mut input, kind, &[body]).unwrap();
        }
        let mut out = Vec::new();
        serve_on(&mut &input[..], &mut out);
        let mut out = &out[..];
        for _ in 0..5 {
            let (status, text) = read_frame(&mut out, MAX_REPLY).unwrap();
            assert_eq!(status, ERROR);
            assert!(!text.is_empty());
        }
        assert!(out.is_empty());
    }

    #[test]
    fn a_program_that_is_not_there_is_an_error() {
        let launch = Launch {
            exe: "/nao/existe".into(),
            args: Vec::new(),
        };
        assert!(matches!(
            Helper::start(&launch, Path::new("x")),
            Err(HelperError::Said(_))
        ));
    }
}
