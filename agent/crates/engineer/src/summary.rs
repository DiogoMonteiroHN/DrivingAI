//! Resumo por voz no fim da sessão (PLANO §4.18): voltas, melhor volta, volta ideal, o que
//! correu bem, as 3 coisas a melhorar (curva e placa/velocidade) e o objetivo para a próxima sessão.
//!
//! Só com dados medidos: a melhor volta e a volta ideal usam só voltas válidas, completas,
//! sem boxes e com o tempo oficial do jogo (nunca um tempo estimado).

use drivingai_core::{DEFAULT_MICROSECTORS, Lap};

use crate::corners::{Corner, CornerAdvice, compare, detect_corners, renumber_like};
use crate::live::{Condition, MIN_LOSS_MS};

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

/// Conselhos só das voltas recentes (as que têm todas as amostras e mostram o hábito de
/// agora, não um erro já corrigido no início da sessão).
pub const TIP_LAPS: usize = drivingai_core::lap::FULL_DETAIL_LAPS;

/// As frases do resumo, pela ordem em que se dizem. Vazio se não houver voltas.
///
/// - `conditions`: a condição (seco, chuva…) de cada volta; melhor volta, volta ideal e
///   conselhos usam só as voltas na condição da última volta que conta (nunca chuva contra
///   seco).
/// - `fixed`: a numeração das curvas da sessão (a da tabela curva a curva).
/// - `ended`: `true` quando o jogo disse que a sessão acabou; `false` num resumo "até agora"
///   (o jogo parou de enviar, mas pode ser só uma pausa).
/// - `race`: sessão de corrida (a volta 1 sai da grelha parada: não serve de comparação).
pub fn session_summary(
    laps: &[Lap],
    conditions: &[(u8, Condition)],
    fixed: &[Corner],
    ended: bool,
    race: bool,
) -> Vec<String> {
    if laps.is_empty() {
        return Vec::new();
    }
    let cond = |l: &Lap| {
        conditions
            .iter()
            .rev()
            .find(|(n, _)| *n == l.number)
            .map(|(_, c)| *c)
    };
    let contam_todas: Vec<&Lap> = laps.iter().filter(|l| official(l)).collect();
    let total = laps.len();
    let voltas = if total == 1 { "volta" } else { "voltas" };
    let cabeca = if ended {
        "Sessão terminada"
    } else {
        "Resumo até agora"
    };
    let mut out = vec![match contam_todas.len() {
        0 => format!("{cabeca}: {total} {voltas}, nenhuma conta para a melhor volta."),
        1 => format!("{cabeca}: {total} {voltas}, 1 conta para a melhor volta."),
        v => format!("{cabeca}: {total} {voltas}, {v} contam para a melhor volta."),
    }];
    // Só a condição da última volta que conta (a de agora).
    let Some(agora) = contam_todas.last().map(|l| cond(l)) else {
        return out;
    };
    let oficiais: Vec<&Lap> = contam_todas
        .iter()
        .copied()
        .filter(|l| cond(l) == agora)
        .collect();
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
            "A volta ideal seria {}: ainda há {} segundos a ganhar.",
            spoken_time(ideal),
            tenths(best.time_ms - ideal)
        ));
    }
    let mudou = oficiais.len() < contam_todas.len();
    if let Some(bem) = went_well(&oficiais, best, race, mudou) {
        out.push(bem);
    }
    // Curvas da melhor volta, com a numeração da sessão.
    let detetadas = detect_corners(best);
    let corners = if fixed.is_empty() {
        detetadas
    } else {
        renumber_like(fixed, &detetadas)
    };
    let tips = top_tips(&oficiais, best, &corners);
    match tips.len() {
        0 => {}
        1 => out.push("Uma coisa a melhorar.".into()),
        2 => out.push("Duas coisas a melhorar.".into()),
        _ => out.push("Três coisas a melhorar.".into()),
    }
    out.extend(tips.into_iter().map(|a| a.message));
    let alvo = ideal.filter(|&i| i < best.time_ms).unwrap_or(best.time_ms);
    out.push(format!(
        "Objetivo para a próxima sessão: {}.",
        spoken_time(alvo)
    ));
    out
}

