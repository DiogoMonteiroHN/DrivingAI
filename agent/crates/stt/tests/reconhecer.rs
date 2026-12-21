//! Reconhecimento de ponta a ponta com som real: os pedaços gravados da biblioteca de voz
//! (`agent/voice/<língua>/`, a mesma voz que o engenheiro usa) passam pelo Whisper e pelo
//! intérprete de pedidos do engenheiro. Nenhum som é inventado.
//!
//! Precisa do modelo (31 MB, fora do git): em `DRIVINGAI_STT_MODEL` ou em
//! `agent/target/stt-modelo/ggml-tiny-q5_1.bin`. Sem ele, o teste avisa e não corre.
//! Para o ter: `curl -L -o agent/target/stt-modelo/ggml-tiny-q5_1.bin <MODEL.url>`.

use std::path::{Path, PathBuf};

use drivingai_engineer::{Lingua, VoiceRequest, voice_request::interpret};
use drivingai_stt::{MODEL, Recognizer, resample};

fn model_path() -> Option<PathBuf> {
    let p = std::env::var_os("DRIVINGAI_STT_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/stt-modelo/ggml-tiny-q5_1.bin")
        });
    p.exists().then_some(p)
}

fn sound(lingua: &str, id: &str) -> Vec<f32> {
    let f = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../voice")
        .join(lingua)
        .join(format!("{id}.ogg"));
    let pcm = drivingai_audio::decode(&f).unwrap_or_else(|e| panic!("{lingua}/{id}: {e}"));
    resample::to_16k(&pcm.samples, drivingai_audio::RATE)
}

#[test]
fn recorded_requests_are_recognised_in_the_four_languages() {
    let Some(path) = model_path() else {
        eprintln!("modelo do Whisper em falta: teste de reconhecimento não corrido");
        return;
    };
    let r = Recognizer::load(&path, &MODEL).expect("o modelo carrega");
    let cmd = |c| VoiceRequest::Command(c);
    let cases: [(&str, Lingua, &str, VoiceRequest); 12] = [
        (
            "pt-PT",
            Lingua::PtPt,
            "prefs.mode.corrida",
            cmd("modo corrida"),
        ),
        (
            "pt-PT",
            Lingua::PtPt,
            "prefs.mode.poupar_pneus",
            cmd("modo poupar pneus"),
        ),
        (
            "pt-PT",
            Lingua::PtPt,
            "prefs.mode.atacar",
            cmd("modo atacar"),
        ),
        (
            "pt-BR",
            Lingua::PtBr,
            "prefs.mode.qualificacao",
            cmd("modo qualificação"),
        ),
        (
            "pt-BR",
            Lingua::PtBr,
            "prefs.mode.poupar_pneus",
            cmd("modo poupar pneus"),
        ),
        ("pt-BR", Lingua::PtBr, "prefs.louder", cmd("fala mais alto")),
        (
            "es-ES",
            Lingua::EsEs,
            "prefs.mode.corrida",
            cmd("modo corrida"),
        ),
        (
            "es-ES",
            Lingua::EsEs,
            "prefs.essential",
            cmd("só o essencial"),
        ),
        (
            "es-ES",
            Lingua::EsEs,
            "prefs.mode.qualificacao",
            cmd("modo qualificação"),
        ),
        (
            "en-GB",
            Lingua::EnGb,
            "prefs.mode.corrida",
            cmd("modo corrida"),
        ),
        (
            "en-GB",
            Lingua::EnGb,
            "prefs.mode.poupar_pneus",
            cmd("modo poupar pneus"),
        ),
        ("en-GB", Lingua::EnGb, "prefs.louder", cmd("fala mais alto")),
    ];
    let mut wrong = Vec::new();
    for (code, lingua, id, want) in cases {
        let heard = r.transcribe(&sound(code, id), code).expect("reconhece");
        let got = interpret(&heard, lingua);
        if got != want {
            wrong.push(format!("{code}/{id}: ouviu {heard:?} → {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn silence_and_noise_are_not_requests() {
    let Some(path) = model_path() else {
        eprintln!("modelo do Whisper em falta: teste de reconhecimento não corrido");
        return;
    };
    let r = Recognizer::load(&path, &MODEL).expect("o modelo carrega");
    assert_eq!(r.transcribe(&vec![0.0; 32_000], "pt-PT").unwrap(), "");
    // Ruído constante (gerador determinista), 4 s, fraco e forte, como o de um motor: nada
    // de pedidos (nem os do vocabulário que o Whisper conhece).
    for amp in [0.02f32, 0.1] {
        let noise = noise(64_000, amp);
        for (code, lingua) in [
            ("pt-PT", Lingua::PtPt),
            ("pt-BR", Lingua::PtBr),
            ("es-ES", Lingua::EsEs),
            ("en-GB", Lingua::EnGb),
        ] {
            let heard = r.transcribe(&noise, code).unwrap();
            let got = interpret(&heard, lingua);
            assert!(
                matches!(got, VoiceRequest::Unknown | VoiceRequest::Free(_)),
                "ruído {amp} em {code} → {heard:?} → {got:?}"
            );
        }
    }
}

fn noise(n: usize, amp: f32) -> Vec<f32> {
    let mut x: u32 = 12_345;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            ((x >> 16) as f32 / 32_768.0 - 1.0) * amp
        })
        .collect()
}

#[test]
fn a_request_over_engine_noise_is_still_understood() {
    let Some(path) = model_path() else {
        return;
    };
    let r = Recognizer::load(&path, &MODEL).expect("o modelo carrega");
    // O pedido gravado com ruído constante por baixo (como o motor no auscultador).
    let s = sound("en-GB", "prefs.mode.corrida");
    let n = noise(s.len(), 0.01);
    let mixed: Vec<f32> = s.iter().zip(&n).map(|(a, b)| a + b).collect();
    let heard = r.transcribe(&mixed, "en-GB").unwrap();
    assert_eq!(
        interpret(&heard, Lingua::EnGb),
        VoiceRequest::Command("modo corrida"),
        "{heard:?}"
    );
}

#[test]
fn a_tap_is_too_short_to_transcribe() {
    let Some(path) = model_path() else {
        return;
    };
    let r = Recognizer::load(&path, &MODEL).expect("o modelo carrega");
    // 0,2 s de fala real: abaixo do mínimo, nem chega ao Whisper.
    let s = sound("pt-PT", "prefs.mode.corrida");
    assert_eq!(r.transcribe(&s[..3_200], "pt-PT").unwrap(), "");
}
