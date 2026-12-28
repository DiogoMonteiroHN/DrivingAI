//! Quanto o próprio LapsMate gasta (PLANO: "Orçamento do agente (bloqueia releases):
//! CPU médio < 1 %, RAM < 100 MB").
//!
//! A app lê o seu processo a cada poucos segundos (barato: só este processo, só CPU e
//! memória), guarda a média e o pico, mostra-os na janela e regista quando passa do
//! orçamento. A CPU é em % de um núcleo dividida pelo número de núcleos lógicos, como o
//! Gestor de Tarefas do Windows a mostra.
//!
//! Mede **só o processo do LapsMate**: a janela (WebView2) corre noutros processos
//! (`msedgewebview2.exe`) e não entra nesta conta. A memória é o conjunto de trabalho
//! (inclui páginas partilhadas).
//!
//! O reconhecimento de voz também é outro processo (ver `drivingai_stt::helper`) e não entra no
//! orçamento, mas a memória dele lê-se à parte e a janela mostra-a. Durante a corrida, para quem fala
//! com o engenheiro, são cerca de 110 MB, mais os 415 MB do ficheiro do modelo, que o sistema pode
//! recuperar. O limite de 100 MB é o do agente; este processo passa-o por pouco e foi aceite pelo Diogo a
//! 28/12/2026 (ver `docs/PLANO.md`). Medido em Linux, falta confirmar no Windows.

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// Orçamento de CPU médio (% do PC inteiro).
pub const BUDGET_CPU_PCT: f32 = 1.0;
/// Orçamento de memória (MB).
pub const BUDGET_RAM_MB: f32 = 100.0;
/// Amostras guardadas para a média (com uma amostra a cada 5 s: os últimos 5 minutos).
const WINDOW: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PerfStats {
    /// CPU média e de pico na janela (% do PC inteiro).
    pub cpu_avg_pct: f32,
    pub cpu_peak_pct: f32,
    /// Memória agora (MB).
    pub ram_mb: f32,
    pub samples: usize,
    /// Memória agora do processo que reconhece a voz (MB), se existir. Fora do orçamento.
    pub voice_mb: Option<f32>,
}

impl PerfStats {
    /// Dentro do orçamento? (Média, não pico: um arranque ou um "Verificar agora" pode
    /// subir um instante.)
    pub fn within_budget(&self) -> bool {
        self.cpu_avg_pct < BUDGET_CPU_PCT && self.ram_mb < BUDGET_RAM_MB
    }

    /// Texto curto para a janela ("CPU 0,3 % · 48 MB").
    pub fn label(&self) -> String {
        format!("CPU {:.1} % · {:.0} MB", self.cpu_avg_pct, self.ram_mb).replace('.', ",")
    }
}

/// Média e pico de uma série de amostras (função pura, testada).
pub fn summarize(cpu: &[f32], ram_mb: f32) -> PerfStats {
    let ok: Vec<f32> = cpu
        .iter()
        .copied()
        .filter(|c| c.is_finite() && *c >= 0.0)
        .collect();
    let n = ok.len();
    PerfStats {
        cpu_avg_pct: if n == 0 {
            0.0
        } else {
            ok.iter().sum::<f32>() / n as f32
        },
        cpu_peak_pct: ok.iter().copied().fold(0.0, f32::max),
        ram_mb: if ram_mb.is_finite() {
            ram_mb.max(0.0)
        } else {
            0.0
        },
        samples: n,
        voice_mb: None,
    }
}

fn mb(bytes: u64) -> f32 {
    bytes as f32 / 1024.0 / 1024.0
}

pub struct SelfMonitor {
    sys: System,
    pid: Pid,
    cores: f32,
    cpu: std::collections::VecDeque<f32>,
    ram_mb: f32,
    last: Option<std::time::Instant>,
}

impl SelfMonitor {
    /// `None` se o sistema não deixar ler o próprio processo.
    pub fn new() -> Option<Self> {
        let pid = sysinfo::get_current_pid().ok()?;
        let mut sys = System::new().ok()?;
        sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
        let cores = sys.cpus().len().max(1) as f32;
        let mut m = Self {
            sys,
            pid,
            cores,
            cpu: std::collections::VecDeque::with_capacity(WINDOW),
            ram_mb: 0.0,
            last: None,
        };
        // No Windows a primeira leitura de um processo não guarda referência: são precisas
        // duas, com pelo menos 200 ms entre elas, antes de a CPU valer alguma coisa.
        m.refresh();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        m.refresh();
        m.cpu.clear();
        m.last = Some(std::time::Instant::now());
        Some(m)
    }

    /// Lê o processo agora (chamar a cada poucos segundos) e devolve o resumo. `voice`: o número do
    /// processo do reconhecimento de voz, se houver.
    pub fn sample(&mut self, voice: Option<u32>) -> PerfStats {
        // Leituras muito juntas repetiriam o valor anterior (o sysinfo não recalcula).
        if self
            .last
            .is_none_or(|t| t.elapsed() >= sysinfo::MINIMUM_CPU_UPDATE_INTERVAL)
        {
            self.refresh();
            self.last = Some(std::time::Instant::now());
        }
        PerfStats {
            voice_mb: voice.and_then(|id| self.child_mb(Pid::from_u32(id))),
            ..self.stats()
        }
    }

    /// Memória (MB) de um processo que esta app arrancou. `None` se já acabou, ou se o número já é de outro.
    fn child_mb(&mut self, pid: Pid) -> Option<f32> {
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            ProcessRefreshKind::nothing().with_memory(),
        );
        let p = self.sys.process(pid)?;
        (p.parent() == Some(self.pid)).then(|| mb(p.memory()))
    }

    fn refresh(&mut self) {
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[self.pid]),
            false,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        if let Some(p) = self.sys.process(self.pid) {
            if self.cpu.len() == WINDOW {
                self.cpu.pop_front();
            }
            self.cpu.push_back(p.cpu_usage() / self.cores);
            self.ram_mb = mb(p.memory());
        }
    }

    pub fn stats(&self) -> PerfStats {
        let cpu: Vec<f32> = self.cpu.iter().copied().collect();
        summarize(&cpu, self.ram_mb)
    }
}
