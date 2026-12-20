//! `drivingai-gravador` — ferramenta de linha de comandos.
//!
//! ```text
//! drivingai-gravador gravar [--porta 20777] [--saida sessao.dai] [--minutos 60]
//! drivingai-gravador info FICHEIRO.dai
//! drivingai-gravador reproduzir FICHEIRO.dai [--porta 20777] [--velocidade 1]
//! drivingai-gravador verificar [--porta 20777] [--segundos 3] [--ecra 20780] [--voz agent/voice/pt-PT]
//! drivingai-gravador ao-vivo [FICHEIRO.dai] [--porta 20777] [--ecra 20780] [--velocidade 1] [--rede sim] [--botao 1] [--voz agent/voice/pt-PT]
//! ```
//! Segurança: escuta e envia **só em 127.0.0.1**; nunca substitui um ficheiro que já existe.

mod summary;

use drivingai_recording::{Reader, Writer};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter};
use std::net::UdpSocket;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const AJUDA: &str = "\
DrivingAI — gravador de telemetria do F1 25

Uso:
  drivingai-gravador gravar [--porta 20777] [--saida sessao.dai] [--minutos 60]
  drivingai-gravador info FICHEIRO.dai
  drivingai-gravador reproduzir FICHEIRO.dai [--porta 20777] [--velocidade 1]
  drivingai-gravador verificar [--porta 20777] [--segundos 3] [--ecra 20780] [--voz agent/voice/pt-PT]
  drivingai-gravador ao-vivo [FICHEIRO.dai] [--porta 20777] [--ecra 20780] [--velocidade 1] [--rede sim] [--botao 1] [--voz agent/voice/pt-PT]

verificar: verifica o PC antes de jogar (Windows, memória, disco, portas, se o jogo
está a enviar dados e no formato certo, voz) e diz o que fazer em cada ponto.

ao-vivo: o engenheiro e o ecrã ao vivo (abre o endereço no browser). Com um ficheiro
.dai usa a sessão gravada; sem ficheiro ouve o jogo. --rede sim deixa ver no tablet
ou telemóvel da mesma rede (com código).

Botão para falar: no jogo, em Controlos, associa a \"UDP Action 1\" (ou a que
escolheres com --botao, de 1 a 12) a um botão livre do volante. Segurar = falar
com o engenheiro (ele cala-se e ouve); toque curto = repete a última mensagem.
Nunca uses o botão de rádio do próprio jogo.

--voz PASTA: usa a biblioteca de voz gravada dessa língua (ex.: agent/voice/pt-PT) e
mostra, para cada mensagem, os pedaços que seriam tocados ou se vai para a voz
gerada na hora. No fim de uma sessão gravada (.dai) lista os pedaços em falta.

No jogo: Definições > Telemetria > UDP ligado, IP 127.0.0.1, porta 20777,
formato 2026, frequência 60 Hz. Para parar a gravação: Ctrl+C.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("gravar") => gravar(&args[1..]),
        Some("info") => info(&args[1..]),
        Some("reproduzir") => reproduzir(&args[1..]),
        Some("ao-vivo") => ao_vivo(&args[1..]),
        Some("verificar") => verificar(&args[1..]),
        _ => {
            println!("{AJUDA}");
            return ExitCode::SUCCESS;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Erro: {e}");
            ExitCode::FAILURE
        }
    }
}

type Res = Result<(), Box<dyn std::error::Error>>;

/// Verifica que só há opções conhecidas, todas com valor, e no máximo `max_positional`
/// argumentos soltos.
fn check_args(args: &[String], allowed: &[&str], max_positional: usize) -> Result<(), String> {
    let mut i = 0;
    let mut positional = 0;
    while i < args.len() {
        let a = &args[i];
        if a.starts_with("--") {
            if !allowed.contains(&a.as_str()) {
                return Err(format!("opção desconhecida: {a}"));
            }
            if args.get(i + 1).is_none_or(|v| v.starts_with("--")) {
                return Err(format!("falta o valor de {a}"));
            }
            i += 2;
        } else {
            positional += 1;
            if positional > max_positional {
                return Err(format!("argumento a mais: {a}"));
            }
            i += 1;
        }
    }
    Ok(())
}

