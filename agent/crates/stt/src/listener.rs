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
//! - [`Listener::try_heard`]: o resultado, quando estiver pronto, ou que já não chega a tempo (nunca bloqueia).
//!
//! Nada disto espera pelo microfone nem pelo reconhecimento: quem chama pode ser a thread
//! da telemetria. O som de cada pergunta só existe na memória até ser reconhecido.
//!
//! Medido em Linux, num PC de 4 núcleos: com o ficheiro já em memória, carregar leva 0,1 s e a primeira
//! conta 0,35 s (do disco, mais o tempo de o ler). Carregado, são cerca de 110 MB de memória própria
//! (perto de 190 MB enquanto se percebe uma fala de 20 s) e os 415 MB do ficheiro, que o sistema pode
//! recuperar. Por isso fica carregado durante a corrida e só aí.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use crate::helper::{Helper, HelperError, Launch};
use crate::mic::{Deliver, Microphone};
use crate::model::Verified;
use crate::{Audio, MicError, onset};

/// Um modelo preparado sem pergunta a seguir (botão preso, microfone que não abriu) sai da
/// memória ao fim disto.
pub const IDLE_UNLOAD: Duration = Duration::from_secs(30);

/// O que se perceber mais do que isto depois de ele largar o botão deita-se fora: "box nesta volta" ouvido
/// tarde já podia ser outra volta. Quem usa isto pede-lhe para repetir. (É o tempo que o engenheiro espera pela
/// resposta antes de voltar a dizer o que o piloto cortou: `HEAR_OUT_MS`, no `arbiter.rs`.)
pub const TOO_LATE: Duration = Duration::from_secs(4);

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
    /// Não se soube o que ele disse antes de [`TOO_LATE`]: já não serve.
    Late,
    /// O microfone não abriu, ou não respondeu até lá (mensagem para o registo).
    NoMic(String),
    /// O reconhecimento falhou (mensagem para o registo).
    Failed(String),
}

/// Sem gravação.
impl From<What> for Heard {
    fn from(what: What) -> Self {
        Self {
            what,
            cut: false,
            note: None,
        }
    }
}

enum Job {
    Prepare,
    /// Ficar (ou deixar de ficar) com o modelo carregado entre perguntas.
    Keep(bool),
    Transcribe {
        audio: Audio,
        code: String,
        /// Quando ele largou o botão.
        released: Instant,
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
    /// Quanto se espera pelo texto.
    timeout: Duration,
    /// O número do processo, para quem o quiser medir (0: não há).
    id: Arc<AtomicU32>,
}

impl Remote {
    /// O processo, ligado. Um que estava parado à espera e entretanto acabou (outro programa fechou-o, por
    /// exemplo) arranca-se outra vez.
    fn helper(&mut self) -> Result<&mut Helper, HelperError> {
        if self.helper.as_mut().is_none_or(Helper::ended) {
            self.unload();
            let path = self.model.path().ok_or_else(|| {
                HelperError::Said("modelo de voz: em falta ou não confere".into())
            })?;
            let h = Helper::start(&self.launch, path)?;
            self.id.store(h.id(), Ordering::Relaxed);
            self.helper = Some(h);
        }
        self.helper
            .as_mut()
            .ok_or(HelperError::Gone("não arrancou"))
    }

