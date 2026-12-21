//! Ouvir o piloto (passo 8, parte 2): o piloto segura o botão do volante, fala, larga, e o
//! engenheiro responde.
//!
//! - **Microfone** ([`mic`]): só abre enquanto o botão está carregado e fecha logo ao largar
//!   (ou se o botão ficar preso). O som fica só na memória, nunca no disco, e é apagado
//!   depois de reconhecido.
//! - **Reconhecimento local** ([`recognizer`]): Whisper (whisper.cpp) no PC, modelo *tiny*
//!   multilíngue quantizado (≈ 31 MB), só CPU e com 2 threads. Corre só depois de o piloto
//!   largar o botão (nunca enquanto conduz sem falar) e o modelo só fica em memória enquanto
//!   é usado (carrega enquanto o piloto fala e sai logo depois da resposta). Nenhum áudio
//!   vai para a cloud.
//! - **Modelo** ([`model`]): descarregado uma vez (HTTPS) e conferido por SHA-256 antes de
//!   ser usado; um ficheiro diferente nunca é carregado.
//! - **Ouvinte** ([`listener`]): junta tudo numa thread à parte, para o ciclo da telemetria
//!   nunca esperar pelo reconhecimento.

pub mod listener;
pub mod mic;
pub mod model;
pub mod recognizer;
pub mod resample;

pub use listener::{Heard, Listener};
pub use mic::{Audio, MicError, Recording};
pub use model::{MODEL, ModelFile};
pub use recognizer::{Recognizer, SttError};

/// Taxa de amostragem que o Whisper espera (mono).
pub const SAMPLE_RATE: u32 = 16_000;

/// Fala mais longa que se guarda (o botão preso mais de 20 s deixa de ouvir, como em
/// `drivingai_engineer::ptt::MAX_HOLD_MS`).
pub const MAX_SECS: u32 = 20;

/// Menos do que isto de som não é uma pergunta (um toque no botão é "repete").
pub const MIN_SECS: f32 = 0.3;
