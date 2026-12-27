//! O ouvinte: microfone + reconhecimento, cada um na sua thread.
//!
//! - [`Listener::keep_ready`]: há corrida → o microfone fica preparado, parado (não ouve nada).
//! - [`Listener::keep_loaded`]: há corrida → o modelo carrega já e fica carregado.
//! - [`Listener::press`]: o botão foi carregado → liga o microfone (já, para não perder o início da
//!   pergunta).
//! - [`Listener::prepare`]: passou o tempo de um toque, é mesmo uma pergunta → carrega o modelo enquanto o
//!   piloto fala, se ainda não estiver.
//! - [`Listener::release`]: o piloto acabou de falar → ouve mais um instante ([`crate::mic::TAIL`]), fecha o
//!   microfone e manda o som para reconhecer.
//! - [`Listener::hush`]: o engenheiro vai falar → esse instante acaba já.
//! - [`Listener::cancel`]: toque curto ("repete") ou botão preso → fecha o microfone e o som perde-se sem
//!   ser ouvido.
//! - [`Listener::try_heard`]: o resultado, quando estiver pronto (nunca bloqueia).
//!
//! Nada disto espera pelo microfone nem pelo reconhecimento: quem chama pode ser a thread
//! da telemetria. O som de cada pergunta só existe na memória até ser reconhecido.
//!
//! Medido num PC de 4 núcleos, com 2 threads: carregar leva 0,4 s com o ficheiro já em memória e
//! 0,7 s do disco (mais 0,4 s a 1 s na primeira conta, enquanto o resto do ficheiro vem). Carregado,
//! são 420 MB de memória e 480 MB do ficheiro, que o sistema pode recuperar. Por isso fica carregado
//! durante a corrida e só aí.

use std::sync::{Arc, mpsc};

use crate::helper::{Helper, HelperError, Launch};
use crate::mic::{Deliver, Microphone};
use crate::model::Verified;
use crate::{Audio, MicError, onset};

/// Um modelo preparado sem pergunta a seguir (botão preso, microfone que não abriu) sai da
/// memória ao fim disto.
pub const IDLE_UNLOAD: std::time::Duration = std::time::Duration::from_secs(30);

/// Pedidos à espera na thread do reconhecimento (mais do que isto: o novo perde-se).
const QUEUE: usize = 4;

/// O que se ouviu numa pergunta, e como.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    pub what: What,
    /// Pode faltar um bocado à frase: já se falava quando o som começou, ou o som parou a meio. "Não
    /// vou às boxes" pode ter ficado "Vou às boxes".
    pub cut: bool,
    /// Como correu a gravação, para o registo: só números ([`Audio::note`]). `None`: não houve gravação.
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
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
                let speech = onset::speech_at_start(&samples);
                let (cut, note) = (speech || audio.stopped, Some(audio.note(speech)));
                drop(audio);
                let what = if samples.is_empty() {
                    What::Nothing
                } else {
                    match t.transcribe(&samples, &code) {
                        Ok(text) if text.trim().is_empty() => What::Nothing,
                        Ok(text) => What::Text(text),
                        Err(e) => What::Failed(e),
                    }
                };
                let heard = Heard { what, cut, note };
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

/// Manda reconhecer. Com a fila cheia, a pergunta perde-se.
fn submit(jobs: &mpsc::SyncSender<Job>, audio: Audio, code: String) -> Result<(), String> {
    jobs.try_send(Job::Transcribe { audio, code })
        .map_err(|_| "reconhecimento de voz ocupado: a pergunta perdeu-se".to_string())
}

/// Microfone e reconhecimento.
pub struct Listener {
    jobs: mpsc::SyncSender<Job>,
    heard: mpsc::Receiver<Heard>,
    mic: Microphone,
    /// O botão está carregado.
    held: bool,
    code: String,
    keep: bool,
    ready: bool,
}

