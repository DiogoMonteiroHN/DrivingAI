//! O PowerShell com a voz do sistema (só Windows). Ver o topo de `lib.rs`.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

use drivingai_audio::{Pcm, Synth};

use crate::{MAX_WAV_BYTES, SAPI_SCRIPT, encoded_command, finish, parse_wav, sanitize, valid_lang};

/// Sem janela de consola a piscar.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Tempo para arrancar e escolher a voz.
const START_TIMEOUT: Duration = Duration::from_secs(15);
/// Tempo para gerar uma frase.
const SAY_TIMEOUT: Duration = Duration::from_secs(8);
/// Arranques depois de falhas: mais do que isto e desiste até reabrir a app.
const MAX_RESTARTS: u32 = 3;

struct Proc {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct Sapi {
    lang: String,
    wav: PathBuf,
    proc: Option<Proc>,
    restarts: u32,
    /// Nome da voz escolhida (para os registos).
    pub voice: String,
}

impl Sapi {
    pub fn start(lang: &str) -> Result<Self, String> {
        if !valid_lang(lang) {
            return Err("língua inválida".into());
        }
        let wav = std::env::temp_dir().join(format!("lapsmate-voz-{}.wav", std::process::id()));
        let mut s = Self {
            lang: lang.to_string(),
            wav,
            proc: None,
            restarts: 0,
            voice: String::new(),
        };
        s.spawn()?;
        Ok(s)
    }

    fn spawn(&mut self) -> Result<(), String> {
        // Caminho completo: nunca um powershell.exe posto ao lado da app.
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let exe = PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let mut child = Command::new(exe)
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
                &encoded_command(SAPI_SCRIPT),
            ])
            .env("LAPSMATE_TTS_LANG", &self.lang)
            .env("LAPSMATE_TTS_WAV", &self.wav)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("não abri a voz do sistema: {e}"))?;
        let stdin = child.stdin.take().ok_or("sem stdin")?;
        let stdout = child.stdout.take().ok_or("sem stdout")?;
        let (tx, lines) = channel();
        thread::Builder::new()
            .name("voz-sistema".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    // Linhas compridas não são do nosso script.
                    if tx.send(line.chars().take(200).collect()).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let p = Proc {
            child,
            stdin,
            lines,
        };
        match p.lines.recv_timeout(START_TIMEOUT) {
            Ok(l) if l.starts_with("voz ") => {
                self.voice = l[4..].to_string();
                self.proc = Some(p);
                Ok(())
            }
            Ok(l) if l == "sem-voz" => Err(format!(
                "o Windows não tem voz em {} (Definições > Hora e idioma > Voz)",
                self.lang
            )),
            Ok(_) => Err("resposta inesperada da voz do sistema".into()),
            Err(_) => Err("a voz do sistema não respondeu".into()),
        }
    }

    fn say_wav(&mut self, text: &str) -> Result<Vec<u8>, String> {
        if self.proc.is_none() {
            if self.restarts >= MAX_RESTARTS {
                return Err("a voz do sistema falhou várias vezes; reabre o LapsMate".into());
            }
            self.restarts += 1;
            self.spawn()?;
        }
        let p = self.proc.as_mut().ok_or("voz do sistema fechada")?;
        let _ = std::fs::remove_file(&self.wav);
        let sent = writeln!(p.stdin, "{text}").and_then(|()| p.stdin.flush());
        let answer = sent.ok().map(|()| p.lines.recv_timeout(SAY_TIMEOUT));
        match answer {
            Some(Ok(l)) if l == "ok" => {}
            Some(Ok(_)) => return Err("a voz do sistema não conseguiu dizer a frase".into()),
            Some(Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected)) | None => {
                // Preso ou morto: termina-o; a próxima frase arranca outro.
                self.proc = None;
                return Err("a voz do sistema não respondeu".into());
            }
        }
        // Lê no máximo o limite (+1 para saber que passou): nunca o ficheiro inteiro.
        let mut bytes = Vec::new();
        let read = std::fs::File::open(&self.wav)
            .and_then(|f| f.take(MAX_WAV_BYTES as u64 + 1).read_to_end(&mut bytes));
        let _ = std::fs::remove_file(&self.wav);
        read.map_err(|e| format!("som da voz do sistema em falta: {e}"))?;
        Ok(bytes)
    }
}

impl Synth for Sapi {
    fn synth(&mut self, text: &str, speed: f32, volume: f32) -> Result<Pcm, String> {
        let text = sanitize(text).ok_or("frase vazia")?;
        let bytes = self.say_wav(&text)?;
        let (samples, rate) = parse_wav(&bytes).map_err(|e| e.to_string())?;
        finish(&samples, rate, speed, volume)
    }
}

impl Drop for Sapi {
    fn drop(&mut self) {
        self.proc = None;
        let _ = std::fs::remove_file(&self.wav);
    }
}
