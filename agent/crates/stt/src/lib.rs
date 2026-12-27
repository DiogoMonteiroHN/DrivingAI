//! Ouvir o piloto (passo 8, parte 2): o piloto segura o botão do volante, fala, larga, e o
//! engenheiro responde.
//!
//! - **Microfone** ([`mic`]): só abre enquanto o botão está carregado e fecha logo ao largar
//!   (ou se o botão ficar preso). O som fica só na memória, nunca no disco, e é apagado
//!   depois de reconhecido.
//! - **Reconhecimento local** ([`recognizer`]): Parakeet da NVIDIA (transcribe.cpp) no PC, só
//!   CPU e com 2 threads. Corre só depois de o piloto largar o botão. Nenhum áudio vai para a
//!   cloud.
//! - **Processo à parte** ([`helper`]): a biblioteca nativa corre fora da app, com prioridade
//!   baixa. Se ela falhar, o engenheiro continua.
//! - **Modelo** ([`model`]): 485 MB, descarregados uma vez (HTTPS) e conferidos por SHA-256 antes
//!   de serem usados; um ficheiro diferente nunca é carregado.
//! - **Processador** ([`cpu`]): se não tiver as instruções de que a biblioteca precisa, nem se
//!   chama.
//! - **Ouvinte** ([`listener`]): junta tudo numa thread à parte, para o ciclo da telemetria
//!   nunca esperar pelo reconhecimento.

pub mod cpu;
pub mod helper;
pub mod listener;
pub mod mic;
pub mod model;
pub mod recognizer;
pub mod resample;

pub use helper::Launch;
pub use listener::{Heard, Listener};
pub use mic::{Audio, MicError, Recording};
pub use model::{MODEL, ModelFile, Verified};
pub use recognizer::{Recognizer, SttError};

/// Taxa de amostragem que o modelo espera (mono).
pub const SAMPLE_RATE: u32 = 16_000;

/// Fala mais longa que se guarda (o botão preso mais de 20 s deixa de ouvir, como em
/// `drivingai_engineer::ptt::MAX_HOLD_MS`).
pub const MAX_SECS: u32 = 20;

/// Menos do que isto de som não é uma pergunta (um toque no botão é "repete").
pub const MIN_SECS: f32 = 0.3;
