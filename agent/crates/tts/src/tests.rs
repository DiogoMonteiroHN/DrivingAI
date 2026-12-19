use super::*;

fn wav(channels: u16, rate: u32, bits: u16, samples: &[i16]) -> Vec<u8> {
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut b = Vec::new();
    b.extend(b"RIFF");
    b.extend((36 + data.len() as u32).to_le_bytes());
    b.extend(b"WAVE");
    b.extend(b"fmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(channels.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * u32::from(channels) * 2).to_le_bytes());
    b.extend((channels * 2).to_le_bytes());
    b.extend(bits.to_le_bytes());
    b.extend(b"data");
    b.extend((data.len() as u32).to_le_bytes());
    b.extend(data);
    b
}

#[test]
fn sanitize_makes_one_short_clean_line() {
    assert_eq!(
        sanitize("  Curva 3:\n trava\r\n mais\ttarde.\u{0007} ").as_deref(),
        Some("Curva 3: trava mais tarde.")
    );
    assert_eq!(sanitize(" \n\t "), None);
    let long = "á".repeat(1000);
    assert_eq!(sanitize(&long).unwrap().chars().count(), MAX_TEXT_CHARS);
}

#[test]
fn parses_pcm16_wav_mono_and_stereo() {
    let (m, r) = parse_wav(&wav(1, 24_000, 16, &[0, 16384, -16384])).unwrap();
    assert_eq!(r, 24_000);
    assert_eq!(m, vec![0.0, 0.5, -0.5]);
    let (s, _) = parse_wav(&wav(2, 24_000, 16, &[16384, 0, -32768, -32768])).unwrap();
    assert_eq!(s, vec![0.25, -1.0]);
}

#[test]
fn bad_wavs_are_errors_not_crashes() {
    assert_eq!(parse_wav(b""), Err(WavError::NotWav));
    assert_eq!(parse_wav(b"RIFF\0\0\0\0WAVE"), Err(WavError::NotWav));
    assert!(matches!(
        parse_wav(&wav(1, 24_000, 8, &[1, 2])),
        Err(WavError::Unsupported(_))
    ));
    assert!(matches!(
        parse_wav(&wav(6, 24_000, 16, &[1; 12])),
        Err(WavError::Unsupported(_))
    ));
    assert!(matches!(
        parse_wav(&wav(1, 200_000_000, 16, &[1])),
        Err(WavError::Unsupported(_))
    ));
    // Tamanhos de bloco mentirosos ou cortados a meio.
    let mut w = wav(1, 24_000, 16, &[1, 2, 3, 4]);
    w[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(parse_wav(&w).unwrap().0.len(), 4);
    let mut w = wav(1, 24_000, 16, &[1, 2]);
    w[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(parse_wav(&w).is_err());
    for cut in 0..44 {
        let _ = parse_wav(&wav(1, 24_000, 16, &[1, 2])[..cut]);
    }
    assert_eq!(
        parse_wav(&vec![0; MAX_WAV_BYTES + 1]),
        Err(WavError::TooBig)
    );
}

#[test]
fn finish_applies_volume_and_speed_only_at_24k() {
    let tone: Vec<f32> = (0..24_000).map(|i| (i as f32 * 0.05).sin() * 0.9).collect();
    let p = finish(&tone, RATE, 1.5, 0.5).unwrap();
    assert!(
        (p.samples.len() as f32 - 16_000.0).abs() < 800.0,
        "{}",
        p.samples.len()
    );
    assert!(p.samples.iter().all(|s| s.abs() <= 0.5));
    assert!(finish(&tone, 16_000, 1.0, 1.0).is_none());
    assert!(finish(&[], RATE, 1.0, 1.0).is_none());
}

#[test]
fn language_and_encoded_command() {
    for ok in ["pt-PT", "pt-BR", "es-ES", "en-GB"] {
        assert!(valid_lang(ok), "{ok}");
    }
    for bad in ["", "pt", "pt-PT-x", "p-PT", "pt-P1", "pt;PT", "pt-PT\n"] {
        assert!(!valid_lang(bad), "{bad:?}");
    }
    // "a" em UTF-16LE = 61 00 → "YQA="; "ab" → 61 00 62 00 → "YQBiAA==".
    assert_eq!(encoded_command("a"), "YQA=");
    assert_eq!(encoded_command("ab"), "YQBiAA==");
    // O script não tem nada que venha de fora.
    assert!(!SAPI_SCRIPT.contains("Invoke-Expression") && !SAPI_SCRIPT.contains("iex"));
}

/// No Windows (CI), a voz do sistema a sério: se houver uma voz em inglês, diz uma frase.
#[cfg(windows)]
#[test]
fn windows_system_voice_speaks_or_says_why_not() {
    match system_voice("en-US") {
        Ok(mut v) => {
            let p = v.synth("Box this lap.", 1.0, 0.8).expect("som");
            assert!(p.samples.len() > 2_400, "{}", p.samples.len());
        }
        Err(e) => eprintln!("sem voz do sistema neste Windows: {e}"),
    }
}
