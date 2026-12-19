use super::*;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "drivingai-diag-{name}-{}-{}",
        std::process::id(),
        now_ms()
    ));
    let _ = fs::remove_dir_all(&d);
    d
}

#[test]
fn keeps_only_the_last_ten_minutes() {
    let log = Log::new();
    let t0 = 1_000_000_000;
    log.push_at(t0, Level::Info, "app", "arranque".into());
    log.push_at(t0 + 60_000, Level::Info, "telemetria", "jogo ligado".into());
    log.push_at(
        t0 + 12 * 60_000,
        Level::Warn,
        "voz",
        "pedaço em falta".into(),
    );
    let e = log.snapshot();
    assert_eq!(e.len(), 1, "{e:?}");
    assert_eq!(e[0].text, "pedaço em falta");
}

#[test]
fn never_grows_beyond_the_limit() {
    let log = Log::new();
    let t = 2_000_000_000;
    for i in 0..10_000u64 {
        log.push_at(t + i, Level::Info, "app", "x".repeat(300));
    }
    assert!(log.bytes() <= MAX_BYTES, "{}", log.bytes());
    let e = log.snapshot();
    assert!(e.len() > 100);
    assert_eq!(
        e.last().unwrap().at_ms,
        t + 9_999,
        "guarda os mais recentes"
    );
    // Linhas enormes são cortadas (com acentos, sem partir carácter).
    log.push_at(t + 20_000, Level::Info, "app", "ç".repeat(5_000));
    assert!(log.snapshot().last().unwrap().text.len() <= MAX_LINE + 4);
}

#[test]
fn diagnostic_detail_only_when_turned_on_and_off_after_the_session() {
    let log = Log::new();
    log.debug("telemetria", "detalhe");
    assert!(log.snapshot().is_empty());
    log.set_diagnostic(true);
    log.debug("telemetria", "detalhe");
    assert_eq!(log.snapshot().len(), 1);
    log.session_ended();
    assert!(!log.diagnostic());
    log.debug("telemetria", "detalhe");
    assert_eq!(log.snapshot().len(), 2, "só o 'fim da sessão' a mais");
}

#[test]
fn removes_personal_data() {
    assert_eq!(
        redact(r"não abri C:\Users\Diogo Silva\AppData\x.ogg"),
        r"não abri C:\Users\…\AppData\x.ogg"
    );
    assert_eq!(
        redact(r"C:\Users\diogo\AppData\x.ogg"),
        r"C:\Users\…\AppData\x.ogg"
    );
    assert_eq!(redact("/home/diogo/voz/a.ogg"), "/home/…/voz/a.ogg");
    assert_eq!(redact("/Users/ana/Library/x"), "/Users/…/Library/x");
    assert_eq!(
        redact("contacto: ana.silva@exemplo.pt, ok"),
        "contacto: <e-mail> ok"
    );
    assert_eq!(redact("volta 3 @ 120 km/h"), "volta 3 @ 120 km/h");
    let log = Log::new();
    log.error("voz", r"falta C:\Users\diogo\voz\a.ogg de diogo@hn.pt");
    let t = &log.snapshot()[0].text;
    assert!(!t.contains("diogo"), "{t}");
}

#[test]
fn writes_to_disk_only_when_asked_and_rotates() {
    let dir = tmp("rodar");
    let log = Log::new();
    for i in 0..400u64 {
        log.push_at(3_000_000_000 + i, Level::Error, "app", "y".repeat(400));
    }
    for _ in 0..25 {
        log.flush_to_disk(&dir).unwrap();
    }
    let mut files: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(files, ["registo.1.txt", "registo.2.txt", "registo.txt"]);
    for f in &files {
        assert!(fs::metadata(dir.join(f)).unwrap().len() <= MAX_FILE_BYTES);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn report_has_no_personal_data_and_a_stable_anonymous_id() {
    let dir = tmp("relatorio");
    let id = pc_id(&dir).unwrap();
    assert_eq!(id.len(), 32);
    assert_eq!(pc_id(&dir).unwrap(), id, "o mesmo PC, o mesmo id");
    let log = Log::new();
    log.info("telemetria", "jogo ligado (F1 25, formato 2026)");
    log.error("voz", r"não abri C:\Users\diogo\voz\a.ogg");
    let r = Report::new(&id, "erro", "voz", "falhou ao tocar", &log)
        .with_description("não ouço nada, escrevam para diogo@hn.pt");
    let json = r.to_json();
    assert!(json.contains(&id) && json.contains("jogo ligado"));
    assert!(!json.contains("diogo"), "{json}");
    let p = r.save_pending(&dir.join("relatorios")).unwrap();
    assert!(fs::read_to_string(p).unwrap().starts_with('{'));
    let _ = fs::remove_dir_all(&dir);
}
