//! Verificação do sistema antes de jogar (passo 12, PLANO §4.29).
//!
//! Corre em segundos, sem pesar, na primeira vez e antes de cada sessão, e mostra cada
//! ponto em verde / amarelo / vermelho com **o que fazer**. Se algo está vermelho, diz o
//! que não vai funcionar e essa parte fica desligada, em vez de arriscar encravar a meio
//! do jogo.
//!
//! O que se verifica aqui (em qualquer sistema): Windows e versão, processador, memória,
//! espaço em disco, porta da telemetria livre, se o jogo está mesmo a enviar dados (e no
//! formato certo), porta do ecrã ao vivo, biblioteca de voz e ligação à cloud. No Windows
//! também a placa gráfica e o codificador de vídeo ([`gpu`]), o WebView2 ([`webview2`]),
//! a saída de som, o microfone, os volantes/comandos que o Windows conhece e a firewall
//! ([`devices`]).

use std::net::{SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::Path;
use std::time::{Duration, Instant};

use drivingai_telemetry_acc::AccSource;
use drivingai_telemetry_f1::{PACKET_FORMAT_2026, parse_header};
use drivingai_telemetry_iracing::{IracingSource, SourceState};
use drivingai_telemetry_lmu::LmuSource;

pub mod devices;
pub mod gpu;
pub mod perf;
pub mod powershell;
pub mod webview2;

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
    /// Se quem chama já sabe se chegaram dados do jogo (a app, que tem a porta aberta).
    /// Só se usa quando esta verificação não ouve a porta ela própria.
    pub game_heard: Option<bool>,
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
                    sysinfo::System::physical_core_count().ok(),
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
    // iRacing e ACC: a memória partilhada (só no Windows; uma leitura, barata).
    let iracing = cfg!(windows).then(|| {
        let mut src = IracingSource::new();
        let _ = src.poll();
        src.state()
    });
    let acc = cfg!(windows).then(|| {
        let mut src = AccSource::new();
        let _ = src.poll();
        src.state()
    });
    let lmu = cfg!(windows).then(|| {
        let mut src = LmuSource::new();
        let _ = src.poll();
        src.state()
    });
    let mut ouviu = o.game_heard;
    if out.last().is_some_and(|c| c.status == Status::Ok) && !o.wait_for_game.is_zero() {
        let h = listen_for_game(o.telemetry_port, o.wait_for_game);
        // Chegou alguma coisa (mesmo no formato errado): passou a firewall.
        ouviu = Some(h.datagrams > 0);
        let nada = h.datagrams == 0;
        let outro = if iracing == Some(SourceState::Live) {
            Some("iRacing")
        } else if acc == Some(SourceState::Live) {
            Some("ACC")
        } else if lmu == Some(SourceState::Live) {
            Some("Le Mans Ultimate")
        } else {
            None
        };
        out.push(if let Some(jogo) = outro.filter(|_| nada) {
            // Sem F1 porque se está a jogar outro jogo: não é um aviso.
            Check::new(
                "game",
                "Dados do jogo (telemetria)",
                Status::Unknown,
                format!("sem dados do F1 25: estás no {jogo}"),
            )
            .fix("Nada a fazer.")
        } else {
            game_check(h, o.telemetry_port)
        });
    }
    out.push(iracing_check(iracing));
    out.push(acc_check(acc));
    out.push(lmu_check(lmu));
    out.push(tcp_port_check(o.live_port));
    out.push(voice_check(o.voice_dir));
    out.push(cloud_check(o.cloud));
    out.push(gpu::gpu_check(gpu::read_gpus().as_deref()));
    out.push(if cfg!(windows) {
        webview2::webview2_check(webview2::read_version().as_deref())
    } else {
        Check::new(
            "webview2",
            "WebView2 (janela da app)",
            Status::Unknown,
            "só existe no Windows",
        )
        .fix("Nada a fazer.")
    });
    let audio = devices::read_audio();
    out.push(devices::audio_check(audio.as_ref()));
    out.push(devices::mic_check(audio.as_ref()));
    out.push(devices::wheel_check(devices::read_controllers().as_deref()));
    let porta = if o.telemetry_port == 0 {
        drivingai_telemetry_f1::DEFAULT_UDP_PORT
    } else {
        o.telemetry_port
    };
    out.push(devices::firewall_check(ouviu, porta));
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
        .filter(|n| *n >= 2_000)
        .max();
    match build {
        Some(b) if b >= 22_000 => Check::new("os", title, Status::Ok, detail),
        Some(_) => Check::new("os", title, Status::Fail, detail)
            .fix(
                "O LapsMate precisa do Windows 11. Se o PC for compatível, atualiza em \
                 Definições > Atualização e Segurança > Windows Update.",
            )
            .disables("app"),
        None => Check::new("os", title, Status::Warn, detail)
            .fix("Não consegui ler a versão do Windows. Confirma que é o Windows 11."),
    }
}

