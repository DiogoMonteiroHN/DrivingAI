//! Verificação do sistema antes de jogar (passo 12, PLANO §4.29).
//!
//! Corre em segundos, sem pesar, na primeira vez e antes de cada sessão, e mostra cada
//! ponto em verde / amarelo / vermelho com **o que fazer**. Se algo está vermelho, diz o
//! que não vai funcionar e essa parte fica desligada, em vez de arriscar encravar a meio
//! do jogo.
//!
//! O que se verifica aqui (em qualquer sistema): Windows e versão, processador, memória,
//! espaço em disco, porta da telemetria livre, se o jogo está mesmo a enviar dados (e no
//! formato certo), porta do ecrã ao vivo, biblioteca de voz e ligação à cloud. Placa
//! gráfica e codificador de vídeo, áudio (saída e microfone), WebView2 e volante/pedais
//! precisam das APIs do Windows: ficam "por verificar" até essa parte estar feita.

use std::net::{SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::Path;
use std::time::{Duration, Instant};

use drivingai_telemetry_f1::{PACKET_FORMAT_2026, parse_header};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// Verde.
    Ok,
    /// Ainda não verificado neste sistema (ex.: precisa das APIs do Windows).
    Unknown,
    /// Amarelo: funciona, mas há algo a melhorar ou a confirmar.
    Warn,
    /// Vermelho: esta parte não vai funcionar e fica desligada.
    Fail,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Ok => "verde",
            Status::Unknown => "por verificar",
            Status::Warn => "amarelo",
            Status::Fail => "vermelho",
        }
    }
}

/// Um ponto da verificação.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub id: &'static str,
    pub title: &'static str,
    pub status: Status,
    /// O que se encontrou (ex.: "Windows 11 (build 26100)").
    pub detail: String,
    /// O que o piloto deve fazer (vazio se está tudo bem).
    pub fix: String,
    /// Parte da app que fica desligada quando está vermelho.
    pub disables: Option<&'static str>,
}

impl Check {
    fn new(
        id: &'static str,
        title: &'static str,
        status: Status,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            id,
            title,
            status,
            detail: detail.into(),
            fix: String::new(),
            disables: None,
        }
    }

    fn fix(mut self, fix: impl Into<String>) -> Self {
        self.fix = fix.into();
        self
    }

    fn disables(mut self, part: &'static str) -> Self {
        self.disables = Some(part);
        self
    }
}

/// O que verificar e onde.
#[derive(Debug, Clone)]
pub struct Options<'a> {
    /// Porta UDP da telemetria (20777 por defeito).
    pub telemetry_port: u16,
    /// Quanto tempo esperar por dados do jogo (0 = não esperar).
    pub wait_for_game: Duration,
    /// Porta do ecrã ao vivo.
    pub live_port: u16,
    /// Pasta da biblioteca de voz da língua (ex.: `agent/voice/pt-PT`).
    pub voice_dir: Option<&'a Path>,
    /// Pasta onde ficam gravações e clips (para o espaço em disco).
    pub data_dir: &'a Path,
    /// Servidor da cloud (`host:443`), se já estiver configurado.
    pub cloud: Option<&'a str>,
}

/// Espaço livre mínimo (GB) para gravações e clips: abaixo disto, amarelo.
pub const MIN_FREE_GB: f64 = 5.0;
/// Memória mínima (GB) recomendada para jogar com a app aberta.
pub const MIN_RAM_GB: f64 = 8.0;

