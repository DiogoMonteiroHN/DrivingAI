//! Condições da pista no iRacing para o painel do ecrã ao vivo, das variáveis do SDK:
//! `TrackTempCrew` e `AirTemp` (°C), `TrackWetness`, `Precipitation` (%) e `WindVel` (m/s, na
//! linha de meta). Uma variável que não existe nessa versão do simulador fica `None`.
//!
//! `WindDir` (radianos) não se usa: o SDK não diz se é de onde vem ou para onde sopra.

use drivingai_telemetry_f1::{Ambiente, Piso};

use crate::irsdk::Frame;

/// `irsdk_TrackWetness`: 1 seca, 2 quase seca, 3 muito pouco molhada, 4 pouco molhada,
/// 5 molhada, 6 muito molhada, 7 extremamente molhada (0 desconhecido).
pub fn piso(wetness: i32) -> Option<Piso> {
    match wetness {
        1 | 2 => Some(Piso::Seco),
        3 | 4 => Some(Piso::Humido),
        5 => Some(Piso::Molhado),
        6 | 7 => Some(Piso::MuitoMolhado),
        _ => None,
    }
}

pub fn ambiente(session_uid: u64, f: &Frame<'_>) -> Ambiente {
    Ambiente {
        session_uid,
        piso: f.i32("TrackWetness").and_then(piso),
        chuva: f.f32("Precipitation").map(|p| p > 0.0),
        pista_c: f.f32("TrackTempCrew").or_else(|| f.f32("TrackTemp")),
        ar_c: f.f32("AirTemp"),
        vento_ms: f.f32("WindVel"),
    }
}
