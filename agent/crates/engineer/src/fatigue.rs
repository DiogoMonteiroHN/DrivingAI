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

/// Saídas de pista (3.11): as gravações `fatigue.off_track` + `fatigue.break`.
pub const OFF_TRACK: &str =
    "Nas últimas voltas estás a sair mais vezes da pista. Que tal 5 minutos de pausa e água?";

/// Voltas com saída de pista que tem de haver nas últimas [`RECENT`].
pub const MIN_OFF_TRACK: usize = 3;
/// Quantas voltas com saída a mais do que o esperado pelo ritmo de antes.
pub const OFF_TRACK_MORE: f64 = 2.0;

/// A frase das saídas de pista, ou `None`. `off_track` diz, por ordem, se cada volta (sem
/// boxes nem flashbacks, válida ou não) teve uma saída de pista: volta invalidada pelo jogo ou
/// um aviso de limites de pista nela. Compara as últimas [`RECENT`] com as até [`RECENT`] * 2
/// anteriores (pelo menos [`MIN_BEFORE`]): têm de ser pelo menos [`MIN_OFF_TRACK`] e
/// [`OFF_TRACK_MORE`] a mais do que as que o ritmo de antes daria em [`RECENT`] voltas. Quem
/// sempre sai muito (a aprender a pista) não ouve isto: não subiu face ao início.
pub fn off_track_call(off_track: &[bool]) -> Option<&'static str> {
    if off_track.len() < RECENT + MIN_BEFORE {
        return None;
    }
    let (before, recent) = off_track.split_at(off_track.len() - RECENT);
    let before = &before[before.len().saturating_sub(RECENT * 2)..];
    let n = |w: &[bool]| w.iter().filter(|&&x| x).count();
    let esperado = n(before) as f64 / before.len() as f64 * RECENT as f64;
    let agora = n(recent);
    (agora >= MIN_OFF_TRACK && agora as f64 >= esperado + OFF_TRACK_MORE).then_some(OFF_TRACK)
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

/// Comprimento de cada microsetor para o sinal de irregularidade (m); o número de
/// microsetores depende da pista (entre [`MICRO_MIN`] e [`MICRO_MAX`]).
pub const MICRO_LEN_M: f32 = 200.0;
const MICRO_MIN: usize = 10;
const MICRO_MAX: usize = 50;
/// Um microsetor está "mais irregular" se a variação típica subir pelo menos isto (ms)...
pub const MICRO_WORSE_MS: f64 = 40.0;
/// ...e ficar pelo menos esta vez maior do que era: um piloto já irregular de origem não
/// está cansado por isso.
pub const WORSE_RATIO: f64 = 2.0;
/// Que parte dos microsetores (%) tem de ficar mais irregular: espalhados pela pista, não
/// uma curva só (uma curva só é um conselho de curva, não cansaço). Numa simulação com
/// ruído igual nas duas janelas (piloto sem cansaço, 80–120 ms por microsetor), 30 % com
/// [`WORSE_RATIO`] 2 dispara em 0,1–0,5 % das voltas; com a variação a dobrar, em ~40 %.
pub const MICRO_MIN_PERCENT: usize = 30;
/// E a soma das subidas nesses microsetores (ms).
pub const MICRO_MIN_SUM_MS: f64 = 250.0;
/// Um ponto de travagem está "mais irregular" se a variação típica subir pelo menos isto (m)
/// (e [`WORSE_RATIO`] vezes).
pub const BRAKE_WORSE_M: f64 = 8.0;
/// Quantas curvas com a travagem mais irregular tem de haver (e pelo menos um terço delas).
pub const BRAKE_MIN_ZONES: usize = 2;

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
/// alguém a aprender a pista, não cansaço. Sem as voltas acima de 107 % da melhor (um pião
/// não faz parecer que piorou).
fn not_improving(laps: &[&Lap]) -> bool {
    let Some((before, recent)) = windows(laps) else {
        return false;
    };
    let best = laps
        .iter()
        .map(|l| f64::from(l.time_ms))
        .fold(f64::INFINITY, f64::min);
    let t = |w: &[&Lap]| -> Option<f64> {
        let v: Vec<f64> = w
            .iter()
            .map(|l| f64::from(l.time_ms))
            .filter(|&t| t <= best * 1.07)
            .collect();
        (!v.is_empty()).then(|| mean(&v))
    };
    matches!((t(before), t(recent)), (Some(b), Some(r)) if r >= b)
}

/// Variação típica (mediana dos desvios à mediana) de uns valores: um valor mau não a muda.
fn spread(v: &[f64]) -> f64 {
    let m = median(v.to_vec());
    median(v.iter().map(|x| (x - m).abs()).collect())
}

