//! Reconhecimento de fala local com o Parakeet (transcribe.cpp, só CPU).

use std::path::Path;

use transcribe_cpp::{Error, Model, RunOptions, SessionOptions};

use crate::{MAX_SECS, MIN_SECS, SAMPLE_RATE};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SttError {
    /// O modelo não existe ou não confere.
    Model(String),
    /// A biblioteca falhou.
    Engine(String),
    /// O processador não tem as instruções de que a biblioteca precisa (ver [`crate::cpu`]).
    Processor,
}

impl std::fmt::Display for SttError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SttError::Model(e) => write!(f, "modelo de voz: {e}"),
            SttError::Engine(e) => write!(f, "reconhecimento de voz: {e}"),
            SttError::Processor => {
                write!(f, "reconhecimento de voz: este processador é antigo demais")
            }
        }
    }
}

impl std::error::Error for SttError {}

/// Threads do reconhecimento: poucas, para não tirar CPU ao jogo (só corre depois de o piloto
/// largar o botão, e dura menos de um segundo).
pub const THREADS: i32 = 2;

/// Som demasiado baixo (RMS) para ser fala: nem se chama a biblioteca.
const MIN_RMS: f32 = 0.003;

/// Código de língua do modelo para a língua da voz ("pt-PT", "pt-BR" → "pt"; "es-ES" → "es";
/// "en-GB" → "en"). Desconhecida: português (a língua da app).
pub fn model_language(code: &str) -> &'static str {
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
    model: Model,
}

impl std::fmt::Debug for Recognizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Recognizer")
    }
}

/// A biblioteca escreve no stderr o que vai fazendo: desliga-se antes da primeira chamada.
fn quiet_logs() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(transcribe_cpp::disable_logging);
}

impl Recognizer {
    /// Carrega o modelo, só se conferir com `m` (tamanho e SHA-256).
    pub fn load(path: &Path, m: &crate::ModelFile) -> Result<Self, SttError> {
        if !crate::model::verify(path, m) {
            return Err(SttError::Model("em falta ou não confere".into()));
        }
        Self::load_verified(path)
    }

    /// Carrega um modelo que quem chama já conferiu (ver [`crate::model::Verified`]).
    pub fn load_verified(path: &Path) -> Result<Self, SttError> {
        if !crate::cpu::supported() {
            return Err(SttError::Processor);
        }
        quiet_logs();
        let model = Model::load(path).map_err(|e| SttError::Model(e.to_string()))?;
        Ok(Self { model })
    }

    /// Texto do que foi dito (mono, 16 kHz, `[-1, 1]`), na língua `code` da voz. Vazio se
    /// não houve fala (silêncio, só ruído, curto demais) ou se não se percebeu. Só os
    /// primeiros [`MAX_SECS`] segundos contam.
    pub fn transcribe(&self, samples: &[f32], code: &str) -> Result<String, SttError> {
        let max = (MAX_SECS * SAMPLE_RATE) as usize;
        let samples = &samples[..samples.len().min(max)];
        if (samples.len() as f32) < MIN_SECS * SAMPLE_RATE as f32
            || !samples.iter().all(|s| s.is_finite())
            || rms(samples) < MIN_RMS
            || !looks_like_speech(samples)
        {
            return Ok(String::new());
        }
        self.run(samples, code).map(|t| clean(&t))
    }

    /// Faz uma conta com um segundo de silêncio. O ficheiro do modelo só vem do disco à medida
    /// que é preciso: assim vem todo agora, e não na primeira pergunta.
    pub fn warm_up(&self) -> Result<(), SttError> {
        self.run(&[0.0; SAMPLE_RATE as usize], "pt").map(drop)
    }

    fn run(&self, samples: &[f32], code: &str) -> Result<String, SttError> {
        let engine = |e: Error| SttError::Engine(e.to_string());
        let mut session = self
            .model
            .session_with(&SessionOptions {
                n_threads: THREADS,
                ..Default::default()
            })
            .map_err(engine)?;
        let options = RunOptions {
            language: Some(model_language(code).into()),
            ..Default::default()
        };
        match session.run(samples, &options) {
            Ok(t) => Ok(t.text),
            // Começou a repetir-se ou ficou a meio: não se sabe o que o piloto disse.
            Err(Error::OutputRepetition { .. } | Error::OutputTruncated { .. }) => {
                Ok(String::new())
            }
            Err(e) => Err(engine(e)),
        }
    }
}

/// A fala tem altos e baixos (sílabas e pausas); um ruído constante (motor, ventoinha,
/// chiado) não. Sem esta diferença, o modelo pode "ouvir" palavras no ruído. Compara a energia
/// das janelas mais fortes com a das mais fracas (30 ms cada).
fn looks_like_speech(s: &[f32]) -> bool {
    const FRAME: usize = 480;
    let mut e: Vec<f32> = s
        .chunks(FRAME)
        .filter(|c| c.len() == FRAME)
        .map(rms)
        .collect();
    if e.len() < 5 {
        return false;
    }
    e.sort_by(f32::total_cmp);
    let low = e[e.len() / 10].max(1e-4);
    let high = e[e.len() * 9 / 10];
    high / low >= MIN_DYNAMICS
}

/// Quantas vezes mais forte tem de ser a fala do que o fundo (energia, ver
/// [`looks_like_speech`]).
const MIN_DYNAMICS: f32 = 3.0;

fn rms(s: &[f32]) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>() / s.len() as f64).sqrt() as f32
}

/// Uma letra do alfabeto latino (com ou sem acentos).
fn is_latin(c: char) -> bool {
    matches!(c, '\0'..='\u{24F}' | '\u{1E00}'..='\u{1EFF}')
}