impl std::fmt::Debug for Listener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listener")
            .field("recording", &self.held)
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
        Self::with_mic(t, code, Microphone::new)
    }

    fn with_mic(
        t: Box<dyn Transcriber + Send>,
        code: &str,
        mic: impl FnOnce(Deliver) -> Microphone,
    ) -> Self {
        let (jobs, jobs_rx) = mpsc::sync_channel(QUEUE);
        let (out, heard) = mpsc::channel();
        // O que o microfone ouve segue da thread dele para a do reconhecimento.
        let (to, back) = (jobs.clone(), out.clone());
        let mic = mic(Arc::new(move |audio: Result<Audio, MicError>, code| {
            let sent = audio
                .map_err(|e| e.to_string())
                .and_then(|a| submit(&to, a, code));
            if let Err(e) = sent {
                let _ = back.send(Heard {
                    what: What::Failed(e),
                    cut: false,
                    note: None,
                });
            }
        }));
        // Sem thread não há reconhecimento: as perguntas dão "ocupado" (ver `submit`).
        let _ = std::thread::Builder::new()
            .name("reconhecimento".into())
            .spawn(move || work(t, jobs_rx, out));
        Self {
            jobs,
            heard,
            mic,
            held: false,
            code: code.to_string(),
            keep: false,
            ready: false,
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

    /// Há corrida (`true`): o microfone fica preparado, para se ligar assim que ele carregue no botão.
    /// Parado, não ouve nada. Fora dela larga-se. Pode chamar-se a cada pacote, como
    /// [`Self::keep_loaded`].
    pub fn keep_ready(&mut self, on: bool) {
        if on != self.ready {
            self.ready = on;
            self.mic.keep_ready(on);
        }
    }

    /// Muda a língua das próximas perguntas.
    pub fn set_language(&mut self, code: &str) {
        self.code = code.to_string();
    }

    /// O microfone está ligado porque o botão está carregado.
    pub fn recording(&self) -> bool {
        self.held
    }

    /// Botão carregado: liga o microfone (se ainda não estiver). Não espera por ele.
    pub fn press(&mut self) {
        if !std::mem::replace(&mut self.held, true) {
            self.mic.press();
        }
    }

    /// É mesmo uma pergunta (não um toque): carrega o modelo enquanto o piloto fala.
    pub fn prepare(&self) {
        let _ = self.jobs.try_send(Job::Prepare);
    }

    /// Botão largado depois de falar: ouve mais um instante, fecha o microfone e manda reconhecer. O
    /// resultado (ou o que falhou) chega por [`Self::try_heard`]. Sem gravação aberta não faz nada.
    pub fn release(&mut self) {
        if std::mem::take(&mut self.held) {
            self.mic.release(&self.code);
        }
    }

    /// Manda reconhecer um som já gravado. Com a fila cheia, perde-se.
    pub fn submit(&self, audio: Audio) -> Result<(), String> {
        submit(&self.jobs, audio, self.code.clone())
    }

    /// Toque curto ou botão preso: fecha o microfone e esquece o som.
    pub fn cancel(&mut self) {
        if std::mem::take(&mut self.held) {
            self.mic.cancel();
        }
    }

    /// O engenheiro vai falar: o fim da pergunta que ainda se ouvia acaba já, para não o apanhar a ele.
    pub fn hush(&mut self) {
        self.mic.hush();
    }

    /// O que se ouviu na última pergunta, se já estiver pronto.
    pub fn try_heard(&self) -> Option<Heard> {
        self.heard.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mic::tests::Fake as FakeCard;
    use std::sync::Mutex;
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
                1 => Err("falhou".into()),
                2 => Ok(" ".into()),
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
            ..Audio::default()
        }
    }

    fn wait(l: &Listener) -> What {
        wait_all(l).what
    }

    fn wait_all(l: &Listener) -> Heard {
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
        assert_eq!(wait(&l), What::Text("modo corrida".into()));
        l.submit(audio(0)).unwrap();
        assert_eq!(wait(&l), What::Nothing);
        l.submit(audio(2)).unwrap();
        assert_eq!(wait(&l), What::Nothing);
        l.set_language("es-ES");
        l.submit(audio(1)).unwrap();
        assert_eq!(wait(&l), What::Failed("falhou".into()));
        let log = log.lock().unwrap();
        assert_eq!(log.langs, ["pt-PT", "pt-PT", "es-ES"]);
        // O modelo sai da memória depois de cada resposta.
        assert_eq!(log.unloaded, 4);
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

    /// O que chega ao engenheiro, do botão ao texto, com um microfone falso.
    fn listener(card: &FakeCard) -> (Listener, Arc<Mutex<Log>>) {
        let log = Arc::new(Mutex::new(Log::default()));
        let t = Box::new(Fake(Arc::clone(&log)));
        let l = Listener::with_mic(t, "pt-PT", |d| Microphone::with(Arc::new(card.clone()), d));
        (l, log)
    }

    #[test]
    fn from_the_button_to_the_text() {
        let card = FakeCard::new(crate::SAMPLE_RATE);
        let (mut l, _) = listener(&card);
        // Largar sem ter carregado não faz nada.
        l.release();
        assert!(!l.recording());
        l.press();
        // Chama-se a cada pacote com o botão carregado: é a mesma pergunta.
        l.press();
        assert!(l.recording());
        card.wait_for((1, 1));
        card.sound(&[0.0; 8_000]);
        card.sound(&[0.5; 8_000]);
        l.release();
        assert!(!l.recording());
        // O fim da frase ainda se ouve.
        std::thread::sleep(crate::mic::TAIL / 2);
        card.sound(&[0.0; 1_600]);
        let h = wait_all(&l);
        assert_eq!(h.what, What::Text("modo corrida".into()));
        assert!(!h.cut);
        assert!(h.note.unwrap().contains("1,1 s de som"));
        assert_eq!(card.lock().opened, 1);
    }

    #[test]
    fn a_sentence_that_may_be_cut_says_so() {
        // Já se falava quando o som começou.
        let card = FakeCard::new(crate::SAMPLE_RATE);
        let (mut l, _) = listener(&card);
        l.press();
        card.wait_for((1, 1));
        card.sound(&[0.5; 8_000]);
        card.sound(&[0.0; 8_000]);
        l.release();
        let h = wait_all(&l);
        assert!(h.cut);
        assert!(h.note.unwrap().contains("já se falava no início"));
        // O microfone desligou-se a meio.
        l.press();
        card.wait_for((1, 1));
        card.sound(&[0.0; 8_000]);
        card.sound(&[0.5; 8_000]);
        card.unplug();
        l.release();
        let h = wait_all(&l);
        assert!(h.cut);
        let note = h.note.unwrap();
        assert!(note.contains("o som parou antes do fim, erro do microfone"));
    }

    #[test]
    fn without_a_microphone_it_says_why() {
        let card = FakeCard::new(48_000);
        card.lock().device = 0;
        let (mut l, log) = listener(&card);
        l.press();
        l.prepare();
        l.release();
        let h = wait_all(&l);
        assert_eq!(h.what, What::Failed(MicError::NoDevice.to_string()));
        assert_eq!(h.note, None);
        // Um toque não chega ao reconhecimento.
        card.lock().device = 1;
        l.press();
        l.cancel();
        assert!(!l.recording());
        std::thread::sleep(crate::mic::TAIL + Duration::from_millis(100));
        assert_eq!(l.try_heard(), None);
        let log = log.lock().unwrap();
        assert_eq!((log.prepared, log.langs.len()), (1, 0));
    }

    #[test]
    fn it_is_ready_only_in_a_race() {
        let card = FakeCard::new(48_000);
        let (mut l, _) = listener(&card);
        for _ in 0..100 {
            l.keep_ready(true);
        }
        card.wait_for((1, 0));
        assert_eq!(card.lock().opened, 1);
        l.keep_ready(false);
        card.wait_for((0, 0));
    }

    /// Com a placa de som a sério (nas máquinas dos testes não há): o botão nunca bloqueia.
    #[test]
    fn the_real_microphone_never_blocks_the_button() {
        let log = Arc::new(Mutex::new(Log::default()));
        let mut l = Listener::with(Box::new(Fake(log)), "pt-PT");
        let t = std::time::Instant::now();
        l.keep_ready(true);
        l.press();
        l.release();
        l.press();
        l.cancel();
        assert!(t.elapsed() < Duration::from_millis(500));
        assert!(!l.recording());
    }
}
