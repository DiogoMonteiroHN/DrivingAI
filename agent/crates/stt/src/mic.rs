//! O microfone: preparado durante a corrida, mas parado, e ligado só enquanto o piloto segura o botão.
//!
//! Abrir o microfone leva tempo, e o piloto começa logo a falar: sem os primeiros 100 ms, "Não vou às
//! boxes" ouve-se "Vou às boxes". Por isso uma thread própria ([`Microphone`]) escolhe o microfone e
//! prepara a captura assim que há corrida ([`Microphone::keep_ready`]; para a app, há corrida enquanto o jogo
//! envia dados, também num treino); o botão só a liga. Quem chama nunca espera (pode ser a thread da
//! telemetria).
//!
//! **Nada se ouve fora do botão.** Preparado não é ligado: no Windows, `IAudioClient::Initialize` reserva
//! a captura e o som só começa com `Start` (a cpal só o chama em `play`). Depois de largar o botão ouve-se
//! mais [`TAIL`], para não cortar a última palavra, e nem isso se o engenheiro for falar
//! ([`Microphone::hush`]). O som fica só na memória (no máximo [`crate::MAX_SECS`] segundos), nunca no
//! disco.
//!
//! **Cada pergunta tem a sua captura.** `pause` (`IAudioClient::Stop`) pára-a mesmo, mas deixa no Windows
//! o último bocado de som, que saía no princípio da pergunta seguinte; a cpal não tem como o deitar fora.
//! Por isso, no fim de cada pergunta a captura fecha-se e prepara-se outra, que nasce vazia.
//!
//! **Auscultadores Bluetooth:** com o microfone deles aberto, o Windows passa o som do jogo para qualidade
//! de chamada (mono, 8 ou 16 kHz). Um microfone desses, ou um que não se saiba como está ligado
//! ([`Mic::hands_free`]), nunca fica preparado: só fica escolhido, e abre-se com o botão, como antes.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, InterfaceType, SampleFormat, SizedSample};

use crate::MAX_SECS;

/// Quanto se ouve depois de ele largar o botão. Medido: sem os últimos 200 ms percebem-se 41 % dos
/// pedidos, em vez de 60 % (pt-PT).
pub const TAIL: Duration = Duration::from_millis(200);

/// A gravação fecha-se sozinha passado isto (segurança, se ninguém a fechar).
const SAFETY_CLOSE: Duration = Duration::from_secs(MAX_SECS as u64 + 5);

/// Um microfone preparado que falhe (desligado, outro por defeito) prepara-se outra vez passado isto,
/// e só algumas vezes seguidas: o botão abre-o na hora de qualquer maneira.
const PREPARE_AGAIN: Duration = Duration::from_secs(1);
const MAX_TRIES: u32 = 3;

/// O som chega de 10 em 10 ms: sem nenhum há mais do que isto, deixou de chegar.
const SILENT: Duration = Duration::from_millis(150);

/// O controlador de som não respondeu em tanto tempo: a pergunta seguinte usa outra thread. (Abrir uns
/// auscultadores Bluetooth pode levar alguns segundos.)
const HUNG: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicError {
    /// Não há microfone (ou o Windows não deixa usá-lo).
    NoDevice,
    /// O microfone existe mas não abriu.
    Open(String),
}

impl std::fmt::Display for MicError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MicError::NoDevice => write!(f, "sem microfone"),
            MicError::Open(e) => write!(f, "o microfone não abriu: {e}"),
        }
    }
}

impl std::error::Error for MicError {}

/// Um microfone escolhido, ainda por abrir. Largá-lo fecha-o.
pub(crate) trait Mic: Send {
    fn rate(&self) -> u32;
    /// Abri-lo pode passar o som do jogo para qualidade de chamada (auscultadores Bluetooth), ou não se sabe.
    fn hands_free(&self) -> bool;
    /// Ainda é este o microfone padrão.
    fn still_default(&self) -> bool;
    /// Prepara a captura, parada. O que ouvir entrega-o a `sink`.
    fn open(&mut self, sink: Sink) -> Result<(), MicError>;
    /// Começa a ouvir.
    fn play(&mut self) -> Result<(), MicError>;
}

