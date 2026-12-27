//! O microfone, aberto só enquanto o piloto segura o botão.
//!
//! [`Recording::start`] abre o microfone padrão do Windows numa thread própria (abrir o
//! microfone nunca atrasa a telemetria); [`Recording::finish`] fecha-o e devolve o som em
//! mono a 16 kHz. Largar a gravação (`drop`) também fecha o microfone e apaga o som. O som
//! fica só na memória (no máximo [`crate::MAX_SECS`] segundos) e nunca vai para o disco.
//! Mesmo que ninguém a feche, a gravação fecha-se sozinha passado esse tempo e mais um
//! pouco.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::MAX_SECS;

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

/// A gravação fecha-se sozinha passado isto (segurança, se ninguém a fechar).
const SAFETY_CLOSE: Duration = Duration::from_secs(MAX_SECS as u64 + 5);

/// O que o microfone já ouviu (mono, à taxa do microfone).
#[derive(Debug, Default)]
struct Captured {
    mono: Vec<f32>,
    rate: u32,
    max: usize,
    /// O microfone não abriu (sabe-se depois, sem fazer esperar quem o pediu).
    error: Option<MicError>,
}

impl Captured {
    fn push_interleaved<T>(&mut self, data: &[T], channels: usize)
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        if channels == 0 {
            return;
        }
        for frame in data.chunks_exact(channels) {
            if self.mono.len() >= self.max {
                return;
            }
            let sum: f32 = frame.iter().map(|s| f32::from_sample_(*s)).sum();
            self.mono.push(sum / channels as f32);
        }
    }
}

/// Uma gravação em curso.
#[derive(Debug)]
pub struct Recording {
    stop: Option<mpsc::Sender<()>>,
    /// Já se mandou parar: se o microfone ainda estiver a abrir, não chega a tocar.
    stopped: Arc<AtomicBool>,
    buf: Arc<Mutex<Captured>>,
}

/// O som gravado, ainda à taxa do microfone (passa a 16 kHz na thread do reconhecimento,
/// nunca na da telemetria).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Audio {
    pub mono: Vec<f32>,
    pub rate: u32,
}

impl Audio {
    /// Em mono a 16 kHz, para o reconhecimento.
    pub fn to_16k(&self) -> Vec<f32> {
        crate::resample::to_16k(&self.mono, self.rate)
    }
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    buf: Arc<Mutex<Captured>>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            // Nunca bloquear a thread do som: se a outra ponta estiver a ler, perde-se este
            // bocado (só acontece no instante em que se fecha).
            if let Ok(mut b) = buf.try_lock() {
                b.push_interleaved(data, channels);
            }
        },
        |_err| {},
        None,
    )
}

fn open(buf: Arc<Mutex<Captured>>, stopped: &AtomicBool) -> Result<Option<cpal::Stream>, MicError> {
    let host = cpal::default_host();
    let device = host.default_input_device().ok_or(MicError::NoDevice)?;
    let supported = device
        .default_input_config()
        .map_err(|e| MicError::Open(e.to_string()))?;
    let config = supported.config();
    {
        let mut b = buf.lock().unwrap_or_else(PoisonError::into_inner);
        b.rate = config.sample_rate;
        b.max = (MAX_SECS as usize).saturating_mul(config.sample_rate as usize);
        // Tudo reservado já: a thread do som nunca tem de pedir memória.
        let cap = b.max;
        b.mono.reserve_exact(cap);
    }
    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, config, buf),
        SampleFormat::I16 => build::<i16>(&device, config, buf),
        SampleFormat::U16 => build::<u16>(&device, config, buf),
        SampleFormat::I32 => build::<i32>(&device, config, buf),
        SampleFormat::I8 => build::<i8>(&device, config, buf),
        SampleFormat::U8 => build::<u8>(&device, config, buf),
        SampleFormat::F64 => build::<f64>(&device, config, buf),
        other => return Err(MicError::Open(format!("formato {other:?} não suportado"))),
    }
    .map_err(|e| MicError::Open(e.to_string()))?;
    // O botão já foi largado enquanto o microfone abria: não chega a ouvir.
    if stopped.load(Ordering::SeqCst) {
        return Ok(None);
    }
    stream.play().map_err(|e| MicError::Open(e.to_string()))?;
    Ok(Some(stream))
}

impl Recording {
    /// Abre o microfone padrão e começa a guardar o som (na memória). Não espera que o
    /// microfone abra (o ciclo da telemetria nunca pára por causa dele): se não abrir, o
    /// erro vem em [`Self::finish`].
    pub fn start() -> Self {
        let buf = Arc::new(Mutex::new(Captured::default()));
        let stopped = Arc::new(AtomicBool::new(false));
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (b, st) = (Arc::clone(&buf), Arc::clone(&stopped));
        let spawned = std::thread::Builder::new()
            .name("microfone".into())
            .spawn(move || {
                let stream = match open(Arc::clone(&b), &st) {
                    Ok(Some(s)) => s,
                    Ok(None) => return,
                    Err(e) => {
                        b.lock().unwrap_or_else(PoisonError::into_inner).error = Some(e);
                        return;
                    }
                };
                // Até mandarem parar (ou a ponta de lá desaparecer), no máximo o tempo de
                // segurança. Ao sair, o stream é largado: o microfone fecha.
                let _ = stop_rx.recv_timeout(SAFETY_CLOSE);
                drop(stream);
            });
        if let Err(e) = spawned {
            buf.lock().unwrap_or_else(PoisonError::into_inner).error =
                Some(MicError::Open(e.to_string()));
        }
        Self {
            stop: Some(stop_tx),
            stopped,
            buf,
        }
    }

    /// Manda fechar o microfone, sem esperar (a thread dele fecha-o logo; quem chama pode
    /// ser a thread da telemetria, que nunca espera pelo controlador de som).
    fn close(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
    }

    /// Fecha o microfone e devolve o que ouviu (mono, à taxa do microfone). Se o microfone
    /// ainda não tinha aberto, devolve som vazio.
    pub fn finish(mut self) -> Result<Audio, MicError> {
        self.close();
        let mut b = self.buf.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(e) = b.error.take() {
            return Err(e);
        }
        Ok(Audio {
            mono: std::mem::take(&mut b.mono),
            rate: b.rate,
        })
    }
}

impl Drop for Recording {
    /// Largar sem `finish` (toque curto, botão preso): fecha o microfone e o som perde-se.
    fn drop(&mut self) {
        self.close();
        let mut b = self.buf.lock().unwrap_or_else(PoisonError::into_inner);
        b.mono = Vec::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_mixes_channels_and_stops_at_the_limit() {
        let mut c = Captured {
            mono: Vec::new(),
            rate: 4,
            max: 3,
            error: None,
        };
        c.push_interleaved(&[1.0f32, 0.0, 0.5, 0.5], 2);
        assert_eq!(c.mono, vec![0.5, 0.5]);
        c.push_interleaved(&[i16::MAX, i16::MAX, 0, 0, 0, 0], 2);
        assert_eq!(c.mono.len(), 3);
        assert!((c.mono[2] - 1.0).abs() < 1e-3);
        c.push_interleaved(&[0.0f32], 0);
        assert_eq!(c.mono.len(), 3);
    }
}
