//! O ouvinte: microfone + reconhecimento numa thread à parte.
//!
//! - [`Listener::press`]: o botão foi carregado → abre o microfone e prepara o modelo (que
//!   carrega enquanto o piloto fala).
//! - [`Listener::release`]: o piloto acabou de falar → fecha o microfone e manda o som para
//!   reconhecer.
//! - [`Listener::cancel`]: toque curto ("repete") ou botão preso → fecha o microfone e o som
//!   perde-se sem ser ouvido.
//! - [`Listener::try_heard`]: o resultado, quando estiver pronto (nunca bloqueia).
//!
//! O som de cada pergunta só existe na memória até ser reconhecido. O modelo sai da
//! memória ao fim de [`IDLE_UNLOAD`] sem perguntas.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use crate::{MicError, ModelFile, Recognizer, Recording};

/// Sem perguntas durante isto, o modelo sai da memória (volta a carregar no próximo botão).
pub const IDLE_UNLOAD: Duration = Duration::from_secs(120);

/// Perguntas à espera de reconhecimento (mais do que isto: a nova perde-se).
const QUEUE: usize = 2;

/// O que se ouviu numa pergunta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// Texto reconhecido (nunca vazio).
    Text(String),
    /// Não houve fala (silêncio, ruído, curto demais).
    Nothing,
    /// O microfone ou o reconhecimento falharam (mensagem para o registo).
    Failed(String),
}

enum Job {
    Prepare,
    Transcribe { samples: Vec<f32>, code: String },
}

/// Reconhece o som de uma pergunta (separado da thread para se testar).
pub trait Transcriber {
    fn transcribe(&mut self, samples: &[f32], code: &str) -> Result<String, String>;
    /// Prepara-se (ex.: carrega o modelo). Por defeito, nada.
    fn prepare(&mut self) -> Result<(), String> {
        Ok(())
    }
    /// Liberta a memória (fica pronto a preparar-se de novo).
    fn unload(&mut self) {}
}

/// O Whisper, carregado só quando é preciso.
struct Whisper {
    path: PathBuf,
    model: ModelFile,
    rec: Option<Recognizer>,
}

impl Transcriber for Whisper {
    fn prepare(&mut self) -> Result<(), String> {
        if self.rec.is_none() {
            self.rec = Some(Recognizer::load(&self.path, &self.model).map_err(|e| e.to_string())?);
        }
        Ok(())
    }

    fn transcribe(&mut self, samples: &[f32], code: &str) -> Result<String, String> {
        self.prepare()?;
        let Some(rec) = &self.rec else {
            return Err("modelo de voz por carregar".into());
        };
        rec.transcribe(samples, code).map_err(|e| e.to_string())
    }

    fn unload(&mut self) {
        self.rec = None;
    }
}