/// Quem sabe qual é o microfone (nos testes, um falso).
pub(crate) trait Host: Send + Sync {
    /// O microfone padrão e o formato dele. Não abre a captura.
    fn choose(&self) -> Result<Box<dyn Mic>, MicError>;
}

/// O que o microfone já ouviu (mono, à taxa do microfone).
#[derive(Debug, Default)]
struct Captured {
    /// O botão está carregado (ou acabou de se largar): só então se guarda alguma coisa.
    on: bool,
    mono: Vec<f32>,
    max: usize,
    /// Quando chegou o primeiro bocado de som, e o último.
    first: Option<Instant>,
    last: Option<Instant>,
    /// Bocados de som que se perderam pelo caminho.
    gaps: u32,
}

/// Para onde vai o que uma captura ouve.
pub(crate) struct Sink {
    buf: Arc<Mutex<Captured>>,
    /// De que captura é (ver [`Cmd::Broke`]).
    stream: u64,
    tx: mpsc::Sender<Cmd>,
}

impl Sink {
    /// Um bocado de som, com os canais entrelaçados. Corre na thread do som: nunca bloqueia nem pede
    /// memória (se a outra ponta estiver a ler, no instante em que se fecha, este bocado perde-se).
    pub fn push<T>(&self, data: &[T], channels: usize)
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        let Ok(mut b) = self.buf.try_lock() else {
            return;
        };
        if !b.on || channels == 0 {
            return;
        }
        let now = Instant::now();
        b.first.get_or_insert(now);
        b.last = Some(now);
        let room = b.max.saturating_sub(b.mono.len());
        b.mono
            .extend(data.chunks_exact(channels).take(room).map(|frame| {
                let sum: f32 = frame.iter().map(|s| f32::from_sample_(*s)).sum();
                sum / channels as f32
            }));
    }

    /// Perdeu-se um bocado de som, e a captura continua.
    pub fn gap(&self) {
        if let Ok(mut b) = self.buf.try_lock() {
            b.gaps += 1;
        }
    }

    /// A captura falhou: o microfone desligou-se, passou a ser outro, ou outra app ficou com ele.
    pub fn broke(&self, why: String) {
        let stream = self.stream;
        let _ = self.tx.send(Cmd::Broke { stream, why });
    }
}

/// O som de uma pergunta, ainda à taxa do microfone (passa a 16 kHz na thread do reconhecimento, nunca
/// na da telemetria), e como se ouviu.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Audio {
    pub mono: Vec<f32>,
    pub rate: u32,
    /// Quanto passou do botão ao primeiro som.
    pub first_sound: Option<Duration>,
    /// O microfone já estava preparado quando ele carregou no botão.
    pub prepared: bool,
    pub gaps: u32,
    /// O som parou de chegar antes do fim: pode faltar um bocado à frase.
    pub stopped: bool,
    /// O erro que o microfone deu a meio (pode ter continuado a ouvir: por exemplo, o padrão passou a ser
    /// outro).
    pub error: Option<String>,
}

impl Audio {
    /// Em mono a 16 kHz, para o reconhecimento.
    pub fn to_16k(&self) -> Vec<f32> {
        crate::resample::to_16k(&self.mono, self.rate)
    }

