//! Regras para PCs fracos (PLANO §4.27): se os clips se podem ligar e em que modo.
//! Os limites estão ⚠️ por afinar no teste final.

use crate::Modo;

/// Memória de vídeo mínima para o modo normal (GB).
pub const MIN_VRAM_GB: f64 = 4.0;
/// Núcleos mínimos para o modo normal.
pub const MIN_NUCLEOS: usize = 4;
/// Memória mínima para o modo normal (GB).
pub const MIN_RAM_GB: f64 = 8.0;
/// Espaço livre mínimo no disco para guardar clips (GB).
pub const MIN_DISCO_GB: f64 = 5.0;

/// O que se sabe do PC (`None`: não se conseguiu ler).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pc {
    pub windows: bool,
    /// A placa tem codificador de vídeo (NVENC, AMF, Quick Sync).
    pub codificador: Option<bool>,
    pub vram_gb: Option<f64>,
    pub nucleos: Option<usize>,
    pub ram_gb: Option<f64>,
    pub disco_livre_gb: Option<f64>,
}

/// Que clips este PC pode ter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elegibilidade {
    /// Não se podem ligar (o motivo é para o piloto).
    Nao(Motivo),
    /// Só no modo leve (PC fraco).
    SoLeve,
    /// Normal ou leve.
    Todos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    SoWindows,
    /// Sem codificador de vídeo na placa: seria o processador a codificar e pesaria no jogo.
    SemCodificador,
    /// Ainda não se sabe se a placa tem codificador.
    PlacaPorVerificar,
    /// Pouco espaço no disco.
    Disco,
}

pub fn elegibilidade(pc: &Pc) -> Elegibilidade {
    if !pc.windows {
        return Elegibilidade::Nao(Motivo::SoWindows);
    }
    match pc.codificador {
        Some(false) => return Elegibilidade::Nao(Motivo::SemCodificador),
        None => return Elegibilidade::Nao(Motivo::PlacaPorVerificar),
        Some(true) => {}
    }
    if pc.disco_livre_gb.is_some_and(|g| g < MIN_DISCO_GB) {
        return Elegibilidade::Nao(Motivo::Disco);
    }
    // Desconhecido conta como fraco (o mais prudente).
    let fraco = pc.vram_gb.is_none_or(|g| g < MIN_VRAM_GB)
        || pc.nucleos.is_none_or(|n| n < MIN_NUCLEOS)
        || pc.ram_gb.is_none_or(|g| g < MIN_RAM_GB);
    if fraco {
        Elegibilidade::SoLeve
    } else {
        Elegibilidade::Todos
    }
}

/// O modo a usar: o que o piloto escolheu, limitado pelo PC. `None`: desligados.
pub fn modo_efetivo(ligado: bool, escolhido: Modo, e: Elegibilidade) -> Option<Modo> {
    if !ligado {
        return None;
    }
    match e {
        Elegibilidade::Nao(_) => None,
        Elegibilidade::SoLeve => Some(Modo::Leve),
        Elegibilidade::Todos => Some(escolhido),
    }
}
