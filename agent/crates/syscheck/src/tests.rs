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
    // Windows 7 / 8.1 também são vermelhos.
    assert_eq!(
        os_check(s("Windows"), s("7"), s("7601")).status,
        Status::Fail
    );
    assert_eq!(
        os_check(s("Windows"), s("8.1"), s("9600")).status,
        Status::Fail
    );
}

#[test]
fn disk_cpu_and_memory_thresholds() {
    assert_eq!(disk_status(50_000_000_000).status, Status::Ok);
    let low = disk_status(2_000_000_000);
    assert_eq!((low.status, low.disables), (Status::Warn, Some("clips")));
    assert_eq!(disk_status(100_000_000).status, Status::Fail);
    assert_eq!(cpu_check(Some(8), 16, s("CPU")).status, Status::Ok);
    // 2 núcleos com 4 threads (ex.: i3) não passa por 4 núcleos.
    assert_eq!(cpu_check(Some(2), 4, s("i3")).status, Status::Warn);
    assert_eq!(cpu_check(None, 2, None).status, Status::Warn);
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
    // Outra app em todas as interfaces também conta como ocupada.
    let all = UdpSocket::bind("0.0.0.0:0").unwrap();
    let port = all.local_addr().unwrap().port();
    assert_eq!(udp_port_check(port).status, Status::Fail);
}

/// Um datagrama com o cabeçalho do F1 25, neste formato.
fn header(format: u16) -> Vec<u8> {
    header_of(format, 25)
}

/// O mesmo, do jogo deste ano (os dois últimos algarismos).
fn header_of(format: u16, year: u8) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(format.to_le_bytes());
    b.extend([year, 1, 20, 1, 2]);
    b.extend(42u64.to_le_bytes());
    b.extend(0f32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend([0u8, 255]);
    b.resize(100, 0);
    b
}

/// Conta a maioria: nem um pacote de outro formato no meio dos bons, nem um bom no meio dos outros, muda o que
/// se diz. O formato dito é o que chega, e não o do último pacote.
#[test]
fn the_wrong_format_is_what_almost_everything_says() {
    let heard = |parts: &[(u16, u32)]| {
        let mut h = Heard::default();
        for &(format, n) in parts {
            (0..n).for_each(|_| h.count(&header(format)));
        }
        h
    };
    let f1_25 = |format| {
        Some(WrongFormat {
            format,
            old_game: None,
        })
    };
    assert_eq!(heard(&[]).wrong_format(), None);
    assert_eq!(heard(&[(2026, 30)]).wrong_format(), None);
    assert_eq!(heard(&[(2026, 30), (2025, 1)]).wrong_format(), None);
    assert_eq!(heard(&[(2025, 30)]).wrong_format(), f1_25(2025));
    assert_eq!(heard(&[(2024, 30)]).wrong_format(), f1_25(2024));
    assert_eq!(heard(&[(2025, 30), (2026, 1)]).wrong_format(), f1_25(2025));
    assert_eq!(heard(&[(2025, 30), (2024, 1)]).wrong_format(), f1_25(2025));
    assert_eq!(heard(&[(2024, 1), (2025, 30)]).wrong_format(), f1_25(2025));
    // Metade serve: o engenheiro trabalha com ela.
    assert_eq!(heard(&[(2025, 20), (2026, 20)]).wrong_format(), None);
    // Outra app, com pacotes que não são de F1.
    let mut noise = heard(&[(2025, 2)]);
    (0..30).for_each(|_| noise.count(b"outra coisa qualquer, com mais de vinte e nove bytes"));
    assert_eq!((noise.datagrams, noise.wrong_format()), (32, None));
    // A verificação do PC diz o mesmo.
    let c = game_check(heard(&[(2025, 30), (2026, 1)]), 20777);
    assert_eq!(c.status, Status::Fail);
    assert!(
        c.fix.starts_with("O F1 25 está a enviar no formato 2025."),
        "{c:?}"
    );
    assert_eq!(
        game_check(heard(&[(2026, 30), (2025, 1)]), 20777).status,
        Status::Ok
    );
}

