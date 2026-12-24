//! Condições da pista no ACC para o painel do ecrã ao vivo: temperaturas, chuva, piso e
//! vento, da documentação da memória partilhada. O que não veio (tudo a zero) fica `None`.
//!
//! O vento é `windSpeed`, em m/s. `windDirection` (radianos) não se usa: a documentação não
//! diz se é de onde vem ou para onde sopra.

use drivingai_telemetry_f1::{Ambiente, Piso};

use crate::layout::{Graphics, Physics};

/// `ACC_TRACK_GRIP_STATUS` → piso. "Greasy" (3) não é seco nem molhado: não se diz.
pub fn piso(grip: i32) -> Option<Piso> {
    match grip {
        0..=2 => Some(Piso::Seco),
        4 => Some(Piso::Humido),
        5 => Some(Piso::Molhado),
        6 => Some(Piso::MuitoMolhado),
        _ => None,
    }
}

pub fn ambiente(session_uid: u64, p: &Physics, g: &Graphics) -> Ambiente {
    // As duas temperaturas exatamente a zero: o jogo ainda não as escreveu.
    let ha_temperaturas = p.air_temp != 0.0 || p.road_temp != 0.0;
    Ambiente {
        session_uid,
        piso: piso(g.track_grip),
        chuva: Some(g.rain_intensity > 0),
        pista_c: ha_temperaturas.then_some(p.road_temp),
        ar_c: ha_temperaturas.then_some(p.air_temp),
        // Zero exato não se distingue de "o jogo não o escreveu".
        vento_ms: Some(g.wind_speed).filter(|&v| v > 0.0),
    }
}