/// Lê `--nome valor` dos argumentos.
fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|w| w[0] == name)
        .map(|w| w[1].as_str())
}

fn port(args: &[String]) -> Result<u16, String> {
    match opt(args, "--porta") {
        None => Ok(drivingai_telemetry_f1::DEFAULT_UDP_PORT),
        Some(p) => p.parse().map_err(|_| format!("porta inválida: {p}")),
    }
}

fn positional(args: &[String]) -> Option<&str> {
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if a.starts_with("--") {
            skip = true;
            continue;
        }
        return Some(a);
    }
    None
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn gravar(args: &[String]) -> Res {
    check_args(args, &["--porta", "--saida", "--minutos"], 0)?;
    let port = port(args)?;
    let minutes: u64 = match opt(args, "--minutos") {
        None => 60,
        Some(m) => m
            .parse()
            .ok()
            .filter(|&m| (1..=240).contains(&m))
            .ok_or("--minutos: 1 a 240")?,
    };
    let path = match opt(args, "--saida") {
        Some(p) => PathBuf::from(p),
        None => PathBuf::from(format!("sessao-{}.dai", now_unix_ms() / 1000)),
    };
    let socket = UdpSocket::bind(("127.0.0.1", port)).map_err(|e| {
        format!("não consegui escutar 127.0.0.1:{port} ({e}). Outra app a usar a porta?")
    })?;
    // create_new: nunca substitui um ficheiro que já existe.
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| format!("não consegui criar {}: {e}", path.display()))?;
    socket.set_read_timeout(Some(Duration::from_secs(1)))?;

    let mut writer = Writer::new(BufWriter::new(file), now_unix_ms())?;
    let mut summary = summary::Summary::default();
    let start = Instant::now();
    let limit = Duration::from_secs(minutes * 60);
    let mut last_report = Instant::now();
    let mut last_flush = Instant::now();
    // Buffer grande: um datagrama maior do que o buffer dá erro no Windows (WSAEMSGSIZE).
    let mut buf = vec![0u8; 65_536];
    let mut ignored = 0u64;
    let mut consecutive_errors = 0u32;
    println!(
        "A gravar em {} (até {minutes} min). Joga normalmente; Ctrl+C para parar.",
        path.display()
    );

    while start.elapsed() < limit {
        match socket.recv_from(&mut buf) {
            Ok((n, _from)) => {
                consecutive_errors = 0;
                let datagram = &buf[..n];
                if n > drivingai_recording::MAX_DATAGRAM {
                    ignored += 1;
                    continue;
                }
                writer.write(start.elapsed().as_micros() as u64, datagram)?;
                summary.add(datagram);
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            // Outros erros (ex.: WSAECONNRESET no Windows) não param a gravação, salvo se repetirem.
            Err(e) => {
                consecutive_errors += 1;
                ignored += 1;
                if consecutive_errors >= 1000 {
                    writer.flush()?;
                    return Err(format!("demasiados erros seguidos a receber: {e}").into());
                }
            }
        }
        // Grava no disco a cada segundo: se o programa for fechado, perde-se no máximo 1 s.
        if last_flush.elapsed() >= Duration::from_secs(1) {
            writer.flush()?;
            last_flush = Instant::now();
        }
        if last_report.elapsed() >= Duration::from_secs(5) {
            last_report = Instant::now();
            println!("{}", summary.one_line(writer.bytes_written()));
            if ignored > 0 {
                println!("  ({ignored} pacotes ignorados por erro ou tamanho)");
            }
        }
    }
    writer.flush()?;
    println!("Terminado. {}", summary.one_line(writer.bytes_written()));
    Ok(())
}