/// O F1 24 e o F1 23 não têm o formato 2026: não se diz que são o F1 25, nem se manda mudar o que lá não está.
/// O ano vem no cabeçalho, e também conta a maioria.
#[test]
fn an_older_f1_game_is_not_told_to_change_the_format() {
    let heard = |parts: &[(u16, u8, u32)]| {
        let mut h = Heard::default();
        for &(format, year, n) in parts {
            (0..n).for_each(|_| h.count(&header_of(format, year)));
        }
        h
    };
    for (format, year) in [(2024, 24), (2023, 24), (2023, 23)] {
        let h = heard(&[(format, year, 30), (2025, 25, 1)]);
        let w = h.wrong_format().unwrap();
        assert_eq!((w.format, w.old_game), (format, Some(year)));
        let c = game_check(h, 20777);
        assert_eq!(c.status, Status::Fail);
        assert!(
            c.fix
                .starts_with(&format!("O LapsMate não lê o F1 {year}.")),
            "{c:?}"
        );
        assert!(!c.fix.contains("Muda para 2026"), "{c:?}");
    }
    // O F1 25 no formato de outro ano é o F1 25. Os eventos de botão com o ano a 0 (bug do jogo) também não
    // fazem dele outro jogo.
    for parts in [
        &[(2024, 25, 30)][..],
        &[(2024, 25, 30), (2024, 24, 1), (2024, 0, 9)],
        &[(2024, 0, 30)],
    ] {
        let w = heard(parts).wrong_format().unwrap();
        assert_eq!((w.format, w.old_game), (2024, None), "{parts:?}");
        assert!(w.text().contains("Muda para 2026"));
    }
}

#[test]
fn hears_the_game_and_spots_the_wrong_format() {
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
        let c = game_check(heard, port);
        assert_eq!(c.status, want, "{format}: {heard:?} {c:?}");
        if want == Status::Fail {
            assert!(c.fix.contains("2026"));
        }
    }
    let silent = game_check(Heard::default(), 20777);
    assert_eq!(silent.status, Status::Warn);
    assert!(silent.fix.contains("127.0.0.1") && silent.fix.contains("20777"));
    assert!(game_check(Heard::default(), 20778).fix.contains("20778"));
    // Lixo de outro jogo/app (formato implausível): amarelo, não "formato errado".
    let noise = game_check(
        Heard {
            datagrams: 10,
            ..Default::default()
        },
        20777,
    );
    assert_eq!(noise.status, Status::Warn);
    let busy = game_check(
        Heard {
            bind_failed: true,
            ..Default::default()
        },
        20777,
    );
    assert_eq!(busy.status, Status::Fail);
    assert!(busy.detail.contains("ocupada"));
}

