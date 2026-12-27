//! A bateria em corrida: Overtake, modo esquecido e retas onde ela acaba
//! ([`drivingai_engineer::energy`]). Por ligar: é o passo P3.

use super::Conselheiro;

#[derive(Debug, Default)]
pub(crate) struct Energia;

impl Conselheiro for Energia {}