/// Corre todas as verificações. Demora no máximo `wait_for_game` + ~3 s.
pub fn run(o: &Options<'_>) -> Vec<Check> {
    let (cpu, ram) = match sysinfo::System::new() {
        Ok(mut sys) => {
            sys.refresh_memory();
            sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
            (
                cpu_check(
                    sys.cpus().len(),
                    sys.cpus().first().map(|c| c.brand().trim().to_string()),
                ),
                ram_check(sys.total_memory(), sys.available_memory()),
            )
        }
        Err(_) => (
            Check::new("cpu", "Processador", Status::Unknown, "não consegui ler")
                .fix("Nada a fazer."),
            Check::new("ram", "Memória", Status::Unknown, "não consegui ler").fix("Nada a fazer."),
        ),
    };
    let mut out = vec![
        os_check(
            sysinfo::System::name().ok(),
            sysinfo::System::os_version().ok(),
            sysinfo::System::kernel_version().ok(),
        ),
        cpu,
        ram,
        disk_check(o.data_dir),
        udp_port_check(o.telemetry_port),
    ];
    if out.last().is_some_and(|c| c.status == Status::Ok) && !o.wait_for_game.is_zero() {
        out.push(game_check(listen_for_game(
            o.telemetry_port,
            o.wait_for_game,
        )));
    }
    out.push(tcp_port_check(o.live_port));
    out.push(voice_check(o.voice_dir));
    out.push(cloud_check(o.cloud));
    for (id, title) in [
        ("gpu", "Placa gráfica e codificador de vídeo (clips)"),
        ("audio", "Áudio: saída para a voz e microfone"),
        ("webview2", "WebView2 (janela da app)"),
        ("wheel", "Volante e pedais"),
    ] {
        out.push(
            Check::new(
                id,
                title,
                Status::Unknown,
                "Verificado na app do Windows (passo 10).",
            )
            .fix("Nada a fazer por agora."),
        );
    }
    out
}

/// O pior estado (para o resumo: verde se tudo verde).
pub fn overall(checks: &[Check]) -> Status {
    checks
        .iter()
        .map(|c| c.status)
        .filter(|s| *s != Status::Unknown)
        .max()
        .unwrap_or(Status::Ok)
}

/// Windows 11 = build 22000 ou mais.
pub fn os_check(name: Option<String>, version: Option<String>, kernel: Option<String>) -> Check {
    let name = name.unwrap_or_else(|| "sistema desconhecido".into());
    let detail = format!(
        "{name} {} (kernel {})",
        version.clone().unwrap_or_default(),
        kernel.clone().unwrap_or_else(|| "?".into())
    );
    let title = "Sistema operativo";
    if !name.to_lowercase().contains("windows") {
        return Check::new("os", title, Status::Warn, detail)
            .fix("A app é para Windows 11. Noutros sistemas só servem as ferramentas de teste.");
    }
    // O número de build vem no fim da versão do kernel ("10.0.26100") ou da versão.
    let build = [kernel.as_deref(), version.as_deref()]
        .into_iter()
        .flatten()
        .flat_map(|v| v.split(['.', ' ']).filter_map(|p| p.parse::<u32>().ok()))
        .filter(|n| *n >= 10_000)
        .max();
    match build {
        Some(b) if b >= 22_000 => Check::new("os", title, Status::Ok, detail),
        Some(_) => Check::new("os", title, Status::Fail, detail)
            .fix("O LapsMate precisa do Windows 11. Atualiza o Windows em Definições > Windows Update.")
            .disables("app"),
        None => Check::new("os", title, Status::Warn, detail)
            .fix("Não consegui ler a versão do Windows. Confirma que é o Windows 11."),
    }
}

pub fn cpu_check(cores: usize, brand: Option<String>) -> Check {
    let detail = format!(
        "{} ({cores} núcleos)",
        brand.unwrap_or_else(|| "processador".into())
    );
    if cores >= 4 {
        Check::new("cpu", "Processador", Status::Ok, detail)
    } else {
        Check::new("cpu", "Processador", Status::Warn, detail).fix(
            "Com menos de 4 núcleos o jogo pode perder imagens. Fecha outras apps enquanto jogas.",
        )
    }
}

