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
fn rejects_paths_outside_the_language_folder_and_bad_json() {
    for bad in ["../../segredo.ogg", "sub/x.ogg", "C:x.ogg", "..", ""] {
        let json = format!(
            r#"{{"lingua":"pt-PT","frases":{{"a":{{"texto":"a","ficheiro":"{bad}","duracao_s":1}}}}}}"#
        );
        assert!(
            matches!(
                Library::from_json(Path::new("/v"), &json),
                Err(LoadError::BadPath(_))
            ),
            "{bad}"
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
