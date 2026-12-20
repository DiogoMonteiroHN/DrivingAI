//! Placa gráfica e codificador de vídeo (para os clips; PLANO §4.29 e "regras para PCs
//! fracos").
//!
//! No Windows lê, do registo das placas de vídeo, o nome e a memória de vídeo de cada
//! placa, através de um PowerShell (script constante, `-EncodedCommand`, caminho completo,
//! tempo limite). Sem código `unsafe`. A decisão (verde/amarelo/vermelho) é uma função
//! pura, testada em qualquer sistema.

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

impl Gpu {
    /// Adaptadores que não são uma placa a sério (ecrã básico, ambiente remoto, virtual).
    pub fn is_virtual(&self) -> bool {
        let n = self.name.to_lowercase();
        [
            "basic", "remote", "virtual", "hyper-v", "vmware", "parsec", "indirect",
        ]
        .iter()
        .any(|k| n.contains(k))
    }

    /// Codificador provável pelo fabricante. ⚠️ Pelo nome: placas muito antigas do mesmo
    /// fabricante podem não o ter (confirmar ao ligar os clips, no passo dos clips).
    pub fn encoder(&self) -> Encoder {
        let n = self.name.to_lowercase();
        if self.is_virtual() {
            Encoder::None
        } else if ["nvidia", "geforce", "quadro", "rtx", "gtx"]
            .iter()
            .any(|k| n.contains(k))
        {
            Encoder::Nvenc
        } else if ["amd", "radeon"].iter().any(|k| n.contains(k)) {
            Encoder::Amf
        } else if n.contains("intel") {
            Encoder::QuickSync
        } else {
            Encoder::None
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

/// A verificação: a melhor placa a sério (mais memória de vídeo) decide.
pub fn gpu_check(gpus: Option<&[Gpu]>) -> Check {
    const ID: &str = "gpu";
    const TITLE: &str = "Placa gráfica e codificador de vídeo (clips)";
    let Some(gpus) = gpus else {
        return Check::new(
            ID,
            TITLE,
            Status::Unknown,
            "não consegui ler as placas de vídeo",
        )
        .fix("Nada a fazer: os clips ficam desligados até se confirmar a placa.");
    };
    let best = gpus
        .iter()
        .filter(|g| !g.is_virtual())
        .max_by_key(|g| (g.encoder() != Encoder::None, g.vram_bytes.unwrap_or(0)));
    let Some(g) = best else {
        return Check::new(ID, TITLE, Status::Fail, "sem placa gráfica a sério (só ecrã básico)")
            .fix("Instala o controlador da placa gráfica (site da NVIDIA, AMD ou Intel). Sem ela, os clips ficam desligados.");
    };
    let gb = g.vram_bytes.map(|b| b as f64 / 1024.0 / 1024.0 / 1024.0);
    let enc = g.encoder();
    let detail = format!(
        "{}{}; codificador: {}",
        g.name,
        gb.map_or(String::new(), |gb| format!(
            ", {gb:.0} GB de memória de vídeo"
        )),
        enc.label()
    );
    if enc == Encoder::None {
        return Check::new(ID, TITLE, Status::Fail, detail)
            .fix("Esta placa não tem codificador de vídeo: os clips ficam desligados (o resto funciona).");
    }
    match gb {
        Some(gb) if gb < MIN_VRAM_GB - 0.25 => Check::new(ID, TITLE, Status::Warn, detail)
            .fix("PC fraco para clips: ficam desligados por defeito; podes ligá-los em modo leve."),
        _ => Check::new(ID, TITLE, Status::Ok, detail),
    }
}

/// Script do PowerShell (constante): nome e memória de vídeo de cada placa, do registo.
pub const GPU_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
try { [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false } catch { }
$k = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
Get-ChildItem $k | ForEach-Object {
  $p = Get-ItemProperty $_.PSPath
  if ($p.DriverDesc) {
    $m = $p.'HardwareInformation.qwMemorySize'
    if ($m -isnot [long] -and $m -isnot [int] -and $m -isnot [uint64]) { $m = '' }
    [Console]::Out.WriteLine(($p.DriverDesc -replace '\|', ' ') + '|' + [string]$m)
  }
}
"#;

/// Lê as placas (só no Windows; noutros sistemas `None`).
pub fn read_gpus() -> Option<Vec<Gpu>> {
    #[cfg(windows)]
    {
        crate::powershell::run(GPU_SCRIPT, std::time::Duration::from_secs(10))
            .map(|t| parse_gpus(&t))
    }
    #[cfg(not(windows))]
    {
        None
    }
}