    /// Como se ouviu a pergunta, para o registo. Só números: nem o que se disse, nem o nome do microfone
    /// (que pode ter o nome da pessoa).
    pub fn note(&self, speech_at_start: bool) -> String {
        let how = if self.prepared {
            "já preparado"
        } else {
            "aberto na hora"
        };
        let mic = format!("(microfone {how}, {} Hz)", self.rate);
        let mut note = match self.first_sound {
            None => format!("pergunta: não chegou som nenhum {mic}"),
            Some(t) => {
                let secs = self.mono.len() as f32 / self.rate.max(1) as f32;
                let secs = format!("{secs:.1}").replace('.', ",");
                let start = if speech_at_start {
                    "já se falava no início"
                } else {
                    "sem fala no início"
                };
                format!(
                    "pergunta: primeiro som {} ms depois do botão {mic}, {secs} s de som, {start}",
                    t.as_millis()
                )
            }
        };
        // O microfone ainda a arrancar, ou um que corta o silêncio (ver `onset`).
        let zeros = self.mono.iter().take_while(|x| **x == 0.0).count();
        if zeros > 0 && zeros == self.mono.len() {
            note.push_str(", só zeros (microfone desligado no botão dele?)");
        } else if let Some(t @ 1..) = (zeros * 1000).checked_div(self.rate as usize) {
            note.push_str(&format!(", os primeiros {t} ms a zeros"));
        }
        if self.gaps > 0 {
            note.push_str(&format!(", {} falhas de som", self.gaps));
        }
        if self.stopped {
            note.push_str(", o som parou antes do fim");
        }
        if let Some(e) = &self.error {
            note.push_str(&format!(", erro do microfone: {e}"));
        }
        note
    }
}

/// O que se pede à thread do microfone.
enum Cmd {
    Keep(bool),
    Press {
        press: u64,
        at: Instant,
    },
    Release {
        at: Instant,
        code: String,
    },
    Cancel,
    Hush,
    /// A captura `stream` falhou.
    Broke {
        stream: u64,
        why: String,
    },
    Close,
}

/// Quem recebe cada pergunta acabada: o som (ou porque é que não há), a língua dela e quando é que ele largou
/// o botão.
pub(crate) type Deliver = Arc<dyn Fn(Result<Audio, MicError>, String, Instant) + Send + Sync>;

/// O que a thread do microfone e quem lhe pede partilham.
#[derive(Default)]
struct Shared {
    /// A pergunta que tem o botão carregado (0: nenhuma). Vê-se antes de ligar o microfone: se ele demorou
    /// a abrir e o botão já foi largado, não chega a ouvir.
    held: AtomicU64,
    /// Desde quando está a tratar de um pedido (ms desde que a thread arrancou, mais 1; 0: à espera).
    busy: AtomicU64,
}

/// O microfone, na thread dele.
pub(crate) struct Microphone {
    host: Arc<dyn Host>,
    deliver: Deliver,
    tx: mpsc::Sender<Cmd>,
    shared: Arc<Shared>,
    started: Instant,
    press: u64,
    keep: bool,
    /// Até quando pode estar a ouvir o fim da última pergunta.
    tail: Option<Instant>,
}

impl Microphone {
    /// O microfone padrão do Windows. `deliver` corre na thread do microfone.
    pub(crate) fn new(deliver: Deliver) -> Self {
        Self::with(Arc::new(Cpal), deliver)
    }

