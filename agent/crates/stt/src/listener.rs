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
//! Medido em Linux, num PC de 4 núcleos: carregar leva 0,4 s com o ficheiro já em memória e 0,7 s do
//! disco (mais 0,4 s a 1 s na primeira conta, enquanto o resto do ficheiro vem). Carregado, são 420 MB
//! de memória e 480 MB do ficheiro, que o sistema pode recuperar. Por isso fica carregado durante a
//! corrida e só aí.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use crate::helper::{Helper, HelperError, Launch};
use crate::model::Verified;
use crate::{Audio, Recording};

/// Um modelo preparado sem pergunta a seguir (botão preso, microfone que não abriu) sai da
/// memória ao fim disto.
pub const IDLE_UNLOAD: Duration = Duration::from_secs(30);

/// O que se perceber mais do que isto depois de ele largar o botão deita-se fora: "box nesta volta" ouvido
/// tarde já podia ser outra volta. Quem usa isto pede-lhe para repetir. (É o tempo que o engenheiro espera pela
/// resposta antes de voltar a dizer o que o piloto cortou: `HEAR_OUT_MS`, no `arbiter.rs`.)
pub const TOO_LATE: Duration = Duration::from_secs(4);

/// Pedidos à espera na thread do reconhecimento (mais do que isto: o novo perde-se).
const QUEUE: usize = 4;

/// O que se ouviu numa pergunta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// Texto reconhecido (nunca vazio).
    Text(String),
    /// Não houve fala (silêncio, ruído, curto demais).
    Nothing,
    /// Só se soube o que ele disse passado [`TOO_LATE`]: já não serve.
    Late,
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

fn work(
    mut t: Box<dyn Transcriber + Send>,
    jobs: mpsc::Receiver<Job>,
    out: mpsc::Sender<(Instant, Heard)>,
) {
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
                // Ficou à espera de outras (o PC engasgou-se): nem se tenta.
                let heard = if released.elapsed() >= TOO_LATE {
                    Heard::Late
                } else {
                    match t.transcribe(&audio.to_16k(), &code) {
                        Ok(text) if text.trim().is_empty() => Heard::Nothing,
                        Ok(text) => Heard::Text(text),
                        Err(e) => Heard::Failed(e),
                    }
                };
                // O som da pergunta acaba aqui. Fora das corridas, o modelo também sai da memória.
                drop(audio);
                if !keep {
                    t.unload();
                }
                if out.send((released, heard)).is_err() {
                    return;
                }
            }
        }
    }
}

/// Microfone e reconhecimento.
pub struct Listener {
    jobs: mpsc::SyncSender<Job>,
    /// O que se ouviu em cada pergunta, e quando é que ele largou o botão.
    heard: mpsc::Receiver<(Instant, Heard)>,
    /// Gravação em curso (o botão está carregado).
    rec: Option<Recording>,
    code: String,
    keep: bool,
    process: Arc<AtomicU32>,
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
        let released = Instant::now();
        let audio = rec.finish().map_err(|e| e.to_string())?;
        self.submit_from(audio, released)
    }

    /// Manda reconhecer um som já gravado. Com a fila cheia, perde-se.
    pub fn submit(&self, audio: Audio) -> Result<(), String> {
        self.submit_from(audio, Instant::now())
    }

    fn submit_from(&self, audio: Audio, released: Instant) -> Result<(), String> {
        let job = Job::Transcribe {
            audio,
            code: self.code.clone(),
            released,
        };
        self.jobs
            .try_send(job)
            .map_err(|_| "reconhecimento de voz ocupado: a pergunta perdeu-se".to_string())
    }

    /// Toque curto ou botão preso: fecha o microfone e esquece o som.
    pub fn cancel(&mut self) {
        self.rec = None;
    }

    /// O que se ouviu na última pergunta, se já estiver pronto. O que chegar tarde demais ([`TOO_LATE`])
    /// perde-se: nunca se faz agora o que ele pediu noutra altura.
    pub fn try_heard(&self) -> Option<Heard> {
        let (released, heard) = self.heard.try_recv().ok()?;
        Some(match heard {
            Heard::Text(_) if released.elapsed() >= TOO_LATE => Heard::Late,
            h => h,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    /// "Box" que só se percebeu segundos depois não vira um pedido de agora.
    #[test]
    fn what_comes_too_late_is_not_said_again() {
        let log = Arc::new(Mutex::new(Log::default()));
        let l = Listener::with(Box::new(Fake(Arc::clone(&log))), "pt-PT");
        let before = |d: Duration| Instant::now().checked_sub(d).unwrap();
        // Ficou na fila mais do que isso: nem se reconhece.
        l.submit_from(audio(16_000), before(TOO_LATE)).unwrap();
        assert_eq!(wait(&l), Heard::Late);
        assert!(log.lock().unwrap().langs.is_empty());
        // Percebeu-se a tempo, mas só se foi ver depois.
        let quase = TOO_LATE - Duration::from_millis(300);
        l.submit_from(audio(16_000), before(quase)).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(wait(&l), Heard::Late);
        assert_eq!(log.lock().unwrap().langs.len(), 1);
        // Um segundo não é tarde.
        l.submit_from(audio(16_000), before(Duration::from_secs(1)))
            .unwrap();
        assert_eq!(wait(&l), Heard::Text("modo corrida".into()));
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
