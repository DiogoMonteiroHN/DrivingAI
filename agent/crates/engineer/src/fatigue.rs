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

/// A frase a dizer quando a condução fica mais irregular (PLANO §4.19), ou `None`.
/// `laps` são as voltas que contam (válidas, completas, sem boxes, tempo oficial) na
/// condição de agora, por ordem.
///
/// 1. Os tempos de volta variam mais: diz-se quanto ([`lap_time_call`]).
/// 2. Se não, os microsetores ou os pontos de travagem ficaram mais irregulares, com as
///    voltas sem melhorar: diz-se [`IRREGULAR`], sem número (os erros podem compensar-se
///    na volta, e a frase com número diria um tempo que não se mediu).
pub fn fatigue_call(laps: &[&Lap]) -> Option<String> {
    lap_time_call(laps).or_else(|| {
        (not_improving(laps) && (microsectors_irregular(laps) || brakes_irregular(laps)))
            .then(|| IRREGULAR.to_string())
    })
}

/// A frase sem número: são as gravações `fatigue.irregular` + `fatigue.break`.
pub const IRREGULAR: &str =
    "As últimas voltas estão mais irregulares. Que tal 5 minutos de pausa e água?";

/// A frase com número, se nas últimas [`RECENT`] voltas os tempos variam bem mais do que nas
/// até [`RECENT`] * 2 anteriores (variação típica, já sem a tendência), com pelo menos
/// [`MIN_OFF_LAPS`] voltas fora do ritmo, e o piloto está mais lento.
pub fn lap_time_call(laps: &[&Lap]) -> Option<String> {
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

// Sinais por microsetor e por travagem. Os limites abaixo são uma primeira estimativa,
// testada com voltas simuladas: falta afiná-los com sessões reais do F1 25.

/// Microsetores por volta para o sinal de irregularidade (cerca de 200 m numa pista de 4 km).
pub const MICROSECTORS: usize = 20;
/// Um microsetor está "mais irregular" se a variação típica subir pelo menos isto (ms).
pub const MICRO_WORSE_MS: f64 = 40.0;
/// Quantos microsetores mais irregulares tem de haver: espalhados pela pista, não uma
/// curva só (uma curva só é um conselho de curva, não cansaço).
pub const MICRO_MIN_COUNT: usize = 3;
/// E a soma das subidas nesses microsetores (ms).
pub const MICRO_MIN_SUM_MS: f64 = 250.0;
/// Um ponto de travagem está "mais irregular" se a variação típica subir pelo menos isto (m).
pub const BRAKE_WORSE_M: f64 = 8.0;
/// Quantas zonas de travagem mais irregulares tem de haver (e pelo menos um terço delas).
pub const BRAKE_MIN_ZONES: usize = 2;
/// Uma travagem conta a partir desta pressão no pedal (0–1), vinda de menos de 0,05.
const BRAKE_ON: f32 = 0.3;
/// Só travagens a sério (km/h no início): não toques no pedal em curva lenta.
const BRAKE_MIN_KMH: f32 = 80.0;
/// A mesma zona de travagem noutra volta: até esta distância (m) da referência.
const BRAKE_MATCH_M: f32 = 60.0;

/// As janelas comparadas (como em [`lap_time_call`]): até [`RECENT`] * 2 voltas antes e as
/// últimas [`RECENT`]. `None` se ainda não há voltas que cheguem.
fn windows<'a, 'b>(laps: &'a [&'b Lap]) -> Option<(&'a [&'b Lap], &'a [&'b Lap])> {
    if laps.len() < RECENT + MIN_BEFORE {
        return None;
    }
    let (before, recent) = laps.split_at(laps.len() - RECENT);
    Some((&before[before.len().saturating_sub(RECENT * 2)..], recent))
}

/// As últimas voltas não estão a melhorar (a média não desce): irregular e mais rápido é
/// alguém a aprender a pista, não cansaço.
fn not_improving(laps: &[&Lap]) -> bool {
    let Some((before, recent)) = windows(laps) else {
        return false;
    };
    let t = |w: &[&Lap]| mean(&w.iter().map(|l| f64::from(l.time_ms)).collect::<Vec<_>>());
    t(recent) >= t(before)
}

/// Variação típica (mediana dos desvios à mediana) de uns valores: um valor mau não a muda.
fn spread(v: &[f64]) -> f64 {
    let m = median(v.to_vec());
    median(v.iter().map(|x| (x - m).abs()).collect())
}

/// Quantos itens ficaram mais irregulares (subida de pelo menos `min`) e a soma das subidas,
/// com cada item medido nas duas janelas (pelo menos 4 valores em cada).
fn worse(items: &[(Vec<f64>, Vec<f64>)], min: f64) -> (usize, f64) {
    items
        .iter()
        .filter(|(b, r)| b.len() >= 4 && r.len() >= 4)
        .map(|(b, r)| spread(r) - spread(b))
        .filter(|&d| d >= min)
        .fold((0, 0.0), |(n, s), d| (n + 1, s + d))
}

