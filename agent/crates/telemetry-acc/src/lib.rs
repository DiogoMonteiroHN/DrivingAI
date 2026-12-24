//! Telemetria do **Assetto Corsa Competizione** pela memória partilhada oficial da Kunos
//! (`Local\acpmf_physics`, `Local\acpmf_graphics`, `Local\acpmf_static`).
//!
//! Regra absoluta do projeto: só se lê o que o jogo publica para isso. Nunca se lê a memória
//! do processo do jogo nem se injeta código. (O ACC tem também a "Broadcasting API" por UDP,
//! com os outros carros; não é precisa para o engenheiro do piloto e fica para depois.)
//!
//! ```text
//! memória partilhada (Windows) → layout (Physics, Graphics, Static)
//!                              → translate::Translator → Packet do telemetry-f1 → pipeline
//! ```
//! Só a abertura da memória é do Windows (crate `drivingai-shm`); o resto corre e testa-se em
//! qualquer sistema com páginas de exemplo construídas a partir da documentação oficial.

pub mod ambiente;
pub mod layout;
mod source;
pub mod translate;

pub use drivingai_shm::SourceState;
pub use source::{AccSource, Poll};
pub use translate::{Identity, Translator};

#[cfg(test)]
mod tests;
