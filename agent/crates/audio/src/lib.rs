//! Tocar a voz do engenheiro (passo 7, parte 2).
//!
//! - Descodifica os pedaços da biblioteca (Ogg/Opus, o formato da biblioteca; também
//!   Ogg/Vorbis) para som (mono, f32, 24 kHz).
//! - Junta os pedaços com as pausas do plano ([`drivingai_voice::Speech`]), muda a
//!   velocidade **sem mudar o tom** ([`drivingai_voice::stretch`]) e aplica o volume.
//! - Toca no dispositivo de saída por defeito (no Windows, WASAPI) e pode parar a meio
//!   (quando o piloto carrega no botão para falar).
//!
//! A voz gerada na hora (quando faltam pedaços) não é feita aqui: [`render`] devolve
//! `None` e o [`Speaker`] passa a frase à voz gerada ([`Synth`]).

use std::fs::File;
use std::num::NonZero;
use std::path::Path;
use std::time::Duration;

use drivingai_voice::{Speech, stretch::stretch};
use rodio::{Decoder, Source};

/// Taxa a que tudo é tocado (os pedaços são gravados a 24 kHz).
pub const RATE: u32 = 24_000;
/// Pedaço mais longo aceite (proteção contra ficheiros estragados).
const MAX_CLIP_SECS: u32 = 30;

/// Som mono a [`RATE`].
#[derive(Debug, Clone, PartialEq)]
pub struct Pcm {
    pub samples: Vec<f32>,
}

impl Pcm {
    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.samples.len() as f64 / f64::from(RATE))
    }
}

#[derive(Debug)]
pub enum AudioError {
    Open(std::io::Error),
    Decode(String),
    TooLong,
    Device(String),
}

impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioError::Open(e) => write!(f, "não abri o pedaço de voz: {e}"),
            AudioError::Decode(e) => write!(f, "pedaço de voz ilegível: {e}"),
            AudioError::TooLong => write!(f, "pedaço de voz longo demais"),
            AudioError::Device(e) => write!(f, "sem saída de som: {e}"),
        }
    }
}

impl std::error::Error for AudioError {}

/// Taxas de amostragem aceites nos ficheiros de voz.
const MIN_FILE_RATE: u32 = 8_000;
const MAX_FILE_RATE: u32 = 192_000;
/// Canais aceites (mono ou estéreo na prática; 8 é o máximo do Vorbis comum).
const MAX_CHANNELS: usize = 8;
/// Pausa máxima entre pedaços.
const MAX_PAUSE_SECS: f64 = 5.0;

/// Ficheiro de pedaço maior do que isto não é lido (30 s de voz ocupam muito menos).
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
/// Amostras por canal no maior pacote Opus (120 ms a 48 kHz).
const MAX_OPUS_FRAME: usize = 5_760;

/// Lê um pedaço (Ogg com Opus ou Vorbis) e devolve-o mono a [`RATE`].
pub fn decode(path: &Path) -> Result<Pcm, AudioError> {
    use std::io::Read;
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(AudioError::Open)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(AudioError::TooLong);
    }
    // O primeiro pacote Ogg diz o codec: "OpusHead" (Opus) ou "\x01vorbis" (Vorbis).
    if bytes.get(28..36) == Some(b"OpusHead") {
        decode_opus(&bytes)
    } else {
        decode_vorbis(bytes)
    }
}

fn decode_vorbis(bytes: Vec<u8>) -> Result<Pcm, AudioError> {
    let dec = Decoder::new_vorbis(std::io::Cursor::new(bytes))
        .map_err(|e| AudioError::Decode(e.to_string()))?;
    let channels = usize::from(dec.channels().get());
    let rate = dec.sample_rate().get();
    // O cabeçalho vem do ficheiro: não confiar nele para o limite de memória.
    if !(MIN_FILE_RATE..=MAX_FILE_RATE).contains(&rate) || channels > MAX_CHANNELS {
        return Err(AudioError::Decode(format!(
            "formato não suportado ({rate} Hz, {channels} canais)"
        )));
    }
    let max = MAX_CLIP_SECS as usize * rate as usize * channels;
    let mut interleaved = Vec::new();
    for s in dec {
        if interleaved.len() >= max {
            return Err(AudioError::TooLong);
        }
        interleaved.push(if s.is_finite() {
            s.clamp(-1.0, 1.0)
        } else {
            0.0
        });
    }
    let mono: Vec<f32> = interleaved
        .chunks(channels.max(1))
        .map(|c| c.iter().sum::<f32>() / c.len() as f32)
        .collect();
    Ok(Pcm {
        samples: resample(&mono, rate, RATE),
    })
}

