//! Reconhecimento de fala local com o Whisper (whisper.cpp, só CPU).

use std::path::Path;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::{MAX_SECS, MIN_SECS, SAMPLE_RATE};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SttError {
    /// O modelo não existe ou não confere.
    Model(String),
    /// O whisper.cpp falhou.
    Whisper(String),
}

impl std::fmt::Display for SttError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SttError::Model(e) => write!(f, "modelo de voz: {e}"),
            SttError::Whisper(e) => write!(f, "reconhecimento de voz: {e}"),
        }
    }
}

impl std::error::Error for SttError {}

/// Threads do reconhecimento: poucas, para não tirar CPU ao jogo (o reconhecimento só corre
/// depois de o piloto largar o botão, e dura menos de um segundo com o modelo tiny).
pub const THREADS: i32 = 2;

/// Acima disto, o Whisper acha que não houve fala: não se usa o texto (evita "ouvir"
/// pedidos no ruído do motor).
const MAX_NO_SPEECH: f32 = 0.6;

/// Som demasiado baixo (RMS) para ser fala: nem se chama o Whisper.
const MIN_RMS: f32 = 0.003;

/// Código de língua do Whisper para a língua da voz ("pt-PT", "pt-BR" → "pt"; "es-ES" →
/// "es"; "en-GB" → "en"). Desconhecida: português (a língua da app).
pub fn whisper_language(code: &str) -> &'static str {
    let c = code.to_ascii_lowercase();
    if c.starts_with("es") {
        "es"
    } else if c.starts_with("en") {
        "en"
    } else {
        "pt"
    }
}

/// O modelo carregado.
pub struct Recognizer {
    ctx: WhisperContext,
}

impl std::fmt::Debug for Recognizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Recognizer")
    }
}

/// O whisper.cpp escreve muito no stderr: desliga-se uma vez.
fn quiet_logs() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(whisper_rs::install_logging_hooks);
}

impl Recognizer {
    /// Carrega o modelo, só se conferir com `m` (tamanho e SHA-256).
    pub fn load(path: &Path, m: &crate::ModelFile) -> Result<Self, SttError> {
        if !crate::model::verify(path, m) {
            return Err(SttError::Model("em falta ou não confere".into()));
        }
        quiet_logs();
        let mut params = WhisperContextParameters::default();
        params.use_gpu(false);
        let p = path
            .to_str()
            .ok_or_else(|| SttError::Model("caminho com caracteres inválidos".into()))?;
        let ctx = WhisperContext::new_with_params(p, params)
            .map_err(|e| SttError::Model(e.to_string()))?;
        Ok(Self { ctx })
    }

    /// Texto do que foi dito (mono, 16 kHz, `[-1, 1]`), na língua `code` da voz. Vazio se
    /// não houve fala (silêncio, só ruído, curto demais). Só os primeiros
    /// [`MAX_SECS`] segundos contam.
    pub fn transcribe(&self, samples: &[f32], code: &str) -> Result<String, SttError> {
        let max = (MAX_SECS * SAMPLE_RATE) as usize;
        let samples = &samples[..samples.len().min(max)];
        if (samples.len() as f32) < MIN_SECS * SAMPLE_RATE as f32 || rms(samples) < MIN_RMS {
            return Ok(String::new());
        }
        // O Whisper precisa de pelo menos 1 s: completa com silêncio.
        let mut padded;
        let audio = if samples.len() < SAMPLE_RATE as usize + SAMPLE_RATE as usize / 10 {
            padded = samples.to_vec();
            padded.resize(SAMPLE_RATE as usize + SAMPLE_RATE as usize / 10, 0.0);
            &padded[..]
        } else {
            samples
        };
        let mut state = self
            .ctx
            .create_state()
            .map_err(|e| SttError::Whisper(e.to_string()))?;
        let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        p.set_language(Some(whisper_language(code)));
        p.set_n_threads(THREADS);
        p.set_translate(false);
        p.set_no_context(true);
        p.set_single_segment(true);
        p.set_no_timestamps(true);
        p.set_print_special(false);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_timestamps(false);
        p.set_suppress_blank(true);
        p.set_suppress_nst(true);
        // Sem novas tentativas a temperaturas mais altas: mais rápido e não inventa.
        p.set_temperature(0.0);
        p.set_temperature_inc(0.0);
        state
            .full(p, audio)
            .map_err(|e| SttError::Whisper(e.to_string()))?;
        let mut text = String::new();
        for i in 0..state.full_n_segments() {
            let Some(seg) = state.get_segment(i) else {
                continue;
            };
            if seg.no_speech_probability() > MAX_NO_SPEECH {
                continue;
            }
            if let Ok(t) = seg.to_str_lossy() {
                text.push_str(&t);
            }
        }
        Ok(clean(&text))
    }
}

fn rms(s: &[f32]) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>() / s.len() as f64).sqrt() as f32
}

/// Tira o que o Whisper põe à volta do texto ("[música]", "(ruído)", espaços) e corta o
/// tamanho (um pedido ao rádio é curto).
fn clean(t: &str) -> String {
    let mut out = String::new();
    let mut depth = 0u32;
    for c in t.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 && !c.is_control() => out.push(c),
            _ => {}
        }
    }
    let joined = out.split_whitespace().collect::<Vec<_>>().join(" ");
    joined.chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages() {
        assert_eq!(whisper_language("pt-PT"), "pt");
        assert_eq!(whisper_language("pt-BR"), "pt");
        assert_eq!(whisper_language("es-ES"), "es");
        assert_eq!(whisper_language("en-GB"), "en");
        assert_eq!(whisper_language("fr-FR"), "pt");
    }

    #[test]
    fn cleans_whisper_markers() {
        assert_eq!(clean("  [Música] Modo corrida. (ruído) "), "Modo corrida.");
        assert_eq!(clean("a\u{7}b"), "ab");
        assert_eq!(clean(&"x".repeat(1000)).len(), 300);
    }

    #[test]
    fn quiet_sound_is_measured() {
        assert_eq!(rms(&[]), 0.0);
        assert!((rms(&[0.5, -0.5]) - 0.5).abs() < 1e-6);
    }
}
