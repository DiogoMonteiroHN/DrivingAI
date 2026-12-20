//! Uma thread só para o som: recebe as mensagens a dizer, lê os pedaços e toca-os.
//!
//! Quem ouve o jogo nunca espera pelo disco, pela placa de som nem pela voz gerada: manda a
//! mensagem por um canal com espaço limitado e segue; [`Speaker::stop`] nunca bloqueia.
//! Uma só voz: cada mensagem nova corta a anterior (o árbitro já decidiu que deve ser dita
//! agora) e [`Speaker::stop`] cala tudo (o piloto carregou no botão para falar), incluindo
//! o que ainda estava na fila ou a ser gerado.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use drivingai_voice::Speech;

use crate::{AudioError, Pcm, render};

/// Mensagens à espera de serem tocadas. Mais do que isto: a mais nova perde-se (a voz
/// está atrasada e o que está na fila já é velho).
const QUEUE: usize = 4;
/// Sem placa de som: tenta abrir outra vez no máximo a este intervalo.
const REOPEN_EVERY: Duration = Duration::from_secs(10);

/// Cala o que está a tocar, chamado de qualquer thread.
pub type Stopper = Box<dyn Fn() + Send + Sync>;

/// Para onde vai o som. No PC é a placa de som ([`crate::Voice`]); nos testes, uma lista.
pub trait Output {
    fn play(&mut self, pcm: Pcm);
    fn stop(&mut self);
    /// "Travão" que cala já, mesmo com a thread da voz ocupada a gerar outra frase.
    fn stopper(&self) -> Option<Stopper> {
        None
    }
}

impl Output for crate::Voice {
    fn play(&mut self, pcm: Pcm) {
        self.say(pcm);
    }
    fn stop(&mut self) {
        crate::Voice::stop(self);
    }
    fn stopper(&self) -> Option<Stopper> {
        Some(crate::brake_for(self.current.clone()))
    }
}

/// Voz gerada na hora (para frases sem pedaços gravados). `Err` com o motivo.
pub trait Synth {
    /// Tempo real (carro em pista): nunca espera pela rede.
    fn synth(&mut self, text: &str, speed: f32, volume: f32) -> Result<Pcm, String>;

    /// O que não é tempo real (conversa, resumo do fim da sessão): pode usar a voz da cloud.
    fn synth_conversation(&mut self, text: &str, speed: f32, volume: f32) -> Result<Pcm, String> {
        self.synth(text, speed, volume)
    }
}

/// O que a janela mostra sobre a voz.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpeakerState {
    /// Sem saída de som (o motivo).
    pub device_error: Option<String>,
    /// Sem voz gerada na hora (o motivo): as frases sem pedaços ficam por dizer.
    pub synth_error: Option<String>,
    /// Mensagens ditas com pedaços gravados.
    pub recorded: u64,
    /// Mensagens ditas com a voz gerada na hora.
    pub generated: u64,
    /// Mensagens que ficaram por dizer (pedaço ilegível sem voz gerada, fila cheia…).
    pub silent: u64,
    /// O último problema (para os registos e a janela).
    pub last_error: Option<String>,
}

/// Uma mensagem com o número do "cala-te" que estava em vigor quando foi pedida.
struct Job {
    speech: Speech,
    epoch: u64,
}

pub struct Speaker {
    tx: SyncSender<Job>,
    state: Arc<Mutex<SpeakerState>>,
    /// Sobe a cada [`Speaker::stop`]: a thread da voz deita fora o que for mais antigo.
    stops: Arc<AtomicU64>,
    /// Travão da saída de som aberta (se a saída o tiver).
    brake: Arc<Mutex<Option<Stopper>>>,
}

impl Speaker {
    /// Arranca a thread do som. `open` cria a saída e `synth` a voz gerada na hora, as duas
    /// dentro da thread (a placa de som não pode mudar de thread e a voz do sistema pode
    /// demorar a abrir: a app não espera por nenhuma). `open` pode ser chamado de novo se
    /// a placa de som não abrir (auscultadores ligados depois).
    pub fn start<O, F, S>(open: F, synth: S) -> Self
    where
        O: Output + 'static,
        F: FnMut() -> Result<O, AudioError> + Send + 'static,
        S: FnOnce() -> Result<Box<dyn Synth>, String> + Send + 'static,
    {
        let (tx, rx) = sync_channel(QUEUE);
        let state = Arc::new(Mutex::new(SpeakerState::default()));
        let stops = Arc::new(AtomicU64::new(0));
        let brake: Arc<Mutex<Option<Stopper>>> = Arc::new(Mutex::new(None));
        let (st, sp, br) = (state.clone(), stops.clone(), brake.clone());
        let spawned = thread::Builder::new()
            .name("voz".into())
            .spawn(move || run(open, synth, rx, &st, &sp, &br));
        if let Err(e) = spawned {
            lock(&state).device_error = Some(format!("a voz não arrancou: {e}"));
        }
        Self {
            tx,
            state,
            stops,
            brake,
        }
    }

    /// Diz a mensagem (corta o que estiver a dizer).
    pub fn say(&self, speech: Speech) {
        let job = Job {
            speech,
            epoch: self.stops.load(Ordering::SeqCst),
        };
        if let Err(TrySendError::Full(_)) = self.tx.try_send(job) {
            let mut s = lock(&self.state);
            s.silent += 1;
            s.last_error = Some("voz atrasada: mensagem descartada".into());
        }
    }