    /// Com outra placa de som (testes).
    pub(crate) fn with(host: Arc<dyn Host>, deliver: Deliver) -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared::default());
        let started = Instant::now();
        let worker = Worker {
            host: Arc::clone(&host),
            deliver: Arc::clone(&deliver),
            tx: tx.clone(),
            shared: Arc::clone(&shared),
            started,
            keep: false,
            ready: None,
            again: None,
            tries: 0,
            streams: 0,
            question: None,
        };
        // Sem thread não há microfone: a pergunta diz que falhou (ver `send`).
        let _ = std::thread::Builder::new()
            .name("microfone".into())
            .spawn(move || worker.run(&rx));
        Self {
            host,
            deliver,
            tx,
            shared,
            started,
            press: 0,
            keep: false,
            tail: None,
        }
    }

    /// Manda um pedido à thread. Se ela já não existe (um erro interno da biblioteca de som), arranca outra.
    fn send(&mut self, cmd: Cmd) {
        if let Err(mpsc::SendError(cmd)) = self.tx.send(cmd) {
            self.restart(cmd);
        }
    }

    /// Arranca outra thread, com este pedido. Só depois se manda preparar: se for isso que rebenta, a
    /// pergunta já abriu o microfone.
    fn restart(&mut self, cmd: Cmd) {
        let (keep, press) = (self.keep, self.press);
        let held = self.shared.held.load(Ordering::SeqCst);
        // (Ao largar a antiga, ela deixa de poder ligar o microfone.)
        *self = Self::with(Arc::clone(&self.host), Arc::clone(&self.deliver));
        (self.keep, self.press) = (keep, press);
        self.shared.held.store(held, Ordering::SeqCst);
        if let Err(mpsc::SendError(Cmd::Release { at, code })) = self.tx.send(cmd) {
            (self.deliver)(Err(MicError::Open("sem thread para ele".into())), code, at);
        }
        if keep {
            let _ = self.tx.send(Cmd::Keep(true));
        }
    }

    /// Há corrida (`true`): deixa o microfone preparado, sem ouvir nada. No fim larga tudo.
    pub fn keep_ready(&mut self, on: bool) {
        self.keep = on;
        self.send(Cmd::Keep(on));
    }

    /// Botão carregado: começa a ouvir.
    pub fn press(&mut self) {
        let busy = self.shared.busy.load(Ordering::SeqCst);
        let hung = busy > 0 && ms(self.started).saturating_sub(busy) > HUNG.as_millis() as u64;
        self.press += 1;
        self.tail = None;
        self.shared.held.store(self.press, Ordering::SeqCst);
        let cmd = Cmd::Press {
            press: self.press,
            at: Instant::now(),
        };
        if hung {
            self.restart(cmd);
        } else {
            self.send(cmd);
        }
    }

    /// Botão largado depois de falar: ouve mais [`TAIL`] e entrega a pergunta. Devolve a hora com que a
    /// entrega.
    pub fn release(&mut self, code: &str) -> Instant {
        self.shared.held.store(0, Ordering::SeqCst);
        let at = Instant::now();
        // (Com folga: quem decide é a thread.)
        self.tail = Some(at + 2 * TAIL);
        self.send(Cmd::Release {
            at,
            code: code.to_string(),
        });
        at
    }

    /// Toque curto ou botão preso: fecha o microfone já e esquece o som.
    pub fn cancel(&mut self) {
        self.shared.held.store(0, Ordering::SeqCst);
        self.tail = None;
        self.send(Cmd::Cancel);
    }

    /// O engenheiro vai falar: se ainda se ouve o fim da última pergunta, acaba já, para não o apanhar a
    /// ele. Chama-se antes de cada frase.
    pub fn hush(&mut self) {
        if self.tail.take().is_some_and(|t| Instant::now() < t) {
            self.send(Cmd::Hush);
        }
    }
}

impl Drop for Microphone {
    fn drop(&mut self) {
        self.shared.held.store(0, Ordering::SeqCst);
        let _ = self.tx.send(Cmd::Close);
    }
}

fn ms(since: Instant) -> u64 {
    since.elapsed().as_millis() as u64
}

/// Uma captura preparada (ou só um microfone escolhido, se for de mãos livres).
struct Ready {
    mic: Box<dyn Mic>,
    open: Option<Stream>,
}

/// Uma captura aberta.
#[derive(Clone)]
struct Stream {
    id: u64,
    buf: Arc<Mutex<Captured>>,
}

