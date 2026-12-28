//! Reconhecimento de ponta a ponta com som real: os pedaços gravados da biblioteca de voz
//! (`agent/voice/<língua>/`, a mesma voz que o engenheiro usa) passam pelo modelo e pelo
//! intérprete de pedidos do engenheiro. Nenhuma fala é inventada; o ruído é.

use std::sync::OnceLock;

use drivingai_engineer::{Lingua, VoiceRequest, voice_request::interpret};
use drivingai_stt::{MODEL, Recognizer};

mod comum;
use comum::{model_path, noise, phrases, sound};

const LINGUAS: [(&str, Lingua); 4] = [
    ("pt-PT", Lingua::PtPt),
    ("pt-BR", Lingua::PtBr),
    ("es-ES", Lingua::EsEs),
    ("en-GB", Lingua::EnGb),
];

/// O modelo, um só para todos os testes (são 110 MB de memória, mais o ficheiro).
fn recognizer() -> Option<&'static Recognizer> {
    static R: OnceLock<Option<Recognizer>> = OnceLock::new();
    R.get_or_init(|| model_path().map(|p| Recognizer::load(&p, &MODEL).expect("o modelo carrega")))
        .as_ref()
}

/// Só as letras e os algarismos, em minúsculas.
fn letters(t: &str) -> Vec<char> {
    t.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Quantas letras é preciso trocar, pôr ou tirar para passar de `a` a `b`.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let changed = diagonal + usize::from(x != y);
            diagonal = row[j + 1];
            row[j + 1] = changed.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[test]
fn distances_are_counted() {
    let d = |a, b| distance(&letters(a), &letters(b));
    assert_eq!(d("Modo corrida.", "modo corrida"), 0);
    assert_eq!(d("Box", "Fox"), 1);
    assert_eq!(d("volta", ""), 5);
    assert_eq!(d("volta", "voltas a"), 2);
}

/// Medido a 27/12/2026 em 293 frases gravadas: 0,6 % a 1,2 % de letras erradas em cada língua
/// (o modelo anterior errava 5 % a 20 %). O limite tem folga para os PCs fazerem as contas de
/// maneiras ligeiramente diferentes.
#[test]
fn the_recorded_phrases_are_heard_almost_without_mistakes() {
    const MAX_WRONG: f32 = 0.03;
    let Some(r) = recognizer() else { return };
    for (code, _) in LINGUAS {
        let (mut wrong, mut total, mut worst) = (0, 0, Vec::new());
        let sample: Vec<_> = phrases(code).into_iter().step_by(3).collect();
        assert!(sample.len() >= 30, "{code}: {}", sample.len());
        for (id, text) in sample {
            let heard = r.transcribe(&sound(code, &id), code).expect("reconhece");
            let (want, got) = (letters(&text), letters(&heard));
            let d = distance(&want, &got);
            wrong += d;
            total += want.len();
            if d > 0 {
                worst.push(format!("{id}: {text:?} → {heard:?}"));
            }
        }
        let share = wrong as f32 / total as f32;
        eprintln!("{code}: {:.1} % de letras erradas", share * 100.0);
        assert!(share <= MAX_WRONG, "{code}: {share} {worst:#?}");
    }
}

/// Cada pedido gravado, tal como sai do microfone e com ruído constante por baixo.
#[test]
fn recorded_requests_are_recognised_in_the_four_languages() {
    let Some(r) = recognizer() else { return };
    let mut wrong = Vec::new();
    for (code, lingua) in LINGUAS {
        for (id, want) in [
            ("prefs.mode.corrida", "modo corrida"),
            ("prefs.mode.qualificacao", "modo qualificação"),
            ("prefs.mode.atacar", "modo atacar"),
            ("prefs.mode.defender", "modo defender"),
            ("prefs.mode.poupar_pneus", "modo poupar pneus"),
            ("prefs.mode.poupar_combustivel", "modo poupar combustível"),
            ("prefs.essential", "só o essencial"),
            ("prefs.louder", "fala mais alto"),
            ("prefs.quieter", "fala mais baixo"),
        ] {
            let clean = sound(code, id);
            for amp in [0.0, 0.03] {
                let mixed: Vec<f32> = clean
                    .iter()
                    .zip(noise(clean.len(), amp))
                    .map(|(a, b)| a + b)
                    .collect();
                let heard = r.transcribe(&mixed, code).expect("reconhece");
                let got = interpret(&heard, lingua);
                if got != VoiceRequest::Command(want) {
                    wrong.push(format!("{code}/{id} ruído {amp}: {heard:?} → {got:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn silence_and_noise_are_not_requests() {
    let Some(r) = recognizer() else { return };
    assert_eq!(r.transcribe(&vec![0.0; 32_000], "pt-PT").unwrap(), "");
    // Ruído constante, 4 s, fraco e forte: nada de pedidos.
    for amp in [0.002f32, 0.02, 0.1, 0.5] {
        let noise = noise(64_000, amp);
        for (code, _) in LINGUAS {
            assert_eq!(r.transcribe(&noise, code).unwrap(), "", "{amp} em {code}");
        }
    }
    // Som estragado (nem é um número).
    assert_eq!(r.transcribe(&[f32::NAN; 32_000], "pt-PT").unwrap(), "");
}

#[test]
fn a_tap_is_too_short_to_transcribe() {
    let Some(r) = recognizer() else { return };
    // 0,2 s de fala real: abaixo do mínimo, nem chega ao modelo.
    let s = sound("pt-PT", "prefs.mode.corrida");
    assert_eq!(r.transcribe(&s[..3_200], "pt-PT").unwrap(), "");
    assert_eq!(r.transcribe(&[], "pt-PT").unwrap(), "");
}
