//! Bloqueio, patinagem e subviragem por curva ([`drivingai_engineer::grip`]). Só mede: vai tudo para
//! a sombra ([`crate::Pipeline::para_sombra`]). Por ligar: é o passo P5.

use super::Conselheiro;

#[derive(Debug, Default)]
pub(crate) struct Aderencia;

impl Conselheiro for Aderencia {}