/// Ogg/Opus (RFC 7845): mono ou estéreo, descodificado já a 24 kHz pela libopus.
fn decode_opus(bytes: &[u8]) -> Result<Pcm, AudioError> {
    let bad = |e: &str| AudioError::Decode(format!("Opus: {e}"));
    let mut r = ogg::PacketReader::new(std::io::Cursor::new(bytes));
    let head = r
        .read_packet()
        .map_err(|e| bad(&e.to_string()))?
        .ok_or_else(|| bad("vazio"))?;
    let d = &head.data;
    if d.len() < 19 || &d[..8] != b"OpusHead" || d[8] & 0xF0 != 0 {
        return Err(bad("cabeçalho inválido"));
    }
    let channels = usize::from(d[9]);
    if !(1..=2).contains(&channels) || d[18] != 0 {
        return Err(bad(&format!("{channels} canais não suportados")));
    }
    let serial = head.stream_serial();
    // O pre-skip vem em amostras a 48 kHz; a voz é descodificada a 24 kHz.
    let skip = usize::from(u16::from_le_bytes([d[10], d[11]])) * RATE as usize / 48_000;
    let mut dec = opus::Decoder::new(
        RATE,
        if channels == 1 {
            opus::Channels::Mono
        } else {
            opus::Channels::Stereo
        },
    )
    .map_err(|e| bad(&e.to_string()))?;
    let max = MAX_CLIP_SECS as usize * RATE as usize;
    let mut buf = vec![0f32; MAX_OPUS_FRAME * channels];
    let mut mono = Vec::new();
    let mut tags_seen = false;
    while let Some(p) = r.read_packet().map_err(|e| bad(&e.to_string()))? {
        if p.stream_serial() != serial {
            continue;
        }
        // O segundo pacote são as etiquetas (OpusTags), não som.
        if !tags_seen {
            tags_seen = true;
            if p.data.starts_with(b"OpusTags") {
                continue;
            }
        }
        let n = dec
            .decode_float(&p.data, &mut buf, false)
            .map_err(|e| bad(&e.to_string()))?;
        for frame in buf[..n * channels].chunks_exact(channels) {
            let v = frame.iter().sum::<f32>() / channels as f32;
            mono.push(if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            });
        }
        if mono.len() > max + skip {
            return Err(AudioError::TooLong);
        }
    }
    if mono.len() <= skip {
        return Err(bad("sem som"));
    }
    mono.drain(..skip);
    Ok(Pcm { samples: mono })
}

/// Reamostragem linear (só para pedaços gravados noutra taxa; a voz é a 24 kHz).
fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || x.is_empty() || from == 0 {
        return x.to_vec();
    }
    let n = (x.len() as u64 * u64::from(to) / u64::from(from)) as usize;
    (0..n)
        .map(|i| {
            let pos = i as f64 * f64::from(from) / f64::from(to);
            let j = pos as usize;
            let t = (pos - j as f64) as f32;
            let a = x[j.min(x.len() - 1)];
            let b = x[(j + 1).min(x.len() - 1)];
            a + (b - a) * t
        })
        .collect()
}

/// O som de uma mensagem: os pedaços em sequência, com as pausas, à velocidade e volume
/// pedidos. `None` para voz gerada na hora (ainda não disponível) ou se algum pedaço não
/// abrir — nunca meia frase.
pub fn render(speech: &Speech) -> Result<Option<Pcm>, AudioError> {
    let Speech::Recorded {
        clips,
        speed,
        volume,
    } = speech
    else {
        return Ok(None);
    };
    let mut out = Vec::new();
    for (clip, pause) in clips {
        let pcm = decode(&clip.path)?;
        out.extend(stretch(&pcm.samples, RATE, *speed));
        let pause = pause.as_secs_f64().clamp(0.0, MAX_PAUSE_SECS);
        let silence = (pause * f64::from(RATE)) as usize;
        out.extend(std::iter::repeat_n(0.0, silence));
    }
    let v = if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        0.8
    };
    for s in &mut out {
        *s *= v;
    }
    Ok(Some(Pcm { samples: out }))
}

/// A frase a tocar agora (partilhada com o "travão", que a cala de outra thread).
type Current = std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<rodio::Player>>>>;

/// Saída de som: toca uma mensagem de cada vez e pode parar a meio.
///
/// Cada frase tem o seu `Player`: calar é largá-lo (ou pô-lo em pausa, no travão), o que
/// é só uma escrita atómica. Nunca se usa `Player::clear()`, que espera pela placa de som
/// e ficaria preso para sempre com os auscultadores desligados a meio de uma frase.
pub struct Voice {
    // Tem de viver enquanto houver som.
    sink: rodio::MixerDeviceSink,
    current: Current,
}

fn lock_current(c: &Current) -> std::sync::MutexGuard<'_, Option<std::sync::Arc<rodio::Player>>> {
    c.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// O travão: põe em pausa a frase a tocar, sem nunca esperar pela placa de som.
pub(crate) fn brake_for(current: Current) -> speaker::Stopper {
    Box::new(move || {
        if let Some(p) = lock_current(&current).as_ref() {
            p.pause();
        }
    })
}

impl Voice {
    /// Abre o dispositivo de saída por defeito.
    pub fn open() -> Result<Self, AudioError> {
        let sink = rodio::DeviceSinkBuilder::open_default_sink()
            .map_err(|e| AudioError::Device(e.to_string()))?;
        Ok(Self {
            sink,
            current: Current::default(),
        })
    }

    /// Toca o som (a frase anterior pára: uma só voz).
    pub fn say(&self, pcm: Pcm) {
        let channels = NonZero::new(1u16).expect("1 canal");
        let rate = NonZero::new(RATE).expect("taxa > 0");
        let player = rodio::Player::connect_new(self.sink.mixer());
        player.append(rodio::buffer::SamplesBuffer::new(
            channels,
            rate,
            pcm.samples,
        ));
        player.play();
        // A anterior é largada aqui: pára sem esperar.
        *lock_current(&self.current) = Some(std::sync::Arc::new(player));
    }

    /// Pára já (o piloto carregou no botão para falar).
    pub fn stop(&self) {
        *lock_current(&self.current) = None;
    }

    pub fn speaking(&self) -> bool {
        lock_current(&self.current)
            .as_ref()
            .is_some_and(|p| !p.empty() && !p.is_paused())
    }
}

pub mod speaker;
pub use speaker::{Output, Speaker, SpeakerState, Stopper, Synth};

#[cfg(test)]
mod tests;
