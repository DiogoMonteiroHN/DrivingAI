//! Duelo com um colega de equipa em pista (passo 3.12, PLANO §4.20): a volta do colega como
//! referência, curva a curva. No fim de cada volta, se o colega for mais rápido em alguma
//! curva, diz a curva onde ganha mais: "Curva 6: o teu colega ganha-te 0,2 segundos."
//!
//! Só frases gravadas (regra da voz, PLANO §4.32): `corner.N` + `duel.mate_gains` +
//! `duel.gain.N` (décimas de 1 a 30). Fora de 0,1–3,0 s não se diz nada. Nunca o nome do
//! colega (não se grava). O conselho do que fazer vem a seguir pelo motor normal das curvas,
//! com a volta do colega como referência.

use drivingai_core::Lap;

use crate::corners::{Corner, time_on};

/// O meio da frase (o pedaço `duel.mate_gains`).
pub const MATE_GAINS: &str = "o teu colega ganha-te";
/// Décimas gravadas (`duel.gain.N`).
pub const MIN_TENTHS: u32 = 1;
pub const MAX_TENTHS: u32 = 30;

/// Tempo (ms) que o colega ganha em cada curva (positivo = o colega é mais rápido), só nas
/// curvas que as duas voltas cobrem de ponta a ponta (desde 100 m antes do troço).
pub fn mate_gains(mine: &Lap, mate: &Lap, corners: &[Corner]) -> Vec<(u8, f32)> {
    let (a, b) = (mine.samples(), mate.samples());
    let cobre = |s: &[drivingai_core::Sample], w0: f32, w1: f32| {
        s.first().is_some_and(|f| f.distance_m <= w0 - 100.0)
            && s.last().is_some_and(|l| l.distance_m >= w1)
    };
    corners
        .iter()
        .filter_map(|c| {
            let (w0, w1) = c.window_m;
            if !cobre(a, w0, w1) || !cobre(b, w0, w1) {
                return None;
            }
            let troco = |s| Some(time_on(s, w1)? - time_on(s, w0)?);
            let g = troco(a)? - troco(b)?;
            g.is_finite().then_some((c.number, g))
        })
        .collect()
}

/// A frase do duelo para esta volta, ou `None` (o colega não ganha 0,1 s em nenhuma curva,
/// ganha mais de 3 s, ou a volta não cobre as curvas). Ex.: "Curva 6: o teu colega ganha-te
/// 0,2 segundos."
pub fn duel_call(mine: &Lap, mate: &Lap, corners: &[Corner]) -> Option<String> {
    let (n, g) = mate_gains(mine, mate, corners)
        .into_iter()
        .filter(|(_, g)| *g > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let tenths = (g / 100.0).round();
    if !(MIN_TENTHS as f32..=MAX_TENTHS as f32).contains(&tenths) {
        return None;
    }
    let t = tenths as u32;
    Some(format!(
        "Curva {n}: {MATE_GAINS} {},{} segundos.",
        t / 10,
        t % 10
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corners::detect_corners;
    use crate::speech::pieces;
    use crate::testlaps::{make_lap, spec, track};

    #[test]
    fn says_where_the_mate_gains_most() {
        let mine = make_lap(1, &track());
        // O colega leva mais 12 km/h na curva 2 (ápice aos 1800 m).
        let mut t = track();
        t[1] = spec(1800.0, 172.0, 4);
        let mate = make_lap(2, &t);
        let corners = detect_corners(&mine);
        let g = mate_gains(&mine, &mate, &corners);
        assert!(g.iter().any(|(n, g)| *n == 2 && *g > 50.0), "{g:?}");
        let call = duel_call(&mine, &mate, &corners).expect("frase");
        assert!(
            call.starts_with("Curva 2: o teu colega ganha-te 0,"),
            "{call}"
        );
        // Só pedaços gravados.
        let p = pieces(&call).expect("pedaços");
        assert_eq!(p[0], "corner.2");
        assert_eq!(p[1], "duel.mate_gains");
        assert!(p[2].starts_with("duel.gain."));
    }

    #[test]
    fn silent_when_the_mate_is_not_quicker() {
        let mine = make_lap(1, &track());
        let corners = detect_corners(&mine);
        assert_eq!(duel_call(&mine, &mine.clone(), &corners), None);
        // Eu sou mais rápido: nada a dizer.
        let mut t = track();
        t[0] = spec(700.0, 80.0, 2);
        let slower = make_lap(2, &t);
        assert_eq!(duel_call(&mine, &slower, &corners), None);
    }

    #[test]
    fn phrase_maps_to_recorded_pieces_and_limits() {
        assert_eq!(
            pieces("Curva 6: o teu colega ganha-te 0,2 segundos.").unwrap(),
            ["corner.6", "duel.mate_gains", "duel.gain.2"]
        );
        assert_eq!(
            pieces("Curva 6: o teu colega ganha-te 1,2 segundos.").unwrap(),
            ["corner.6", "duel.mate_gains", "duel.gain.12"]
        );
        assert_eq!(pieces("Curva 6: o teu colega ganha-te 3,1 segundos."), None);
        assert_eq!(pieces("Curva 6: o teu colega ganha-te 0,0 segundos."), None);
        assert_eq!(
            pieces("Curva 31: o teu colega ganha-te 0,2 segundos."),
            None
        );
    }
}
