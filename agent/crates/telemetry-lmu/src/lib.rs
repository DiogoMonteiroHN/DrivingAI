//! Telemetria do **Le Mans Ultimate** pela memória partilhada oficial do próprio jogo
//! (`LMU_Data`, desde a versão 1.2 do LMU; formato no `SharedMemoryInterface.hpp` que a
//! Studio 397 publica com o jogo, na pasta `Support\SharedMemoryInterface`).
//!
//! Regra absoluta do projeto: só se lê o que o jogo publica para isso. Nunca se lê a memória
//! do processo do jogo nem se injeta código. **Não se usa** o plugin de terceiros
//! `rFactor2SharedMemoryMapPlugin` (uma DLL carregada pelo jogo): só a memória que o LMU
//! cria sozinho.
//!
//! ```text
//! memória partilhada LMU_Data (Windows) → layout::Sample (pontuação + telemetria do piloto)
//!                                       → translate::Translator → Packet do telemetry-f1 → pipeline
//! ```
//! Só a abertura da memória é do Windows (crate `drivingai-shm`); o resto corre e testa-se em
//! qualquer sistema com memórias de exemplo **sintéticas**, construídas a partir do formato
//! publicado (nada aqui é uma gravação do jogo real).

pub mod ambiente;
pub mod layout;
mod source;
pub mod translate;

pub use drivingai_shm::SourceState;
pub use source::{LmuSource, Poll};
pub use translate::{Identity, Translator};

#[cfg(test)]
mod tests;