/// `cores` = núcleos físicos (se o sistema os disser); `threads` = processadores lógicos.
pub fn cpu_check(cores: Option<usize>, threads: usize, brand: Option<String>) -> Check {
    let brand = brand.unwrap_or_else(|| "processador".into());
    let detail = match cores {
        Some(c) => format!("{brand} ({c} núcleos, {threads} threads)"),
        None => format!("{brand} ({threads} threads)"),
    };
    if cores.unwrap_or(threads) >= 4 {
        Check::new("cpu", "Processador", Status::Ok, detail)
    } else {
        Check::new("cpu", "Processador", Status::Warn, detail).fix(
            "Com menos de 4 núcleos o jogo pode perder imagens. Fecha outras apps enquanto jogas.",
        )
    }
}

/// Uma casa decimal, com vírgula ("15,8").
fn decimal(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

pub fn ram_check(total: u64, available: u64) -> Check {
    let gb = |b: u64| b as f64 / 1024.0 / 1024.0 / 1024.0;
    // Decimais com vírgula, como se escreve em PT (a janela troca-a por ponto em EN-GB).
    let detail = format!(
        "{} GB no total, {} GB livres",
        decimal(gb(total)),
        decimal(gb(available))
    );
    if gb(total) >= MIN_RAM_GB - 0.5 {
        Check::new("ram", "Memória", Status::Ok, detail)
    } else {
        Check::new("ram", "Memória", Status::Warn, detail)
            .fix("Menos de 8 GB: fecha o browser e outras apps enquanto jogas.")
    }
}

/// Espaço livre no disco da pasta dos dados (o disco com o ponto de montagem mais longo
/// que contém a pasta). Só lê o espaço (não acorda discos externos).
pub fn disk_check(dir: &Path) -> Check {
    let kind = sysinfo::DiskRefreshKind::nothing().with_storage();
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list_specifics(kind) else {
        return Check::new(
            "disk",
            "Espaço em disco",
            Status::Warn,
            "Não consegui ler os discos.",
        )
        .fix("Confirma que há pelo menos 5 GB livres para gravações e clips.");
    };
    let dir = absolute_plain(dir);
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

/// O básico do PC para as regras dos clips (PLANO §4.27): núcleos físicos, memória total
/// (GB) e espaço livre no disco de `dir` (GB). `None` no que não se conseguiu ler.
pub fn pc_basico(dir: &Path) -> (Option<usize>, Option<f64>, Option<f64>) {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let (nucleos, ram) = match sysinfo::System::new() {
        Ok(mut sys) => {
            sys.refresh_memory();
            (
                sysinfo::System::physical_core_count().ok(),
                Some(sys.total_memory() as f64 / GB).filter(|g| *g > 0.0),
            )
        }
        Err(_) => (None, None),
    };
    let kind = sysinfo::DiskRefreshKind::nothing().with_storage();
    let disco = sysinfo::Disks::new_with_refreshed_list_specifics(kind)
        .ok()
        .and_then(|disks| {
            let dir = absolute_plain(dir);
            disks
                .iter()
                .filter(|d| dir.starts_with(d.mount_point()))
                .max_by_key(|d| d.mount_point().as_os_str().len())
                .map(|d| d.available_space() as f64 / GB)
        });
    (nucleos, ram, disco)
}

/// Memória livre agora, em bytes (`None` se não se conseguir ler).
pub fn memoria_livre() -> Option<u64> {
    let mut sys = sysinfo::System::new().ok()?;
    sys.refresh_memory();
    Some(sys.available_memory()).filter(|b| *b > 0)
}

/// Caminho absoluto sem o prefixo `\\?\` do Windows (que o `canonicalize` põe e que os
/// pontos de montagem `C:\` não têm).
pub fn absolute_plain(dir: &Path) -> std::path::PathBuf {
    let abs = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let text = abs.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => std::path::PathBuf::from(rest),
        _ => abs,
    }
}

pub fn disk_status(free_bytes: u64) -> Check {
    let gb = free_bytes as f64 / 1e9;
    let detail = format!("{} GB livres", decimal(gb));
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

/// A porta UDP da telemetria está livre. Também tenta em todas as interfaces
/// (`0.0.0.0`), porque no Windows outra app ligada aí pode partilhar a porta com uma
/// ligação em 127.0.0.1 e ficar sem os pacotes sem ninguém saber.
pub fn udp_port_check(port: u16) -> Check {
    let title = "Porta da telemetria";
    // Uma de cada vez (fechando logo a seguir): as duas ao mesmo tempo chocam entre si.
    let busy = UdpSocket::bind(("127.0.0.1", port))
        .map(drop)
        .and_then(|()| UdpSocket::bind(("0.0.0.0", port)).map(drop))
        .err();
    match busy {
        None => Check::new("udp", title, Status::Ok, format!("porta {port} livre")),
        Some(e) => Check::new(
            "udp",
            title,
            Status::Fail,
            format!("porta {port} ocupada ({e})"),
        )
        .fix(format!(
            "Outra app de telemetria (ex.: SimHub) está a usar a porta {port}. Fecha-a, ou \
                 escolhe outra porta no jogo e no LapsMate."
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
    /// Pacotes de F1 noutro formato (o jogo está configurado para 2024, 2025…).
    pub other_f1: u32,
    /// O formato da maioria desses, e o ano do jogo que os manda (os dois do cabeçalho).
    pub other: Option<(u16, u8)>,
    /// Quantos a mais do que os outros (a conta dos votos da maioria).
    votes: u32,
    /// Não deu para ouvir a porta (ocupada entre as duas verificações).
    pub bind_failed: bool,
}

/// Formatos UDP dos jogos de F1 da Codemasters/EA que fazem sentido.
fn plausible_f1_format(f: u16) -> bool {
    (2018..=2030).contains(&f)
}

impl Heard {
    /// Conta um datagrama que chegou à porta (só lê o cabeçalho).
    pub fn count(&mut self, datagram: &[u8]) {
        self.datagrams = self.datagrams.saturating_add(1);
        match parse_header(datagram) {
            Ok(h) if h.packet_format == PACKET_FORMAT_2026 => {
                self.good = self.good.saturating_add(1);
            }
            Ok(h) if plausible_f1_format(h.packet_format) && h.packet_id <= 16 => {
                self.other_f1 = self.other_f1.saturating_add(1);
                let this = Some((h.packet_format, h.game_year));
                if self.other == this {
                    self.votes = self.votes.saturating_add(1);
                } else if self.votes == 0 {
                    (self.other, self.votes) = (this, 1);
                } else {
                    self.votes -= 1;
                }
            }
            _ => {}
        }
    }

    /// O jogo está a enviar noutro formato, e qual: é o que chega em quase tudo. Um ou outro pacote
    /// perdido, de um lado ou do outro, não muda nada.
    pub fn wrong_format(&self) -> Option<WrongFormat> {
        let most = self.other_f1.saturating_mul(2) >= self.datagrams;
        let almost_no_good = self.good.saturating_mul(9) <= self.other_f1;
        let (format, year) = self.other.filter(|_| most && almost_no_good)?;
        Some(WrongFormat {
            format,
            old_game: OLD_GAMES.contains(&year).then_some(year),
        })
    }
}

/// Os jogos de F1 anteriores ao F1 25 que dizem o ano no cabeçalho. Fora daqui (0 nos eventos de botão
/// antes da corrida, ou os cabeçalhos mais antigos, que não o têm) não se sabe, e não se acusa o jogo.
const OLD_GAMES: std::ops::Range<u8> = 23..25;

/// O que chega à porta e o LapsMate não lê.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrongFormat {
    pub format: u16,
    /// Vem de um jogo anterior ao F1 25 (24: F1 24). Esse não tem o formato 2026, nem o Season Pack.
    pub old_game: Option<u8>,
}

impl WrongFormat {
    /// O que dizer a quem tem o jogo assim (PT-PT; as outras línguas estão em
    /// `docs/localizacao/textos-app.md`, `aviso.formato` e `aviso.jogoAntigo`). Os nomes do menu são os de
    /// `docs/GRAVAR-SESSAO.md`; por confirmar no jogo em cada língua.
    pub fn text(&self) -> String {
        match self.old_game {
            Some(year) => format!(
                "O LapsMate não lê o F1 {year}. Dos jogos de F1, só lê o F1 25, com o 2026 Season \
                 Pack e o formato UDP em 2026."
            ),
            None => format!(
                "O F1 25 está a enviar no formato {}. Muda para 2026 em Definições > Definições de \
                 telemetria > Formato UDP. Se 2026 não aparecer, falta o 2026 Season Pack.",
                self.format
            ),
        }
    }
}

/// Escuta a porta durante `wait` (ou até chegarem pacotes bons suficientes).
pub fn listen_for_game(port: u16, wait: Duration) -> Heard {
    let mut h = Heard::default();
    let Ok(sock) = UdpSocket::bind(("127.0.0.1", port)) else {
        h.bind_failed = true;
        return h;
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
    let mut buf = vec![0u8; 2048];
    let start = Instant::now();
    while start.elapsed() < wait && h.good < 20 {
        if let Ok((n, _)) = sock.recv_from(&mut buf) {
            h.count(&buf[..n]);
        }
    }
    h
}

pub fn game_check(h: Heard, port: u16) -> Check {
    let title = "Dados do jogo (telemetria)";
    // Indicações iguais às da ajuda; os nomes exatos do menu do F1 25 estão por confirmar.
    let steps = format!(
        "No jogo (nomes do menu por confirmar): Definições > Telemetria: UDP ligado, \
         IP 127.0.0.1, porta {port}, formato 2026, frequência 60 Hz."
    );
    if h.bind_failed {
        return Check::new("game", title, Status::Fail, format!("porta {port} ocupada"))
            .fix("Outra app ficou com a porta. Fecha-a e volta a verificar.")
            .disables("engenheiro ao vivo");
    }
    if let Some(w) = h.wrong_format() {
        return Check::new(
            "game",
            title,
            Status::Fail,
            format!("o jogo envia no formato {}", w.format),
        )
        .fix(w.text())
        .disables("engenheiro ao vivo");
    }
    if h.good > 0 {
        return Check::new(
            "game",
            title,
            Status::Ok,
            format!("{} pacotes no formato 2026", h.good),
        );
    }
    if h.datagrams > 0 {
        return Check::new(
            "game",
            title,
            Status::Warn,
            format!("{} pacotes que não são do F1 25", h.datagrams),
        )
        .fix(format!(
            "Há outra app ou outro jogo a enviar para esta porta. {steps}"
        ));
    }
    Check::new(
        "game",
        title,
        Status::Warn,
        "sem dados (o jogo está aberto?)",
    )
    .fix(format!("Abre o jogo e entra numa sessão. {steps}"))
}

/// iRacing: a memória partilhada do iRacing SDK (`None` fora do Windows). O iRacing não
/// precisa de configurar nada: o SDK está sempre ligado.
pub fn iracing_check(state: Option<SourceState>) -> Check {
    shm_game_check("iracing", "iRacing (telemetria)", "iRacing", state)
}

/// ACC: a memória partilhada da Kunos (`None` fora do Windows). Também sem configurar nada.
pub fn acc_check(state: Option<SourceState>) -> Check {
    shm_game_check("acc", "ACC (telemetria)", "ACC", state)
}

/// Le Mans Ultimate: a memória partilhada oficial do jogo (`LMU_Data`; `None` fora do
/// Windows). Ao contrário do iRacing e do ACC, segundo quem já a lê o LMU só a publica com
/// "Enable Plugins" ligado nas definições do jogo (⚠️ nome e sítio da opção a confirmar).
pub fn lmu_check(state: Option<SourceState>) -> Check {
    let c = shm_game_check(
        "lmu",
        "Le Mans Ultimate (telemetria)",
        "Le Mans Ultimate",
        state,
    );
    if state == Some(SourceState::Closed) {
        c.fix(
            "Nada a fazer. Se jogas Le Mans Ultimate, abre-o: o LapsMate liga-se sozinho. Se \
             não ligar, no jogo liga a opção dos plugins (Enable Plugins) e reinicia-o \
             (nome da opção por confirmar).",
        )
    } else {
        c
    }
}

/// Um jogo lido pela memória partilhada: verde a receber; fechado ou à espera não é aviso
/// (o piloto pode estar a jogar outro jogo).
fn shm_game_check(
    id: &'static str,
    title: &'static str,
    nome: &str,
    state: Option<SourceState>,
) -> Check {
    match state {
        None => Check::new(id, title, Status::Unknown, "só existe no Windows").fix("Nada a fazer."),
        Some(SourceState::Live) => Check::new(
            id,
            title,
            Status::Ok,
            format!("a receber dados do {nome}"),
        ),
        Some(SourceState::Waiting) => Check::new(
            id,
            title,
            Status::Unknown,
            format!("o {nome} está aberto, sem carro em pista"),
        )
        .fix("Entra num carro: o engenheiro começa quando saíres para a pista."),
        Some(SourceState::Closed) => Check::new(
            id,
            title,
            Status::Unknown,
            format!("o {nome} está fechado (só conta se jogas {nome})"),
        )
        .fix(format!(
            "Nada a fazer. Se jogas {nome}, abre-o: o LapsMate liga-se sozinho, sem configurar nada."
        )),
        Some(SourceState::Unsupported) => Check::new(
            id,
            title,
            Status::Fail,
            format!("versão do {nome} que o LapsMate ainda não conhece"),
        )
        .fix("Atualiza o LapsMate. Se já está atualizado, diz-nos em Reportar problema.")
        .disables(if id == "acc" {
            "engenheiro ao vivo no ACC"
        } else if id == "lmu" {
            "engenheiro ao vivo no Le Mans Ultimate"
        } else {
            "engenheiro ao vivo no iRacing"
        }),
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
        .fix(format!(
            "Fecha a app que usa a porta {port}. Na ferramenta de teste podes escolher \
                 outra com --ecra; a app do LapsMate escolhe outra sozinha."
        ))
        .disables("ecrã ao vivo nesta porta"),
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

/// Nome de servidor aceitável (só letras, algarismos, `.` e `-`; sem porta nem esquema).
fn valid_host(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 253
        && !h.starts_with(['.', '-'])
        && h.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

/// Ligação à cloud (debrief, setups, clips). Sem cloud, o engenheiro local funciona.
/// Só confirma que o servidor responde na porta 443 (não confirma o HTTPS); tudo, incluindo
/// a resolução do nome, num prazo de 3 s.
pub fn cloud_check(host: Option<&str>) -> Check {
    let title = "Ligação à cloud";
    let Some(host) = host else {
        return Check::new("cloud", title, Status::Ok, "ainda não configurada")
            .fix("Nada a fazer: o engenheiro no PC funciona sem internet.");
    };
    if !valid_host(host) {
        return Check::new("cloud", title, Status::Warn, "endereço da cloud inválido")
            .fix("Reinstala o LapsMate.");
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    let (tx, rx) = std::sync::mpsc::channel();
    let h = host.to_string();
    let _ = std::thread::Builder::new()
        .name("verificar-cloud".into())
        .spawn(move || {
            let addrs: Vec<SocketAddr> = (h.as_str(), 443)
                .to_socket_addrs()
                .map(|a| a.collect())
                .unwrap_or_default();
            let ok = addrs.iter().any(|a| {
                let left = deadline.saturating_duration_since(Instant::now());
                !left.is_zero() && TcpStream::connect_timeout(a, left).is_ok()
            });
            let _ = tx.send(ok);
        });
    let left = deadline.saturating_duration_since(Instant::now());
    if rx.recv_timeout(left).unwrap_or(false) {
        Check::new("cloud", title, Status::Ok, format!("{host} responde"))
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
