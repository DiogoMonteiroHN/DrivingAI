//! Duelo com um colega de equipa em pista (passo 3.12, PLANO §4.20): a volta do colega como
//! referência, curva a curva. No fim de cada volta, se o colega for mais rápido em alguma
//! curva, diz a curva onde ganha mais: "Curva 6: o teu colega ganha-te 0,2 segundos."
//!
//! Só frases gravadas (regra da voz, PLANO §4.32): `corner.N` + `duel.mate_gains` +
//! `duel.gain.N` (décimas de 1 a 30). Fora de 0,1–3,0 s não se diz nada. Nunca o nome do
//! colega (não se grava). O conselho do que fazer vem a seguir pelo motor normal das curvas,
//! com a volta do colega como referência.

use drivingai_core::Lap;

use crate::corners::{Corner, lap_metrics};

/// O meio da frase (o pedaço `duel.mate_gains`).
pub const MATE_GAINS: &str = "o teu colega ganha-te";
/// Décimas gravadas (`duel.gain.N`).
pub const MIN_TENTHS: u32 = 1;
pub const MAX_TENTHS: u32 = 30;

/// Diferença máxima entre os comprimentos de pista das duas voltas (m): mais do que isto,
/// não é a mesma pista (ou o mesmo traçado) e não se compara.
const MESMA_PISTA_M: f32 = 50.0;
/// Curvas com pedaço gravado (`corner.1` a `corner.30`).
const MAX_CURVA_GRAVADA: u8 = 30;

/// Tempo (ms) que o colega ganha em cada curva (positivo = o colega é mais rápido). As
/// mesmas regras do [`lap_metrics`] nas duas voltas: a volta cobre o troço, a travagem começa
/// dentro dele e há acelerador a fundo antes do fim (fora ficam voltas de saída, entradas
/// nas boxes e voltas cortadas por um flashback). Pistas de comprimento diferente: nada.
pub fn mate_gains(mine: &Lap, mate: &Lap, corners: &[Corner]) -> Vec<(u8, f32)> {
    if (mine.track_length_m - mate.track_length_m).abs() > MESMA_PISTA_M {
        return Vec::new();
    }
    // `lap_metrics(volta, referência)` dá o troço da volta menos o da referência.
    let minhas = lap_metrics(mine, mate, corners);
    let dele = lap_metrics(mate, mine, corners);
    minhas
        .iter()
        .filter(|m| dele.iter().any(|d| d.corner == m.corner))
        .filter_map(|m| Some((m.corner, m.delta_ms? as f32)))
        .collect()
}

/// A frase do duelo para esta volta, ou `None`. Diz a curva (1 a 30) onde o colega ganha
/// mais, entre as que arredondam a 0,1–3,0 s (de 50 ms a 3049 ms); uma curva fora disso (um
/// pião, por exemplo) não cala as outras. Ex.: "Curva 6: o teu colega ganha-te 0,2
/// segundos."
pub fn duel_call(mine: &Lap, mate: &Lap, corners: &[Corner]) -> Option<String> {
    let (n, t) = mate_gains(mine, mate, corners)
        .into_iter()
        .filter(|(n, _)| (1..=MAX_CURVA_GRAVADA).contains(n))
        .map(|(n, g)| (n, (g / 100.0).round()))
        .filter(|(_, t)| (MIN_TENTHS as f32..=MAX_TENTHS as f32).contains(t))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let t = t as u32;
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
    fn other_track_or_unrecorded_corner_is_silent() {
        let mine = make_lap(1, &track());
        let mut t = track();
        t[1] = spec(1800.0, 172.0, 4);
        let mate = make_lap(2, &t);
        let mut corners = detect_corners(&mine);
        // A curva onde ganha, renumerada para 31 (sem pedaço gravado): não se diz.
        for c in &mut corners {
            if c.number == 2 {
                c.number = 31;
            }
        }
        if let Some(call) = duel_call(&mine, &mate, &corners) {
            assert!(!call.starts_with("Curva 31"), "{call}");
            assert!(pieces(&call).is_some(), "{call}");
        }
        // Outra pista (comprimento diferente): nada.
        let corners = detect_corners(&mine);
        let other = Lap::new(
            2,
            mate.time_ms,
            true,
            mate.track_length_m + 200.0,
            mate.samples().to_vec(),
        );
        assert_eq!(duel_call(&mine, &other, &corners), None);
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
