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

mod speaker_tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    #[derive(Debug, PartialEq)]
    enum Ev {
        Play(usize),
        Stop,
    }

    struct Fake(Arc<Mutex<Vec<Ev>>>);
    impl Output for Fake {
        fn play(&mut self, pcm: Pcm) {
            self.0.lock().unwrap().push(Ev::Play(pcm.samples.len()));
        }
        fn stop(&mut self) {
            self.0.lock().unwrap().push(Ev::Stop);
        }
    }

    struct Beep;
    impl Synth for Beep {
        fn synth(&mut self, text: &str, _speed: f32, _volume: f32) -> Result<Pcm, String> {
            Ok(Pcm {
                samples: vec![0.0; text.len()],
            })
        }
    }

    fn wait(cond: impl Fn() -> bool) {
        let t = Instant::now();
        while !cond() {
            assert!(t.elapsed() < Duration::from_secs(5), "tempo esgotado");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn recorded(name: &str) -> Speech {
        Speech::Recorded {
            clips: vec![(
                Clip {
                    id: "x".into(),
                    path: fixture(name),
                    text: "x".into(),
                    duration: Duration::from_millis(600),
                },
                Duration::ZERO,
            )],
            speed: 1.0,
            volume: 0.8,
        }
    }

    fn generated(text: &str) -> Speech {
        Speech::Generated {
            text: text.into(),
            speed: 1.0,
            volume: 0.8,
        }
    }

    #[test]
    fn plays_recorded_and_generated_and_stops() {
        let evs = Arc::new(Mutex::new(Vec::new()));
        let e = evs.clone();
        let sp = Speaker::start(
            move || Ok(Fake(e.clone())),
            || Ok(Box::new(Beep) as Box<dyn Synth>),
        );
        sp.say(recorded("tom-140hz.ogg"));
        wait(|| sp.state().recorded == 1);
        sp.say(generated("Trava nos 50."));
        wait(|| sp.state().generated == 1);
        sp.stop();
        wait(|| evs.lock().unwrap().len() == 3);
        let evs = evs.lock().unwrap();
        assert!(matches!(evs[0], Ev::Play(n) if n > 10_000));
        assert_eq!(evs[1], Ev::Play("Trava nos 50.".len()));
        assert_eq!(evs[2], Ev::Stop);
    }

    #[test]
    fn without_synth_or_with_bad_clip_stays_silent_not_crashing() {
        let evs = Arc::new(Mutex::new(Vec::new()));
        let e = evs.clone();
        let sp = Speaker::start(
            move || Ok(Fake(e.clone())),
            || Err("sem voz pt-PT".to_string()),
        );
        sp.say(generated("Curva nova."));
        sp.say(recorded("opus.ogg"));
        wait(|| sp.state().silent >= 2);
        let st = sp.state();
        assert_eq!(st.recorded + st.generated, 0);
        assert!(st.last_error.is_some(), "o Opus fica registado");
        assert_eq!(st.synth_error.as_deref(), Some("sem voz pt-PT"));
        assert!(evs.lock().unwrap().is_empty());
    }

    #[test]
    fn no_sound_device_is_reported() {
        let sp = Speaker::start(
            || Err::<Fake, _>(AudioError::Device("sem placa".into())),
            || Ok(Box::new(Beep) as Box<dyn Synth>),
        );
        sp.say(generated("Olá."));
        wait(|| sp.state().silent == 1);
        assert!(sp.state().device_error.unwrap().contains("sem placa"));
    }
}

mod review_tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    struct Null;
    impl Output for Null {
        fn play(&mut self, _pcm: Pcm) {}
        fn stop(&mut self) {}
    }

    struct Slow;
    impl Synth for Slow {
        fn synth(&mut self, _t: &str, _s: f32, _v: f32) -> Result<Pcm, String> {
            // A voz do sistema pode demorar até SAY_TIMEOUT (8 s) ou START_TIMEOUT (15 s).
            std::thread::sleep(Duration::from_secs(3));
            Ok(Pcm {
                samples: vec![0.0; 10],
            })
        }
    }

    fn generated(text: &str) -> Speech {
        Speech::Generated {
            text: text.into(),
            speed: 1.0,
            volume: 0.8,
        }
    }

    /// O agente chama `stop()` com o mutex dele preso: não pode ficar à espera da voz.
    #[test]
    fn stop_never_blocks_the_caller_while_the_voice_is_busy() {
        let sp = Speaker::start(|| Ok(Null), || Ok(Box::new(Slow) as Box<dyn Synth>));
        // A primeira ocupa a thread da voz; as seguintes enchem a fila.
        sp.say(generated("frase 0"));
        std::thread::sleep(Duration::from_millis(200));
        for i in 1..6 {
            sp.say(generated(&format!("frase {i}")));
        }
        let t = Instant::now();
        sp.stop();
        assert!(
            t.elapsed() < Duration::from_millis(500),
            "stop() bloqueou {:?} (fila cheia, voz ocupada)",
            t.elapsed()
        );
    }

    struct Count(Arc<Mutex<u32>>);
    impl Synth for Count {
        fn synth(&mut self, _t: &str, _s: f32, _v: f32) -> Result<Pcm, String> {
            *self.0.lock().unwrap() += 1;
            Ok(Pcm {
                samples: vec![0.0; 10],
            })
        }
    }

    /// A biblioteca PT-PT verdadeira é Ogg/Opus: um pedaço que não abre não pode deixar o
    /// piloto sem aviso quando há voz do sistema.
    #[test]
    fn unreadable_clip_falls_back_to_the_system_voice() {
        let n = Arc::new(Mutex::new(0));
        let c = n.clone();
        let sp = Speaker::start(
            || Ok(Null),
            move || Ok(Box::new(Count(c)) as Box<dyn Synth>),
        );
        sp.say(Speech::Recorded {
            clips: vec![(
                Clip {
                    id: "x".into(),
                    path: fixture("opus.ogg"),
                    text: "trava nos cem.".into(),
                    duration: Duration::from_millis(600),
                },
                Duration::ZERO,
            )],
            speed: 1.0,
            volume: 0.8,
        });
        let t = Instant::now();
        while sp.state().silent + sp.state().generated == 0 && t.elapsed() < Duration::from_secs(5)
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(sp.state().generated, 1, "ficou calado: {:?}", sp.state());
    }

    /// O pedaço verdadeiro da biblioteca PT-PT (branch passo/voz-biblioteca) tem de abrir.
    #[test]
    fn real_library_clip_decodes_if_present() {
        let p =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../voice/pt-PT/brake.current.100.ogg");
        if !p.exists() {
            return;
        }
        decode(&p).expect("pedaço real (Ogg/Opus) da biblioteca PT-PT");
    }
}
