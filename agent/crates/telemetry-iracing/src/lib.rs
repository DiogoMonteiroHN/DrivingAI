//! Telemetria do **iRacing** pela memória partilhada oficial do iRacing SDK (irsdk).
//!
//! Regra absoluta do projeto: só se lê o que o simulador publica para isso (a memória
//! partilhada `Local\IRSDKMemMapFileName` do SDK). Nunca se lê a memória do processo do jogo
//! nem se injeta código.
//!
//! ```text
//! memória partilhada (Windows) → irsdk::Snapshot → Frame + SessionInfo
//!                              → translate::Translator → Packet do telemetry-f1 → pipeline
//! ```
//! A abertura da memória é a única parte do Windows (crate `drivingai-shm`, atrás de
//! `cfg(windows)`); o formato, o YAML e a tradução correm em qualquer sistema e testam-se com
//! bytes de exemplo construídos a partir da documentação do SDK.

pub mod ambiente;
pub mod irsdk;
pub mod session_info;
mod source;
pub mod translate;

pub use session_info::SessionInfo;
pub use source::{IracingSource, Poll, SourceState};
pub use translate::{Identity, Translator};

/// Nome da memória partilhada do iRacing SDK (`IRSDK_MEMMAPFILENAME`).
pub const MEMMAP_NAME: &str = "Local\\IRSDKMemMapFileName";
/// Evento que o simulador assinala a cada amostra nova (`IRSDK_DATAVALIDEVENTNAME`).
pub const DATA_VALID_EVENT: &str = "Local\\IRSDKDataValidEvent";

#[cfg(test)]
mod tests;
#[cfg(test)]
mod testutil;