    /// Faz um pedido. Só se repete, uma vez, se o processo já tinha acabado antes dele. Sem resposta a tempo
    /// não: o piloto já esperou, e o som que pôs o processo a andar às voltas (ou o fez acabar) faria o mesmo
    /// outra vez.
    fn ask<T>(&mut self, f: impl Fn(&mut Helper) -> Result<T, HelperError>) -> Result<T, String> {
        let mut r = self.helper().and_then(&f);
        if matches!(r, Err(HelperError::Ended)) {
            self.unload();
            r = self.helper().and_then(&f);
        }
        if matches!(r, Err(HelperError::Ended | HelperError::Gone(_))) {
            self.unload();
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
        let timeout = self.timeout;
        self.ask(|h| h.transcribe(samples, code, timeout))
    }

    fn unload(&mut self) {
        self.id.store(0, Ordering::Relaxed);
        self.helper = None;
    }
}

fn work(mut t: Box<dyn Transcriber + Send>, jobs: mpsc::Receiver<Job>, out: mpsc::Sender<Reply>) {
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
            Job::Transcribe {
                audio,
                code,
                released,
            } => {
                let samples = audio.to_16k();
                let speech = onset::speech_at_start(&samples);
                let (cut, note) = (speech || audio.stopped, Some(audio.note(speech)));
                drop(audio);
                let what = if samples.is_empty() {
                    What::Nothing
                } else if released.elapsed() >= TOO_LATE {
                    // Ficou à espera de outras (o PC engasgou-se): nem se tenta.
                    What::Late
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
                if out.send((released, Some(heard))).is_err() {
                    return;
                }
            }
        }
    }
}

/// Manda reconhecer. Com a fila cheia, a pergunta perde-se.
fn submit(
    jobs: &mpsc::SyncSender<Job>,
    audio: Audio,
    code: String,
    released: Instant,
) -> Result<(), String> {
    let job = Job::Transcribe {
        audio,
        code,
        released,
    };
    jobs.try_send(job)
        .map_err(|_| "reconhecimento de voz ocupado: a pergunta perdeu-se".to_string())
}

/// Quando é que ele largou o botão, e o que se ouviu. `None`: o microfone já entregou o som, falta reconhecê-lo.
type Reply = (Instant, Option<Heard>);

/// Uma pergunta por responder.
struct Asked {
    released: Instant,
    /// O microfone já entregou o som.
    recorded: bool,
}

/// Microfone e reconhecimento.
pub struct Listener {
    jobs: mpsc::SyncSender<Job>,
    heard: mpsc::Receiver<Reply>,
    asked: RefCell<Vec<Asked>>,
    mic: Microphone,
    /// O botão está carregado.
    held: bool,
    code: String,
    keep: bool,
    ready: bool,
    process: Arc<AtomicU32>,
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
        let id = Arc::new(AtomicU32::new(0));
        let remote = Remote {
            model,
            launch,
            helper: None,
            timeout: TOO_LATE,
            id: Arc::clone(&id),
        };
        Self {
            process: id,
            ..Self::with(Box::new(remote), code)
        }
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
        let mic = mic(Arc::new(
            move |audio: Result<Audio, MicError>, code, released| {
                let heard = match audio {
                    Err(e) => Some(What::NoMic(e.to_string())),
                    Ok(a) => {
                        let _ = back.send((released, None));
                        submit(&to, a, code, released).err().map(What::Failed)
                    }
                };
                if let Some(what) = heard {
                    let _ = back.send((released, Some(what.into())));
                }
            },
        ));
        // Sem thread não há reconhecimento: as perguntas dão "ocupado" (ver `submit`).
        let _ = std::thread::Builder::new()
            .name("reconhecimento".into())
            .spawn(move || work(t, jobs_rx, out));
        Self {
            jobs,
            heard,
            asked: RefCell::default(),
            mic,
            held: false,
            code: code.to_string(),
            keep: false,
            ready: false,
            process: Arc::default(),
        }
    }