impl Stream {
    fn lock(&self) -> MutexGuard<'_, Captured> {
        self.buf.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A pergunta em curso.
struct Question {
    press: u64,
    at: Instant,
    /// O microfone que a ouve, e a captura dele.
    mic: Result<(Box<dyn Mic>, Stream), MicError>,
    prepared: bool,
    error: Option<String>,
    /// Botão largado: quando (ouve-se mais [`TAIL`]), e a língua da pergunta.
    end: Option<(Instant, String)>,
}

struct Worker {
    host: Arc<dyn Host>,
    deliver: Deliver,
    tx: mpsc::Sender<Cmd>,
    shared: Arc<Shared>,
    started: Instant,
    keep: bool,
    ready: Option<Ready>,
    /// Quando preparar outra vez um que falhou, e quantas vezes seguidas já falhou.
    again: Option<Instant>,
    tries: u32,
    streams: u64,
    question: Option<Question>,
}

impl Worker {
    fn run(mut self, rx: &mpsc::Receiver<Cmd>) {
        loop {
            let until = match &self.question {
                Some(q) => Some(q.end.as_ref().map_or(q.at + SAFETY_CLOSE, |e| e.0 + TAIL)),
                None => self.again,
            };
            let cmd = match until {
                None => rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())),
            };
            self.shared
                .busy
                .store(ms(self.started) + 1, Ordering::SeqCst);
            match cmd {
                Ok(Cmd::Close) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => self.time_is_up(),
                Ok(cmd) => self.handle(cmd),
            }
            self.shared.busy.store(0, Ordering::SeqCst);
        }
    }

    fn time_is_up(&mut self) {
        match &self.question {
            Some(q) if q.end.is_some() => self.finish(),
            // Ninguém a fechou: o microfone fecha-se e o som perde-se.
            Some(_) => self.forget(),
            None => self.prepare(),
        }
    }

    fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Close => {}
            Cmd::Keep(on) => {
                (self.keep, self.tries) = (on, 0);
                if !on {
                    (self.ready, self.again) = (None, None);
                } else if self.question.is_none() {
                    self.prepare();
                }
            }
            Cmd::Press { press, at } => {
                // Ainda se ouvia o fim da anterior: acaba aqui.
                if self.question.as_ref().is_some_and(|q| q.end.is_some()) {
                    self.finish();
                }
                self.listen(press, at);
            }
            Cmd::Release { at, code } => match &mut self.question {
                Some(q) => {
                    q.end = Some((at, code));
                    // Nada para ouvir: não abriu, ou o botão foi largado antes de abrir.
                    let hears = q.mic.as_ref().is_ok_and(|(_, s)| s.lock().on);
                    if !hears {
                        self.finish();
                    }
                }
                // Já se tinha fechado sozinha.
                None => (self.deliver)(Ok(Audio::default()), code, at),
            },
            Cmd::Cancel => self.forget(),
            Cmd::Hush => {
                if self.question.as_ref().is_some_and(|q| q.end.is_some()) {
                    self.finish();
                }
            }
            Cmd::Broke { stream, why } => self.broke(stream, why),
        }
    }

    /// Escolhe o microfone e prepara a captura, parada. Se falhar, abre-se com o botão.
    fn prepare(&mut self) {
        self.again = None;
        if !self.keep || self.ready.is_some() {
            return;
        }
        let Ok(mut mic) = self.host.choose() else {
            return;
        };
        let open = if mic.hands_free() {
            None
        } else {
            match self.open(mic.as_mut()) {
                Ok(s) => Some(s),
                Err(_) => return,
            }
        };
        self.ready = Some(Ready { mic, open });
    }

    fn open(&mut self, mic: &mut dyn Mic) -> Result<Stream, MicError> {
        self.streams += 1;
        let max = (MAX_SECS as usize + 1).saturating_mul(mic.rate() as usize);
        let s = Stream {
            id: self.streams,
            buf: Arc::new(Mutex::new(Captured {
                max,
                // Tudo reservado já: a thread do som nunca tem de pedir memória.
                mono: Vec::with_capacity(max),
                ..Captured::default()
            })),
        };
        mic.open(Sink {
            buf: Arc::clone(&s.buf),
            stream: s.id,
            tx: self.tx.clone(),
        })?;
        Ok(s)
    }

    fn listen(&mut self, press: u64, at: Instant) {
        self.again = None;
        // (Uma captura preparada avisa quando o microfone padrão muda; um só escolhido, não.)
        let ready = self
            .ready
            .take()
            .filter(|r| r.open.is_some() || r.mic.still_default());
        let prepared = ready.as_ref().is_some_and(|r| r.open.is_some());
        let mic = match ready.map(|r| self.start(press, r)) {
            Some(Ok(m)) => Ok((m, prepared)),
            // Sem nada preparado, ou o que estava já não serve: abre-se na hora.
            Some(Err(_)) | None => self.start_now(press).map(|m| (m, false)),
        };
        let (mic, prepared) = match mic {
            Ok((m, p)) => (Ok(m), p),
            Err(e) => (Err(e), false),
        };
        self.question = Some(Question {
            press,
            at,
            mic,
            prepared,
            error: None,
            end: None,
        });
    }

    fn start_now(&mut self, press: u64) -> Result<(Box<dyn Mic>, Stream), MicError> {
        let mic = self.host.choose()?;
        self.start(press, Ready { mic, open: None })
    }

    /// Liga o microfone, se o botão da pergunta `press` ainda estiver carregado.
    fn start(&mut self, press: u64, r: Ready) -> Result<(Box<dyn Mic>, Stream), MicError> {
        let Ready { mut mic, open } = r;
        let stream = match open {
            Some(s) => s,
            None => self.open(mic.as_mut())?,
        };
        if self.shared.held.load(Ordering::SeqCst) == press {
            stream.lock().on = true;
            if let Err(e) = mic.play() {
                stream.lock().on = false;
                return Err(e);
            }
        }
        Ok((mic, stream))
    }

    fn broke(&mut self, stream: u64, why: String) {
        if let Some(r) = &self.ready
            && r.open.as_ref().is_some_and(|s| s.id == stream)
        {
            self.ready = None;
            self.tries += 1;
            if self.tries <= MAX_TRIES {
                self.again = Some(Instant::now() + PREPARE_AGAIN);
            }
            return;
        }
        let Some(q) = &mut self.question else { return };
        let Ok((_, s)) = &q.mic else { return };
        if s.id != stream {
            return;
        }
        let heard = s.lock().first.is_some();
        // O que estava preparado já não servia (só ao ligar é que o Windows o diz): abre-se na hora.
        if q.prepared && !heard && q.end.is_none() {
            let press = q.press;
            // Larga já o antigo: pode continuar a ouvir, e o outro demorar a abrir para lá do botão.
            q.mic = Err(MicError::NoDevice);
            let mic = self.start_now(press);
            if let Some(q) = &mut self.question {
                (q.mic, q.prepared) = (mic, false);
            }
        } else {
            q.error.get_or_insert(why);
        }
    }

    /// Acabou a pergunta: entrega-a, fecha o microfone e prepara-o para a próxima.
    fn finish(&mut self) {
        let Some(q) = self.question.take() else {
            return;
        };
        let (released, code) = q.end.unwrap_or_else(|| (Instant::now(), String::new()));
        let audio = match &q.mic {
            Err(e) => Err(e.clone()),
            Ok((mic, s)) => {
                let mut b = s.lock();
                b.on = false;
                match q.error {
                    // Ligou-se, falhou e não se ouviu nada.
                    Some(e) if b.first.is_none() => Err(MicError::Open(e)),
                    error => Ok(Audio {
                        mono: std::mem::take(&mut b.mono),
                        rate: mic.rate(),
                        first_sound: b.first.map(|t| t.saturating_duration_since(q.at)),
                        prepared: q.prepared,
                        gaps: b.gaps,
                        stopped: b.last.is_some_and(|t| t.elapsed() > SILENT),
                        error,
                    }),
                }
            }
        };
        (self.deliver)(audio, code, released);
        // Só agora se fecha: o reconhecimento não espera pelo controlador de som.
        drop(q.mic);
        self.tries = 0;
        self.prepare();
    }

    /// Fecha o microfone e esquece o som.
    fn forget(&mut self) {
        if let Some(q) = self.question.take() {
            if let Ok((_, s)) = &q.mic {
                let mut b = s.lock();
                (b.on, b.mono) = (false, Vec::new());
            }
            drop(q);
            self.prepare();
        }
    }
}

