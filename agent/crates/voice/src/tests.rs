use super::*;

const MANIFEST: &str = r#"{
  "lingua": "pt-PT",
  "custo_total_usd": 0.01,
  "frases": {
    "corner.1": {"texto": "Curva um,", "ficheiro": "corner.1.ogg", "duracao_s": 0.8},
    "brake.current.100": {"texto": "estás a travar na placa dos cem.", "ficheiro": "brake.current.100.ogg", "duracao_s": 1.6},
    "brake.target.50": {"texto": "Trava nos cinquenta.", "ficheiro": "brake.target.50.ogg", "duracao_s": 1.0}
  }
}"#;

fn lib() -> Library {
    Library::from_json(Path::new("/voz/pt-PT"), MANIFEST).expect("manifesto")
}

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn joins_recorded_pieces_with_pauses() {
    let mut l = lib();
    assert_eq!(l.language(), "pt-PT");
    assert_eq!(l.len(), 3);
    let p = ids(&["corner.1", "brake.current.100", "brake.target.50"]);
    let s = l.plan(Some(&p), "Curva 1: …", 100, 80);
    let Speech::Recorded {
        clips,
        speed,
        volume,
    } = &s
    else {
        panic!("{s:?}");
    };
    assert_eq!((*speed, *volume), (1.0, 0.8));
    let got: Vec<(&str, u128)> = clips
        .iter()
        .map(|(c, p)| (c.id.as_str(), p.as_millis()))
        .collect();
    // Vírgula 90 ms, ponto 260 ms, nada depois do último.
    assert_eq!(
        got,
        [
            ("corner.1", 90),
            ("brake.current.100", 260),
            ("brake.target.50", 0)
        ]
    );
    assert_eq!(clips[0].0.path, Path::new("/voz/pt-PT/corner.1.ogg"));
    assert_eq!(
        s.duration(),
        Duration::from_millis(800 + 90 + 1600 + 260 + 1000)
    );
    assert_eq!(l.missing().count(), 0);
}

/// Com esta tabela sabe-se quanto dura uma frase antes de a planear.
#[test]
fn each_piece_has_its_duration_and_pause() {
    let l = lib();
    let mut t: Vec<_> = l
        .durations()
        .map(|(id, d, p)| (id, d.as_millis(), p.as_millis()))
        .collect();
    t.sort_unstable();
    assert_eq!(
        t,
        [
            ("brake.current.100", 1_600, 260),
            ("brake.target.50", 1_000, 260),
            ("corner.1", 800, 90)
        ]
    );
}

#[test]
fn faster_speech_is_shorter() {
    let mut l = lib();
    let p = ids(&["corner.1", "brake.target.50"]);
    let normal = l.plan(Some(&p), "", 100, 80).duration();
    let fast = l.plan(Some(&p), "", 150, 80).duration();
    let too_fast = l.plan(Some(&p), "", 400, 80).duration();
    assert!(fast < normal);
    assert_eq!(fast, too_fast, "limitado a 1,5×");
    let Speech::Recorded { speed, volume, .. } = l.plan(Some(&p), "", 10, 250) else {
        panic!();
    };
    assert_eq!((speed, volume), (MIN_SPEED, 1.0));
}

#[test]
fn a_missing_piece_makes_the_whole_phrase_generated() {
    let mut l = lib();
    let p = ids(&["corner.1", "brake.current.150", "brake.target.50"]);
    let s = l.plan(
        Some(&p),
        "Curva 1: estás a travar na placa dos 150. Trava nos 50.",
        100,
        80,
    );
    assert!(
        matches!(&s, Speech::Generated { text, .. } if text.contains("150")),
        "nunca meia frase gravada: {s:?}"
    );
    assert_eq!(l.missing().collect::<Vec<_>>(), ["brake.current.150"]);
    // Sem pedaços (frase desconhecida): voz gerada, nada registado.
    assert!(matches!(
        l.plan(None, "Olá.", 100, 80),
        Speech::Generated { .. }
    ));
    assert!(matches!(
        l.plan(Some(&[]), "Olá.", 100, 80),
        Speech::Generated { .. }
    ));
    assert_eq!(l.missing().count(), 1);
}

#[test]
fn rejects_files_that_are_not_the_id_and_bad_json() {
    for (id, file) in [
        ("a", "../../segredo.ogg"),
        ("a", "sub/x.ogg"),
        ("a", "C:x.ogg"),
        ("a", ".."),
        ("a", ""),
        ("corner.1", "corner.2.ogg"),
        ("CON", "CON.ogg"),
        ("con", "con"),
        ("..", "...ogg"),
        ("a b", "a b.ogg"),
    ] {
        let json = format!(
            r#"{{"lingua":"pt-PT","frases":{{"{id}":{{"texto":"a","ficheiro":"{file}","duracao_s":1}}}}}}"#
        );
        assert!(
            matches!(
                Library::from_json(Path::new("/v"), &json),
                Err(LoadError::BadPath(_))
            ),
            "{id} → {file}"
        );
    }
    assert!(matches!(
        Library::from_json(Path::new("/v"), "{"),
        Err(LoadError::Json(_))
    ));
    // Durações absurdas ficam limitadas.
    let json =
        r#"{"lingua":"x","frases":{"a":{"texto":"a.","ficheiro":"a.ogg","duracao_s":1e30}}}"#;
    let l = Library::from_json(Path::new("/v"), json).unwrap();
    assert_eq!(l.get("a").unwrap().duration, Duration::from_secs(30));
}

#[test]
fn pieces_without_a_file_on_disk_do_not_count() {
    let dir = std::env::temp_dir().join(format!("drivingai-voz-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), MANIFEST).unwrap();
    std::fs::write(dir.join("corner.1.ogg"), b"x").unwrap();
    std::fs::write(dir.join("brake.target.50.ogg"), b"x").unwrap();
    let mut l = Library::load(&dir).unwrap();
    assert_eq!(l.len(), 2);
    assert_eq!(l.missing_files(), ["brake.current.100"]);
    let p = ids(&["corner.1", "brake.current.100", "brake.target.50"]);
    assert!(matches!(
        l.plan(Some(&p), "x", 100, 80),
        Speech::Generated { .. }
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duration_never_panics() {
    for speed in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let s = Speech::Generated {
            text: "olá".into(),
            speed,
            volume: 1.0,
            conversation: false,
        };
        let _ = s.duration();
    }
}

#[test]
fn loads_the_real_manifest_if_present() {
    // A biblioteca PT-PT está no branch das vozes; quando estiver no repositório, este
    // teste confirma que o manifesto verdadeiro é lido.
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../voice/pt-PT");
    if !dir.join("manifest.json").exists() {
        return;
    }
    let l = Library::load(&dir).expect("manifesto PT-PT");
    assert_eq!(l.language(), "pt-PT");
    assert!(!l.is_empty());
}

#[test]
fn only_portuguese_voices_read_the_engineer_text() {
    use crate::reads_portuguese_text as pt;
    assert!(pt("pt-PT") && pt("pt-BR") && pt("PT-pt") && pt("pt"));
    assert!(!pt("es-ES") && !pt("en-GB") && !pt("") && !pt("ptx"));
}
