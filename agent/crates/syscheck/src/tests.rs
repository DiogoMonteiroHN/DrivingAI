use super::*;

fn s(v: &str) -> Option<String> {
    Some(v.to_string())
}

#[test]
fn windows_11_is_green_and_10_is_red() {
    assert_eq!(
        os_check(s("Windows"), s("11 (26100)"), s("26100")).status,
        Status::Ok
    );
    assert_eq!(
        os_check(s("Windows"), s("11"), s("10.0.22631")).status,
        Status::Ok
    );
    let w10 = os_check(s("Windows"), s("10 (19045)"), s("19045"));
    assert_eq!(w10.status, Status::Fail);
    assert!(w10.fix.contains("Windows 11") && w10.disables == Some("app"));
    assert_eq!(os_check(s("Windows"), None, None).status, Status::Warn);
    assert_eq!(
        os_check(s("Ubuntu"), s("24.04"), s("6.8.0")).status,
        Status::Warn
    );
    assert_eq!(os_check(None, None, None).status, Status::Warn);
}

#[test]
fn disk_cpu_and_memory_thresholds() {
    assert_eq!(disk_status(50_000_000_000).status, Status::Ok);
    let low = disk_status(2_000_000_000);
    assert_eq!((low.status, low.disables), (Status::Warn, Some("clips")));
    assert_eq!(disk_status(100_000_000).status, Status::Fail);
    assert_eq!(cpu_check(8, s("CPU")).status, Status::Ok);
    assert_eq!(cpu_check(2, None).status, Status::Warn);
    let gb = 1024 * 1024 * 1024u64;
    assert_eq!(ram_check(16 * gb, 8 * gb).status, Status::Ok);
    assert_eq!(ram_check(4 * gb, gb).status, Status::Warn);
}

#[test]
fn a_busy_telemetry_port_is_red_and_says_what_to_do() {
    let busy = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = busy.local_addr().unwrap().port();
    let c = udp_port_check(port);
    assert_eq!(c.status, Status::Fail);
    assert!(c.fix.contains("SimHub") && c.disables == Some("engenheiro ao vivo"));
    drop(busy);
    assert_eq!(udp_port_check(port).status, Status::Ok);
}

#[test]
fn hears_the_game_and_spots_the_wrong_format() {
    fn header(format: u16) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(format.to_le_bytes());
        b.extend([25, 1, 20, 1, 2]);
        b.extend(42u64.to_le_bytes());
        b.extend(0f32.to_le_bytes());
        b.extend(0u32.to_le_bytes());
        b.extend(0u32.to_le_bytes());
        b.extend([0u8, 255]);
        b.resize(100, 0);
        b
    }
    for (format, want) in [(2026u16, Status::Ok), (2025, Status::Fail)] {
        let port = UdpSocket::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let sender = std::thread::spawn(move || {
            let s = UdpSocket::bind("127.0.0.1:0").unwrap();
            for _ in 0..30 {
                let _ = s.send_to(&header(format), ("127.0.0.1", port));
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        let heard = listen_for_game(port, Duration::from_secs(2));
        sender.join().unwrap();
        let c = game_check(heard);
        assert_eq!(c.status, want, "{format}: {heard:?} {c:?}");
        if want == Status::Fail {
            assert!(c.fix.contains("2026"));
        }
    }
    let silent = game_check(Heard::default());
    assert_eq!(silent.status, Status::Warn);
    assert!(silent.fix.contains("127.0.0.1") && silent.fix.contains("20777"));
    let noise = game_check(Heard {
        datagrams: 5,
        ..Default::default()
    });
    assert_eq!(noise.status, Status::Warn);
}

#[test]
fn voice_cloud_and_overall() {
    assert_eq!(voice_check(None).status, Status::Warn);
    assert_eq!(
        voice_check(Some(Path::new("/nao/existe"))).status,
        Status::Warn
    );
    assert_eq!(cloud_check(None).status, Status::Ok);
    let checks = vec![
        Check::new("a", "a", Status::Ok, ""),
        Check::new("b", "b", Status::Unknown, ""),
    ];
    assert_eq!(
        overall(&checks),
        Status::Ok,
        "por verificar não pinta de amarelo"
    );
    let mut worse = checks.clone();
    worse.push(Check::new("c", "c", Status::Fail, ""));
    assert_eq!(overall(&worse), Status::Fail);
}

#[test]
fn full_run_is_quick_and_has_every_point() {
    let dir = std::env::temp_dir();
    let start = Instant::now();
    let checks = run(&Options {
        telemetry_port: 0,
        wait_for_game: Duration::ZERO,
        live_port: 0,
        voice_dir: None,
        data_dir: &dir,
        cloud: None,
    });
    assert!(start.elapsed() < Duration::from_secs(5));
    let ids: Vec<&str> = checks.iter().map(|c| c.id).collect();
    for id in [
        "os", "cpu", "ram", "disk", "udp", "live", "voice", "cloud", "gpu", "audio", "webview2",
        "wheel",
    ] {
        assert!(ids.contains(&id), "{id}: {ids:?}");
    }
    // Cada ponto que não está verde diz o que fazer.
    for c in &checks {
        if !matches!(c.status, Status::Ok) {
            assert!(!c.fix.is_empty(), "{c:?}");
        }
    }
}