/// O microfone pode ser de uns auscultadores em modo de chamada. Só não é se se souber que está ligado por
/// USB ou à placa de som do PC: no Windows a cpal não reconhece a ligação (`BTHHFENUM`) dos microfones de
/// mãos livres, e um virtual pode ter um desses por baixo. Mesmo por cabo, não com menos de 44,1 kHz (as
/// mãos livres são a 8 ou 16 kHz, e o LE Audio vai a 32), nem com o nome que o Windows 10 lhes dá.
fn hands_free(rate: u32, link: InterfaceType, name: &str) -> bool {
    let wired = matches!(link, InterfaceType::BuiltIn | InterfaceType::Usb);
    !wired || rate < 44_100 || name.to_lowercase().contains("hands-free")
}

/// A placa de som a sério.
struct Cpal;

struct CpalMic {
    device: cpal::Device,
    id: Option<cpal::DeviceId>,
    config: cpal::SupportedStreamConfig,
    stream: Option<cpal::Stream>,
}

fn cpal_id(device: &cpal::Device) -> Option<cpal::DeviceId> {
    device.id().ok()
}

fn cpal_error(e: &cpal::Error) -> MicError {
    MicError::Open(e.to_string())
}

impl Host for Cpal {
    fn choose(&self) -> Result<Box<dyn Mic>, MicError> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or(MicError::NoDevice)?;
        let id = cpal_id(&device);
        let config = device.default_input_config().map_err(|e| cpal_error(&e))?;
        Ok(Box::new(CpalMic {
            device,
            id,
            config,
            stream: None,
        }))
    }
}

