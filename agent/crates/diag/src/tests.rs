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
fn never_uses_more_memory_than_the_limit() {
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
    // Linhas enormes: cortadas e a memória reservada é a do texto cortado.
    for i in 0..400u64 {
        log.push_at(t + 20_000 + i, Level::Info, "app", "ç".repeat(50_000));
    }
    let real: usize = log
        .snapshot()
        .iter()
        .map(|e| e.text.capacity() + std::mem::size_of::<Entry>())
        .sum();
    assert!(real <= MAX_BYTES, "memória real {real}");
    assert!(log.snapshot().last().unwrap().text.len() <= MAX_LINE + 4);
}

#[test]
fn diagnostic_detail_only_when_turned_on_and_off_after_the_session() {
    let log = Log::new();
    let mut built = 0;
    log.debug_with("telemetria", || {
        built += 1;
        "detalhe".into()
    });
    assert_eq!(built, 0, "o texto nem é criado");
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
    let cases = [
        (
            r"não abri C:\Users\Diogo Silva\AppData\x.ogg",
            r"não abri C:\Users\…\AppData\x.ogg",
        ),
        (r"C:\Users\diogo\AppData\x.ogg", r"C:\Users\…\AppData\x.ogg"),
        (r"C:\USERS\DIOGO\voz\a.ogg", r"C:\USERS\…\voz\a.ogg"),
        ("c:/users/diogo/voz/a.ogg", "c:/users/…/voz/a.ogg"),
        (
            r#""C:\\Users\\diogo\\voz\\a.ogg""#,
            r#""C:\\Users\\…\\voz\\a.ogg""#,
        ),
        (r#""C:\\Users\\Zé\\voz""#, r#""C:\\Users\\…\\voz""#),
        (
            r"C:\documents and settings\diogo\x",
            r"C:\documents and settings\…\x",
        ),
        (r"D:\Users\joão", r"D:\Users\…"),
        (r"\\?\C:\Users\ana\x", r"\\?\C:\Users\…\x"),
        (r"\\DIOGO-PC\Users\diogo\voz", r"\\…\Users\…\voz"),
        ("/home/diogo/voz/a.ogg", "/home/…/voz/a.ogg"),
        ("/Users/ana/Library/x", "/Users/…/Library/x"),
        (
            r"perfil em C:\Users\Diogo e voz em D:\voz\a.ogg",
            r"perfil em C:\Users\… e voz em D:\voz\a.ogg",
        ),
        // Com um separador mais à frente apaga-se até ele: antes texto a menos do que um nome.
        ("abri /home/diogo e depois x/y", "abri /home/…/y"),
        (
            "https://drivingai.app/home/painel ok",
            "https://drivingai.app/home/painel ok",
        ),
        (
            "contacto: ana.silva@exemplo.pt, ok",
            "contacto: <e-mail>, ok",
        ),
        ("(diogo@hn.pt)", "(<e-mail>)"),
        ("volta 3 @ 120 km/h", "volta 3 @ 120 km/h"),
        ("pneus@95.2 ok", "pneus@95.2 ok"),
        ("OneDrive - Empresa Lda", "OneDrive - Empresa Lda"),
        (r"\\?\UNC\SERVIDOR\share\x", r"\\?\UNC\…\share\x"),
        (r"path=\\SERVIDOR\share", r"path=\\…\share"),
        (r"C:\Users\Diogo Silva\AppData\x", r"C:\Users\…\AppData\x"),
        (
            r"C:\Users\Ana Maria Sousa Lima\AppData\x",
            r"C:\Users\…\AppData\x",
        ),
        ("/mnt/c/users/diogo/x", "/mnt/c/users/…/x"),
        ("ligado a 85.240.1.2:20777", "ligado a <ip>:20777"),
        ("ouvir 192.168.1.20:20777", "ouvir 192.168.1.20:20777"),
        ("ligado a 85.240.1.2.", "ligado a <ip>."),
        ("ouvir 127.0.0.1 e 10.0.0.5", "ouvir 127.0.0.1 e 10.0.0.5"),
        ("Windows 10.0.26100.1", "Windows 10.0.26100.1"),
        ("versão 1.2.3.4-beta", "versão <ip>-beta"),
        ("v6 2001:db8:85a3::8a2e:370:7334 fim", "v6 <ip> fim"),
        ("local fe80::1 fim", "local fe80::1 fim"),
        ("de ::ffff:85.240.1.2:20777", "de <ip>:20777"),
        ("de ::ffff:192.168.1.5", "de ::ffff:192.168.1.5"),
        ("volta 1:23.456 às 12:30:45", "volta 1:23.456 às 12:30:45"),
        ("std::io::Error deadbeef", "std::io::Error deadbeef"),
        ("", ""),
    ];
    for (input, want) in cases {
        assert_eq!(redact(input), want, "{input}");
    }
    // Nunca rebenta, com acentos e separadores em qualquer sítio.
    for s in [
        r"\\",
        r"\\\\",
        r"\Users\",
        r"\Users\\\",
        "/home/",
        "/home//é",
        r"C:\\Users\\\\Zé",
        "ç\\\\Users\\\\ç\\",
        "@",
        "a@",
        "@b.pt",
    ] {
        let _ = redact(s);
    }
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
    fs::write(dir.join("pc-id"), "estragado").unwrap();
    let new = pc_id(&dir).unwrap();
    assert_ne!(new, id);
    assert_eq!(pc_id(&dir).unwrap(), new);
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

#[test]
fn pending_reports_are_capped_and_never_overwrite_each_other() {
    let dir = tmp("tecto");
    let log = Log::new();
    let r = Report::new("x", "erro", "app", "falhou", &log);
    let mut saved = Vec::new();
    for _ in 0..30 {
        saved.push(r.save_pending(&dir).unwrap());
    }
    let left: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(left.len(), MAX_PENDING_REPORTS);
    // Ficam os mais recentes, todos com nomes diferentes.
    for p in &saved[saved.len() - MAX_PENDING_REPORTS..] {
        assert!(left.contains(p), "{p:?}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_poisoned_lock_does_not_turn_the_log_off() {
    let log = std::sync::Arc::new(Log::new());
    let l2 = log.clone();
    let _ = std::thread::spawn(move || {
        let _g = l2.ring.lock().unwrap();
        panic!("rebenta com o bloqueio na mão");
    })
    .join();
    assert!(log.ring.is_poisoned());
    log.info("app", "continua");
    assert_eq!(log.snapshot().len(), 1);
}

#[test]
fn the_crash_log_never_waits_for_the_lock() {
    let log = Log::new();
    let g = log.ring.lock().unwrap();
    let e = make_entry(1, 1, Level::Error, "app", "encravou".into());
    assert!(!log.insert(e, true), "desiste em vez de esperar");
    assert!(log.try_snapshot().is_empty());
    drop(g);
}

#[test]
fn reports_say_the_app_version() {
    set_app_version("9.8.7");
    set_app_version("1.1.1");
    let r = Report::new("pc", "erro", "app", "x", &Log::new());
    assert_eq!(r.app_version, "9.8.7");
}