/// O que correu bem (só factos medidos): quanto se melhorou desde a primeira volta que
/// contou (nunca em corrida: a volta 1 sai da grelha parada), ou quantas outras voltas
/// ficaram a menos de meio segundo da melhor (regularidade).
fn went_well(oficiais: &[&Lap], best: &Lap, race: bool, mudou_condicao: bool) -> Option<String> {
    let primeira = oficiais.first()?;
    let ganho = primeira.time_ms.saturating_sub(best.time_ms);
    if !race && primeira.number != best.number && ganho >= 100 {
        let desde = if mudou_condicao {
            "desde a primeira volta nestas condições"
        } else {
            "desde a primeira volta que contou"
        };
        return Some(format!(
            "Correu bem: melhoraste {} segundos {desde}.",
            tenths(ganho)
        ));
    }
    let perto = oficiais
        .iter()
        .filter(|l| l.number != best.number && l.time_ms < best.time_ms + 500)
        .count();
    (perto >= 2)
        .then(|| format!("Correu bem: {perto} voltas a menos de meio segundo da tua melhor."))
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

/// As curvas onde se perdeu mais tempo nas voltas recentes, face à melhor volta. O
/// conselho é o da volta mais recente que perde nessa curva (o hábito de agora, não um
/// erro isolado). Só conselhos com um problema concreto (placa, velocidade, mudança).
fn top_tips(oficiais: &[&Lap], best: &Lap, corners: &[Corner]) -> Vec<CornerAdvice> {
    let recentes = oficiais
        .iter()
        .filter(|l| !(l.number == best.number && l.time_ms == best.time_ms))
        .rev()
        .take(TIP_LAPS);
    // (curva, perda total, conselho da volta mais recente)
    let mut por_curva: Vec<(u8, f32, CornerAdvice)> = Vec::new();
    for l in recentes {
        for a in compare(l, best, corners, MIN_LOSS_MS) {
            if a.findings.is_empty() {
                continue;
            }
            match por_curva.iter_mut().find(|(c, _, _)| *c == a.corner) {
                // As voltas vêm da mais recente para a mais antiga: o conselho fica o 1.º.
                Some((_, total, _)) => *total += a.loss_ms,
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
        assert!(session_summary(&[], &[], &[], true, false).is_empty());
    }

    #[test]
    fn summary_has_best_lap_tips_and_target() {
        let best = make_lap(3, &track());
        let mut slow = track();
        slow[0] = spec(700.0, 75.0, 2); // curva 1 mais lenta
        let laps = vec![make_lap(1, &slow), make_lap(2, &slow), best];
        let r = session_summary(&laps, &[], &[], true, false);
        assert_eq!(
            r[0],
            "Sessão terminada: 3 voltas, 3 contam para a melhor volta."
        );
        assert!(
            r[1].starts_with("A tua melhor volta foi a volta 3: "),
            "{r:?}"
        );
        assert!(
            r.iter()
                .any(|l| l.ends_with("coisa a melhorar.") || l.ends_with("coisas a melhorar.")),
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
        let r = session_summary(&[quick, invalid, ok], &[], &[], true, false);
        assert_eq!(
            r[0],
            "Sessão terminada: 3 voltas, 1 conta para a melhor volta."
        );
        assert!(
            r[1].starts_with("A tua melhor volta foi a volta 3"),
            "{r:?}"
        );
        // Sem voltas válidas: só a contagem.
        let mut bad = make_lap(1, &track());
        bad.valid = false;
        assert_eq!(
            session_summary(&[bad], &[], &[], false, false),
            vec!["Resumo até agora: 1 volta, nenhuma conta para a melhor volta.".to_string()]
        );
    }

    #[test]
    fn what_went_well_is_only_measured_facts() {
        let mut lenta = make_lap(1, &track());
        lenta.time_ms += 1_200;
        let r = session_summary(&[lenta, make_lap(2, &track())], &[], &[], true, false);
        assert!(
            r.iter()
                .any(|l| l
                    == "Correu bem: melhoraste 1,2 segundos desde a primeira volta que contou."),
            "{r:?}"
        );
        // A primeira foi a melhor, mas outras 2 perto dela: regularidade.
        let r = session_summary(
            &[
                make_lap(1, &track()),
                make_lap(2, &track()),
                make_lap(3, &track()),
            ],
            &[],
            &[],
            true,
            false,
        );
        assert!(
            r.iter()
                .any(|l| l == "Correu bem: 2 voltas a menos de meio segundo da tua melhor."),
            "{r:?}"
        );
        // Corrida: a volta 1 sai da grelha parada; não se compara com ela.
        let mut arranque = make_lap(1, &track());
        arranque.time_ms += 4_000;
        let r = session_summary(&[arranque, make_lap(2, &track())], &[], &[], true, true);
        assert!(!r.iter().any(|l| l.contains("melhoraste")), "{r:?}");
        // Uma volta só: nada a dizer (não se inventa).
        let r = session_summary(&[make_lap(1, &track())], &[], &[], true, false);
        assert!(!r.iter().any(|l| l.starts_with("Correu bem")), "{r:?}");
    }

    #[test]
    fn rain_laps_are_never_compared_with_a_dry_best() {
        // Voltas 1-2 em seco (rápidas), 3-4 à chuva (mais lentas na curva 1).
        let mut chuva = track();
        chuva[0] = spec(700.0, 70.0, 2);
        let mut seca = make_lap(1, &track());
        seca.time_ms -= 3_000;
        let laps = vec![
            seca,
            make_lap(2, &track()),
            make_lap(3, &chuva),
            make_lap(4, &chuva),
        ];
        let cond = [
            (1, Condition::Dry),
            (2, Condition::Dry),
            (3, Condition::HeavyRain),
            (4, Condition::HeavyRain),
        ];
        let r = session_summary(&laps, &cond, &[], true, false);
        // A melhor é a da chuva (a condição de agora), não a seca.
        assert!(
            r[1].starts_with("A tua melhor volta foi a volta 3"),
            "{r:?}"
        );
        // Iguais entre si: nada a melhorar na curva 1 face à chuva.
        assert!(!r.iter().any(|l| l.starts_with("Curva 1")), "{r:?}");
    }

    #[test]
    fn ideal_lap_line_when_microsectors_beat_the_best() {
        // Volta 1 rápida no início, volta 2 rápida no fim: a ideal junta as duas.
        let mut a = track();
        a[2] = spec(3000.0, 100.0, 3);
        let mut b = track();
        b[0] = spec(700.0, 75.0, 2);
        let r = session_summary(&[make_lap(1, &a), make_lap(2, &b)], &[], &[], true, false);
        assert!(
            r.iter().any(|l| l.starts_with("A volta ideal seria ")),
            "{r:?}"
        );
        assert!(r.iter().any(|l| l.contains("a ganhar")), "{r:?}");
    }
}

/// Briefing do desafio desta pista (passo 3.8), a partir dos desafios da conta: a margem da
/// melhor volta para a volta ideal e a curva onde mais se perde. `None` se não há nada que
/// valha a pena dizer (margem pequena e sem curva). Não é tempo real: vai para a voz da
/// conversa.
pub fn challenge_briefing(
    margem_ms: Option<u32>,
    curva: Option<u8>,
    perda_ms: Option<u32>,
) -> Option<String> {
    let margem = margem_ms.filter(|&m| m >= 100);
    let curva = curva.zip(perda_ms.filter(|&p| p >= 50));
    match (margem, curva) {
        (None, None) => None,
        (Some(m), None) => Some(format!(
            "Desafio nesta pista: a tua volta ideal está {} segundos abaixo da tua melhor.",
            tenths(m)
        )),
        (None, Some((c, p))) => Some(format!(
            "Desafio nesta pista: onde mais perdes é a curva {c}, cerca de {} segundos por volta.",
            tenths(p)
        )),
        (Some(m), Some((c, p))) => Some(format!(
            "Desafio nesta pista: a tua volta ideal está {} segundos abaixo da tua melhor. Onde mais perdes é a curva {c}, cerca de {} segundos por volta.",
            tenths(m),
            tenths(p)
        )),
    }
}

#[cfg(test)]
mod challenge_tests {
    use super::challenge_briefing;

    #[test]
    fn says_the_margin_and_the_corner_only_when_worth_it() {
        assert_eq!(challenge_briefing(None, None, None), None);
        assert_eq!(
            challenge_briefing(Some(40), Some(5), Some(20)),
            None,
            "pouco demais"
        );
        assert_eq!(
            challenge_briefing(Some(700), Some(5), Some(180)).unwrap(),
            "Desafio nesta pista: a tua volta ideal está 0,7 segundos abaixo da tua melhor. Onde mais perdes é a curva 5, cerca de 0,2 segundos por volta."
        );
        assert!(
            challenge_briefing(Some(1_250), None, None)
                .unwrap()
                .contains("1,3 segundos")
        );
        assert!(
            challenge_briefing(None, Some(3), Some(400))
                .unwrap()
                .contains("curva 3")
        );
    }
}