impl CpalMic {
    fn build<T>(&self, sink: Sink) -> Result<cpal::Stream, cpal::Error>
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        let config = self.config.config();
        let channels = usize::from(config.channels);
        let sink = Arc::new(sink);
        let errors = Arc::clone(&sink);
        self.device.build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| sink.push(data, channels),
            move |e: cpal::Error| match e.kind() {
                ErrorKind::Xrun => errors.gap(),
                // A captura continua.
                ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => {}
                _ => errors.broke(e.to_string()),
            },
            None,
        )
    }
}

impl Mic for CpalMic {
    fn rate(&self) -> u32 {
        self.config.sample_rate()
    }

    fn hands_free(&self) -> bool {
        // O nome só serve para isto: nunca vai para o registo.
        self.device.description().map_or(true, |d| {
            hands_free(self.rate(), d.interface_type(), d.name())
        })
    }

    fn still_default(&self) -> bool {
        let now = cpal::default_host().default_input_device();
        now.is_some_and(|d| cpal_id(&d) == self.id)
    }

    fn open(&mut self, sink: Sink) -> Result<(), MicError> {
        let stream = match self.config.sample_format() {
            SampleFormat::F32 => self.build::<f32>(sink),
            SampleFormat::I16 => self.build::<i16>(sink),
            SampleFormat::U16 => self.build::<u16>(sink),
            SampleFormat::I32 => self.build::<i32>(sink),
            SampleFormat::I8 => self.build::<i8>(sink),
            SampleFormat::U8 => self.build::<u8>(sink),
            SampleFormat::F64 => self.build::<f64>(sink),
            other => return Err(MicError::Open(format!("formato {other:?} não suportado"))),
        };
        self.stream = Some(stream.map_err(|e| cpal_error(&e))?);
        Ok(())
    }

    fn play(&mut self) -> Result<(), MicError> {
        let stream = self.stream.as_ref().ok_or(MicError::NoDevice)?;
        stream.play().map_err(|e| cpal_error(&e))
    }
}

#[cfg(test)]
#[path = "mic_tests.rs"]
pub(crate) mod tests;
