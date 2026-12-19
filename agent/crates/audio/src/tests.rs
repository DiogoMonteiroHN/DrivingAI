use super::*;
use drivingai_voice::Clip;

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn freq(x: &[f32]) -> f32 {
    let core = &x[x.len() / 10..x.len() * 9 / 10];
    let c = core
        .windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count();
    c as f32 / 2.0 / (core.len() as f32 / RATE as f32)
}

#[test]
fn decodes_vorbis_to_mono_24k() {
    let p = decode(&fixture("tom-140hz.ogg")).unwrap();
    assert!(
        (p.duration().as_secs_f32() - 0.6).abs() < 0.05,
        "{:?}",
        p.duration()
    );
    assert!((freq(&p.samples) - 140.0).abs() < 5.0);
    // Estéreo a 48 kHz: passa a mono a 24 kHz, mesmo tom.
    let s = decode(&fixture("tom-220hz-estereo-48k.ogg")).unwrap();
    assert!((s.duration().as_secs_f32() - 0.4).abs() < 0.05);
    assert!((freq(&s.samples) - 220.0).abs() < 6.0);
}

#[test]
fn opus_and_missing_files_are_errors_not_crashes() {
    assert!(matches!(
        decode(&fixture("opus.ogg")),
        Err(AudioError::Decode(_))
    ));
    assert!(matches!(
        decode(&fixture("nao-existe.ogg")),
        Err(AudioError::Open(_))
    ));
}

fn clip(name: &str) -> Clip {
    Clip {
        id: name.into(),
        path: fixture(name),
        text: "x,".into(),
        duration: Duration::from_millis(600),
    }
}

#[test]
fn renders_pieces_with_pauses_speed_and_volume() {
    let speech = Speech::Recorded {
        clips: vec![
            (clip("tom-140hz.ogg"), Duration::from_millis(90)),
            (clip("tom-140hz.ogg"), Duration::ZERO),
        ],
        speed: 1.0,
        volume: 0.5,
    };
    let pcm = render(&speech).unwrap().unwrap();
    let secs = pcm.duration().as_secs_f32();
    assert!((secs - 1.29).abs() < 0.06, "{secs}");
    let peak = |p: &Pcm| p.samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let full = render(&Speech::Recorded {
        clips: vec![(clip("tom-140hz.ogg"), Duration::ZERO)],
        speed: 1.0,
        volume: 1.0,
    })
    .unwrap()
    .unwrap();
    let ratio = peak(&pcm) / peak(&full);
    assert!((ratio - 0.5).abs() < 0.02, "volume a metade: {ratio}");
    // Mais depressa: mais curto, mesmo tom.
    let fast = Speech::Recorded {
        clips: vec![(clip("tom-140hz.ogg"), Duration::ZERO)],
        speed: 1.5,
        volume: 1.0,
    };
    let f = render(&fast).unwrap().unwrap();
    assert!((f.duration().as_secs_f32() - 0.4).abs() < 0.05);
    assert!((freq(&f.samples) - 140.0).abs() < 6.0);
}

#[test]
fn generated_voice_is_not_rendered_and_a_bad_piece_stops_the_whole_phrase() {
    let g = Speech::Generated {
        text: "Olá.".into(),
        speed: 1.0,
        volume: 1.0,
    };
    assert_eq!(render(&g).unwrap(), None);
    let bad = Speech::Recorded {
        clips: vec![
            (clip("tom-140hz.ogg"), Duration::ZERO),
            (clip("nao-existe.ogg"), Duration::ZERO),
        ],
        speed: 1.0,
        volume: 1.0,
    };
    assert!(render(&bad).is_err(), "nunca meia frase");
}

/// Revisão: um pedaço com uma taxa absurda no cabeçalho (200 MHz) não pode rebentar a
/// app (overflow em `MAX_CLIP_SECS * rate`) nem servir para gastar memória sem limite.
#[test]
fn absurd_sample_rate_is_an_error_not_a_panic() {
    let r = std::panic::catch_unwind(|| decode(&fixture("taxa-enorme.ogg")));
    assert!(
        matches!(r, Ok(Err(_))),
        "taxa de 200 MHz no cabeçalho tem de dar erro, não pânico"
    );
}