fn info(args: &[String]) -> Res {
    check_args(args, &[], 1)?;
    let path = positional(args).ok_or("indica o ficheiro .dai")?;
    let reader = Reader::new(BufReader::new(File::open(path)?))?;
    let mut summary = summary::Summary::default();
    let mut last_us = 0;
    let mut r = reader;
    for rec in r.by_ref() {
        let rec = rec?;
        last_us = rec.offset_us;
        summary.add(&rec.data);
    }
    println!("{}", summary.report(last_us));
    if r.was_truncated() {
        println!(
            "Nota: o ficheiro acabava a meio de um registo (gravação interrompida) — ignorado."
        );
    }
    Ok(())
}

fn reproduzir(args: &[String]) -> Res {
    check_args(args, &["--porta", "--velocidade"], 1)?;
    let path = positional(args).ok_or("indica o ficheiro .dai")?;
    let port = port(args)?;
    let speed: f64 = match opt(args, "--velocidade") {
        None => 1.0,
        Some(s) => s
            .parse()
            .ok()
            .filter(|v: &f64| *v > 0.0 && *v <= 100.0)
            .ok_or("--velocidade: >0 e ≤100")?,
    };
    let reader = Reader::new(BufReader::new(File::open(path)?))?;
    let socket = UdpSocket::bind(("127.0.0.1", 0))?;
    // Relógio virtual: cada intervalo entre pacotes é limitado a 10 s (ficheiros corrompidos
    // não podem pôr o programa a dormir para sempre nem causar overflow).
    let mut clock = Instant::now();
    let mut prev_us: Option<u64> = None;
    let mut sent = 0u64;
    println!("A reproduzir {path} para 127.0.0.1:{port} (×{speed}).");
    for rec in reader {
        let rec = rec?;
        clock += replay_gap(prev_us, rec.offset_us, speed);
        prev_us = Some(rec.offset_us);
        if let Some(wait) = clock.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        socket.send_to(&rec.data, ("127.0.0.1", port))?;
        sent += 1;
    }
    println!("Enviados {sent} pacotes.");
    Ok(())
}

fn verificar(args: &[String]) -> Res {
    use drivingai_syscheck::{Options, Status, overall, run};
    check_args(args, &["--porta", "--segundos", "--ecra", "--voz"], 0)?;
    let telemetry_port = port(args)?;
    let live_port: u16 = match opt(args, "--ecra") {
        None => drivingai_live::LiveConfig::default().port,
        Some(p) => p
            .parse()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("porta do ecrã inválida: {p}"))?,
    };
    if telemetry_port == 0 {
        return Err("--porta: de 1 a 65535".into());
    }
    let secs: u64 = match opt(args, "--segundos") {
        None => 3,
        Some(v) => v
            .parse()
            .ok()
            .filter(|n| *n <= 60)
            .ok_or("--segundos: de 0 a 60")?,
    };
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    println!("A verificar o PC (até {secs} s à espera de dados do jogo)…\n");
    let checks = run(&Options {
        telemetry_port,
        wait_for_game: Duration::from_secs(secs),
        live_port,
        voice_dir: opt(args, "--voz").map(std::path::Path::new),
        data_dir: &dir,
        cloud: None,
        game_heard: None,
    });
    for c in &checks {
        let mark = match c.status {
            Status::Ok => "[ok]",
            Status::Warn => "[!!]",
            Status::Fail => "[XX]",
            Status::Unknown => "[..]",
        };
        println!("{mark} {} — {}: {}", c.title, c.status.label(), c.detail);
        if c.status != Status::Ok && !c.fix.is_empty() {
            println!("     O que fazer: {}", c.fix);
        }
        if let (Status::Fail, Some(part)) = (c.status, c.disables) {
            println!("     Fica desligado: {part}");
        }
    }
    let pending = checks
        .iter()
        .filter(|c| c.status == Status::Unknown)
        .count();
    println!(
        "\nResultado: {} ({pending} pontos ainda por verificar na app do Windows)",
        overall(&checks).label()
    );
    Ok(())
}

/// Pasta dos dados da app (registos, relatórios, id anónimo do PC).
fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join("DrivingAI"))
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share/drivingai"))
        })
        .unwrap_or_else(|| PathBuf::from("drivingai-dados"))
}

struct LiveOpts {
    talk_action: u8,
    lan: bool,
    screen_port: u16,
    speed: f64,
}

