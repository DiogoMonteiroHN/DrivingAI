//! Os extras da volta (0.2.3): o que a app grava além da volta normal, para o site mostrar depois.
//!
//! O contrato é o `docs/formatos/EXTRAS-DA-VOLTA.md`: canais do carro do piloto por distância,
//! traçado dos rivais, linha do carro por volta e quadro dos concorrentes por sessão. Aqui está o
//! formato do ficheiro ([`formato`]) e quem o enche ([`Gravador`]); a fila em disco e o envio são
//! do `drivingai-cloud`.
//!
//! Regra: o que o jogo não deu fica ausente, nunca a zero. E de uma pessoa nunca se guarda nome,
//! número nem id: só o índice do carro e a equipa.

mod carro;
pub mod formato;
mod gravador;
mod piloto;
mod quadro;
mod rivais;

pub use carro::{LinhaCarro, MAX_JSON as MAX_JSON_CARRO};
pub use gravador::{ExtrasVolta, Gravador};
pub use quadro::{MAX_JSON as MAX_JSON_QUADRO, Quadro};
