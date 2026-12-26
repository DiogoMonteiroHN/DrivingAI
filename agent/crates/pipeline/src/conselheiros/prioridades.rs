//! As prioridades do stint: uma ou duas curvas onde o piloto perde tempo de forma repetida
//! ([`drivingai_engineer::priorities`]). Por ligar: é o passo P1.

use super::Conselheiro;

#[derive(Debug, Default)]
pub(crate) struct Prioridades;

impl Conselheiro for Prioridades {}
