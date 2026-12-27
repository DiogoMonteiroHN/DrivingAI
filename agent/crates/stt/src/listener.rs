//! O ouvinte: microfone + reconhecimento numa thread à parte.
//!
//! - [`Listener::press`]: o botão foi carregado → abre o microfone (já, para não perder o
//!   início da pergunta).
//! - [`Listener::keep_loaded`]: há corrida → o modelo carrega já e fica carregado.
//! - [`Listener::prepare`]: passou o tempo de um toque, é mesmo uma pergunta → carrega o
//!   modelo enquanto o piloto fala, se ainda não estiver.
//! - [`Listener::release`]: o piloto acabou de falar → fecha o microfone e manda o som para
//!   reconhecer.
//! - [`Listener::cancel`]: toque curto ("repete") ou botão preso → fecha o microfone e o som
//!   perde-se sem ser ouvido.
//! - [`Listener::try_heard`]: o resultado, quando estiver pronto (nunca bloqueia).
//!
//! Nada disto espera pelo microfone nem pelo reconhecimento: quem chama pode ser a thread
//! da telemetria. O som de cada pergunta só existe na memória até ser reconhecido.
//!
//! Medido num PC de 4 núcleos, com 2 threads: carregar leva 0,4 s com o ficheiro já em memória e
//! 0,7 s do disco (mais 0,4 s a 1 s na primeira conta, enquanto o resto do ficheiro vem). Carregado,
//! são 420 MB de memória e 480 MB do ficheiro, que o sistema pode recuperar. Por isso fica carregado
//! durante a corrida e só aí.

use std::sync::mpsc;

use crate::helper::{Helper, HelperError, Launch};
use crate::model::Verified;
use crate::{Audio, Recording};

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
    /// Ficar (ou deixar de ficar) com o modelo carregado entre perguntas.
    Keep(bool),
    Transcribe {
        audio: Audio,
        code: String,
    },
}

/// Reconhece o som de uma pergunta (separado da thread para se testar).
pub trait Transcriber {
    fn transcribe(&mut self, samples: &[f32], code: &str) -> Result<String, String>;
    /// Prepara-se (ex.: carrega o modelo). Por defeito, nada.
    fn prepare(&mut self) -> Result<(), String> {
        Ok(())
    }
    /// Prepara-se com tempo, para a primeira pergunta já não esperar por nada.
    fn warm_up(&mut self) -> Result<(), String> {
        self.prepare()
    }
    /// Liberta a memória (fica pronto a preparar-se de novo).
    fn unload(&mut self) {}
}

/// O modelo num processo à parte ([`crate::helper`]), que só existe quando é preciso.
struct Remote {
    model: Verified,
    launch: Launch,
    helper: Option<Helper>,
}

impl Remote {
    fn helper(&mut self) -> Result<&mut Helper, HelperError> {
        if self.helper.is_none() {
            let path = self.model.path().ok_or_else(|| {
                HelperError::Said("modelo de voz: em falta ou não confere".into())
            })?;
            self.helper = Some(Helper::start(&self.launch, path)?);
        }
        self.helper
            .as_mut()
            .ok_or(HelperError::Gone("não arrancou"))
    }

    /// Faz um pedido. Um processo que já estava parado à espera e entretanto acabou (outro
    /// programa fechou-o, por exemplo) arranca-se outra vez, uma vez.
    fn ask<T>(&mut self, f: impl Fn(&mut Helper) -> Result<T, HelperError>) -> Result<T, String> {
        let waiting = self.helper.is_some();
        let mut r = self.helper().and_then(&f);
        if matches!(r, Err(HelperError::Gone(_))) {
            self.helper = None;
            if waiting {
                r = self.helper().and_then(&f);
            }
        }
        if matches!(r, Err(HelperError::Gone(_))) {
            self.helper = None;
        }
        r.map_err(|e| e.to_string())
    }
}

impl Transcriber for Remote {
    fn prepare(&mut self) -> Result<(), String> {
        self.ask(|_| Ok(()))
    }

    fn warm_up(&mut self) -> Result<(), String> {
        self.ask(Helper::warm_up)
    }

    fn transcribe(&mut self, samples: &[f32], code: &str) -> Result<String, String> {
        self.ask(|h| h.transcribe(samples, code))
    }

    fn unload(&mut self) {
        self.helper = None;
    }
}

fn work(mut t: Box<dyn Transcriber + Send>, jobs: mpsc::Receiver<Job>, out: mpsc::Sender<Heard>) {
    let mut keep = false;
    loop {
        let job = match jobs.recv_timeout(IDLE_UNLOAD) {
            Ok(j) => j,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if !keep {
                    t.unload();
                }
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        match job {
            // Um erro a preparar volta a aparecer (e a ser registado) na transcrição.
            Job::Prepare => {
                let _ = t.prepare();
            }
            Job::Keep(on) => {
                keep = on;
                if on {
                    let _ = t.warm_up();
                } else {
                    t.unload();
                }
            }
            Job::Transcribe { audio, code } => {
                let samples = audio.to_16k();
                drop(audio);
                let heard = match t.transcribe(&samples, &code) {
                    Ok(text) if text.trim().is_empty() => Heard::Nothing,
                    Ok(text) => Heard::Text(text),
                    Err(e) => Heard::Failed(e),
                };
                // O som da pergunta acaba aqui. Fora das corridas, o modelo também sai da memória.
                drop(samples);
                if !keep {
                    t.unload();
                }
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
    keep: bool,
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
    /// Com o modelo já conferido, no processo à parte que `launch` arranca (ver
    /// [`crate::helper`]), na língua `code` da voz ("pt-PT", "es-ES"…).
    pub fn new(model: Verified, launch: Launch, code: &str) -> Self {
        Self::with(
            Box::new(Remote {
                model,
                launch,
                helper: None,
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
            keep: false,
        }
    }

    /// Há corrida (`true`): o modelo carrega já e fica carregado entre perguntas, para nenhuma
    /// esperar por ele. Fora dela sai da memória. Pode chamar-se a cada pacote: só faz alguma
    /// coisa quando muda, e nunca espera.
    pub fn keep_loaded(&mut self, on: bool) {
        if on != self.keep && self.jobs.try_send(Job::Keep(on)).is_ok() {
            self.keep = on;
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
        warmed: u32,
        unloaded: u32,
        langs: Vec<String>,
    }

    struct Fake(Arc<Mutex<Log>>);

    impl Transcriber for Fake {
        fn prepare(&mut self) -> Result<(), String> {
            self.0.lock().unwrap().prepared += 1;
            Ok(())
        }
        fn warm_up(&mut self) -> Result<(), String> {
            self.0.lock().unwrap().warmed += 1;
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
    fn in_a_race_the_model_stays_loaded() {
        let log = Arc::new(Mutex::new(Log::default()));
        let mut l = Listener::with(Box::new(Fake(Arc::clone(&log))), "pt-PT");
        let seen = || {
            let l = log.lock().unwrap();
            (l.warmed, l.unloaded)
        };
        // Chama-se a cada pacote; só conta quando muda.
        l.keep_loaded(false);
        for _ in 0..100 {
            l.keep_loaded(true);
        }
        for _ in 0..2 {
            l.submit(audio(16_000)).unwrap();
            wait(&l);
        }
        assert_eq!(seen(), (1, 0));
        // Acabou a corrida: sai da memória já, e volta a sair depois de cada pergunta.
        l.keep_loaded(false);
        l.submit(audio(16_000)).unwrap();
        wait(&l);
        assert_eq!(seen(), (1, 2));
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