/// A subida da variação típica de um item (antes, recentes), se for "mais irregular": pelo
/// menos `min` e [`WORSE_RATIO`] vezes, com pelo menos 4 valores em cada janela.
fn got_worse(b: &[f64], r: &[f64], min: f64) -> Option<f64> {
    if b.len() < 4 || r.len() < 4 {
        return None;
    }
    let (sb, sr) = (spread(b), spread(r));
    (sr - sb >= min && sr >= sb * WORSE_RATIO).then_some(sr - sb)
}

/// Os microsetores ficaram mais irregulares nas últimas voltas, espalhados pela pista.
pub fn microsectors_irregular(laps: &[&Lap]) -> bool {
    let Some((before, recent)) = windows(laps) else {
        return false;
    };
    let len = recent[0].track_length_m;
    if !(len.is_finite() && len > 0.0) {
        return false;
    }
    let count = ((len / MICRO_LEN_M).round() as usize).clamp(MICRO_MIN, MICRO_MAX);
    let times = |w: &[&Lap]| -> Vec<Vec<f32>> {
        w.iter()
            .filter_map(|l| l.microsector_times(count))
            .collect()
    };
    let (b, r) = (times(before), times(recent));
    let col = |w: &[Vec<f32>], k: usize| w.iter().map(|t| f64::from(t[k])).collect::<Vec<_>>();
    let (n, sum) = (0..count)
        .filter_map(|k| got_worse(&col(&b, k), &col(&r, k), MICRO_WORSE_MS))
        .fold((0, 0.0), |(n, s), d| (n + 1, s + d));
    n * 100 >= count * MICRO_MIN_PERCENT && sum >= MICRO_MIN_SUM_MS
}

