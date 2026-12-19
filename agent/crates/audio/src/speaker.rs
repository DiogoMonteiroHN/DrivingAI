//! Uma thread só para o som: recebe as mensagens a dizer, lê os pedaços e toca-os.
//!
//! Quem ouve o jogo nunca espera pelo disco nem pela placa de som: manda a mensagem por um
//! canal com espaço limitado e segue. Uma só voz: cada mensagem nova corta a anterior
//! (o árbitro já decidiu que deve ser dita agora) e [`Speaker::stop`] cala tudo (o piloto
//! carregou no botão para falar).

use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use drivingai_voice::Speech;

use crate::{AudioError, Pcm, render};

/// Mensagens à espera de serem tocadas. Mais do que isto: a mais nova perde-se (a voz
/// está atrasada e o que está na fila já é velho).
const QUEUE: usize = 4;

/// Para onde vai o som. No PC é a placa de som ([`crate::Voice`]); nos testes, uma lista.
pub trait Output {
    fn play(&mut self, pcm: Pcm);
    fn stop(&mut self);
}

impl Output for crate::Voice {
    fn play(&mut self, pcm: Pcm) {
        self.say(pcm);
    }
    fn stop(&mut self) {
        crate::Voice::stop(self);
    }
}

/// Voz gerada na hora (para frases sem pedaços gravados). `None` se não conseguir.
pub trait Synth {
    fn synth(&mut self, text: &str, speed: f32, volume: f32) -> Option<Pcm>;
}

/// O que a janela mostra sobre a voz.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpeakerState {
    /// Sem saída de som (o motivo).
    pub device_error: Option<String>,
    /// Mensagens ditas com pedaços gravados.
    pub recorded: u64,
    /// Mensagens ditas com a voz gerada na hora.
    pub generated: u64,
    /// Sem voz gerada na hora (o motivo): as frases sem pedaços ficam por dizer.
    pub synth_error: Option<String>,
    /// Mensagens que ficaram por dizer (pedaço ilegível, sem voz gerada, fila cheia).
    pub silent: u64,
    /// O último problema (para os registos e a janela).
    pub last_error: Option<String>,
}

enum Cmd {
    Say(Speech),
    Stop,
}

pub struct Speaker {
    tx: SyncSender<Cmd>,
    state: Arc<Mutex<SpeakerState>>,
}

impl Speaker {
    /// Arranca a thread do som. `open` cria a saída e `synth` a voz gerada na hora, as duas
    /// dentro da thread (a placa de som não pode mudar de thread e a voz do sistema pode
    /// demorar a abrir: a app não espera por nenhuma).
    pub fn start<O, F, S>(open: F, synth: S) -> Self
    where
        O: Output + 'static,
        F: FnOnce() -> Result<O, AudioError> + Send + 'static,
        S: FnOnce() -> Result<Box<dyn Synth>, String> + Send + 'static,
    {
        let (tx, rx) = sync_channel(QUEUE);
        let state = Arc::new(Mutex::new(SpeakerState::default()));
        let st = state.clone();
        let spawned = thread::Builder::new()
            .name("voz".into())
            .spawn(move || run(open, synth, rx, &st));
        if let Err(e) = spawned {
            lock(&state).device_error = Some(format!("a voz não arrancou: {e}"));
        }
        Self { tx, state }
    }

    /// Diz a mensagem (corta o que estiver a dizer).
    pub fn say(&self, speech: Speech) {
        if let Err(TrySendError::Full(_)) = self.tx.try_send(Cmd::Say(speech)) {
            let mut s = lock(&self.state);
            s.silent += 1;
            s.last_error = Some("voz atrasada: mensagem descartada".into());
        }
    }

    /// Cala já.
    pub fn stop(&self) {
        // Mesmo com a fila cheia o «cala-te» tem de chegar: espera pelo espaço (a thread
        // da voz despacha a fila depressa, nunca fica presa à espera de quem envia).
        let _ = self.tx.send(Cmd::Stop);
    }

    pub fn state(&self) -> SpeakerState {
        lock(&self.state).clone()
    }
}

fn lock(m: &Mutex<SpeakerState>) -> std::sync::MutexGuard<'_, SpeakerState> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn run<O, F, S>(open: F, make_synth: S, rx: Receiver<Cmd>, state: &Mutex<SpeakerState>)
where
    O: Output,
    F: FnOnce() -> Result<O, AudioError>,
    S: FnOnce() -> Result<Box<dyn Synth>, String>,
{
    let mut out = match open() {
        Ok(o) => Some(o),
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
    while let Ok(cmd) = rx.recv() {
        // Só a mensagem mais recente conta: se chegaram várias, as antigas já passaram.
        let mut cmd = cmd;
        while let Ok(next) = rx.try_recv() {
            if let Cmd::Say(_) = cmd {
                lock(state).silent += 1;
            }
            cmd = next;
        }
        match cmd {
            Cmd::Stop => {
                if let Some(o) = out.as_mut() {
                    o.stop();
                }
            }
            Cmd::Say(speech) => {
                let pcm = match &speech {
                    Speech::Recorded { .. } => match render(&speech) {
                        Ok(p) => p.map(|p| (p, true)),
                        Err(e) => {
                            lock(state).last_error = Some(e.to_string());
                            None
                        }
                    },
                    Speech::Generated {
                        text,
                        speed,
                        volume,
                    } => synth
                        .as_mut()
                        .and_then(|s| s.synth(text, *speed, *volume))
                        .map(|p| (p, false)),
                };
                let mut s = lock(state);
                match (pcm, out.as_mut()) {
                    (Some((pcm, recorded)), Some(o)) => {
                        if recorded {
                            s.recorded += 1;
                        } else {
                            s.generated += 1;
                        }
                        drop(s);
                        o.play(pcm);
                    }
                    _ => s.silent += 1,
                }
            }
        }
    }
}
