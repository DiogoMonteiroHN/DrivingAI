//! Resumo por voz no fim da sessão (PLANO §4.18): voltas, melhor volta, volta ideal, as
//! 3 coisas a melhorar (curva e placa/velocidade) e o objetivo para a próxima sessão.
//!
//! Só com dados medidos: a melhor volta e a volta ideal usam só voltas válidas, completas,
//! sem boxes e com o tempo oficial do jogo (nunca um tempo estimado).

use drivingai_core::{DEFAULT_MICROSECTORS, Lap};

use crate::corners::{Corner, CornerAdvice, compare};
use crate::live::MIN_LOSS_MS;

/// Máximo de coisas a melhorar no resumo.
pub const MAX_TIPS: usize = 3;

/// Tempo dito pelo engenheiro: "1 minuto e 23,456 segundos", "58,031 segundos".
pub fn spoken_time(ms: u32) -> String {
    let min = ms / 60_000;
    let s = (ms % 60_000) / 1000;
    let mil = ms % 1000;
    let seg = format!("{s},{mil:03} segundos");
    match min {
        0 => seg,
        1 => format!("1 minuto e {seg}"),
        n => format!("{n} minutos e {seg}"),
    }
}

/// Segundos com décimas: "0,4".
fn tenths(ms: u32) -> String {
    let d = (ms + 50) / 100;
    format!("{},{}", d / 10, d % 10)
}

/// Conta para o resumo: válida, completa, sem boxes e com o tempo oficial.
fn official(l: &Lap) -> bool {
    l.usable() && !l.time_estimated
}

/// As frases do resumo, pela ordem em que se dizem. Vazio se não houver voltas.
/// `corners` são as curvas da referência da sessão (para os conselhos).
pub fn session_summary(laps: &[Lap], corners: &[Corner]) -> Vec<String> {
    if laps.is_empty() {
        return Vec::new();
    }
    let oficiais: Vec<&Lap> = laps.iter().filter(|l| official(l)).collect();
    let total = laps.len();
    let voltas = if total == 1 { "volta" } else { "voltas" };
    let mut out = vec![match oficiais.len() {
        0 => format!("Sessão terminada: {total} {voltas}, nenhuma válida."),
        1 => format!("Sessão terminada: {total} {voltas}, 1 válida."),
        v => format!("Sessão terminada: {total} {voltas}, {v} válidas."),
    }];
    // A melhor: a mais rápida; empate, a primeira a fazer o tempo.
    let Some(best) = oficiais
        .iter()
        .copied()
        .min_by_key(|l| (l.time_ms, l.number))
    else {
        return out;
    };
    out.push(format!(
        "A tua melhor volta foi a volta {}: {}.",
        best.number,
        spoken_time(best.time_ms)
    ));
    // Volta ideal: a soma dos melhores microsetores medidos.
    let ideal = ideal_ms(&oficiais);
    if let Some(ideal) = ideal
        && ideal + 50 <= best.time_ms
    {
        out.push(format!(
            "A volta ideal seria {}: tens {} segundos para encontrar.",
            spoken_time(ideal),
            tenths(best.time_ms - ideal)
        ));
    }
    let tips = top_tips(&oficiais, best, corners);
    match tips.len() {
        0 => {}
        1 => out.push("Uma coisa a melhorar:".into()),
        2 => out.push("Duas coisas a melhorar:".into()),
        _ => out.push("Três coisas a melhorar:".into()),
    }
    out.extend(tips.into_iter().map(|a| a.message));
    let alvo = ideal.filter(|&i| i < best.time_ms).unwrap_or(best.time_ms);
    out.push(format!(
        "Objetivo para a próxima sessão: {}.",
        spoken_time(alvo)
    ));
    out
}

