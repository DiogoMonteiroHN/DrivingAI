//! Ecrã ao vivo (passo 9): servidor só local (127.0.0.1) por defeito, página leve com
//! Canvas 2D (sem GPU), 20–30 atualizações por segundo. Modo tablet/telemóvel na rede
//! local só se ligado à mão, com código de emparelhamento.

pub mod aviso;
pub mod osm;
pub mod painel;
pub mod server;
pub mod snapshot;

pub use aviso::{Aviso, FormatoErrado, SemOuvido};
pub use painel::Painel;
pub use server::{LiveConfig, LiveHub, LiveServer};
pub use snapshot::{LiveSnapshot, SectorColor, TeamEntry, TrackMap};

/// Atualizações por segundo enviadas ao ecrã ao vivo por defeito (20–30 Hz, sem GPU).
pub const DEFAULT_LIVE_HZ: u32 = 25;
