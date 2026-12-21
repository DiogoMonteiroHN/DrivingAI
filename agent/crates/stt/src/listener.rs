//! O ouvinte: microfone + reconhecimento numa thread à parte.
//!
//! - [`Listener::press`]: o botão foi carregado → abre o microfone (já, para não perder o
//!   início da pergunta).
//! - [`Listener::prepare`]: passou o tempo de um toque, é mesmo uma pergunta → carrega o
//!   modelo enquanto o piloto fala.
//! - [`Listener::release`]: o piloto acabou de falar → fecha o microfone e manda o som para
//!   reconhecer.
//! - [`Listener::cancel`]: toque curto ("repete") ou botão preso → fecha o microfone e o som
//!   perde-se sem ser ouvido.
//! - [`Listener::try_heard`]: o resultado, quando estiver pronto (nunca bloqueia).
//!
//! Nada disto espera pelo microfone nem pelo reconhecimento: quem chama pode ser a thread
//! da telemetria. O som de cada pergunta só existe na memória até ser reconhecido; o modelo
//! sai da memória logo depois de cada resposta.

use std::path::PathBuf;
use std::sync::mpsc;

use crate::{Audio, ModelFile, Recognizer, Recording};

/// Um modelo preparado sem pergunta a seguir (botão preso, microfone que não abriu) sai da
/// memória ao fim disto.
pub const IDLE_UNLOAD: std::time::Duration = std::time::Duration::from_secs(30);

/// Pedidos à espera na thread do reconhecimento (mais do que isto: o novo perde-se).
const QUEUE: usize = 4;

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
    Transcribe { audio: Audio, code: String },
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
    /// O ficheiro já foi conferido (SHA-256) nesta execução, com este tamanho e esta data:
    /// não se volta a ler os 31 MB a cada pergunta.
    verified: Option<(u64, std::time::SystemTime)>,
}

impl Whisper {
    fn stamp(&self) -> Option<(u64, std::time::SystemTime)> {
        let m = std::fs::metadata(&self.path).ok()?;
        Some((m.len(), m.modified().ok()?))
    }
}

impl Transcriber for Whisper {
    fn prepare(&mut self) -> Result<(), String> {
        if self.rec.is_some() {
            return Ok(());
        }
        let stamp = self.stamp();
        let rec = if stamp.is_some() && stamp == self.verified {
            Recognizer::load_verified(&self.path)
        } else {
            Recognizer::load(&self.path, &self.model)
        }
        .map_err(|e| e.to_string())?;
        self.verified = stamp;
        self.rec = Some(rec);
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
        let job = match jobs.recv_timeout(IDLE_UNLOAD) {
            Ok(j) => j,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                t.unload();
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        match job {
            Job::Prepare => {
                // Um erro aqui volta a aparecer (e a ser registado) na transcrição.
                let _ = t.prepare();
            }
            Job::Transcribe { audio, code } => {
                let samples = audio.to_16k();
                drop(audio);
                let heard = match t.transcribe(&samples, &code) {
                    Ok(text) if text.trim().is_empty() => Heard::Nothing,
                    Ok(text) => Heard::Text(text),
                    Err(e) => Heard::Failed(e),
                };
                // O som da pergunta acaba aqui; o modelo sai da memória até à próxima.
                drop(samples);
                t.unload();
                if out.send(heard).is_err() {
                    return;
                }
            }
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
                verified: None,
            }),
            code,
        )
    }

    /// Com outro reconhecedor (testes).
    pub fn with(t: Box<dyn Transcriber + Send>, code: &str) -> Self {
        let (jobs, jobs_rx) = mpsc::sync_channel(QUEUE);
        let (out, heard) = mpsc::channel();
        // Sem thread não há reconhecimento: as perguntas dão "ocupado" (ver `submit`).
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

    /// Botão carregado: abre o microfone (se ainda não estiver). Não espera por ele.
    pub fn press(&mut self) {
        if self.rec.is_none() {
            self.rec = Some(Recording::start());
        }
    }

    /// É mesmo uma pergunta (não um toque): carrega o modelo enquanto o piloto fala.
    pub fn prepare(&self) {
        let _ = self.jobs.try_send(Job::Prepare);
    }

    /// Botão largado depois de falar: fecha o microfone e manda reconhecer. O resultado
    /// chega por [`Self::try_heard`]. Sem gravação aberta não faz nada.
    pub fn release(&mut self) -> Result<(), String> {
        let Some(rec) = self.rec.take() else {
            return Ok(());
        };
        let audio = rec.finish().map_err(|e| e.to_string())?;
        self.submit(audio)
    }

    /// Manda reconhecer um som já gravado. Com a fila cheia, perde-se.
    pub fn submit(&self, audio: Audio) -> Result<(), String> {
        let job = Job::Transcribe {
            audio,
            code: self.code.clone(),
        };
        self.jobs
            .try_send(job)
            .map_err(|_| "reconhecimento de voz ocupado: a pergunta perdeu-se".to_string())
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
    use std::time::Duration;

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

    fn audio(n: usize) -> Audio {
        Audio {
            mono: vec![0.1; n],
            rate: crate::SAMPLE_RATE,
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
        l.submit(audio(16_000)).unwrap();
        assert_eq!(wait(&l), Heard::Text("modo corrida".into()));
        l.submit(audio(0)).unwrap();
        assert_eq!(wait(&l), Heard::Nothing);
        l.set_language("es-ES");
        l.submit(audio(1)).unwrap();
        assert_eq!(wait(&l), Heard::Failed("falhou".into()));
        let log = log.lock().unwrap();
        assert_eq!(log.langs, ["pt-PT", "pt-PT", "es-ES"]);
        // O modelo sai da memória depois de cada resposta.
        assert_eq!(log.unloaded, 3);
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
        // Largar logo (ainda a abrir): não espera pelo microfone.
        let t = std::time::Instant::now();
        let _ = l.release();
        assert!(t.elapsed() < Duration::from_millis(500));
        assert!(!l.recording());
        l.press();
        l.prepare();
        l.cancel();
        assert!(!l.recording());
        std::thread::sleep(Duration::from_millis(50));
        assert!(log.lock().unwrap().prepared >= 1);
    }
}