#[test]
fn voice_cloud_and_overall() {
    assert_eq!(voice_check(None).status, Status::Warn);
    assert_eq!(
        voice_check(Some(Path::new("/nao/existe"))).status,
        Status::Warn
    );
    assert_eq!(cloud_check(None).status, Status::Ok);
    for bad in ["localhost:443", "https://x.pt", "", "-a.pt", "a b"] {
        let c = cloud_check(Some(bad));
        assert_eq!(c.detail, "endereço da cloud inválido", "{bad}");
    }
    // Nome que não existe: amarelo, e dentro do prazo.
    let t = Instant::now();
    assert_eq!(cloud_check(Some("nao-existe.invalid")).status, Status::Warn);
    assert!(t.elapsed() < Duration::from_secs(4));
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
    let opts = Options {
        telemetry_port: 0,
        wait_for_game: Duration::ZERO,
        live_port: 0,
        voice_dir: None,
        data_dir: &dir,
        cloud: None,
        game_heard: None,
    };
    // A primeira vez lê a placa gráfica (PowerShell no Windows, com limite de 15 s; num PC
    // ou runner a frio pode passar dos 5 s): acaba sempre dentro dos limites.
    let start = Instant::now();
    run(&opts);
    assert!(
        start.elapsed() < Duration::from_secs(20),
        "{:?}",
        start.elapsed()
    );
    // Depois a placa fica guardada (a app lê-a uma vez): a verificação é rápida.
    let start = Instant::now();
    let checks = run(&opts);
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
    let ids: Vec<&str> = checks.iter().map(|c| c.id).collect();
    for id in [
        "os", "cpu", "ram", "disk", "udp", "live", "voice", "cloud", "gpu", "audio", "mic",
        "webview2", "wheel", "firewall",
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

#[test]
fn disk_is_found_for_the_temp_folder() {
    // No Windows o canonicalize dá `\\?\C:\…`: tem de encontrar o disco na mesma.
    let c = disk_check(&std::env::temp_dir());
    assert!(c.detail.contains("GB livres"), "{c:?}");
    let plain = absolute_plain(&std::env::temp_dir());
    assert!(!plain.to_string_lossy().starts_with(r"\\?\"), "{plain:?}");
}

mod perf_tests {
    use crate::perf::{BUDGET_RAM_MB, SelfMonitor, summarize};

    #[test]
    fn summary_ignores_bad_samples_and_checks_the_budget() {
        let s = summarize(&[0.2, 0.4, f32::NAN, -1.0, 0.6], 48.0);
        assert_eq!(s.samples, 3);
        assert!((s.cpu_avg_pct - 0.4).abs() < 1e-6);
        assert!((s.cpu_peak_pct - 0.6).abs() < 1e-6);
        assert!(s.within_budget());
        assert_eq!(s.label(), "CPU 0,4 % · 48 MB");
        assert!(!summarize(&[3.0], 10.0).within_budget(), "CPU acima");
        assert!(
            !summarize(&[0.1], BUDGET_RAM_MB + 1.0).within_budget(),
            "RAM acima"
        );
        assert_eq!(summarize(&[], f32::INFINITY).ram_mb, 0.0);
    }

    #[test]
    fn reads_its_own_process() {
        let Some(mut m) = SelfMonitor::new() else {
            return; // sistema sem acesso aos processos: nada a medir
        };
        std::thread::sleep(std::time::Duration::from_millis(250));
        let s = m.sample(None);
        assert_eq!(s.samples, 1);
        assert!(s.ram_mb > 1.0, "{s:?}");
        assert!(s.cpu_avg_pct >= 0.0);
        assert_eq!(s.voice_mb, None);
    }

    /// O processo que reconhece a voz mede-se à parte e não entra no orçamento.
    #[test]
    fn the_voice_process_is_measured_on_its_own() {
        let Some(mut m) = SelfMonitor::new() else {
            return;
        };
        let espera = if cfg!(windows) { "pause" } else { "read x" };
        let shell = if cfg!(windows) { "cmd" } else { "sh" };
        let mut filho = std::process::Command::new(shell)
            .args([if cfg!(windows) { "/C" } else { "-c" }, espera])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let s = m.sample(Some(filho.id()));
        assert!(s.voice_mb.is_some_and(|mb| mb > 0.0), "{s:?}");
        let so = m.sample(None);
        assert_eq!((so.voice_mb, s.within_budget()), (None, so.within_budget()));
        filho.kill().unwrap();
        filho.wait().unwrap();
        // Já acabou, ou o número é de um programa que não é desta app.
        assert_eq!(m.sample(Some(filho.id())).voice_mb, None);
        if cfg!(target_os = "linux") {
            assert_eq!(m.sample(Some(1)).voice_mb, None);
        }
    }
}

mod gpu_tests {
    use crate::Status;
    use crate::gpu::{Encoder, Gpu, gpu_check, parse_gpus};

    #[test]
    fn parses_the_script_output_defensively() {
        let g = parse_gpus(
            "NVIDIA GeForce RTX 3060|12884901888\r\nMicrosoft Basic Display Adapter|\n\n|5\nIntel(R) UHD Graphics 630|lixo\n",
        );
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].vram_bytes, Some(12_884_901_888));
        assert_eq!(g[1].vram_bytes, None);
        assert_eq!(g[2].encoder(), Encoder::QuickSync);
        let huge = format!("{}|1\n", "x".repeat(10_000)).repeat(100);
        let g = parse_gpus(&huge);
        assert!(g.len() <= 8 && g[0].name.len() <= 100);
    }

    fn gpu(name: &str, gb: u64) -> Gpu {
        Gpu {
            name: name.into(),
            vram_bytes: Some(gb << 30),
        }
    }

    #[test]
    fn decides_like_the_plan_for_weak_pcs() {
        let ok = gpu_check(Some(&[gpu("NVIDIA GeForce RTX 3060", 12)]));
        assert_eq!(ok.status, Status::Ok);
        assert!(ok.detail.contains("NVENC") && ok.detail.contains("12 GB"));
        // Menos de 4 GB: amarelo (clips desligados por defeito).
        let weak = gpu_check(Some(&[gpu("AMD Radeon RX 550", 2)]));
        assert_eq!(weak.status, Status::Warn);
        // Só o ecrã básico: amarelo, só os clips ficam desligados.
        let basic = gpu_check(Some(&[gpu("Microsoft Basic Display Adapter", 0)]));
        assert_eq!(basic.status, Status::Warn);
        assert_eq!(basic.disables, Some("clips"));
        // Portátil com Intel + NVIDIA: decide a NVIDIA.
        let laptop = gpu_check(Some(&[
            gpu("Intel(R) Iris(R) Xe Graphics", 1),
            gpu("NVIDIA GeForce RTX 4060 Laptop GPU", 8),
        ]));
        assert_eq!(laptop.status, Status::Ok);
        assert!(laptop.detail.starts_with("NVIDIA"));
        // Fabricante desconhecido: sem codificador conhecido.
        let m = gpu_check(Some(&[gpu("Matrox G200", 1)]));
        assert_eq!((m.status, m.disables), (Status::Warn, Some("clips")));
        // Não consegui ler (fora do Windows): por verificar.
        assert_eq!(gpu_check(None).status, Status::Unknown);
    }
}

/// No Windows (CI): o script lê o registo sem encravar e devolve uma lista.
#[cfg(windows)]
#[test]
fn windows_reads_the_video_adapters() {
    let t = std::time::Instant::now();
    let g = crate::gpu::read_gpus();
    eprintln!("placas: {g:?} em {:?}", t.elapsed());
    assert!(t.elapsed() < std::time::Duration::from_secs(17));
    // O runner tem pelo menos o adaptador de vídeo da máquina virtual.
    assert!(g.as_ref().is_some_and(|v| !v.is_empty()), "{g:?}");
    println!("{:?}", crate::gpu::gpu_check(g.as_deref()));
}

/// Testes da revisão (bugs confirmados na decisão; falham hoje).
mod gpu_review_tests {
    use crate::Status;
    use crate::gpu::{Encoder, Gpu, gpu_check, parse_gpus};

    /// PowerShell bloqueado (antivírus, ASR, modo de linguagem restrito) ou saída
    /// inválida: o script não escreve nada. Não é "sem placa": é "por verificar".
    #[test]
    fn empty_script_output_is_unknown_not_fail() {
        let g = parse_gpus("");
        assert_eq!(gpu_check(Some(&g)).status, Status::Unknown);
    }

    /// Memória de vídeo desconhecida (controlador antigo só com `MemorySize`, ou sem
    /// nenhum valor) não pode dar verde: a regra do PC fraco não foi verificada.
    #[test]
    fn unknown_vram_is_not_green() {
        let g = [Gpu {
            name: "NVIDIA GeForce GTX 1050".into(),
            vram_bytes: None,
        }];
        assert_ne!(gpu_check(Some(&g)).status, Status::Ok);
    }

    /// Portátil híbrido: a NVIDIA sem `qwMemorySize` perde para a Intel integrada
    /// (128 MB) e o PC aparece como fraco por causa da placa errada.
    #[test]
    fn hybrid_laptop_prefers_discrete_even_without_vram() {
        let g = [
            Gpu {
                name: "Intel(R) UHD Graphics 620".into(),
                vram_bytes: Some(128 << 20),
            },
            Gpu {
                name: "NVIDIA GeForce GTX 1650".into(),
                vram_bytes: None,
            },
        ];
        assert!(gpu_check(Some(&g)).detail.starts_with("NVIDIA"));
    }

    /// Placas sem codificador vendidas com o nome do fabricante (GT 1030 / MX150 = GP108
    /// sem NVENC; Radeon HD 5000/6000 sem VCE; Intel G41/GMA sem Quick Sync).
    #[test]
    fn encoderless_gpus_are_not_classified_by_brand() {
        for name in [
            "NVIDIA GeForce GT 1030",
            "NVIDIA GeForce MX150",
            "AMD Radeon HD 6450",
            "Intel(R) G41 Express Chipset",
        ] {
            let g = Gpu {
                name: name.into(),
                vram_bytes: Some(2 << 30),
            };
            assert_eq!(g.encoder(), Encoder::None, "{name}");
        }
    }
}

#[test]
fn webview2_instalado_ou_nao() {
    use crate::webview2::webview2_check;
    let ok = webview2_check(Some("131.0.2903.112"));
    assert_eq!(ok.status, Status::Ok);
    assert!(ok.detail.contains("131.0.2903.112"));
    for falta in [
        None,
        Some("0.0.0.0"),
        Some(""),
        Some("lixo"),
        Some("1.2.3"),
        Some("1.2.3.4.5"),
        Some("1.2.3.x"),
    ] {
        let c = webview2_check(falta);
        assert_eq!(c.status, Status::Fail, "{falta:?}");
        assert!(!c.fix.is_empty());
    }
}

mod devices_tests {
    use crate::Status;
    use crate::devices::{Audio, audio_check, firewall_check, mic_check, wheel_check};

    fn a(o: Option<&str>, i: Option<&str>) -> Audio {
        Audio {
            output: o.map(str::to_string),
            input: i.map(str::to_string),
        }
    }

    #[test]
    fn audio_needs_an_output_and_warns_without_a_microphone() {
        assert_eq!(
            audio_check(Some(&a(Some("Colunas"), None))).status,
            Status::Ok
        );
        let sem_saida = audio_check(Some(&a(None, Some("Mic"))));
        assert_eq!(sem_saida.status, Status::Fail);
        assert!(sem_saida.disables.is_some());
        assert_eq!(mic_check(Some(&a(None, Some("Mic")))).status, Status::Ok);
        let sem_mic = mic_check(Some(&a(Some("Colunas"), None)));
        assert_eq!(sem_mic.status, Status::Warn);
        assert!(!sem_mic.fix.is_empty());
        // Não deu para ler: por confirmar, nunca verde.
        assert_eq!(audio_check(None).status, Status::Unknown);
        assert_eq!(mic_check(None).status, Status::Unknown);
        // Nomes do sistema: sem caracteres de controlo nem textos enormes.
        let c = mic_check(Some(&a(None, Some(&format!("A\u{7}B{}", "x".repeat(500))))));
        assert!(!c.detail.contains('\u{7}'));
        assert!(c.detail.len() < 200);
    }

    #[test]
    fn outside_windows_audio_is_not_claimed() {
        if !cfg!(windows) {
            assert_eq!(crate::devices::read_audio(), None);
        }
    }

    #[test]
    fn wheel_lists_what_windows_knows() {
        assert_eq!(wheel_check(None).status, Status::Unknown);
        assert_eq!(wheel_check(Some(&[])).status, Status::Warn);
        let um = ["Volante X".to_string()];
        // A lista do Windows não prova que está ligado: nunca verde.
        let c = wheel_check(Some(&um));
        assert_eq!(c.status, Status::Unknown);
        assert!(c.detail.contains("Volante X"));
        assert!(!c.fix.is_empty());
        let muitos: Vec<String> = (0..6).map(|i| format!("C{i}")).collect();
        assert!(wheel_check(Some(&muitos)).detail.ends_with("e mais 2"));
    }

    #[test]
    fn firewall_is_fine_once_the_game_data_arrives() {
        assert_eq!(firewall_check(Some(true), 20777).status, Status::Ok);
        let c = firewall_check(Some(false), 20777);
        assert_eq!(c.status, Status::Unknown);
        assert!(c.fix.contains("20777"));
        assert_eq!(firewall_check(None, 20777).status, Status::Unknown);
    }

    /// No Windows (CI): ler os dispositivos não encrava nem rebenta.
    #[cfg(windows)]
    #[test]
    fn windows_reads_audio_and_controllers() {
        let t = std::time::Instant::now();
        let a = crate::devices::read_audio();
        let c = crate::devices::read_controllers();
        eprintln!("áudio: {a:?}; comandos: {c:?} em {:?}", t.elapsed());
        assert!(t.elapsed() < std::time::Duration::from_secs(10));
    }
}

/// Modelos da verificação do PC nas 4 línguas, gerados de `docs/localizacao/textos-app.md`
/// por `scripts/textos-app.py` (a janela traduz o PT-PT que o código manda).
fn modelos_pc() -> Vec<String> {
    let js = include_str!("../../../app/ui/textos.js");
    let i = js.find("window.LM_PC = ").expect("LM_PC em textos.js") + "window.LM_PC = ".len();
    // "];" sem o fim de linha (no Windows o checkout pode trazer CRLF).
    let fim = js[i..].find("];").expect("fim do LM_PC") + i + 1;
    let v: Vec<Vec<String>> = serde_json::from_str(&js[i..fim]).expect("JSON do LM_PC");
    v.into_iter().map(|m| m[0].clone()).collect()
}

/// `texto` encaixa no modelo (`{x}` = qualquer texto)?
fn encaixa(modelo: &str, texto: &str) -> bool {
    match modelo.find('{') {
        None => modelo == texto,
        Some(a) => {
            let Some(b) = modelo[a..].find('}').map(|b| a + b + 1) else {
                return modelo == texto;
            };
            let (antes, resto) = (&modelo[..a], &modelo[b..]);
            let Some(t) = texto.strip_prefix(antes) else {
                return false;
            };
            (0..=t.len())
                .filter(|&k| t.is_char_boundary(k))
                .any(|k| encaixa(resto, &t[k..]))
        }
    }
}

#[test]
fn every_check_message_has_a_translation() {
    let modelos = modelos_pc();
    let tem = |t: &str| t.is_empty() || modelos.iter().any(|m| encaixa(m, t));
    let audio = devices::Audio {
        output: s("Colunas"),
        input: s("Microfone USB"),
    };
    let gpus = [gpu::Gpu {
        name: "NVIDIA GeForce RTX 4070".into(),
        vram_bytes: Some(12 << 30),
    }];
    let checks = vec![
        os_check(s("Windows"), s("11 (26100)"), s("26100")),
        os_check(s("Windows"), s("10 (19045)"), s("19045")),
        os_check(s("Windows"), None, None),
        os_check(s("Linux"), s("6"), s("6.1")),
        cpu_check(Some(2), 4, s("Intel")),
        cpu_check(None, 8, None),
        ram_check(4 << 30, 1 << 30),
        disk_status(1_000_000_000),
        disk_status(100_000_000_000),
        game_check(Heard::default(), 20777),
        game_check(
            Heard {
                datagrams: 9,
                other_f1: 9,
                other: Some((2025, 25)),
                ..Default::default()
            },
            20777,
        ),
        game_check(
            Heard {
                datagrams: 9,
                other_f1: 9,
                other: Some((2024, 24)),
                ..Default::default()
            },
            20777,
        ),
        voice_check(None),
        cloud_check(None),
        cloud_check(Some("exemplo.supabase.co")),
        devices::audio_check(Some(&audio)),
        devices::audio_check(None),
        devices::mic_check(Some(&audio)),
        devices::mic_check(None),
        devices::wheel_check(Some(&["Volante X".to_string()])),
        devices::wheel_check(Some(&[])),
        devices::firewall_check(Some(true), 20777),
        devices::firewall_check(None, 20777),
        gpu::gpu_check(Some(&gpus)),
        gpu::gpu_check(Some(&[gpu::Gpu {
            name: "Placa X".into(),
            vram_bytes: None,
        }])),
        gpu::gpu_check(Some(&[gpu::Gpu {
            name: "NVIDIA GeForce GT 710".into(),
            vram_bytes: Some(1 << 30),
        }])),
        devices::wheel_check(Some(&["A", "B", "C", "D", "E", "F"].map(String::from))),
        cpu_check(Some(8), 16, s("AMD Ryzen 7")),
        ram_check(32 << 30, 20 << 30),
        voice_check(Some(std::path::Path::new("C:/LapsMate/voz"))),
        gpu::gpu_check(None),
        gpu::gpu_check(Some(&[])),
    ];
    for c in &checks {
        for t in [c.title, c.detail.as_str(), c.fix.as_str(), c.status.label()] {
            assert!(
                tem(t),
                "sem tradução em docs/localizacao/textos-app.md (correr scripts/textos-app.py): {t:?}"
            );
        }
        if let Some(d) = c.disables {
            assert!(tem(d), "sem tradução: {d:?}");
        }
    }
}

/// Os textos da janela (`data-t` do HTML) existem nas 4 línguas; o PT-PT do HTML do cartão do
/// botão do volante (o que se vê antes de o `app.js` correr) é o do documento.
#[test]
fn every_window_text_exists_in_every_language() {
    let js = include_str!("../../../app/ui/textos.js");
    let i = js.find("window.LM_TEXTOS = ").expect("LM_TEXTOS") + "window.LM_TEXTOS = ".len();
    let fim = js[i..].find("};").expect("fim do LM_TEXTOS") + i + 1;
    let textos: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> =
        serde_json::from_str(&js[i..fim]).expect("JSON do LM_TEXTOS");
    assert_eq!(textos.len(), 4);
    let html = include_str!("../../../app/ui/index.html");
    let mut do_volante = 0;
    for p in html.split("data-t=\"").skip(1) {
        let (chave, resto) = p.split_once('"').expect("data-t fechado");
        for (lingua, t) in &textos {
            assert!(t.contains_key(chave), "{chave} sem texto em {lingua}");
        }
        if chave.starts_with("volante.") || chave.starts_with("udp.") {
            do_volante += 1;
            let (_, texto) = resto.split_once('>').expect("elemento");
            let (texto, _) = texto.split_once('<').expect("fim do texto");
            assert_eq!(texto, textos["pt-PT"][chave], "{chave}");
        }
    }
    assert!(do_volante >= 10, "{do_volante}");
}

#[test]
fn iracing_check_by_state() {
    use drivingai_telemetry_iracing::SourceState;
    assert_eq!(iracing_check(None).status, Status::Unknown);
    assert_eq!(iracing_check(Some(SourceState::Live)).status, Status::Ok);
    let fechado = iracing_check(Some(SourceState::Closed));
    // Quem joga F1 não deve ver um aviso por o iRacing estar fechado.
    assert_eq!(fechado.status, Status::Unknown);
    assert!(fechado.fix.contains("sem configurar"));
    let espera = iracing_check(Some(SourceState::Waiting));
    assert_eq!(espera.status, Status::Unknown);
    let velho = iracing_check(Some(SourceState::Unsupported));
    assert_eq!(velho.status, Status::Fail);
    assert!(velho.disables.is_some());
    assert!(
        [fechado, espera, velho]
            .iter()
            .all(|c| c.id == "iracing" && !c.fix.is_empty())
    );
}

#[test]
fn acc_check_like_iracing() {
    use drivingai_telemetry_iracing::SourceState;
    assert_eq!(acc_check(Some(SourceState::Live)).status, Status::Ok);
    let f = acc_check(Some(SourceState::Closed));
    assert_eq!((f.id, f.status), ("acc", Status::Unknown));
    assert!(f.detail.contains("ACC") && f.fix.contains("sem configurar"));
    let v = acc_check(Some(SourceState::Unsupported));
    assert_eq!(v.disables, Some("engenheiro ao vivo no ACC"));
    // Os textos do iRacing ficam iguais aos do 5.1.
    assert_eq!(
        iracing_check(Some(SourceState::Closed)).detail,
        "o iRacing está fechado (só conta se jogas iRacing)"
    );
}

#[test]
fn lmu_check_like_acc_but_mentions_the_plugins_option() {
    assert_eq!(lmu_check(Some(SourceState::Live)).status, Status::Ok);
    let f = lmu_check(Some(SourceState::Closed));
    assert_eq!((f.id, f.status), ("lmu", Status::Unknown));
    assert!(f.detail.contains("Le Mans Ultimate") && f.fix.contains("Enable Plugins"));
    let v = lmu_check(Some(SourceState::Unsupported));
    assert_eq!(v.disables, Some("engenheiro ao vivo no Le Mans Ultimate"));
}
