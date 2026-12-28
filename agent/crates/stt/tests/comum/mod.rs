//! O que os testes com o modelo a sério partilham: onde ele está e as frases gravadas.
//!
//! O modelo (415 MB, fora do git) procura-se em `DRIVINGAI_STT_MODEL` ou em
//! `agent/target/stt-modelo/`. Para o ter, na pasta `agent`:
//!
//! ```text
//! mkdir -p target/stt-modelo
//! curl -L -o target/stt-modelo/parakeet-tdt-0.6b-v3-Q4_K_M-leve.gguf <MODEL.url>
//! ```
//!
//! Sem ele, os testes avisam e não correm. No GitHub Actions
//! (`DRIVINGAI_STT_OBRIGATORIO`), falhar em silêncio não serve: é erro.

#![allow(dead_code)] // cada ficheiro de testes usa só uma parte

use std::path::{Path, PathBuf};

use drivingai_stt::{MODEL, resample};

pub fn model_path() -> Option<PathBuf> {
    let p = std::env::var_os("DRIVINGAI_STT_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/stt-modelo")
                .join(MODEL.file_name)
        });
    if p.exists() {
        return Some(p);
    }
    assert!(
        std::env::var_os("DRIVINGAI_STT_OBRIGATORIO").is_none(),
        "falta o modelo do reconhecimento de voz em {}",
        p.display()
    );
    eprintln!("sem o modelo do reconhecimento de voz: teste não corrido");
    None
}

fn voice(code: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../voice")
        .join(code)
}

/// Uma frase gravada, em mono a 16 kHz.
pub fn sound(code: &str, id: &str) -> Vec<f32> {
    let f = voice(code).join(format!("{id}.ogg"));
    let pcm = drivingai_audio::decode(&f).unwrap_or_else(|e| panic!("{code}/{id}: {e}"));
    resample::to_16k(&pcm.samples, drivingai_audio::RATE)
}

/// As frases gravadas inteiras e sem números (id e texto), pela ordem do id. Os números ficam de
/// fora porque o modelo os escreve em algarismos; "Box, box.", porque uma repetição se diz uma vez.
pub fn phrases(code: &str) -> Vec<(String, String)> {
    let json = std::fs::read_to_string(voice(code).join("manifest.json")).unwrap();
    let m: serde_json::Value = serde_json::from_str(&json).unwrap();
    let mut v: Vec<_> = m["frases"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(id, _)| {
            [
                "damage.", "energy.", "fatigue.", "flag.", "gap.", "mode.", "pit.", "plan.",
                "praise.", "prefs.", "rain.", "session.", "spot.", "summary.", "tyres.", "voice.",
                "wing.",
            ]
            .iter()
            .any(|p| id.starts_with(p))
                && !id.split('.').any(|p| p.bytes().all(|b| b.is_ascii_digit()))
        })
        .map(|(id, f)| (id.clone(), f["texto"].as_str().unwrap().to_string()))
        .filter(|(id, t)| t.ends_with(['.', '!', '?']) && !id.ends_with(".many") && id != "pit.box")
        .collect();
    v.sort();
    v
}

/// Ruído constante (gerador determinista), como o de um motor ou de uma ventoinha.
pub fn noise(n: usize, amp: f32) -> Vec<f32> {
    let mut x: u32 = 12_345;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            ((x >> 16) as f32 / 32_768.0 - 1.0) * amp
        })
        .collect()
}