/// Os microsetores ficaram mais irregulares nas últimas voltas, espalhados pela pista.
pub fn microsectors_irregular(laps: &[&Lap]) -> bool {
    let Some((before, recent)) = windows(laps) else {
        return false;
    };
    let times = |w: &[&Lap]| -> Vec<Vec<f32>> {
        w.iter()
            .filter_map(|l| l.microsector_times(MICROSECTORS))
            .collect()
    };
    let (b, r) = (times(before), times(recent));
    let col = |w: &[Vec<f32>], k: usize| w.iter().map(|t| f64::from(t[k])).collect::<Vec<_>>();
    let items: Vec<_> = (0..MICROSECTORS)
        .map(|k| (col(&b, k), col(&r, k)))
        .collect();
    let (n, sum) = worse(&items, MICRO_WORSE_MS);
    n >= MICRO_MIN_COUNT && sum >= MICRO_MIN_SUM_MS
}

/// Onde começa cada travagem a sério da volta (m).
fn brake_points(lap: &Lap) -> Vec<f32> {
    let mut out = Vec::new();
    let mut off = true;
    for s in lap.samples() {
        if off && s.brake >= BRAKE_ON && s.speed_kmh >= BRAKE_MIN_KMH {
            out.push(s.distance_m);
        }
        off = s.brake < 0.05;
    }
    out
}

/// Os pontos de travagem ficaram mais irregulares nas últimas voltas, em várias zonas.
/// As zonas são as da volta mais rápida das anteriores; em cada volta conta a travagem mais
/// perto de cada zona (até [`BRAKE_MATCH_M`]).
pub fn brakes_irregular(laps: &[&Lap]) -> bool {
    let Some((before, recent)) = windows(laps) else {
        return false;
    };
    let Some(reference) = before.iter().min_by_key(|l| l.time_ms) else {
        return false;
    };
    let zones = brake_points(reference);
    if zones.is_empty() {
        return false;
    }
    let at = |w: &[&Lap], z: f32| -> Vec<f64> {
        w.iter()
            .filter_map(|l| {
                brake_points(l)
                    .into_iter()
                    .map(|d| d - z)
                    .filter(|x| x.abs() <= BRAKE_MATCH_M)
                    .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            })
            .map(f64::from)
            .collect()
    };
    let items: Vec<_> = zones
        .iter()
        .map(|&z| (at(before, z), at(recent, z)))
        .collect();
    let (n, _) = worse(&items, BRAKE_WORSE_M);
    n >= BRAKE_MIN_ZONES && n * 3 >= zones.len()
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

    /// Voltas de pista com cada curva travada com a desaceleração `decel[i]` (muda o ponto de
    /// travagem e o tempo dos microsetores) e o mesmo tempo oficial (a volta não muda).
    fn shaped(decels: &[[f32; 3]]) -> Vec<Lap> {
        decels
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let mut t = track();
                for (c, &x) in t.iter_mut().zip(d) {
                    c.decel = x;
                }
                let mut l = make_lap(i as u8 + 1, &t);
                l.time_ms = 90_000;
                l
            })
            .collect()
    }

    const STEADY: [f32; 3] = [40.0, 40.0, 40.0];

    #[test]
    fn brakes_and_microsectors_getting_irregular_suggest_a_pause_without_a_number() {
        let mut d = vec![STEADY; 6];
        d.extend([
            [20.0, 55.0, 30.0],
            [55.0, 20.0, 70.0],
            [30.0, 70.0, 20.0],
            [70.0, 30.0, 55.0],
            [40.0, 40.0, 40.0],
        ]);
        let v = shaped(&d);
        let r: Vec<&Lap> = v.iter().collect();
        assert!(
            brakes_irregular(&r),
            "pontos de travagem a mudar de volta para volta"
        );
        assert!(
            microsectors_irregular(&r),
            "microsetores a mudar de volta para volta"
        );
        // Os tempos de volta não mudam: a frase é a sem número.
        assert_eq!(lap_time_call(&r), None);
        assert_eq!(fatigue_call(&r).as_deref(), Some(IRREGULAR));
    }

    #[test]
    fn steady_one_bad_lap_or_improving_is_not_irregular() {
        let v = shaped(&[STEADY; 11]);
        let r: Vec<&Lap> = v.iter().collect();
        assert!(!brakes_irregular(&r) && !microsectors_irregular(&r));
        assert_eq!(fatigue_call(&r), None);
        // Um erro só numa volta das últimas não é cansaço.
        let mut d = vec![STEADY; 8];
        d.extend([[20.0, 60.0, 20.0], STEADY, STEADY]);
        let v = shaped(&d);
        let r: Vec<&Lap> = v.iter().collect();
        assert!(!brakes_irregular(&r) && !microsectors_irregular(&r));
        // Irregular mas a melhorar (voltas mais rápidas): a aprender, não cansaço.
        let mut d = vec![STEADY; 6];
        d.extend([
            [20.0, 55.0, 30.0],
            [55.0, 20.0, 70.0],
            [30.0, 70.0, 20.0],
            [70.0, 30.0, 55.0],
            [40.0, 40.0, 40.0],
        ]);
        let mut v = shaped(&d);
        for l in v.iter_mut().skip(6) {
            l.time_ms = 89_000;
        }
        let r: Vec<&Lap> = v.iter().collect();
        assert_eq!(fatigue_call(&r), None);
        // Poucas voltas: nada.
        let v = shaped(&d[..8]);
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
