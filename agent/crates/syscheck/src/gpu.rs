//! Placa gráfica e codificador de vídeo (para os clips; PLANO §4.29 e "regras para PCs
//! fracos").
//!
//! No Windows lê as placas **ligadas** (`Win32_VideoController`) e, para cada uma, a
//! memória de vídeo no registo do controlador dela, através de um PowerShell (script
//! constante, `-EncodedCommand`, caminho completo, tempo limite). Lê-se uma vez por
//! execução da app (o resultado fica guardado). Sem código `unsafe`. A decisão
//! (verde/amarelo/por verificar) é uma função pura, testada em qualquer sistema.
//!
//! Só os clips dependem disto: uma placa fraca ou sem codificador desliga os clips
//! (amarelo), nunca o resto da app.

use std::sync::Mutex;

use crate::{Check, Status};

/// Placa com menos memória de vídeo do que isto: PC fraco (clips desligados por defeito).
pub const MIN_VRAM_GB: f64 = 4.0;
/// Nome mais comprido que se guarda (o resto é cortado).
const MAX_NAME: usize = 100;
/// Placas que se leem no máximo (um PC normal tem 1 ou 2).
const MAX_GPUS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gpu {
    pub name: String,
    pub vram_bytes: Option<u64>,
}

/// Codificador de vídeo da placa (o que grava os clips sem pesar no processador).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoder {
    Nvenc,
    Amf,
    QuickSync,
    None,
}

impl Encoder {
    pub fn label(self) -> &'static str {
        match self {
            Encoder::Nvenc => "NVENC",
            Encoder::Amf => "AMF",
            Encoder::QuickSync => "Quick Sync",
            Encoder::None => "nenhum",
        }
    }
}

/// Placas conhecidas sem codificador, apesar da marca (GP108 sem NVENC, Fermi; Radeon
/// anteriores ao VCE; Intel anteriores ao Quick Sync).
const NO_ENCODER: [&str; 14] = [
    "gt 1030",
    "mx110",
    "mx130",
    "mx150",
    "mx230",
    "mx250",
    "mx330",
    "mx350",
    "geforce 4",
    "radeon hd 5",
    "radeon hd 6",
    "ati ",
    "g41",
    "gma",
];

impl Gpu {
    /// Adaptadores que não são uma placa a sério (ecrã básico, ambiente remoto, virtual).
    pub fn is_virtual(&self) -> bool {
        let n = self.name.to_lowercase();
        [
            "basic",
            "remote",
            "virtual",
            "hyper-v",
            "vmware",
            "parsec",
            "indirect",
            "citrix",
            "spacedesk",
            "displaylink",
            "idd",
        ]
        .iter()
        .any(|k| n.contains(k))
    }

    /// Codificador provável pelo fabricante e modelo. ⚠️ Pelo nome: confirmar no passo dos
    /// clips, com a API do codificador.
    pub fn encoder(&self) -> Encoder {
        let n = self.name.to_lowercase();
        if self.is_virtual() || NO_ENCODER.iter().any(|k| n.contains(k)) {
            Encoder::None
        } else if n.contains("nvidia") || n.contains("geforce") || n.contains("quadro") {
            Encoder::Nvenc
        } else if n.contains("amd") || n.contains("radeon") {
            Encoder::Amf
        } else if n.contains("intel") {
            Encoder::QuickSync
        } else {
            Encoder::None
        }
    }

    /// Placa dedicada (prioridade num portátil com duas placas).
    fn discrete(&self) -> bool {
        let n = self.name.to_lowercase();
        match self.encoder() {
            Encoder::Nvenc => true,
            // "AMD Radeon(TM) Graphics" / "Vega" sem RX: a integrada dos Ryzen.
            Encoder::Amf => n.contains(" rx ") || n.contains("rx ") || n.contains("pro w"),
            Encoder::QuickSync => n.contains("arc"),
            Encoder::None => false,
        }
    }
}

/// Lê a saída do script: uma placa por linha, `nome|bytes` (bytes pode faltar).
pub fn parse_gpus(text: &str) -> Vec<Gpu> {
    text.lines()
        .filter_map(|line| {
            let (name, mem) = line.rsplit_once('|').unwrap_or((line, ""));
            let name: String = name
                .chars()
                .filter(|c| !c.is_control())
                .take(MAX_NAME)
                .collect();
            let name = name.trim().to_string();
            if name.is_empty() {
                return None;
            }
            let vram_bytes = mem.trim().parse::<u64>().ok().filter(|b| *b > 0);
            Some(Gpu { name, vram_bytes })
        })
        .take(MAX_GPUS)
        .collect()
}

fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1024.0 / 1024.0;
    if mb < 1024.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{:.0} GB", mb / 1024.0)
    }
}

/// A verificação: a melhor placa a sério decide (com codificador, dedicada, mais memória).
pub fn gpu_check(gpus: Option<&[Gpu]>) -> Check {
    const ID: &str = "gpu";
    const TITLE: &str = "Placa gráfica e codificador de vídeo (clips)";
    let unknown = || {
        Check::new(
            ID,
            TITLE,
            Status::Unknown,
            "não consegui ler as placas de vídeo",
        )
        .fix("Os clips ficam desligados até se confirmar a placa (não tens de fazer nada).")
        .disables("clips")
    };
    // Sem resposta, ou resposta vazia (antivírus, PowerShell bloqueado): não sabemos.
    let Some(gpus) = gpus.filter(|g| !g.is_empty()) else {
        return unknown();
    };
    let best = gpus.iter().filter(|g| !g.is_virtual()).max_by_key(|g| {
        (
            g.encoder() != Encoder::None,
            g.discrete(),
            g.vram_bytes.unwrap_or(0),
        )
    });
    let Some(g) = best else {
        return Check::new(ID, TITLE, Status::Warn, "só o ecrã básico do Windows")
            .fix("Instala o controlador da placa gráfica (site da NVIDIA, AMD ou Intel). Até lá, os clips ficam desligados (o resto funciona).")
            .disables("clips");
    };
    let enc = g.encoder();
    let detail = format!(
        "{}{}; codificador: {}",
        g.name,
        g.vram_bytes.map_or(String::new(), |b| format!(
            ", {} de memória de vídeo",
            size(b)
        )),
        enc.label()
    );
    if enc == Encoder::None {
        return Check::new(ID, TITLE, Status::Warn, detail)
            .fix("Esta placa não tem codificador de vídeo: os clips ficam desligados (o resto funciona).")
            .disables("clips");
    }
    match g.vram_bytes.map(|b| b as f64 / 1024.0 / 1024.0 / 1024.0) {
        Some(gb) if gb >= MIN_VRAM_GB - 0.25 => Check::new(ID, TITLE, Status::Ok, detail),
        Some(_) => Check::new(ID, TITLE, Status::Warn, detail)
            .fix("PC fraco para clips: ficam desligados por defeito; podes ligá-los em modo leve."),
        None => Check::new(ID, TITLE, Status::Warn, format!("{detail}; memória de vídeo desconhecida"))
            .fix("Clips desligados por defeito até se saber a memória de vídeo; podes ligá-los em modo leve."),
    }
}

/// Script do PowerShell (constante): para cada placa ligada, o nome e a memória de vídeo
/// do registo do controlador dela (`qwMemorySize`; nos controladores antigos `MemorySize`).
pub const GPU_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
try { [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false } catch { }
$class = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\'
foreach ($v in Get-CimInstance Win32_VideoController) {
  $m = ''
  $drv = (Get-ItemProperty ('HKLM:\SYSTEM\CurrentControlSet\Enum\' + $v.PNPDeviceID)).Driver
  if ($drv) {
    $p = Get-ItemProperty ($class + $drv)
    $q = $p.'HardwareInformation.qwMemorySize'
    $d = $p.'HardwareInformation.MemorySize'
    if ($q -is [long]) { $m = [string]$q }
    elseif ($d -is [int]) { $m = [string][BitConverter]::ToUInt32([BitConverter]::GetBytes($d), 0) }
    elseif ($d -is [byte[]] -and $d.Length -ge 4) { $m = [string][BitConverter]::ToUInt32($d, 0) }
  }
  [Console]::Out.WriteLine(([string]$v.Name -replace '[\r\n|]', ' ') + '|' + $m)
}
"#;

/// Lê as placas (só no Windows; noutros sistemas `None`). Uma leitura boa fica guardada
/// (as placas não mudam com a app aberta); uma falha volta a ser tentada na próxima vez.
pub fn read_gpus() -> Option<Vec<Gpu>> {
    static CACHE: Mutex<Option<Vec<Gpu>>> = Mutex::new(None);
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if cache.is_none() {
        #[cfg(windows)]
        {
            *cache = crate::powershell::run(GPU_SCRIPT, std::time::Duration::from_secs(15))
                .map(|t| parse_gpus(&t))
                .filter(|g| !g.is_empty());
        }
    }
    cache.clone()
}