    /// Cala já, sem esperar pela thread da voz: o que estiver na fila ou a ser gerado
    /// deixa de ser tocado, e o que estiver a tocar pára quando a thread o vir.
    pub fn stop(&self) {
        self.stops.fetch_add(1, Ordering::SeqCst);
        // Cala já o que está a tocar, sem esperar que a thread da voz acabe o que faz.
        if let Some(brake) = self
            .brake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            brake();
        }
        // Acorda a thread se estiver parada à espera (fila cheia: ela verá o número).
        let _ = self.tx.try_send(Job {
            speech: Speech::Generated {
                text: String::new(),
                speed: 1.0,
                volume: 0.0,
                conversation: false,
            },
            epoch: u64::MAX,
        });
    }

    pub fn state(&self) -> SpeakerState {
        lock(&self.state).clone()
    }
}

fn lock(m: &Mutex<SpeakerState>) -> std::sync::MutexGuard<'_, SpeakerState> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// O texto dos pedaços, para a voz gerada dizer a frase quando um pedaço não abre.
fn text_of(speech: &Speech) -> String {
    match speech {
        Speech::Recorded { clips, .. } => clips
            .iter()
            .map(|(c, _)| c.text.trim())
            .collect::<Vec<_>>()
            .join(" "),
        Speech::Generated { text, .. } => text.clone(),
    }
}

fn run<O, F, S>(
    mut open: F,
    make_synth: S,
    rx: Receiver<Job>,
    state: &Mutex<SpeakerState>,
    stops: &AtomicU64,
    brake: &Mutex<Option<Stopper>>,
) where
    O: Output,
    F: FnMut() -> Result<O, AudioError>,
    S: FnOnce() -> Result<Box<dyn Synth>, String>,
{
    let mut last_open = Instant::now();
    let set_brake = |o: &O| *brake.lock().unwrap_or_else(PoisonError::into_inner) = o.stopper();
    let mut out = match open() {
        Ok(o) => {
            set_brake(&o);
            Some(o)
        }
        Err(e) => {
            lock(state).device_error = Some(e.to_string());
            None
        }
    };
    let mut synth = match make_synth() {
        Ok(s) => Some(s),
        Err(e) => {
            lock(state).synth_error = Some(e);
            None
        }
    };
    let mut stopped_at = 0u64;
    while let Ok(job) = rx.recv() {
        // Só a mensagem mais recente conta: se chegaram várias, as antigas já passaram.
        let mut job = job;
        while let Ok(next) = rx.try_recv() {
            // O aviso de "cala-te" nunca substitui uma mensagem verdadeira.
            if next.epoch == u64::MAX && job.epoch != u64::MAX {
                continue;
            }
            if job.epoch != u64::MAX {
                lock(state).silent += 1;
            }
            job = next;
        }
        let now_stop = stops.load(Ordering::SeqCst);
        if now_stop != stopped_at {
            stopped_at = now_stop;
            if let Some(o) = out.as_mut() {
                o.stop();
            }
        }
        // Pedida antes de um "cala-te" (ou o próprio aviso de "cala-te"): não se diz.
        if job.epoch < now_stop || job.epoch == u64::MAX {
            if job.epoch != u64::MAX {
                lock(state).silent += 1;
            }
            continue;
        }
        // Sem placa de som: tenta outra vez (auscultadores ligados depois do arranque).
        if out.is_none() && last_open.elapsed() >= REOPEN_EVERY {
            last_open = Instant::now();
            match open() {
                Ok(o) => {
                    set_brake(&o);
                    out = Some(o);
                    lock(state).device_error = None;
                }
                Err(e) => lock(state).device_error = Some(e.to_string()),
            }
        }
        let Some(o) = out.as_mut() else {
            lock(state).silent += 1;
            continue;
        };
        let (speed, volume) = match &job.speech {
            Speech::Recorded { speed, volume, .. } | Speech::Generated { speed, volume, .. } => {
                (*speed, *volume)
            }
        };
        let recorded = match &job.speech {
            Speech::Recorded { .. } => match render(&job.speech) {
                Ok(p) => p,
                Err(e) => {
                    // Pedaço ilegível ou em falta: a frase inteira vai para a voz gerada.
                    lock(state).last_error = Some(e.to_string());
                    None
                }
            },
            Speech::Generated { .. } => None,
        };
        let pcm = match recorded {
            Some(p) => Some((p, true)),
            None => {
                let text = text_of(&job.speech);
                let conversa = matches!(
                    job.speech,
                    Speech::Generated {
                        conversation: true,
                        ..
                    }
                );
                match synth.as_mut().map(|s| {
                    if conversa {
                        s.synth_conversation(&text, speed, volume)
                    } else {
                        s.synth(&text, speed, volume)
                    }
                }) {
                    Some(Ok(p)) => Some((p, false)),
                    Some(Err(e)) => {
                        lock(state).last_error = Some(e);
                        None
                    }
                    None => None,
                }
            }
        };
        // Um "cala-te" enquanto se gerava a frase: não a toca e cala o que estava a tocar.
        let now_stop = stops.load(Ordering::SeqCst);
        if now_stop != stopped_at {
            stopped_at = now_stop;
            o.stop();
            lock(state).silent += 1;
            continue;
        }
        let mut s = lock(state);
        match pcm {
            Some((pcm, recorded)) => {
                if recorded {
                    s.recorded += 1;
                } else {
                    s.generated += 1;
                }
                drop(s);
                o.play(pcm);
            }
            None => s.silent += 1,
        }
    }
}
