//! Cansaço e concentração (PLANO §4.19): quando as últimas voltas ficam bem mais
//! irregulares do que antes na mesma sessão, o engenheiro sugere uma pausa, com calma.
//!
//! Só olha para a condução (tempos de volta oficiais, na mesma condição): não é um aviso
//! médico. O piloto pode desligar o tema ("cansaco") nas preferências.

use drivingai_core::Lap;

/// Voltas recentes comparadas com as anteriores.
pub const RECENT: usize = 5;
/// Voltas anteriores mínimas para haver comparação (antes disso não se diz nada).
pub const MIN_BEFORE: usize = 5;
/// Diferença mínima de irregularidade (desvio padrão, ms) para sugerir uma pausa.
pub const MIN_WORSE_MS: f64 = 300.0;
/// Depois de uma sugestão, quantas voltas até poder haver outra.
pub const COOLDOWN_LAPS: usize = 10;

/// Desvio padrão dos tempos.
fn spread(t: &[f64]) -> f64 {
    let n = t.len() as f64;
    let m = t.iter().sum::<f64>() / n;
    (t.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt()
}

fn mean(t: &[f64]) -> f64 {
    t.iter().sum::<f64>() / t.len() as f64
}

/// A frase a dizer, se as últimas [`RECENT`] voltas estão pelo menos [`MIN_WORSE_MS`] mais
/// irregulares (e mais lentas) do que as até [`RECENT`] * 2 anteriores. `laps` são as voltas
/// que contam (válidas, completas, sem boxes, tempo oficial) na condição de agora, por ordem.
pub fn fatigue_call(laps: &[&Lap]) -> Option<String> {
    if laps.len() < RECENT + MIN_BEFORE {
        return None;
    }
    let times: Vec<f64> = laps.iter().map(|l| f64::from(l.time_ms)).collect();
    let best = times.iter().copied().fold(f64::INFINITY, f64::min);
    // Voltas acima de 107 % da melhor (um pião, um incidente) ficam de fora: são um erro
    // isolado, não irregularidade.
    let normal =
        |x: &[f64]| -> Vec<f64> { x.iter().copied().filter(|&v| v <= best * 1.07).collect() };
    let (before, recent) = times.split_at(times.len() - RECENT);
    let before = normal(&before[before.len().saturating_sub(RECENT * 2)..]);
    let recent = normal(recent);
    if before.len() < 3 || recent.len() < 3 {
        return None;
    }
    let worse = spread(&recent) - spread(&before);
    let slower = mean(&recent) - mean(&before);
    if worse < MIN_WORSE_MS || slower <= 0.0 {
        return None;
    }
    let d = (worse / 100.0).round() as u32; // décimas
    Some(format!(
        "As últimas {RECENT} voltas estão {},{} segundos mais irregulares. Que tal 5 minutos de pausa e água?",
        d / 10,
        d % 10
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testlaps::{make_lap, track};

    fn laps(times: &[u32]) -> Vec<Lap> {
        times
            .iter()
            .enumerate()
            .map(|(i, &t)| {
                let mut l = make_lap(i as u8 + 1, &track());
                l.time_ms = t;
                l
            })
            .collect()
    }

    #[test]
    fn suggests_a_pause_when_the_last_laps_get_irregular() {
        let v = laps(&[
            90_000, 90_100, 89_950, 90_050, 90_000, // regulares
            90_300, 91_500, 90_200, 92_000, 90_900, // irregulares e mais lentas
        ]);
        let r: Vec<&Lap> = v.iter().collect();
        let f = fatigue_call(&r).expect("devia sugerir pausa");
        assert!(f.starts_with("As últimas 5 voltas estão "), "{f}");
        assert!(f.ends_with("Que tal 5 minutos de pausa e água?"));
    }

    #[test]
    fn quiet_when_steady_faster_or_too_few_laps() {
        let v = laps(&[90_000; 10]);
        assert_eq!(fatigue_call(&v.iter().collect::<Vec<_>>()), None);
        // Irregulares mas mais rápidas (a aprender): não é cansaço.
        let v = laps(&[
            92_000, 92_100, 91_950, 92_050, 92_000, 89_000, 90_500, 88_800, 90_900, 89_200,
        ]);
        assert_eq!(fatigue_call(&v.iter().collect::<Vec<_>>()), None);
        let v = laps(&[90_000, 92_000, 88_000]);
        assert_eq!(fatigue_call(&v.iter().collect::<Vec<_>>()), None);
        // Um pião numa volta não conta como irregularidade (limite dos 107 %).
        let v = laps(&[
            90_000, 90_100, 89_950, 90_050, 90_000, 90_000, 90_100, 130_000, 90_050, 90_000,
        ]);
        assert_eq!(fatigue_call(&v.iter().collect::<Vec<_>>()), None);
    }
}