    /// O número do processo que reconhece a voz, enquanto existe.
    pub fn process(&self) -> Option<u32> {
        Some(self.process.load(Ordering::Relaxed)).filter(|&id| id != 0)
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
            let released = self.mic.release(&self.code);
            self.asks(released, false);
        }
    }

    fn asks(&self, released: Instant, recorded: bool) {
        self.asked.borrow_mut().push(Asked { released, recorded });
    }

    /// Manda reconhecer um som já gravado. Com a fila cheia, perde-se.
    pub fn submit(&self, audio: Audio) -> Result<(), String> {
        self.submit_from(audio, Instant::now())
    }

    fn submit_from(&self, audio: Audio, released: Instant) -> Result<(), String> {
        submit(&self.jobs, audio, self.code.clone(), released)?;
        self.asks(released, true);
        Ok(())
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

    /// O que se ouviu numa pergunta, se já estiver pronto. O que chegar tarde demais ([`TOO_LATE`]) perde-se:
    /// nunca se faz agora o que ele pediu noutra altura. E não se espera por isso: com o microfone preso a
    /// abrir, ou o modelo ainda a carregar, diz-se nessa altura que não se ouviu. Cada pergunta tem uma resposta
    /// só.
    pub fn try_heard(&self) -> Option<Heard> {
        let mut asked = self.asked.borrow_mut();
        for (released, heard) in self.heard.try_iter() {
            let Some(i) = asked.iter().position(|a| a.released == released) else {
                // Já se disse que não se ouviu.
                continue;
            };
            let Some(mut heard) = heard else {
                asked[i].recorded = true;
                continue;
            };
            asked.remove(i);
            if matches!(heard.what, What::Text(_)) && released.elapsed() >= TOO_LATE {
                heard.what = What::Late;
            }
            return Some(heard);
        }
        let lost = |a: &Asked| a.released.elapsed() >= TOO_LATE;
        let i = asked.iter().position(lost)?;
        let what = if asked.remove(i).recorded {
            What::Late
        } else {
            What::NoMic("o microfone não respondeu a tempo".into())
        };
        Some(what.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mic::tests::Fake as FakeCard;
    use std::sync::Mutex;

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

    /// "Box" que só se percebeu segundos depois não vira um pedido de agora.
    #[test]
    fn what_comes_too_late_is_not_said_again() {
        let log = Arc::new(Mutex::new(Log::default()));
        let l = Listener::with(Box::new(Fake(Arc::clone(&log))), "pt-PT");
        let before = |d: Duration| Instant::now().checked_sub(d).unwrap();
        // Ficou na fila mais do que isso: nem se reconhece.
        l.submit_from(audio(16_000), before(TOO_LATE)).unwrap();
        assert_eq!(wait(&l), What::Late);
        assert!(log.lock().unwrap().langs.is_empty());
        // Percebeu-se a tempo, mas só se foi ver depois.
        let quase = TOO_LATE - Duration::from_millis(300);
        l.submit_from(audio(16_000), before(quase)).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(wait(&l), What::Late);
        assert_eq!(log.lock().unwrap().langs.len(), 1);
        // Um segundo não é tarde.
        l.submit_from(audio(16_000), before(Duration::from_secs(1)))
            .unwrap();
        assert_eq!(wait(&l), What::Text("modo corrida".into()));
    }

    /// Um processo de faz de conta: responde ao modelo e a seguir faz `then`. Cada arranque deixa uma linha em
    /// `arranques`.
    #[cfg(unix)]
    fn remote(name: &str, then: &str) -> (Remote, impl Fn() -> usize) {
        let dir =
            std::env::temp_dir().join(format!("drivingai-ouvinte-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (file, starts) = (dir.join("modelo.bin"), dir.join("arranques"));
        let _ = std::fs::remove_file(&starts);
        std::fs::write(&file, b"x").unwrap();
        let model = crate::ModelFile {
            file_name: "modelo.bin",
            url: "",
            sha256: "2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881",
            bytes: 1,
        };
        // O pedido do modelo: 5 bytes e o caminho dele.
        let load = 5 + file.to_str().unwrap().len();
        let ok = r"printf 'K\000\000\000\000'";
        let script = format!(
            "echo >> '{}'; head -c {load} > /dev/null; {ok}; {then}",
            starts.display()
        );
        let r = Remote {
            model: Verified::check(&file, &model).unwrap(),
            launch: Launch {
                exe: "/bin/sh".into(),
                args: vec!["-c".into(), script.into()],
            },
            helper: None,
            timeout: Duration::from_millis(300),
            id: Arc::default(),
        };
        let count = move || {
            std::fs::read_to_string(&starts)
                .unwrap_or_default()
                .lines()
                .count()
        };
        (r, count)
    }

    /// Sem resposta a tempo, ou o processo acabou com este som: não se tenta outra vez, porque o piloto já
    /// esperou. O pedido seguinte tem um processo novo.
    #[cfg(unix)]
    #[test]
    fn a_question_without_an_answer_is_not_asked_twice() {
        for (name, then) in [
            ("parado", "head -c 5 > /dev/null; exec sleep 30"),
            ("acabou", "head -c 5 > /dev/null; exit 3"),
        ] {
            let (mut r, starts) = remote(name, then);
            r.prepare().unwrap();
            assert_eq!(starts(), 1, "{name}");
            let t = Instant::now();
            assert!(r.transcribe(&[0.0; 10], "pt-PT").is_err(), "{name}");
            assert!(t.elapsed() < Duration::from_secs(2), "{name}");
            assert_eq!(starts(), 1, "{name}");
            assert!(r.transcribe(&[0.0; 10], "pt-PT").is_err(), "{name}");
            assert_eq!(starts(), 2, "{name}");
        }
    }

    /// O processo que acabou enquanto esperava pela próxima pergunta não a estraga.
    #[cfg(unix)]
    #[test]
    fn a_helper_that_ended_while_waiting_is_started_again() {
        let (mut r, starts) = remote("morto", "exec sleep 30");
        r.prepare().unwrap();
        let id = r.helper.as_ref().unwrap().id();
        let kill = std::process::Command::new("kill")
            .args(["-9", &id.to_string()])
            .status();
        assert!(kill.unwrap().success());
        std::thread::sleep(Duration::from_millis(100));
        r.prepare().unwrap();
        assert_eq!(starts(), 2);
        // Está a acabar, e só se dá por isso ao fazer o pedido: arranca-se outro e pede-se-lhe, uma vez só.
        let (mut r, starts) = remote("a-acabar", "exec sleep 30 0<&-");
        r.prepare().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(r.transcribe(&[0.0; 100_000], "pt-PT").is_err());
        assert_eq!(starts(), 2);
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
        assert_eq!(h.what, What::NoMic(MicError::NoDevice.to_string()));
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

    /// O microfone preso a abrir (um controlador avariado, uns auscultadores que não respondem): cada pergunta
    /// tem resposta a tempo, e uma só, que diz que foi ele. O que chegar depois já não interessa.
    #[test]
    fn a_microphone_stuck_opening_still_gets_an_answer() {
        let card = FakeCard::new(crate::SAMPLE_RATE);
        card.lock().slow = TOO_LATE + Duration::from_secs(1);
        let (mut l, log) = listener(&card);
        let mut asked = Vec::new();
        for _ in 0..2 {
            l.press();
            std::thread::sleep(Duration::from_millis(400));
            l.release();
            asked.push(Instant::now());
        }
        assert_eq!(l.try_heard(), None);
        for t in asked {
            let h = loop {
                assert!(t.elapsed() < TOO_LATE + Duration::from_millis(500));
                if let Some(h) = l.try_heard() {
                    break h;
                }
                std::thread::sleep(Duration::from_millis(10));
            };
            assert!(matches!(h.what, What::NoMic(_)), "{h:?}");
        }
        // Já abriu, para as duas.
        std::thread::sleep(Duration::from_millis(2_500));
        assert_eq!(l.try_heard(), None);
        assert!(log.lock().unwrap().langs.is_empty());
        card.lock().slow = Duration::ZERO;
        l.press();
        card.wait_for((1, 1));
        card.sound(&[0.1; 16_000]);
        l.release();
        assert_eq!(wait(&l), What::Text("modo corrida".into()));
    }

    /// O som chegou, e o reconhecimento é que não responde: também não se espera por ele.
    #[test]
    fn a_recognizer_that_hangs_is_late() {
        struct Hangs;
        impl Transcriber for Hangs {
            fn transcribe(&mut self, _: &[f32], _: &str) -> Result<String, String> {
                std::thread::sleep(TOO_LATE + Duration::from_secs(1));
                Ok("box".into())
            }
        }
        let card = FakeCard::new(crate::SAMPLE_RATE);
        let mut l = Listener::with_mic(Box::new(Hangs), "pt-PT", |d| {
            Microphone::with(Arc::new(card.clone()), d)
        });
        l.press();
        card.wait_for((1, 1));
        card.sound(&[0.1; 16_000]);
        l.release();
        let t = Instant::now();
        while t.elapsed() < TOO_LATE - Duration::from_millis(200) {
            assert_eq!(l.try_heard(), None);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(wait(&l), What::Late);
        assert!(t.elapsed() < TOO_LATE + Duration::from_millis(500));
        std::thread::sleep(Duration::from_millis(1_500));
        assert_eq!(l.try_heard(), None);
    }

    /// Não chegou som nenhum: por muito que o microfone tenha demorado, foi ele, e não o reconhecimento.
    #[test]
    fn late_without_a_sound_is_the_microphones_fault() {
        let (jobs, jobs_rx) = mpsc::channel();
        let (out, heard) = mpsc::channel();
        let log = Arc::new(Mutex::new(Log::default()));
        std::thread::spawn(move || work(Box::new(Fake(log)), jobs_rx, out));
        for (samples, what) in [(0, What::Nothing), (16_000, What::Late)] {
            let job = Job::Transcribe {
                audio: audio(samples),
                code: "pt-PT".into(),
                released: Instant::now().checked_sub(TOO_LATE).unwrap(),
            };
            jobs.send(job).unwrap();
            let (_, h) = heard.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(h.unwrap().what, what, "{samples}");
        }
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