/// Soma dos melhores microsetores medidos (só voltas com o tempo oficial).
fn ideal_ms(oficiais: &[&Lap]) -> Option<u32> {
    let mut best: Option<Vec<u32>> = None;
    for l in oficiais {
        let Some(ms) = l.measured_microsectors_ms(DEFAULT_MICROSECTORS) else {
            continue;
        };
        match &mut best {
            None => best = Some(ms),
            Some(b) => b.iter_mut().zip(&ms).for_each(|(x, y)| *x = (*x).min(*y)),
        }
    }
    best.map(|b| b.iter().sum())
}

/// As curvas onde se perdeu mais tempo ao longo da sessão, face à melhor volta, com o
/// conselho da volta em que se perdeu mais nessa curva.
fn top_tips(oficiais: &[&Lap], best: &Lap, corners: &[Corner]) -> Vec<CornerAdvice> {
    let mut por_curva: Vec<(u8, f32, CornerAdvice)> = Vec::new();
    for l in oficiais {
        if l.number == best.number && l.time_ms == best.time_ms {
            continue;
        }
        for a in compare(l, best, corners, MIN_LOSS_MS) {
            match por_curva.iter_mut().find(|(c, _, _)| *c == a.corner) {
                Some((_, total, pior)) => {
                    *total += a.loss_ms;
                    if a.loss_ms > pior.loss_ms {
                        *pior = a;
                    }
                }
                None => por_curva.push((a.corner, a.loss_ms, a)),
            }
        }
    }
    por_curva.sort_by(|a, b| b.1.total_cmp(&a.1));
    por_curva
        .into_iter()
        .take(MAX_TIPS)
        .map(|(_, _, a)| a)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corners::detect_corners;
    use crate::testlaps::{make_lap, spec, track};

    #[test]
    fn spoken_times() {
        assert_eq!(spoken_time(83_456), "1 minuto e 23,456 segundos");
        assert_eq!(spoken_time(58_031), "58,031 segundos");
        assert_eq!(spoken_time(125_005), "2 minutos e 5,005 segundos");
        assert_eq!(tenths(440), "0,4");
        assert_eq!(tenths(1_050), "1,1");
    }

    #[test]
    fn nothing_to_say_without_laps() {
        assert!(session_summary(&[], &[]).is_empty());
    }

    #[test]
    fn summary_has_best_lap_tips_and_target() {
        let best = make_lap(3, &track());
        let mut slow = track();
        slow[0] = spec(700.0, 75.0, 2); // curva 1 mais lenta
        let laps = vec![make_lap(1, &slow), make_lap(2, &slow), best.clone()];
        let corners = detect_corners(&best);
        let r = session_summary(&laps, &corners);
        assert_eq!(r[0], "Sessão terminada: 3 voltas, 3 válidas.");
        assert!(
            r[1].starts_with("A tua melhor volta foi a volta 3: "),
            "{r:?}"
        );
        assert!(
            r.iter()
                .any(|l| l.ends_with("coisa a melhorar:") || l.ends_with("coisas a melhorar:")),
            "{r:?}"
        );
        assert!(r.iter().any(|l| l.starts_with("Curva 1")), "{r:?}");
        assert!(
            r.last()
                .unwrap()
                .starts_with("Objetivo para a próxima sessão: ")
        );
    }

    #[test]
    fn estimated_or_invalid_laps_never_become_the_best() {
        let mut quick = make_lap(1, &track());
        quick.time_ms -= 5_000;
        quick.time_estimated = true;
        let mut invalid = make_lap(2, &track());
        invalid.time_ms -= 4_000;
        invalid.valid = false;
        let ok = make_lap(3, &track());
        let r = session_summary(&[quick, invalid, ok.clone()], &detect_corners(&ok));
        assert_eq!(r[0], "Sessão terminada: 3 voltas, 1 válida.");
        assert!(
            r[1].starts_with("A tua melhor volta foi a volta 3"),
            "{r:?}"
        );
        // Sem voltas válidas: só a contagem.
        let mut bad = make_lap(1, &track());
        bad.valid = false;
        assert_eq!(
            session_summary(&[bad], &[]),
            vec!["Sessão terminada: 1 volta, nenhuma válida.".to_string()]
        );
    }
}