pub fn ram_check(total: u64, available: u64) -> Check {
    let gb = |b: u64| b as f64 / 1024.0 / 1024.0 / 1024.0;
    let detail = format!(
        "{:.1} GB no total, {:.1} GB livres",
        gb(total),
        gb(available)
    );
    if gb(total) >= MIN_RAM_GB - 0.5 {
        Check::new("ram", "Memória", Status::Ok, detail)
    } else {
        Check::new("ram", "Memória", Status::Warn, detail)
            .fix("Menos de 8 GB: fecha o browser e outras apps enquanto jogas.")
    }
}

/// Espaço livre no disco da pasta dos dados (o disco com o ponto de montagem mais longo
/// que contém a pasta).
pub fn disk_check(dir: &Path) -> Check {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else {
        return Check::new(
            "disk",
            "Espaço em disco",
            Status::Warn,
            "Não consegui ler os discos.",
        )
        .fix("Confirma que há pelo menos 5 GB livres para gravações e clips.");
    };
    let dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let disk = disks
        .iter()
        .filter(|d| dir.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len());
    let Some(d) = disk else {
        return Check::new(
            "disk",
            "Espaço em disco",
            Status::Warn,
            "Não encontrei o disco.",
        )
        .fix("Confirma que há pelo menos 5 GB livres para gravações e clips.");
    };
    disk_status(d.available_space())
}

pub fn disk_status(free_bytes: u64) -> Check {
    let gb = free_bytes as f64 / 1e9;
    let detail = format!("{gb:.1} GB livres");
    if gb >= MIN_FREE_GB {
        Check::new("disk", "Espaço em disco", Status::Ok, detail)
    } else if gb >= 0.5 {
        Check::new("disk", "Espaço em disco", Status::Warn, detail)
            .fix("Pouco espaço: os clips ficam desligados até haver pelo menos 5 GB livres.")
            .disables("clips")
    } else {
        Check::new("disk", "Espaço em disco", Status::Fail, detail)
            .fix("Disco quase cheio: liberta espaço. Gravações e clips ficam desligados.")
            .disables("gravações e clips")
    }
}

/// A porta UDP da telemetria está livre (só em 127.0.0.1).
pub fn udp_port_check(port: u16) -> Check {
    let title = "Porta da telemetria";
    match UdpSocket::bind(("127.0.0.1", port)) {
        Ok(_) => Check::new("udp", title, Status::Ok, format!("127.0.0.1:{port} livre")),
        Err(e) => Check::new("udp", title, Status::Fail, format!("127.0.0.1:{port} ocupada ({e})"))
            .fix(format!(
                "Outra app (ex.: SimHub, Crew Chief) está a usar a porta {port}. Fecha-a, ou \
                 escolhe outra porta no jogo e no LapsMate, ou usa o reencaminhamento UDP dessa app."
            ))
            .disables("engenheiro ao vivo"),
    }
}

/// O que se ouviu na porta da telemetria.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Heard {
    pub datagrams: u32,
    /// Pacotes com o formato 2026 (o que o LapsMate lê).
    pub good: u32,
    /// Outro formato (o jogo está configurado para 2024, 2025…).
    pub other_format: Option<u16>,
}

