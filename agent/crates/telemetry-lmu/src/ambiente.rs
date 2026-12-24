//! Condições da pista no LMU para o painel do ecrã ao vivo: temperaturas, chuva e água na
//! pista, de `ScoringInfoV01`.
//!
//! **Sem vento, por agora:** o LMU publica `mWind` (três `double`, logo a seguir a
//! `mTrackTemp`), mas o cabeçalho oficial só diz "wind speed", sem unidade nem referência da
//! direção. Mostrar um número com a unidade adivinhada seria inventar: fica para quando se
//! confirmar no jogo.

use drivingai_telemetry_f1::{Ambiente, Piso};

use crate::layout::ScoringInfo;

/// Água média no traçado (0–1) → piso, com os limiares de [`crate::translate::weather`]
/// (nossos, a afinar no jogo).
pub fn piso(agua: f64) -> Piso {
    if agua >= 0.5 {
        Piso::MuitoMolhado
    } else if agua >= 0.15 {
        Piso::Molhado
    } else {
        Piso::Seco
    }
}

pub fn ambiente(session_uid: u64, sc: &ScoringInfo) -> Ambiente {
    // As duas temperaturas exatamente a zero: o jogo ainda não as escreveu.
    let ha_temperaturas = sc.ambient_temp != 0.0 || sc.track_temp != 0.0;
    Ambiente {
        session_uid,
        piso: Some(piso(sc.avg_path_wetness)),
        chuva: Some(sc.raining >= 0.1),
        pista_c: ha_temperaturas.then_some(sc.track_temp as f32),
        ar_c: ha_temperaturas.then_some(sc.ambient_temp as f32),
        vento_ms: None,
    }
}
