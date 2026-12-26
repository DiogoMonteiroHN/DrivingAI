//! Pneus e combustível ao longo do stint: onde levantar o pé, e quando já chega
//! ([`drivingai_engineer::fuel_lift`]). Por ligar: é o passo P4. O que já se diz hoje está em
//! [`crate::especialistas`].

use super::Conselheiro;

#[derive(Debug, Default)]
pub(crate) struct Pneus;

impl Conselheiro for Pneus {}