/// Escuta a porta durante `wait` (ou até chegarem pacotes bons suficientes).
pub fn listen_for_game(port: u16, wait: Duration) -> Heard {
    let mut h = Heard::default();
    let Ok(sock) = UdpSocket::bind(("127.0.0.1", port)) else {
        return h;
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
    let mut buf = vec![0u8; 2048];
    let start = Instant::now();
    while start.elapsed() < wait && h.good < 20 {
        if let Ok((n, _)) = sock.recv_from(&mut buf) {
            h.datagrams = h.datagrams.saturating_add(1);
            match parse_header(&buf[..n]) {
                Ok(hd) if hd.packet_format == PACKET_FORMAT_2026 => h.good += 1,
                Ok(hd) => h.other_format = Some(hd.packet_format),
                Err(_) => {}
            }
        }
    }
    h
}

pub fn game_check(h: Heard) -> Check {
    let title = "Dados do jogo (telemetria)";
    // Mesmas indicações da ajuda do gravador (nomes exatos do menu do jogo por confirmar).
    let steps = "No jogo: Definições > Telemetria: UDP ligado, IP 127.0.0.1, porta 20777, \
                 formato 2026, frequência 60 Hz.";
    match h {
        Heard { good, .. } if good > 0 => Check::new(
            "game",
            title,
            Status::Ok,
            format!("{good} pacotes no formato 2026"),
        ),
        Heard {
            other_format: Some(f),
            ..
        } => Check::new(
            "game",
            title,
            Status::Fail,
            format!("o jogo envia no formato {f}"),
        )
        .fix(format!("Muda o Formato UDP para 2026. {steps}"))
        .disables("engenheiro ao vivo"),
        Heard { datagrams, .. } if datagrams > 0 => Check::new(
            "game",
            title,
            Status::Warn,
            format!("{datagrams} pacotes que não são do F1 25"),
        )
        .fix(format!("Há outra app a enviar para esta porta. {steps}")),
        _ => Check::new(
            "game",
            title,
            Status::Warn,
            "sem dados (o jogo está aberto?)",
        )
        .fix(format!("Abre o jogo e entra numa sessão. {steps}")),
    }
}

/// A porta TCP do ecrã ao vivo está livre (só em 127.0.0.1).
pub fn tcp_port_check(port: u16) -> Check {
    let title = "Porta do ecrã ao vivo";
    match std::net::TcpListener::bind(("127.0.0.1", port)) {
        Ok(_) => Check::new("live", title, Status::Ok, format!("127.0.0.1:{port} livre")),
        Err(e) => Check::new(
            "live",
            title,
            Status::Warn,
            format!("127.0.0.1:{port} ocupada ({e})"),
        )
        .fix("O ecrã ao vivo usa outra porta automaticamente; o endereço aparece na app.")
        .disables("ecrã ao vivo na porta habitual"),
    }
}

/// Biblioteca de voz: manifesto da língua presente.
pub fn voice_check(dir: Option<&Path>) -> Check {
    let title = "Voz do engenheiro";
    let Some(dir) = dir else {
        return Check::new(
            "voice",
            title,
            Status::Warn,
            "sem biblioteca de voz configurada",
        )
        .fix("As mensagens vão em voz gerada na hora (pode soar diferente).");
    };
    let manifest = dir.join("manifest.json");
    match std::fs::metadata(&manifest) {
        Ok(m) if m.is_file() && m.len() > 0 => Check::new(
            "voice",
            title,
            Status::Ok,
            format!("biblioteca em {}", dir.display()),
        ),
        _ => Check::new("voice", title, Status::Warn, "biblioteca de voz em falta")
            .fix("Reinstala o LapsMate. Até lá, as mensagens vão em voz gerada na hora."),
    }
}

/// Ligação à cloud (debrief, setups, clips). Sem cloud, o engenheiro local funciona.
pub fn cloud_check(host: Option<&str>) -> Check {
    let title = "Ligação à cloud";
    let Some(host) = host else {
        return Check::new("cloud", title, Status::Ok, "ainda não configurada")
            .fix("Nada a fazer: o engenheiro no PC funciona sem internet.");
    };
    let addr: Option<SocketAddr> = (host, 443)
        .to_socket_addrs()
        .ok()
        .and_then(|mut a| a.next());
    let ok = addr.is_some_and(|a| TcpStream::connect_timeout(&a, Duration::from_secs(3)).is_ok());
    if ok {
        Check::new("cloud", title, Status::Ok, format!("{host} acessível"))
    } else {
        Check::new(
            "cloud",
            title,
            Status::Warn,
            format!("sem ligação a {host}"),
        )
        .fix("Sem internet: o engenheiro funciona; debrief, setups e clips esperam pela ligação.")
        .disables("debrief, setups e envio de clips")
    }
}

#[cfg(test)]
mod tests;