fn work(mut t: Box<dyn Transcriber + Send>, jobs: mpsc::Receiver<Job>, out: mpsc::Sender<Heard>) {
    loop {
        match jobs.recv_timeout(IDLE_UNLOAD) {
            Ok(Job::Prepare) => {
                // Um erro aqui volta a aparecer (e a ser dito) na transcrição.
                let _ = t.prepare();
            }
            Ok(Job::Transcribe { samples, code }) => {
                let heard = match t.transcribe(&samples, &code) {
                    Ok(text) if text.trim().is_empty() => Heard::Nothing,
                    Ok(text) => Heard::Text(text),
                    Err(e) => Heard::Failed(e),
                };
                // O som da pergunta acaba aqui.
                drop(samples);
                if out.send(heard).is_err() {
                    return;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => t.unload(),
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Microfone e reconhecimento.
pub struct Listener {
    jobs: mpsc::SyncSender<Job>,
    heard: mpsc::Receiver<Heard>,
    /// Gravação em curso (o botão está carregado).
    rec: Option<Recording>,
    code: String,
}

impl std::fmt::Debug for Listener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listener")
            .field("recording", &self.rec.is_some())
            .field("code", &self.code)
            .finish()
    }
}

impl Listener {
    /// Com o Whisper e o modelo em `path` (conferido contra `model` antes de carregar), na
    /// língua `code` da voz ("pt-PT", "es-ES"…).
    pub fn new(path: PathBuf, model: ModelFile, code: &str) -> Self {
        Self::with(
            Box::new(Whisper {
                path,
                model,
                rec: None,
            }),
            code,
        )
    }

    /// Com outro reconhecedor (testes).
    pub fn with(t: Box<dyn Transcriber + Send>, code: &str) -> Self {
        let (jobs, jobs_rx) = mpsc::sync_channel(QUEUE);
        let (out, heard) = mpsc::channel();
        // Sem thread não há reconhecimento: as perguntas dão "falhou" (ver `release`).
        let _ = std::thread::Builder::new()
            .name("reconhecimento".into())
            .spawn(move || work(t, jobs_rx, out));
        Self {
            jobs,
            heard,
            rec: None,
            code: code.to_string(),
        }
    }

    /// Muda a língua das próximas perguntas.
    pub fn set_language(&mut self, code: &str) {
        self.code = code.to_string();
    }

    /// O microfone está aberto.
    pub fn recording(&self) -> bool {
        self.rec.is_some()
    }

    /// Botão carregado: abre o microfone (se ainda não estiver) e prepara o modelo.
    pub fn press(&mut self) {
        if self.rec.is_none() {
            self.rec = Some(Recording::start());
            let _ = self.jobs.try_send(Job::Prepare);
        }
    }

    /// Botão largado depois de falar: fecha o microfone e manda reconhecer. O resultado
    /// chega por [`Self::try_heard`]. Sem gravação aberta não faz nada.
    pub fn release(&mut self) -> Result<(), MicError> {
        let Some(rec) = self.rec.take() else {
            return Ok(());
        };
        let samples = rec.finish()?;
        self.submit(samples)
    }

    /// Manda reconhecer um som já gravado (mono, 16 kHz). Com a fila cheia, perde-se.
    pub fn submit(&self, samples: Vec<f32>) -> Result<(), MicError> {
        let job = Job::Transcribe {
            samples,
            code: self.code.clone(),
        };
        if self.jobs.try_send(job).is_err() {
            return Err(MicError::Open("reconhecimento ocupado".into()));
        }
        Ok(())
    }

    /// Toque curto ou botão preso: fecha o microfone e esquece o som.
    pub fn cancel(&mut self) {
        self.rec = None;
    }

    /// O que se ouviu na última pergunta, se já estiver pronto.
    pub fn try_heard(&self) -> Option<Heard> {
        self.heard.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Log {
        prepared: u32,
        unloaded: u32,
        langs: Vec<String>,
    }

    struct Fake(Arc<Mutex<Log>>);

    impl Transcriber for Fake {
        fn prepare(&mut self) -> Result<(), String> {
            self.0.lock().unwrap().prepared += 1;
            Ok(())
        }
        fn transcribe(&mut self, samples: &[f32], code: &str) -> Result<String, String> {
            self.0.lock().unwrap().langs.push(code.to_string());
            match samples.len() {
                0 => Ok(String::new()),
                1 => Err("falhou".into()),
                _ => Ok("modo corrida".into()),
            }
        }
        fn unload(&mut self) {
            self.0.lock().unwrap().unloaded += 1;
        }
    }

    fn wait(l: &Listener) -> Heard {
        for _ in 0..200 {
            if let Some(h) = l.try_heard() {
                return h;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("sem resposta");
    }

    #[test]
    fn results_come_back_without_blocking() {
        let log = Arc::new(Mutex::new(Log::default()));
        let mut l = Listener::with(Box::new(Fake(Arc::clone(&log))), "pt-PT");
        assert_eq!(l.try_heard(), None);
        l.submit(vec![0.1; 16_000]).unwrap();
        assert_eq!(wait(&l), Heard::Text("modo corrida".into()));
        l.submit(Vec::new()).unwrap();
        assert_eq!(wait(&l), Heard::Nothing);
        l.set_language("es-ES");
        l.submit(vec![0.1]).unwrap();
        assert_eq!(wait(&l), Heard::Failed("falhou".into()));
        assert_eq!(log.lock().unwrap().langs, ["pt-PT", "pt-PT", "es-ES"]);
    }

    #[test]
    fn release_without_press_does_nothing_and_cancel_closes() {
        let log = Arc::new(Mutex::new(Log::default()));
        let mut l = Listener::with(Box::new(Fake(Arc::clone(&log))), "pt-PT");
        assert!(l.release().is_ok());
        assert!(!l.recording());
        // Aqui (sem placa de som) o microfone não abre; o botão nunca bloqueia por isso.
        l.press();
        assert!(l.recording());
        l.cancel();
        assert!(!l.recording());
        assert_eq!(l.try_heard(), None);
    }
}
