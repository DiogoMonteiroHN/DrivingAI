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
/// Subida mínima da variação típica (ms) para sugerir uma pausa.
pub const MIN_WORSE_MS: f64 = 250.0;
/// Voltas "fora do ritmo" (longe da tendência) que tem de haver nas recentes: um erro só
/// numa volta não é cansaço.
pub const MIN_OFF_LAPS: usize = 2;
/// A partir de quanto (ms) longe da tendência uma volta está "fora do ritmo".
pub const OFF_MS: f64 = 500.0;
/// Depois de uma sugestão, quantas voltas até poder haver outra.
pub const COOLDOWN_LAPS: usize = 10;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Quanto cada volta se afasta da tendência da janela: um pneu a cair volta após volta é
/// tendência, não irregularidade. Ajuste robusto (Theil–Sen: mediana dos declives), para
/// que uma volta má não desvie a tendência das outras.
fn residuals(t: &[f64]) -> Vec<f64> {
    let mut slopes = Vec::new();
    for i in 0..t.len() {
        for j in i + 1..t.len() {
            slopes.push((t[j] - t[i]) / (j - i) as f64);
        }
    }
    let b = if slopes.is_empty() {
        0.0
    } else {
        median(slopes)
    };
    let a = median(
        t.iter()
            .enumerate()
            .map(|(i, y)| y - b * i as f64)
            .collect(),
    );
    t.iter()
        .enumerate()
        .map(|(i, y)| y - (a + b * i as f64))
        .collect()
}

/// Variação típica (mediana dos desvios absolutos à tendência): uma volta má não a muda.
fn typical(t: &[f64]) -> f64 {
    median(residuals(t).iter().map(|x| x.abs()).collect())
}

fn mean(t: &[f64]) -> f64 {
    t.iter().sum::<f64>() / t.len() as f64
}

/// A frase a dizer, se nas últimas [`RECENT`] voltas os tempos variam bem mais do que nas
/// até [`RECENT`] * 2 anteriores (variação típica, já sem a tendência), com pelo menos
/// [`MIN_OFF_LAPS`] voltas fora do ritmo, e o piloto está mais lento. `laps` são as voltas
/// que contam (válidas, completas, sem boxes, tempo oficial) na condição de agora, por ordem.
pub fn fatigue_call(laps: &[&Lap]) -> Option<String> {
    if laps.len() < RECENT + MIN_BEFORE {
        return None;
    }
    let times: Vec<f64> = laps.iter().map(|l| f64::from(l.time_ms)).collect();
    let best = times.iter().copied().fold(f64::INFINITY, f64::min);
    // Voltas acima de 107 % da melhor (um pião, um incidente) ficam de fora.
    let normal =
        |x: &[f64]| -> Vec<f64> { x.iter().copied().filter(|&v| v <= best * 1.07).collect() };
    let (before, recent) = times.split_at(times.len() - RECENT);
    let before = normal(&before[before.len().saturating_sub(RECENT * 2)..]);
    let recent = normal(recent);
    if before.len() < 4 || recent.len() < 4 {
        return None;
    }
    let worse = typical(&recent) - typical(&before);
    let off = residuals(&recent)
        .iter()
        .filter(|r| r.abs() > OFF_MS)
        .count();
    let slower = mean(&recent) - mean(&before);
    if worse < MIN_WORSE_MS || off < MIN_OFF_LAPS || slower <= 0.0 {
        return None;
    }
    // Décimas, entre 0,3 e 3,0 s: são as frases gravadas (`fatigue.var.3` a `fatigue.var.30`);
    // mais do que 3 s diz-se "3,0" (o conselho é o mesmo).
    let d = (worse / 100.0).round().clamp(3.0, 30.0) as u32;
    Some(format!(
        "Nas últimas {RECENT} voltas os tempos estão a variar mais {},{} segundos do que antes. Que tal 5 minutos de pausa e água?",
        d / 10,
        d % 10
    ))
}