/// Opções do `ao-vivo`. Um engano aqui é de quem escreve o comando, não um erro da app:
/// não gera relatório.
fn live_opts(args: &[String]) -> Result<LiveOpts, Box<dyn std::error::Error>> {
    use drivingai_live::LiveConfig;
    check_args(
        args,
        &[
            "--porta",
            "--ecra",
            "--velocidade",
            "--rede",
            "--botao",
            "--voz",
        ],
        1,
    )?;
    let talk_action: u8 = match opt(args, "--botao") {
        None => drivingai_pipeline::DEFAULT_TALK_ACTION,
        Some(b) => b
            .parse()
            .ok()
            .filter(|n| (1..=12).contains(n))
            .ok_or("--botao: número da UDP Action, de 1 a 12")?,
    };
    let lan = match opt(args, "--rede") {
        None | Some("nao") | Some("não") => false,
        Some("sim") => true,
        Some(v) => return Err(format!("--rede: sim ou nao (não {v})").into()),
    };
    let screen_port: u16 = match opt(args, "--ecra") {
        None => LiveConfig::default().port,
        Some(p) => p
            .parse()
            .map_err(|_| format!("porta do ecrã inválida: {p}"))?,
    };
    let speed: f64 = match opt(args, "--velocidade") {
        None => 1.0,
        Some(s) => s
            .parse()
            .ok()
            .filter(|v: &f64| *v > 0.0 && *v <= 100.0)
            .ok_or("--velocidade: >0 e ≤100")?,
    };
    Ok(LiveOpts {
        talk_action,
        lan,
        screen_port,
        speed,
    })
}

fn ao_vivo(args: &[String]) -> Res {
    let opts = live_opts(args)?;
    let dir = data_dir();
    let log = std::sync::Arc::new(drivingai_diag::Log::new());
    let pc = drivingai_diag::pc_id(&dir).unwrap_or_else(|_| drivingai_diag::random_id());
    drivingai_diag::install_panic_hook(log.clone(), dir.clone(), pc.clone());
    log.info(
        "app",
        format!("arranque (ao-vivo, versão {})", env!("CARGO_PKG_VERSION")),
    );
    let r = ao_vivo_run(args, opts, &log);
    if let Err(e) = &r {
        log.error("app", e.to_string());
        let _ = log.flush_to_disk(&dir);
        if let Ok(p) = drivingai_diag::Report::new(&pc, "erro", "ao-vivo", &e.to_string(), &log)
            .save_pending(&dir.join("relatorios"))
        {
            eprintln!(
                "Relatório de erro guardado em {} (sem dados pessoais).",
                p.display()
            );
        }
    }
    r
}

