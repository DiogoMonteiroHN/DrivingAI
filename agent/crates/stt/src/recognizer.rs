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

/// Palavras no máximo numa resposta do Whisper (um pedido ao rádio tem poucas).
const MAX_TOKENS: i32 = 40;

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

/// Pedidos que o engenheiro sabe responder, ditos como o piloto os diria (dá contexto ao
/// Whisper: não é o que o piloto disse).
///
/// A lista é curta de propósito. Com as perguntas inteiras ("quanto combustível tenho?"), o
/// modelo pequeno repetia-se ou punha palavras da lista no que o piloto disse, e deixava de
/// perceber pedidos que já percebia. Das perguntas só ficam as palavras que importam, e no
/// início: com elas no fim, percebia pior as frases gravadas.
pub fn vocabulary(code: &str) -> &'static str {
    match code.to_ascii_lowercase().as_str() {
        "pt-br" => {
            "Rádio da equipe. Box, vou parar, combustível, pneus, bateria, última volta, carro da \
             frente, carro de trás. Modo corrida, modo classificação, modo atacar, modo defender, \
             economizar pneus, economizar combustível, só o essencial, fala mais devagar, \
             fala mais alto, repete, qual é a minha melhor volta?"
        }
        c if c.starts_with("es") => {
            "Radio del equipo. Box, voy a parar, combustible, neumáticos, batería, última vuelta, \
             coche de delante, coche de detrás. Modo carrera, modo clasificación, modo atacar, \
             modo defender, cuidar los neumáticos, ahorrar combustible, solo lo esencial, habla \
             más despacio, habla más alto, repite, ¿cuál es mi mejor vuelta?"
        }
        c if c.starts_with("en") => {
            "Team radio. Box, I want to stop, fuel, tyres, battery, last lap, car ahead, car behind. Race \
             mode, qualifying mode, attack mode, defend mode, save the tyres, save fuel, \
             essentials only, speak slower, speak louder, repeat, what's my best lap?"
        }
        _ => {
            "Rádio da equipa. Box, vou parar, combustível, pneus, bateria, última volta, carro da \
             frente, carro de trás. Modo corrida, modo qualificação, modo atacar, modo defender, \
             poupar pneus, poupar combustível, só o essencial, fala mais devagar, \
             fala mais alto, repete, qual é a minha melhor volta?"
        }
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
        Self::load_verified(path)
    }

    /// Carrega um modelo que quem chama já conferiu ([`crate::model::verify`]) e que não
    /// mudou desde então (mesmo tamanho e data).
    pub fn load_verified(path: &Path) -> Result<Self, SttError> {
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
        if (samples.len() as f32) < MIN_SECS * SAMPLE_RATE as f32
            || rms(samples) < MIN_RMS
            || !looks_like_speech(samples)
        {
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
        // O codificador do Whisper trabalha sempre sobre 30 s de som; uma pergunta ao rádio
        // tem 1 a 3 s. Encurtar a janela ao tamanho da fala (50 posições por segundo, mais
        // folga) corta o tempo de CPU para menos de metade.
        let ctx = ((audio.len() as f32 / SAMPLE_RATE as f32) * 50.0).ceil() as i32 + 64;
        p.set_audio_ctx(ctx.min(1500));
        // Um pedido ao rádio é curto: sem isto, a janela curta faz o Whisper repetir a frase.
        p.set_max_tokens(MAX_TOKENS);
        // O vocabulário dos pedidos (os que o engenheiro sabe responder) ajuda o modelo
        // pequeno a acertar nas palavras.
        p.set_initial_prompt(vocabulary(code));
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

/// A fala tem altos e baixos (sílabas e pausas); um ruído constante (motor, ventoinha,
/// chiado) não. Sem esta diferença, o Whisper tende a "ouvir" as palavras do vocabulário no
/// ruído. Compara a energia das janelas mais fortes com a das mais fracas (30 ms cada).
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

/// O Whisper às vezes repete a frase ("modo corrida, modo corrida, modo corrida"): fica cada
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
    fn every_language_has_a_vocabulary() {
        for c in ["pt-PT", "pt-BR", "es-ES", "en-GB"] {
            assert!(vocabulary(c).len() > 50);
        }
        assert_ne!(vocabulary("pt-PT"), vocabulary("pt-BR"));
    }

    /// O que se diz ao Whisper que o piloto pode pedir é mesmo o que o engenheiro percebe.
    #[test]
    fn everything_in_the_vocabulary_is_understood() {
        use drivingai_engineer::voice_request::{Question, VoiceRequest, interpret};
        use drivingai_engineer::{DriverPrefs, Lingua, PrefChange};
        for (code, lingua) in [
            ("pt-PT", Lingua::PtPt),
            ("pt-BR", Lingua::PtBr),
            ("es-ES", Lingua::EsEs),
            ("en-GB", Lingua::EnGb),
        ] {
            let (_, pedidos) = vocabulary(code).split_once(". ").unwrap();
            let mut perguntas = Vec::new();
            let mut paragem = 0;
            for t in pedidos.split_inclusive([',', '.', '?']) {
                let t = t.trim().trim_end_matches([',', '.']);
                match interpret(t, lingua) {
                    VoiceRequest::Ask(q) => perguntas.push(q),
                    VoiceRequest::BoxNow | VoiceRequest::WantsStop => paragem += 1,
                    VoiceRequest::Repeat | VoiceRequest::Command(_) => {}
                    VoiceRequest::Free(t) => assert_ne!(
                        DriverPrefs::default().apply_command(&t),
                        PrefChange::NotUnderstood,
                        "{code}: {t}"
                    ),
                    r => panic!("{code}: {t:?} → {r:?}"),
                }
            }
            for q in [
                Question::Fuel,
                Question::Tyres,
                Question::Battery,
                Question::LastLap,
                Question::BestLap,
                Question::GapAhead,
                Question::GapBehind,
            ] {
                assert!(
                    perguntas.contains(&q),
                    "{code}: falta {q:?} em {perguntas:?}"
                );
            }
            assert_eq!(paragem, 2, "{code}");
            // Mais comprida do que isto, o modelo pequeno começa a repetir-se.
            assert!(vocabulary(code).chars().count() <= 320, "{code}");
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
