//! O registo de um encravamento (panic), num processo à parte (o hook é global).

use std::sync::Arc;

use drivingai_diag::{Log, MAX_PANIC_REPORTS, install_panic_hook};

#[test]
fn a_crash_is_recorded_without_personal_data_and_without_flooding_the_disk() {
    let dir = std::env::temp_dir().join(format!("drivingai-panico-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let log = Arc::new(Log::new());
    log.info("app", "arranque");
    install_panic_hook(log.clone(), dir.clone(), "abc".into());
    // Muitos encravamentos seguidos (ex.: uma thread por ligação), com um caminho em
    // formato de depuração e um nome acentuado na mensagem.
    for _ in 0..20 {
        let _ = std::thread::spawn(|| {
            panic!("não abri {:?}", r"C:\Users\Zé\voz\a.ogg");
        })
        .join();
    }
    let reports: Vec<_> = std::fs::read_dir(dir.join("relatorios"))
        .expect("relatórios guardados")
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(reports.len() as u32, MAX_PANIC_REPORTS);
    for r in &reports {
        let json = std::fs::read_to_string(r).unwrap();
        assert!(
            json.contains("encravou") && json.contains("arranque"),
            "{json}"
        );
        assert!(!json.contains("Zé"), "{json}");
    }
    let registo = std::fs::read_to_string(dir.join("registo.txt")).unwrap();
    assert!(registo.contains("encravou") && !registo.contains("Zé"));
    // O registo continua a funcionar depois.
    log.info("app", "continua");
    assert!(log.snapshot().iter().any(|e| e.text == "continua"));
    let _ = std::fs::remove_dir_all(&dir);
}