fn ao_vivo_run(args: &[String], opts: LiveOpts, log: &drivingai_diag::Log) -> Res {
    use drivingai_engineer::{Decision, DriverPrefs, PttEvent};
    use drivingai_live::{LiveConfig, LiveHub, LiveServer};
    use drivingai_pipeline::Pipeline;

    let LiveOpts {
        talk_action,
        lan,
        screen_port,
        speed,
    } = opts;
    let hub = LiveHub::new();
    let server = LiveServer::start(
        LiveConfig {
            port: screen_port,
            lan,
            ..Default::default()
        },
        hub.clone(),
    )?;
    let mut pipe = Pipeline::new(hub, DriverPrefs::default(), drivingai_live::DEFAULT_LIVE_HZ);
    pipe.set_talk_action(talk_action);
    let mut voice = match opt(args, "--voz") {
        None => None,
        Some(dir) => {
            let lib = drivingai_voice::Library::load(std::path::Path::new(dir))?;
            println!("Voz: {} pedaços gravados ({}).", lib.len(), lib.language());
            if !lib.missing_files().is_empty() {
                println!(
                    "Voz: {} pedaços do manifesto sem ficheiro (ficam de fora): {}",
                    lib.missing_files().len(),
                    lib.missing_files().join(", ")
                );
            }
            Some(lib)
        }
    };
    println!("Botão para falar: UDP Action {talk_action} (segurar = falar, toque = repete).");
    let started = Instant::now();
    println!("Ecrã ao vivo: {}", server.url("IP-DESTE-PC"));
    if let Some(code) = server.pairing_code() {
        println!("Código para o tablet/telemóvel: {code}");
    }
    let mut say = |pipe: &mut Pipeline, decs: Vec<Decision>| {
        for ev in pipe.take_talk_events() {
            match ev {
                PttEvent::TalkStart => println!("[botão] a ouvir-te… (o engenheiro cala-se)"),
                PttEvent::TalkEnd { held_ms } => {
                    println!(
                        "[botão] pergunta acabada ({:.1} s). Respostas por voz: passo 7.",
                        held_ms as f64 / 1000.0
                    )
                }
                PttEvent::Repeat => println!("[botão] repete a última mensagem"),
                PttEvent::Stuck => {
                    log.warn("botão", "botão para falar preso mais de 20 s");
                    println!(
                        "[botão] carregado há mais de 20 s: deixo de ouvir até o largares. \
                     Confirma nos controlos do jogo que a UDP Action não está num pedal ou eixo."
                    )
                }
            }
        }
        for d in decs {
            let (Decision::Say(m) | Decision::Interrupt(m)) = d;
            println!("[rádio] {}", m.text);
            if let Some(lib) = voice.as_mut() {
                let pieces = drivingai_engineer::speech::pieces(&m.text);
                let has_pattern = pieces.is_some();
                let prefs = pipe.prefs_mut();
                let (rate, vol) = (prefs.voice_rate_pct, prefs.voice_volume_pct);
                match lib.plan(pieces.as_deref(), &m.text, u16::from(rate), vol) {
                    s @ drivingai_voice::Speech::Recorded { .. } => {
                        let drivingai_voice::Speech::Recorded { clips, .. } = &s else {
                            unreachable!()
                        };
                        let ids: Vec<&str> = clips.iter().map(|(c, _)| c.id.as_str()).collect();
                        println!(
                            "[voz] gravada: {} ({:.1} s)",
                            ids.join(" + "),
                            s.duration().as_secs_f32()
                        );
                    }
                    s => {
                        let why = if has_pattern {
                            "faltam pedaços gravados"
                        } else {
                            "frase sem pedaços no catálogo"
                        };
                        log.warn("voz", format!("voz gerada ({why}): {}", m.key));
                        println!(
                            "[voz] gerada na hora ({:.1} s): {why}",
                            s.duration().as_secs_f32()
                        )
                    }
                }
            }
        }
    };
    if let Some(path) = positional(args) {
        log.info("telemetria", "a usar uma sessão gravada");
        let file = File::open(path).map_err(|e| format!("não consegui abrir {path}: {e}"))?;
        let reader = Reader::new(BufReader::new(file))?;
        let mut clock = Instant::now();
        let mut prev_us: Option<u64> = None;
        println!("A usar a sessão gravada {path} (×{speed}). Ctrl+C para sair.");
        for rec in reader {
            let rec = rec?;
            clock += replay_gap(prev_us, rec.offset_us, speed);
            prev_us = Some(rec.offset_us);
            if let Some(wait) = clock.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            }
            // Relógio da gravação (não o real): com --velocidade, os tempos do botão e
            // do rádio ficam os do jogo.
            let decs = pipe.on_datagram(&rec.data, rec.offset_us / 1000);
            say(&mut pipe, decs);
        }
        if let Some(lib) = voice.as_ref() {
            let missing: Vec<&str> = lib.missing().collect();
            if !missing.is_empty() {
                println!("Voz: pedaços em falta (gravar): {}", missing.join(", "));
            }
            if lib.without_pieces() > 0 {
                println!(
                    "Voz: {} mensagens sem pedaços no catálogo (voz gerada).",
                    lib.without_pieces()
                );
            }
            if missing.is_empty() && lib.without_pieces() == 0 {
                println!("Voz: todas as mensagens tinham pedaços gravados.");
            }
        }
        println!("Fim da sessão gravada. O ecrã fica aberto mais 60 s.");
        std::thread::sleep(Duration::from_secs(60));
    } else {
        let port = port(args)?;
        let socket = UdpSocket::bind(("127.0.0.1", port))?;
        socket.set_read_timeout(Some(Duration::from_millis(500)))?;
        println!("À espera do jogo em 127.0.0.1:{port}. Ctrl+C para sair.");
        log.info("telemetria", format!("à espera do jogo na porta {port}"));
        let mut buf = vec![0u8; 64 * 1024];
        let mut connected = false;
        loop {
            match socket.recv_from(&mut buf) {
                Ok((n, _)) => {
                    if !connected {
                        connected = true;
                        log.info("telemetria", "jogo ligado (primeiros dados)");
                    }
                    let decs = pipe.on_datagram(
                        &buf[..n.min(drivingai_recording::MAX_DATAGRAM)],
                        started.elapsed().as_millis() as u64,
                    );
                    say(&mut pipe, decs);
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    }
    drop(server);
    Ok(())
}

/// Tempo a esperar entre dois pacotes na reprodução, limitado a 10 s.
fn replay_gap(prev_us: Option<u64>, now_us: u64, speed: f64) -> Duration {
    let Some(prev) = prev_us else {
        return Duration::ZERO;
    };
    let delta_s = now_us.saturating_sub(prev) as f64 / 1e6 / speed;
    Duration::try_from_secs_f64(delta_s.min(10.0)).unwrap_or(Duration::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_arguments() {
        assert!(check_args(&s(&["--porta", "1"]), &["--porta"], 0).is_ok());
        assert!(check_args(&s(&["--minutos"]), &["--minutos"], 0).is_err());
        assert!(
            check_args(
                &s(&["--minutos", "--porta", "1"]),
                &["--minutos", "--porta"],
                0
            )
            .is_err()
        );
        assert!(check_args(&s(&["--xpto", "1"]), &["--porta"], 0).is_err());
        assert!(check_args(&s(&["a.dai", "b.dai"]), &[], 1).is_err());
        assert!(check_args(&s(&["a.dai"]), &[], 1).is_ok());
    }

    #[test]
    fn replay_gaps_are_bounded() {
        assert_eq!(replay_gap(None, 5_000_000, 1.0), Duration::ZERO);
        assert_eq!(
            replay_gap(Some(0), 16_667, 1.0),
            Duration::from_micros(16_667)
        );
        assert_eq!(replay_gap(Some(0), u64::MAX, 0.01), Duration::from_secs(10));
        assert_eq!(replay_gap(Some(100), 50, 1.0), Duration::ZERO);
        assert_eq!(replay_gap(Some(0), 2_000_000, 2.0), Duration::from_secs(1));
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn parses_options() {
        let a = s(&["--porta", "20888", "--saida", "x.dai"]);
        assert_eq!(port(&a), Ok(20888));
        assert_eq!(opt(&a, "--saida"), Some("x.dai"));
        assert!(port(&s(&["--porta", "abc"])).is_err());
        assert_eq!(port(&s(&[])), Ok(20777));
    }

    #[test]
    fn positional_skips_option_values() {
        assert_eq!(positional(&s(&["--porta", "1", "f.dai"])), Some("f.dai"));
        assert_eq!(positional(&s(&["--porta", "1"])), None);
    }

    #[test]
    fn record_then_replay_over_localhost() {
        // Grava 3 datagramas através de UDP real em localhost e volta a lê-los.
        let rx = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let port = rx.local_addr().unwrap().port();
        let tx = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        let mut w = Writer::new(Vec::new(), 0).unwrap();
        let mut buf = [0u8; 4096];
        for i in 0..3u8 {
            tx.send_to(&[i; 10], ("127.0.0.1", port)).unwrap();
            let (n, _) = rx.recv_from(&mut buf).unwrap();
            w.write(u64::from(i) * 1000, &buf[..n]).unwrap();
        }
        let bytes = w.into_inner();
        let recs: Vec<_> = Reader::new(bytes.as_slice())
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(recs.len(), 3);
        assert_eq!(recs[2].data, vec![2; 10]);
    }
}