/// Os pontos de travagem ficaram mais irregulares nas últimas voltas, em várias curvas.
/// As curvas e o ponto de travagem são os dos conselhos de curva ([`crate::corners`]),
/// medidos em cada volta como na volta mais rápida das anteriores.
///
/// Só conta uma curva onde as travagens recentes se espalham **para os dois lados** do
/// habitual: travar sempre mais cedo (atrás de um carro mais lento) é tráfego, não cansaço.
pub fn brakes_irregular(laps: &[&Lap]) -> bool {
    let Some((before, recent)) = windows(laps) else {
        return false;
    };
    let Some(reference) = before.iter().min_by_key(|l| l.time_ms) else {
        return false;
    };
    let corners = crate::corners::detect_corners(reference);
    if corners.is_empty() {
        return false;
    }
    // Uma linha por volta, uma coluna por curva (calculado uma vez por volta).
    let points = |w: &[&Lap]| -> Vec<Vec<Option<f64>>> {
        w.iter()
            .map(|l| {
                corners
                    .iter()
                    .map(|c| crate::corners::measure_like(l, c).map(|m| f64::from(m.brake_m)))
                    .collect()
            })
            .collect()
    };
    let (pb, pr) = (points(before), points(recent));
    let col = |w: &[Vec<Option<f64>>], k: usize| w.iter().filter_map(|v| v[k]).collect::<Vec<_>>();
    let n = (0..corners.len())
        .filter(|&k| {
            let (b, r) = (col(&pb, k), col(&pr, k));
            if got_worse(&b, &r, BRAKE_WORSE_M).is_none() {
                return false;
            }
            let usual = median(b.clone());
            let h = BRAKE_WORSE_M / 2.0;
            r.iter().any(|&x| x < usual - h) && r.iter().any(|&x| x > usual + h)
        })
        .count();
    n >= BRAKE_MIN_ZONES && n * 3 >= corners.len()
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
    /// travagem e o tempo dos microsetores), com o pedal do travão analógico (rampa de
    /// 0,15 s) e o tempo da volta que a simulação dá.
    fn shaped(decels: &[[f32; 3]]) -> Vec<Lap> {
        decels
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let mut t = crate::testlaps::track();
                for (c, &x) in t.iter_mut().zip(d) {
                    c.decel = x;
                }
                crate::testlaps::make_lap_pedal(i as u8 + 1, &t, 0.15)
            })
            .collect()
    }

    const STEADY: [f32; 3] = [40.0, 40.0, 40.0];

    #[test]
    fn brake_points_scattered_both_ways_are_irregular_even_with_an_analogue_pedal() {
        // Travagens 10–20 m antes e depois do habitual (30–55 m/s²). Com só ±7–12 m a
        // variação típica fica em 7 m, abaixo de BRAKE_WORSE_M: limite por afinar com dados reais.
        let mut d = vec![STEADY; 6];
        d.extend([
            [30.0, 55.0, 33.0],
            [55.0, 30.0, 50.0],
            [33.0, 50.0, 30.0],
            [50.0, 33.0, 55.0],
            [40.0, 40.0, 40.0],
        ]);
        let v = shaped(&d);
        let r: Vec<&Lap> = v.iter().collect();
        assert!(
            brakes_irregular(&r),
            "pontos de travagem a mudar de volta para volta"
        );
    }

    /// Pista simulada com 10 curvas; nas últimas 5 voltas cada curva é travada com uma
    /// desaceleração diferente de volta para volta (o erro espalha-se pela pista toda).
    fn ten_corners(irregular: bool) -> Vec<Lap> {
        let base: Vec<_> = (0..10)
            .map(|k| crate::testlaps::spec(250.0 + 380.0 * k as f32, 90.0 + 8.0 * k as f32, 3))
            .collect();
        let pattern = [22.0f32, 60.0, 30.0, 50.0, 40.0];
        (0..11)
            .map(|i| {
                let mut t = base.clone();
                if irregular && i >= 6 {
                    for (k, c) in t.iter_mut().enumerate() {
                        c.decel = pattern[(i + k) % pattern.len()];
                    }
                }
                crate::testlaps::make_lap_pedal(i as u8 + 1, &t, 0.15)
            })
            .collect()
    }

    #[test]
    fn microsectors_and_brakes_getting_irregular_suggest_a_pause_without_a_number() {
        let v = ten_corners(true);
        let r: Vec<&Lap> = v.iter().collect();
        assert!(
            microsectors_irregular(&r),
            "microsetores a mudar de volta para volta"
        );
        assert!(brakes_irregular(&r));
        assert!(not_improving(&r), "as voltas não ficam mais rápidas");
        // Os tempos de volta mudam pouco (abaixo do limite da frase com número).
        assert_eq!(lap_time_call(&r), None);
        assert_eq!(fatigue_call(&r).as_deref(), Some(IRREGULAR));
        let v = ten_corners(false);
        let r: Vec<&Lap> = v.iter().collect();
        assert_eq!(fatigue_call(&r), None);
    }

    #[test]
    fn worse_needs_an_absolute_and_a_relative_rise() {
        // Variação típica 2 → 12: mais irregular.
        let calm = [100.0, 102.0, 98.0, 100.0, 104.0, 96.0];
        let wide = [100.0, 112.0, 88.0, 100.0, 124.0, 76.0];
        assert!(got_worse(&calm, &wide, 8.0).is_some());
        // Já irregular de origem (12 → 20): sobe 8, mas não 1,75 vezes.
        let wider = [100.0, 120.0, 80.0, 100.0, 140.0, 60.0];
        assert_eq!(got_worse(&wide, &wider, 8.0), None);
        // Poucos valores: não se compara.
        assert_eq!(got_worse(&calm[..3], &wide, 8.0), None);
    }

    #[test]
    fn traffic_steady_one_bad_lap_or_improving_is_not_irregular() {
        let v = shaped(&[STEADY; 11]);
        let r: Vec<&Lap> = v.iter().collect();
        assert!(!brakes_irregular(&r) && !microsectors_irregular(&r));
        assert_eq!(fatigue_call(&r), None);
        // Atrás de um carro mais lento: 3 das últimas 5 voltas a travar mais cedo em todas
        // as curvas (só para um lado), é tráfego.
        // (mais cedo por quantidades diferentes: 10 a 20 m).
        let mut d = vec![STEADY; 6];
        d.extend([[31.0; 3], STEADY, [34.0; 3], [36.0; 3], STEADY]);
        let v = shaped(&d);
        let r: Vec<&Lap> = v.iter().collect();
        assert!(!brakes_irregular(&r), "travar sempre mais cedo é tráfego");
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
            l.time_ms -= 1_000;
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

    #[test]
    fn more_off_track_laps_than_at_the_start() {
        use super::{OFF_TRACK, off_track_call};
        let v = |s: &str| s.chars().map(|c| c == 'x').collect::<Vec<bool>>();
        // 10 voltas limpas e 3 saídas nas 5 últimas: diz-se.
        assert_eq!(off_track_call(&v("..........x.x.x")), Some(OFF_TRACK));
        // Poucas voltas antes: nada.
        assert_eq!(off_track_call(&v("....xx.x.")), None);
        // Só 2 nas últimas: nada.
        assert_eq!(off_track_call(&v("..........x..x.")), None);
        // Sempre a sair (a aprender a pista): 4 em 10 antes → 2 esperadas; 3 não chega.
        assert_eq!(off_track_call(&v(".x.x.x.x..x.x.x")), None);
        // ... mas 5 em 5 sim (2 + 2 ≤ 5).
        assert_eq!(off_track_call(&v(".x.x.x.x..xxxxx")), Some(OFF_TRACK));
        // Só contam as 10 antes das últimas 5 (as do início da sessão já não).
        assert_eq!(off_track_call(&v("xxxxx..........x.x.x")), Some(OFF_TRACK));
    }
}