/// "Em ritmo" (PLANO §4.19): quantas voltas seguidas contam.
pub const RHYTHM_LAPS: usize = 4;
/// Variação típica máxima (ms, já sem a tendência) nessas voltas.
pub const RHYTHM_MS: f64 = 150.0;
/// Nenhuma dessas voltas se afasta mais do que isto (ms) da tendência.
pub const RHYTHM_MAX_OFF_MS: f64 = 400.0;
/// A média dessas voltas fica a menos disto da melhor (0,5 %).
pub const RHYTHM_NEAR_BEST: f64 = 1.005;
/// Em ritmo, conselhos de curva que valem menos do que isto (ms) não se dizem: não se
/// interrompe um piloto em ritmo por pouco (segurança e condições dizem-se sempre).
pub const SMALL_TIP_MS: f32 = 200.0;

/// O piloto está em ritmo: as últimas [`RHYTHM_LAPS`] voltas são regulares (variação típica
/// até [`RHYTHM_MS`]) e perto da melhor da sessão. `laps` como em [`fatigue_call`].
pub fn in_rhythm(laps: &[&Lap]) -> bool {
    if laps.len() < RHYTHM_LAPS {
        return false;
    }
    let times: Vec<f64> = laps.iter().map(|l| f64::from(l.time_ms)).collect();
    let best = times.iter().copied().fold(f64::INFINITY, f64::min);
    let recent = &times[times.len() - RHYTHM_LAPS..];
    if recent.iter().any(|&t| t > best * 1.07) {
        return false;
    }
    // A variação típica ignora uma volta má; em ritmo não pode haver nenhuma.
    let pior = residuals(recent)
        .iter()
        .fold(0.0_f64, |m, r| m.max(r.abs()));
    typical(recent) <= RHYTHM_MS
        && pior <= RHYTHM_MAX_OFF_MS
        && mean(recent) <= best * RHYTHM_NEAR_BEST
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
        assert!(
            f.starts_with("Nas últimas 5 voltas os tempos estão a variar mais "),
            "{f}"
        );
        assert!(f.ends_with("Que tal 5 minutos de pausa e água?"));
    }

    #[test]
    fn variation_is_capped_at_the_recorded_phrases() {
        let v = laps(&[
            90_000, 90_100, 89_950, 90_050, 90_000, // regulares
            90_000, 90_400, 94_800, 96_000, 90_000, // muito irregulares (3,15 s)
        ]);
        let r: Vec<&Lap> = v.iter().collect();
        let f = fatigue_call(&r).expect("devia sugerir pausa");
        assert!(f.contains("variar mais 3,0 segundos"), "{f}");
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
        // Um erro só numa volta (3 s) não é cansaço.
        let v = laps(&[
            90_000, 90_100, 89_950, 90_050, 90_000, 90_000, 90_100, 93_000, 90_050, 90_000,
        ]);
        assert_eq!(fatigue_call(&v.iter().collect::<Vec<_>>()), None);
        // Pneus a cair volta após volta: tendência, não irregularidade.
        let v = laps(&[
            90_000, 90_100, 89_950, 90_050, 90_000, 90_500, 91_100, 91_700, 92_400, 93_000,
        ]);
        assert_eq!(fatigue_call(&v.iter().collect::<Vec<_>>()), None);
        // Um pião numa volta não conta como irregularidade (limite dos 107 %).
        let v = laps(&[
            90_000, 90_100, 89_950, 90_050, 90_000, 90_000, 90_100, 130_000, 90_050, 90_000,
        ]);
        assert_eq!(fatigue_call(&v.iter().collect::<Vec<_>>()), None);
    }

    #[test]
    fn in_rhythm_needs_regular_laps_near_the_best() {
        let l = laps(&[90_000, 89_000, 89_050, 88_980, 89_020]);
        let r: Vec<&Lap> = l.iter().collect();
        assert!(in_rhythm(&r));
        // Uma volta 0,6 s fora: já não.
        let l = laps(&[90_000, 89_000, 89_600, 88_980, 89_020]);
        let r: Vec<&Lap> = l.iter().collect();
        assert!(!in_rhythm(&r));
        // Regular mas longe da melhor (1 %): não.
        let l = laps(&[88_000, 90_000, 89_900, 89_950, 89_920]);
        let r: Vec<&Lap> = l.iter().collect();
        assert!(!in_rhythm(&r));
        // Poucas voltas: não.
        let l = laps(&[89_000, 89_000, 89_000]);
        let r: Vec<&Lap> = l.iter().collect();
        assert!(!in_rhythm(&r));
    }
}