/// Tira o que não é fala ("[música]", "(ruído)", espaços) e corta o tamanho (um pedido ao rádio
/// é curto). Com letras de outro alfabeto o modelo não percebeu: às vezes, numa palavra só,
/// escreve em russo. Fica vazio, que é "não percebi".
fn clean(t: &str) -> String {
    if t.chars().any(|c| c.is_alphabetic() && !is_latin(c)) {
        return String::new();
    }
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
    let short: String = joined.chars().take(300).collect();
    without_repeats(&without_loop(&short))
}

/// A frase inteira repetida sem pontuação pelo meio ("modo corrida modo corrida modo c"): fica só a
/// primeira vez. O último bocado pode vir cortado.
fn without_loop(t: &str) -> String {
    let words: Vec<&str> = t.split_whitespace().collect();
    let keys: Vec<String> = words
        .iter()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect()
        })
        .collect();
    let last = keys.len().saturating_sub(1);
    let repeats = |n: &usize| {
        (*n..keys.len()).all(|i| {
            let before = &keys[i - n];
            *before == keys[i] || i == last && before.starts_with(&keys[i])
        })
    };
    let once = (1..=words.len() / 2).find(repeats).unwrap_or(words.len());
    words[..once].join(" ")
}

/// O modelo pode repetir a frase ("modo corrida, modo corrida, modo corrida"): fica cada
/// parte (separada por pontuação) só uma vez, pela ordem.
fn without_repeats(t: &str) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut out = String::new();
    let mut start = 0;
    for (i, c) in t.char_indices() {
        if matches!(c, '.' | ',' | '?' | '!' | ';') || i + c.len_utf8() == t.len() {
            let end = i + c.len_utf8();
            let part = &t[start..end];
            let key: String = part
                .chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect();
            // Um último bocado cortado a meio que é o início de uma parte já dita
            // ("modo corrida, modo") também é repetição.
            let cut_repeat = end == t.len()
                && !part.ends_with(['.', ',', '?', '!', ';'])
                && seen.iter().any(|k| k.starts_with(&key));
            if !key.is_empty() && !seen.contains(&key) && !cut_repeat {
                seen.push(key);
                out.push_str(part);
            }
            start = end;
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages() {
        assert_eq!(model_language("pt-PT"), "pt");
        assert_eq!(model_language("pt-BR"), "pt");
        assert_eq!(model_language("es-ES"), "es");
        assert_eq!(model_language("en-GB"), "en");
        assert_eq!(model_language("fr-FR"), "pt");
    }

    #[test]
    fn cleans_what_is_not_speech() {
        assert_eq!(clean("  [Música] Modo corrida. (ruído) "), "Modo corrida.");
        assert_eq!(clean("a\u{7}b"), "ab");
        assert_eq!(clean(&"x".repeat(1000)).len(), 300);
    }

    #[test]
    fn repeated_parts_are_said_once() {
        assert_eq!(
            clean("Mado corrida, modo corrida, modo corrida, modo corrida, modo c"),
            "Mado corrida, modo corrida,"
        );
        assert_eq!(
            clean("Só o essencial a partir de agora. Só o essencial a"),
            "Só o essencial a partir de agora."
        );
        assert_eq!(clean("modo corrida, pneus"), "modo corrida, pneus");
        assert_eq!(clean("Race mode. Race mode. Race mode."), "Race mode.");
        assert_eq!(
            clean("Qual é a minha melhor volta?"),
            "Qual é a minha melhor volta?"
        );
        assert_eq!(clean(""), "");
        // Sem pontuação pelo meio, com o fim inteiro ou cortado.
        assert_eq!(
            clean("Modo economizar pneus Modo economizar pneus Modo economizar pneus"),
            "Modo economizar pneus"
        );
        assert_eq!(clean("modo corrida Modo corrida modo c"), "modo corrida");
        // Uma palavra repetida a meio não é a frase toda repetida.
        assert_eq!(
            clean("vou parar na volta a seguir à volta doze"),
            "vou parar na volta a seguir à volta doze"
        );
    }

    #[test]
    fn other_alphabets_are_not_understood() {
        assert_eq!(clean("Бокс."), "");
        assert_eq!(clean("Box, бокс."), "");
        assert_eq!(clean("Στοπ"), "");
        assert_eq!(clean("停"), "");
        for t in [
            "Às boxes já, não ouvi.",
            "¿Cuánto falta? ¡Ñoño!",
            "Quinn's 1.ª volta: 30 %",
        ] {
            assert_eq!(clean(t), t);
        }
    }

    #[test]
    fn constant_noise_is_not_speech_but_bursts_are() {
        let mut x: u32 = 7;
        let mut noise = || {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (x >> 16) as f32 / 32_768.0 - 1.0
        };
        let flat: Vec<f32> = (0..64_000).map(|_| noise() * 0.05).collect();
        assert!(!looks_like_speech(&flat));
        // "Sílabas": 0,2 s fortes, 0,2 s fracas, sobre o mesmo ruído.
        let bursts: Vec<f32> = (0..64_000)
            .map(|i| noise() * if (i / 3_200) % 2 == 0 { 0.3 } else { 0.02 })
            .collect();
        assert!(looks_like_speech(&bursts));
        assert!(!looks_like_speech(&[0.5; 1_000]));
    }

    #[test]
    fn quiet_sound_is_measured() {
        assert_eq!(rms(&[]), 0.0);
        assert!((rms(&[0.5, -0.5]) - 0.5).abs() < 1e-6);
    }
}
