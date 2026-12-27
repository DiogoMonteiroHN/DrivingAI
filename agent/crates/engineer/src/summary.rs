//! Resumo por voz no fim da sessão (PLANO §4.18): voltas, melhor volta, volta ideal, o que
//! correu bem, as 3 coisas a melhorar (curva e metros/velocidade) e o objetivo para a próxima sessão.
//!
//! Só com dados medidos: a melhor volta e a volta ideal usam só voltas válidas, completas,
//! sem boxes e com o tempo oficial do jogo (nunca um tempo estimado).

use drivingai_core::{DEFAULT_MICROSECTORS, Lap};

use crate::corners::{Corner, CornerAdvice, compare, renumber_like};
use crate::energy::EnergyFacts;
use crate::lingua::Lingua;
use crate::live::{Condition, MIN_LOSS_MS};
use crate::official::OfficialCorner;
use crate::para_voz::decimas;
use crate::zones::Zones;

/// Máximo de coisas a melhorar no resumo.
pub const MAX_TIPS: usize = 3;

/// Tempo como se escreve nas frases da voz da conversa: "1 minuto e 23,456 segundos",
/// "58,031 segundos". O ecrã mostra-o assim; a voz di-lo às décimas ([`crate::para_voz`]).
pub fn spoken_time(ms: u32) -> String {
    spoken_time_in(ms, Lingua::PtPt)
}

/// [`spoken_time`] na língua da voz ("1 minute 23.456" em EN, como na rádio britânica).
pub fn spoken_time_in(ms: u32, l: Lingua) -> String {
    let min = ms / 60_000;
    let s = format!("{}{}{:03}", (ms % 60_000) / 1000, l.decimal(), ms % 1000);
    match (l, min) {
        (Lingua::EnGb, 0) => format!("{s} seconds"),
        (Lingua::EnGb, 1) => format!("1 minute {s}"),
        (Lingua::EnGb, n) => format!("{n} minutes {s}"),
        (_, 0) => format!("{s} segundos"),
        (Lingua::EsEs, 1) => format!("1 minuto y {s} segundos"),
        (Lingua::EsEs, n) => format!("{n} minutos y {s} segundos"),
        (_, 1) => format!("1 minuto e {s} segundos"),
        (_, n) => format!("{n} minutos e {s} segundos"),
    }
}

/// Segundos com décimas: "0,4" ("0.4" em EN).
fn tenths(ms: u32, l: Lingua) -> String {
    let d = decimas(ms);
    format!("{}{}{}", d / 10, l.decimal(), d % 10)
}

/// Conta para o resumo: válida, completa, sem boxes e com o tempo oficial.
fn official(l: &Lap) -> bool {
    l.usable() && !l.time_estimated
}

/// Conselhos só das voltas recentes (as que têm todas as amostras e mostram o hábito de
/// agora, não um erro já corrigido no início da sessão).
pub const TIP_LAPS: usize = drivingai_core::lap::FULL_DETAIL_LAPS;

/// O conselho de uma curva numa volta, comparada com a melhor: só o que é justo pedir ao piloto
/// ([`crate::live::LiveCoach::fair_in_lap`]). Recebe a volta, a melhor, a curva e o conselho.
pub type Fair<'a> = dyn Fn(&Lap, &Lap, &Corner, CornerAdvice) -> Option<CornerAdvice> + 'a;

/// O que se sabe das voltas além do que elas trazem.
pub struct LapFacts<'a> {
    /// A condição (seco, chuva…) de cada volta; melhor volta, volta ideal e conselhos usam só as
    /// voltas na condição da última volta que conta (nunca chuva contra seco). As que não se podem
    /// comparar com nenhuma (começou a chover a meio) ficam de fora desta lista.
    pub conditions: &'a [(u8, Condition)],
    pub fair: &'a Fair<'a>,
    /// As curvas oficiais da pista (vazio: a numeração é a da app).
    pub official: &'a [OfficialCorner],
    /// Combustível a mais numa corrida inteira: voltas que sobraram, e quantas menos se podem levar
    /// ([`crate::fuel_lift::fuel_too_much`]).
    pub fuel_left: Option<(f32, u8)>,
    /// A bateria numa corrida que acabou. `None`: não se mediu, ou ainda não acabou.
    pub energy: Option<EnergyFacts>,
}

/// As frases do resumo, pela ordem em que se dizem. Vazio se não houver voltas.
///
/// - `fixed`: a numeração das curvas da sessão (a da tabela curva a curva).
/// - `ended`: `true` quando o jogo disse que a sessão acabou; `false` num resumo "até agora"
///   (o jogo parou de enviar, mas pode ser só uma pausa).
/// - `race`: sessão de corrida (a volta 1 sai da grelha parada: não serve de comparação).
/// - `l`: a língua da voz.
/// - `traduzir`: o conselho de uma curva (escrito em PT-PT) na língua da voz, ou `None` se
///   não houver texto nessa língua (não se diz). A contagem ("Duas coisas a melhorar")
///   faz-se depois, só com os que se dizem.
pub fn session_summary(
    laps: &[Lap],
    facts: &LapFacts,
    fixed: &[Corner],
    ended: bool,
    race: bool,
    l: Lingua,
    traduzir: &dyn Fn(&str) -> Option<String>,
) -> Vec<String> {
    if laps.is_empty() {
        return Vec::new();
    }
    let cond = |l: &Lap| {
        facts
            .conditions
            .iter()
            .rev()
            .find(|(n, _)| *n == l.number)
            .map(|(_, c)| *c)
    };
    let contam_todas: Vec<&Lap> = laps.iter().filter(|l| official(l)).collect();
    let total = laps.len();
    let mut out = vec![t::cabeca(l, ended, total, contam_todas.len())];
    let sobrou = facts.fuel_left.map(|(voltas, menos)| {
        // Arredondado para baixo: nunca sobrou mais do que se diz.
        let d = (voltas * 10.0) as u32;
        let voltas = format!("{}{}{}", d / 10, l.decimal(), d % 10);
        t::sobrou_combustivel(l, &voltas, menos)
    });
    let sobrou = sobrou.into_iter().chain(battery_facts(facts.energy, l));
    // Só a condição da última volta que conta (a de agora).
    let agora = contam_todas.iter().rev().find_map(|l| cond(l));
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
        out.extend(sobrou);
        return out;
    };
    out.push(t::melhor(l, best.number, &spoken_time_in(best.time_ms, l)));
    // Volta ideal: a soma dos melhores microsetores medidos.
    let ideal = ideal_ms(&oficiais);
    if let Some(ideal) = ideal
        && ideal + 50 <= best.time_ms
    {
        // O que falta é a diferença entre os dois tempos como a voz os diz (às décimas):
        // "35,3 … 34,9 … quatro décimas". Iguais às décimas: não se diz.
        let ganho = decimas(best.time_ms) - decimas(ideal);
        if ganho > 0 {
            out.push(t::ideal(
                l,
                &spoken_time_in(ideal, l),
                &tenths(ganho * 100, l),
            ));
        }
    }
    let mudou = oficiais.len() < contam_todas.len();
    if let Some(bem) = went_well(&oficiais, best, race, mudou, l) {
        out.push(bem);
    }
    out.extend(sobrou);
    // Curvas da melhor volta, com a numeração da sessão (e nos sítios da sessão).
    let zonas = Zones::known(fixed).with_reference(best);
    let detetadas = zonas.corners().to_vec();
    let corners = if fixed.is_empty() {
        detetadas
    } else {
        renumber_like(facts.official, fixed, &detetadas)
    };
    // Só os conselhos que se dizem nesta língua; a contagem vem depois.
    let tips: Vec<String> = top_tips(&oficiais, best, &corners, facts.fair)
        .into_iter()
        .filter_map(|a| traduzir(&a.message))
        .collect();
    if let Some(c) = t::coisas(l, tips.len()) {
        out.push(c.into());
    }
    out.extend(tips);
    let alvo = ideal.filter(|&i| i < best.time_ms).unwrap_or(best.time_ms);
    out.push(t::objetivo(l, &spoken_time_in(alvo, l)));
    out
}

/// A bateria numa corrida: só o que se mediu, sem conselho. Uma vez só não se conta.
fn battery_facts(e: Option<EnergyFacts>, l: Lingua) -> Vec<String> {
    let e = e.unwrap_or_default();
    // Poucas metas em muitas: não é o costume dele.
    let often = e.low >= 2 && u16::from(e.low) * 5 >= u16::from(e.lines);
    let low = often.then(|| t::metas_sem_bateria(l, e.low, e.lines));
    let ran_out = e.ran_out.filter(|(_, laps)| *laps >= 2);
    let ran_out = ran_out.map(|(corner, laps)| t::ficou_sem_bateria(l, corner, laps));
    low.into_iter().chain(ran_out).collect()
}

/// O que correu bem (só factos medidos): quanto se melhorou desde a primeira volta que
/// contou (nunca em corrida: a volta 1 sai da grelha parada), ou quantas outras voltas
/// ficaram a menos de meio segundo da melhor (regularidade).
fn went_well(
    oficiais: &[&Lap],
    best: &Lap,
    race: bool,
    mudou_condicao: bool,
    l: Lingua,
) -> Option<String> {
    let primeira = oficiais.first()?;
    let ganho = primeira.time_ms.saturating_sub(best.time_ms);
    if !race && primeira.number != best.number && ganho >= 100 {
        return Some(t::melhoraste(l, &tenths(ganho, l), mudou_condicao));
    }
    let perto = oficiais
        .iter()
        .filter(|l| l.number != best.number && l.time_ms < best.time_ms + 500)
        .count();
    (perto >= 2).then(|| t::regular(l, perto))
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
/// erro isolado). Só conselhos com um problema concreto (travagem, velocidade, mudança).
fn top_tips(oficiais: &[&Lap], best: &Lap, corners: &[Corner], fair: &Fair) -> Vec<CornerAdvice> {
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
            let curva = corners.iter().find(|c| c.number == a.corner);
            let Some(a) = curva.and_then(|c| fair(l, best, c, a)) else {
                continue;
            };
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

    const PT: Lingua = Lingua::PtPt;
    fn igual(m: &str) -> Option<String> {
        Some(m.to_string())
    }

    /// O resumo sem nada contra pedir ao piloto o que a melhor volta fez.
    pub(super) fn session_summary(
        laps: &[Lap],
        conditions: &[(u8, Condition)],
        fixed: &[Corner],
        ended: bool,
        race: bool,
        l: Lingua,
        traduzir: &dyn Fn(&str) -> Option<String>,
    ) -> Vec<String> {
        let facts = LapFacts {
            conditions,
            fair: &|_, _, _, a| Some(a),
            official: &[],
            fuel_left: None,
            energy: None,
        };
        super::session_summary(laps, &facts, fixed, ended, race, l, traduzir)
    }

    /// Uma volta que não se compara com as outras (choveu a meio) não é a melhor, nem decide a
    /// condição; e só se dizem os conselhos justos para o carro de cada volta.
    #[test]
    fn a_lap_of_no_condition_and_an_unfair_tip_stay_out() {
        let mut cedo = track();
        cedo[0].decel = 22.0;
        let mut mista = make_lap(4, &track());
        mista.time_ms -= 2_000;
        let laps = [
            make_lap(1, &track()),
            make_lap(2, &cedo),
            make_lap(3, &cedo),
            mista,
        ];
        let conditions = [1, 2, 3].map(|n| (n, Condition::LightRain));
        let resumo = |fair: &Fair| {
            let conditions = &conditions;
            let facts = LapFacts {
                conditions,
                fair,
                official: &[],
                fuel_left: None,
                energy: None,
            };
            super::session_summary(&laps, &facts, &[], true, true, PT, &igual)
        };
        let dica = "Curva 1: trava 15 metros mais tarde.";
        let r = resumo(&|_, _, _, a| Some(a));
        assert!(
            r[1].starts_with("A tua melhor volta foi a volta 1"),
            "{r:?}"
        );
        assert!(r.iter().any(|t| t == dica), "{r:?}");
        let r = resumo(&|l, melhor, c, a| {
            assert_eq!((melhor.number, c.number), (1, a.corner));
            (l.number == 9).then_some(a)
        });
        assert!(!r.iter().any(|t| t.starts_with("Curva ")), "{r:?}");
    }

    /// O combustível que sobrou diz-se nas 4 línguas, também sem nenhuma volta que conte.
    #[test]
    fn the_fuel_left_is_in_the_summary_in_every_language() {
        let voltas = |valid: bool| {
            let mut v = [make_lap(1, &track()), make_lap(2, &track())];
            v.iter_mut().for_each(|l| l.valid = valid);
            v
        };
        let resumo = |valid: bool, l: Lingua, fuel_left: Option<(f32, u8)>| {
            let facts = LapFacts {
                conditions: &[],
                fair: &|_, _, _, a| Some(a),
                official: &[],
                fuel_left,
                energy: None,
            };
            super::session_summary(&voltas(valid), &facts, &[], true, true, l, &igual)
        };
        for (l, uma, voz, tres) in [
            (
                PT,
                "Sobraram 2,4 voltas de combustível. Numa corrida igual podes levar menos 1 volta.",
                "Sobraram duas vírgula quatro voltas",
                "menos 3 voltas.",
            ),
            (
                Lingua::PtBr,
                "Sobraram 2,4 voltas de combustível. Numa corrida igual, você pode levar 1 volta a menos.",
                "Sobraram duas vírgula quatro voltas",
                "3 voltas a menos.",
            ),
            (
                Lingua::EsEs,
                "Han sobrado 2,4 vueltas de combustible. En una carrera igual puedes llevar 1 vuelta menos.",
                "Han sobrado dos coma cuatro vueltas",
                "3 vueltas menos.",
            ),
            (
                Lingua::EnGb,
                "You finished with 2.4 laps of fuel left. For a race like this you can carry 1 lap less.",
                "You finished with two point four laps",
                "3 laps less.",
            ),
        ] {
            for valid in [true, false] {
                let r = resumo(valid, l, Some((2.49, 1)));
                assert_eq!(r.iter().filter(|t| *t == uma).count(), 1, "{r:?}");
            }
            let dito = crate::para_voz(uma, l);
            assert!(dito.starts_with(voz), "{dito}");
            let r = resumo(true, l, Some((4.0, 3)));
            assert!(r.iter().any(|t| t.ends_with(tres)), "{r:?}");
            let r = resumo(true, l, None).join(" ").to_lowercase();
            assert!(!r.contains("combust") && !r.contains("fuel"), "{r}");
        }
    }

    /// A bateria: factos, sem conselho, nas 4 línguas, também sem nenhuma volta que conte.
    #[test]
    fn the_battery_facts_are_in_the_summary_in_every_language() {
        let resumo = |valid: bool, l: Lingua, low: u8, lines: u8, ran_out: Option<(u8, u8)>| {
            let mut laps = vec![make_lap(1, &track()), make_lap(2, &track())];
            laps.iter_mut().for_each(|x| x.valid = valid);
            let facts = LapFacts {
                conditions: &[],
                fair: &|_, _, _, a| Some(a),
                official: &[],
                fuel_left: None,
                energy: Some(EnergyFacts {
                    lines,
                    low,
                    ran_out,
                }),
            };
            super::session_summary(&laps, &facts, &[], true, true, l, &igual)
        };
        for (l, metas, reta) in [
            (
                PT,
                "Passaste 7 de 20 metas com menos de 15 % da bateria.",
                "Ficaste sem bateria no fim da reta para a curva 8 em 5 voltas.",
            ),
            (
                Lingua::PtBr,
                "Você passou 7 de 20 vezes na linha com menos de 15 % da bateria.",
                "Você ficou sem bateria no fim da reta para a curva 8 em 5 voltas.",
            ),
            (
                Lingua::EsEs,
                "Pasaste 7 de 20 veces por meta con menos del 15 % de la batería.",
                "Te quedaste sin batería al final de la recta hacia la curva 8 en 5 vueltas.",
            ),
            (
                Lingua::EnGb,
                "You crossed the line with less than 15% battery on 7 of 20 laps.",
                "You ran out of battery at the end of the straight into Turn 8 on 5 laps.",
            ),
        ] {
            for valid in [true, false] {
                let r = resumo(valid, l, 7, 20, Some((8, 5)));
                for uma in [metas, reta] {
                    assert_eq!(r.iter().filter(|t| *t == uma).count(), 1, "{r:?}");
                }
            }
            // Uma vez só, ou poucas metas em muitas: não se conta.
            for r in [
                resumo(true, l, 1, 3, Some((8, 1))),
                resumo(true, l, 2, 20, None),
                resumo(true, l, 0, 0, None),
            ] {
                let r = r.join(" ").to_lowercase();
                assert!(!r.contains("bater") && !r.contains("batter"), "{r}");
            }
        }
    }

    #[test]
    fn spoken_times() {
        assert_eq!(spoken_time(83_456), "1 minuto e 23,456 segundos");
        assert_eq!(spoken_time(58_031), "58,031 segundos");
        assert_eq!(spoken_time(125_005), "2 minutos e 5,005 segundos");
        assert_eq!(tenths(440, PT), "0,4");
        assert_eq!(tenths(1_050, PT), "1,1");
    }

    #[test]
    fn nothing_to_say_without_laps() {
        assert!(session_summary(&[], &[], &[], true, false, PT, &igual).is_empty());
    }

    #[test]
    fn summary_has_best_lap_tips_and_target() {
        let best = make_lap(3, &track());
        let mut slow = track();
        slow[0] = spec(700.0, 75.0, 2); // curva 1 mais lenta
        let laps = vec![make_lap(1, &slow), make_lap(2, &slow), best];
        let r = session_summary(&laps, &[], &[], true, false, PT, &igual);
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
        let r = session_summary(&[quick, invalid, ok], &[], &[], true, false, PT, &igual);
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
            session_summary(&[bad], &[], &[], false, false, PT, &igual),
            vec!["Resumo até agora: 1 volta, nenhuma conta para a melhor volta.".to_string()]
        );
    }

    #[test]
    fn what_went_well_is_only_measured_facts() {
        let mut lenta = make_lap(1, &track());
        lenta.time_ms += 1_200;
        let r = session_summary(
            &[lenta, make_lap(2, &track())],
            &[],
            &[],
            true,
            false,
            PT,
            &igual,
        );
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
            PT,
            &igual,
        );
        assert!(
            r.iter()
                .any(|l| l == "Correu bem: 2 voltas a menos de meio segundo da tua melhor."),
            "{r:?}"
        );
        // Corrida: a volta 1 sai da grelha parada; não se compara com ela.
        let mut arranque = make_lap(1, &track());
        arranque.time_ms += 4_000;
        let r = session_summary(
            &[arranque, make_lap(2, &track())],
            &[],
            &[],
            true,
            true,
            PT,
            &igual,
        );
        assert!(!r.iter().any(|l| l.contains("melhoraste")), "{r:?}");
        // Uma volta só: nada a dizer (não se inventa).
        let r = session_summary(&[make_lap(1, &track())], &[], &[], true, false, PT, &igual);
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
        let r = session_summary(&laps, &cond, &[], true, false, PT, &igual);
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
        let r = session_summary(
            &[make_lap(1, &a), make_lap(2, &b)],
            &[],
            &[],
            true,
            false,
            PT,
            &igual,
        );
        assert!(
            r.iter().any(|l| l.starts_with("A volta ideal seria ")),
            "{r:?}"
        );
        assert!(r.iter().any(|l| l.contains("a ganhar")), "{r:?}");
    }

    /// O que falta para a volta ideal bate certo com os dois tempos como a voz os diz (às
    /// décimas): nunca "35,3 … 34,9 … cinco décimas".
    #[test]
    fn the_ideal_gain_matches_the_two_times_as_said() {
        // "…: 58,031 segundos" → 580 décimas (as voltas de teste têm menos de um minuto).
        let tempo = |l: &str| {
            let (antes, _) = l.split_once(" segundos").unwrap();
            let s = antes.rsplit(' ').next().unwrap();
            decimas(s.replace(',', "").parse().unwrap())
        };
        let mut vistos = 0;
        for k in 0u8..30 {
            let mut a = track();
            a[2] = spec(3000.0, 100.0, 3);
            let mut b = track();
            b[0] = spec(700.0, 75.0 + f32::from(k) * 0.7, 2);
            let laps = [make_lap(1, &a), make_lap(2, &b)];
            let r = session_summary(&laps, &[], &[], true, false, PT, &igual);
            let Some(ideal) = r.iter().find(|l| l.starts_with("A volta ideal seria ")) else {
                continue;
            };
            let ganho = tempo(&r[1]) - tempo(ideal);
            let dito = format!("ainda há {},{} segundos", ganho / 10, ganho % 10);
            assert!(ideal.contains(&dito), "{:?} {ideal}", r[1]);
            vistos += 1;
        }
        assert!(vistos >= 10, "{vistos}");
    }

    #[test]
    fn spoken_times_in_each_language() {
        assert_eq!(spoken_time_in(83_456, Lingua::EnGb), "1 minute 23.456");
        assert_eq!(spoken_time_in(58_031, Lingua::EnGb), "58.031 seconds");
        assert_eq!(spoken_time_in(125_005, Lingua::EnGb), "2 minutes 5.005");
        assert_eq!(
            spoken_time_in(83_456, Lingua::EsEs),
            "1 minuto y 23,456 segundos"
        );
        assert_eq!(
            spoken_time_in(125_005, Lingua::EsEs),
            "2 minutos y 5,005 segundos"
        );
        assert_eq!(
            spoken_time_in(83_456, Lingua::PtBr),
            "1 minuto e 23,456 segundos"
        );
        assert_eq!(tenths(1_050, Lingua::EnGb), "1.1");
    }

    /// Voltas lentas nas curvas 1 e 2 (dois conselhos) e uma melhor.
    fn com_dois_conselhos() -> Vec<Lap> {
        let mut slow = track();
        slow[0] = spec(700.0, 75.0, 2);
        slow[1] = spec(1800.0, 90.0, 3);
        vec![
            make_lap(1, &slow),
            make_lap(2, &slow),
            make_lap(3, &track()),
        ]
    }

    #[test]
    fn english_summary_with_translated_tips() {
        let laps = com_dois_conselhos();
        let pt = session_summary(&laps, &[], &[], true, false, PT, &igual);
        assert!(pt.iter().any(|l| l == "Duas coisas a melhorar."), "{pt:?}");
        let tr = |m: &str| Some(format!("EN<{m}>"));
        let r = session_summary(&laps, &[], &[], true, false, Lingua::EnGb, &tr);
        assert_eq!(r[0], "Session over: 3 laps, 3 count towards your best lap.");
        assert_eq!(r[1], "Your best lap was lap 3: 54.054 seconds.");
        assert!(r[1].contains('.') && !r[1].contains(','), "{r:?}");
        let i = r
            .iter()
            .position(|l| l == "Two things to work on.")
            .expect("contagem");
        assert!(
            r[i + 1].starts_with("EN<Curva ") && r[i + 2].starts_with("EN<Curva "),
            "{r:?}"
        );
        assert!(
            r.last()
                .unwrap()
                .starts_with("Target for your next session: ")
        );
        // Nada fica em português (fora dos conselhos traduzidos).
        for l in r.iter().filter(|l| !l.starts_with("EN<")) {
            assert!(!l.contains("volta") && !l.contains("segundos"), "{l}");
        }
    }

    #[test]
    fn singular_lap_counts_in_each_language() {
        let mut bad = make_lap(1, &track());
        bad.valid = false;
        let um = [make_lap(1, &track())];
        for (l, nenhuma, uma) in [
            (
                Lingua::EsEs,
                "Resumen hasta ahora: 1 vuelta, ninguna cuenta para la mejor vuelta.",
                "Sesión terminada: 1 vuelta, 1 cuenta para la mejor vuelta.",
            ),
            (
                Lingua::EnGb,
                "Summary so far: 1 lap, none count towards your best lap.",
                "Session over: 1 lap, 1 counts towards your best lap.",
            ),
            (
                Lingua::PtBr,
                "Resumo até agora: 1 volta, nenhuma conta para a melhor volta.",
                "Sessão encerrada: 1 volta, 1 conta para a melhor volta.",
            ),
        ] {
            assert_eq!(
                session_summary(
                    std::slice::from_ref(&bad),
                    &[],
                    &[],
                    false,
                    false,
                    l,
                    &igual
                ),
                vec![nenhuma.to_string()]
            );
            assert_eq!(
                session_summary(&um, &[], &[], true, false, l, &igual)[0],
                uma
            );
        }
    }

    #[test]
    fn untranslated_tips_are_dropped_and_the_count_follows() {
        let laps = com_dois_conselhos();
        // Só o 1.º conselho tem texto nesta língua: "Una cosa", não "Dos cosas".
        let primeiro = session_summary(&laps, &[], &[], true, false, PT, &igual)
            .into_iter()
            .find(|l| l.starts_with("Curva "))
            .unwrap();
        let tr = |m: &str| (m == primeiro).then(|| "ES".to_string());
        let r = session_summary(&laps, &[], &[], true, false, Lingua::EsEs, &tr);
        let i = r
            .iter()
            .position(|l| l == "Una cosa que mejorar.")
            .expect("{r:?}");
        assert_eq!(r[i + 1], "ES");
        assert!(
            r[i + 2].starts_with("Objetivo para la próxima sesión: "),
            "{r:?}"
        );
        // Nenhum traduzido: nem a contagem.
        let r = session_summary(&laps, &[], &[], true, false, Lingua::EsEs, &|_| None);
        assert!(!r.iter().any(|l| l.contains("que mejorar")), "{r:?}");
        assert_eq!(
            r[0],
            "Sesión terminada: 3 vueltas, 3 cuentan para la mejor vuelta."
        );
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
    l: Lingua,
) -> Option<String> {
    let margem = margem_ms.filter(|&m| m >= 100);
    let curva = curva.zip(perda_ms.filter(|&p| p >= 50));
    match (margem, curva) {
        (None, None) => None,
        (Some(m), None) => Some(t::desafio_ideal(l, &tenths(m, l))),
        (None, Some((c, p))) => Some(t::desafio_curva(l, c, &tenths(p, l))),
        (Some(m), Some((c, p))) => Some(t::desafio_os_dois(l, &tenths(m, l), c, &tenths(p, l))),
    }
}

#[cfg(test)]
mod challenge_tests {
    use super::challenge_briefing;
    use crate::lingua::Lingua;

    #[test]
    fn briefing_in_each_language() {
        assert_eq!(
            challenge_briefing(Some(700), Some(5), Some(180), Lingua::EnGb).unwrap(),
            "Challenge at this track: your ideal lap is 0.7 seconds quicker than your best. Where you lose most is Turn 5, about 0.2 seconds a lap."
        );
        assert_eq!(
            challenge_briefing(None, Some(3), Some(400), Lingua::EsEs).unwrap(),
            "Reto en este circuito: donde más pierdes es la curva 3, unos 0,4 segundos por vuelta."
        );
        assert_eq!(
            challenge_briefing(Some(1_250), None, None, Lingua::PtBr).unwrap(),
            "Desafio nesta pista: sua volta ideal está 1,3 segundos abaixo da sua melhor."
        );
    }

    #[test]
    fn says_the_margin_and_the_corner_only_when_worth_it() {
        assert_eq!(challenge_briefing(None, None, None, Lingua::PtPt), None);
        assert_eq!(
            challenge_briefing(Some(40), Some(5), Some(20), Lingua::PtPt),
            None,
            "pouco demais"
        );
        assert_eq!(
            challenge_briefing(Some(700), Some(5), Some(180), Lingua::PtPt).unwrap(),
            "Desafio nesta pista: a tua volta ideal está 0,7 segundos abaixo da tua melhor. Onde mais perdes é a curva 5, cerca de 0,2 segundos por volta."
        );
        assert!(
            challenge_briefing(Some(1_250), None, None, Lingua::PtPt)
                .unwrap()
                .contains("1,3 segundos")
        );
        assert!(
            challenge_briefing(None, Some(3), Some(400), Lingua::PtPt)
                .unwrap()
                .contains("curva 3")
        );
    }
}

/// O que o jogo diz da corrida antes da partida (pacote de sessão).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RaceInfo {
    pub total_laps: u8,
    /// Janela de paragem da estratégia do piloto: (volta ideal, última volta). 0 = sem.
    pub pit_window: (u8, u8),
    /// Previsão desta sessão: (minutos, tempo 0–5, % de chuva).
    pub forecast: Vec<(u8, u8, u8)>,
    pub track_temp_c: i8,
    /// Combustível a mais (+) ou a menos (−) no fim da corrida, em voltas: o combustível no
    /// depósito na grelha a dividir pelo consumo por volta medido nos treinos nesta pista,
    /// menos as voltas da corrida. `None` sem essa medida. (Não se usa o valor do MFD,
    /// `m_fuelRemainingLaps`: não está confirmado se é a margem ou as voltas totais.)
    pub fuel_margin_laps: Option<f32>,
    /// Pneus com que se parte: composto visual do jogo, idade (voltas) e desgaste do pneu
    /// mais gasto (%).
    pub start_tyre: Option<StartTyre>,
    /// Desgaste medido nos treinos nesta pista com o composto da partida.
    pub practice_wear: Option<crate::wear::WearRate>,
    /// O carro não tem pneus intermédios (F2, F1 clássico): com chuva só há os de chuva.
    pub no_inters: bool,
}

/// Os pneus na grelha (pacotes de estado do carro e de danos).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StartTyre {
    pub compound: u8,
    pub age_laps: u8,
    pub wear_pct: f32,
}

/// Margem de combustível (voltas) abaixo da qual se diz "à justa". Escolha nossa.
pub const FUEL_TIGHT_LAPS: f32 = 0.5;

/// Margem negativa a partir da qual se diz que falta (menos do que isto arredonda a 0,0).
const FUEL_SHORT_LAPS: f32 = 0.05;

/// Margem maior do que esta não é plausível (medida estragada): não se diz nada.
const FUEL_MAX_MARGIN_LAPS: f32 = 10.0;

/// Idade dos pneus na grelha acima da qual o valor não é plausível: não se diz.
const MAX_START_TYRE_AGE: u8 = 60;

/// Pista fria (°C): os pneus demoram a aquecer. Escolha nossa, não do jogo.
pub const COLD_TRACK_C: i8 = 18;

/// Plano de corrida (passo 3.13, PLANO §4.24) dito antes da partida: voltas, janela de
/// paragem do jogo, previsão de chuva com o plano B e a temperatura da pista. Só com o que o
/// jogo publica (nada de desgaste inventado). Não é tempo real: vai para a voz da conversa.
pub fn race_plan(info: &RaceInfo, l: Lingua) -> Option<String> {
    if info.total_laps < 3 {
        return None;
    }
    let mut out = vec![t::plano(l, info.total_laps)];
    if let Some(p) = info.start_tyre
        && p.age_laps <= MAX_START_TYRE_AGE
        && let Some(f) = t::pneus_partida(l, p.compound, p.age_laps)
    {
        out.push(f);
    }
    let (ideal, ultima) = info.pit_window;
    let janela = ideal > 0 && ideal < info.total_laps;
    if janela {
        if ultima > ideal && ultima < info.total_laps {
            out.push(t::janela(l, ideal, Some(ultima)));
        } else {
            out.push(t::janela(l, ideal, None));
        }
    }
    if let Some(f) = wear_line(info, janela.then_some(ideal), l) {
        out.push(f);
    }
    if let Some(f) = fuel_line(info.fuel_margin_laps, l) {
        out.push(f);
    }
    let mut previsao: Vec<(u8, u8, u8)> = info.forecast.clone();
    previsao.sort_unstable_by_key(|&(m, _, _)| m);
    let chuva_agora = previsao.first().is_some_and(|&(m, t, _)| m == 0 && t >= 3);
    let primeira_chuva = previsao.iter().find(|&&(_, t, _)| t >= 3).copied();
    let max_pct = previsao.iter().map(|&(_, _, p)| p).max().unwrap_or(0);
    match primeira_chuva {
        Some(_) if chuva_agora => out.push(t::comeca_chuva(l).into()),
        // Chuva forte ou tempestade (4, 5): pneus de chuva; chuva fraca: intermédios (se os há).
        Some((m, tempo, p)) => {
            out.push(t::chuva_prevista(l, m, p, tempo >= 4 || info.no_inters));
        }
        // Esta frase manda pôr intermédios: sem eles, não se diz nada sobre a chuva.
        None if max_pct >= 30 => {
            if !info.no_inters {
                out.push(t::probabilidade(l, max_pct));
            }
        }
        None if !previsao.is_empty() => out.push(t::sem_chuva(l).into()),
        None => {}
    }
    let graus = info.track_temp_c;
    if graus >= crate::live::HOT_TRACK_C {
        out.push(t::pista_quente(l, graus));
    } else if graus <= COLD_TRACK_C {
        out.push(t::pista_fria(l, graus));
    }
    Some(out.join(" "))
}

/// Até onde chegam os pneus da partida ao ritmo medido nos treinos: na volta ideal da
/// janela ou, sem janela, no fim da corrida; ou a volta em que chegam aos 100 %.
fn wear_line(info: &RaceInfo, ideal: Option<u8>, l: Lingua) -> Option<String> {
    let p = info.start_tyre?;
    let w = info.practice_wear?;
    if w.compound != p.compound
        || !w.pct_per_lap.is_finite()
        || w.pct_per_lap < crate::wear::MIN_WEAR_PER_LAP
        || !p.wear_pct.is_finite()
        || !(0.0..100.0).contains(&p.wear_pct)
    {
        return None;
    }
    let ate = ideal.unwrap_or(info.total_laps);
    // As contas com o ritmo dito (arredondado às décimas), para quem as faz de cabeça.
    let rate = (w.pct_per_lap * 10.0).round() / 10.0;
    let d = format!("{:.1}", rate).replace('.', &l.decimal().to_string());
    // Volta em que o pneu mais gasto chega aos 100 % (fim dessa volta).
    let cem = ((100.0 - p.wear_pct) / rate).ceil();
    let pct = (p.wear_pct + rate * f32::from(ate)).round();
    if cem <= f32::from(ate) || pct >= 100.0 {
        let n = cem.clamp(1.0, f32::from(ate)) as u8;
        return t::desgaste_cem(l, p.compound, &d, n);
    }
    let pct = pct as u8;
    t::desgaste_ate(l, p.compound, &d, ideal, pct)
}

/// Combustível pelo valor do MFD: margem, à justa ou a menos.
fn fuel_line(margem: Option<f32>, l: Lingua) -> Option<String> {
    let m = margem?;
    if !m.is_finite() || m.abs() > FUEL_MAX_MARGIN_LAPS {
        return None;
    }
    let d = |x: f32| format!("{:.1}", x.abs()).replace('.', &l.decimal().to_string());
    Some(if m >= FUEL_TIGHT_LAPS {
        t::combustivel_mais(l, &d(m))
    } else if m <= -FUEL_SHORT_LAPS {
        t::combustivel_menos(l, &d(m))
    } else {
        t::combustivel_justo(l).to_string()
    })
}

#[cfg(test)]
mod race_plan_tests {
    use super::{RaceInfo, StartTyre, race_plan};
    use crate::lingua::Lingua;
    use crate::wear::WearRate;

    fn info() -> RaceInfo {
        RaceInfo {
            total_laps: 28,
            pit_window: (12, 16),
            forecast: vec![(0, 1, 5), (10, 2, 10)],
            track_temp_c: 30,
            ..Default::default()
        }
    }

    fn com_pneus(i: &mut RaceInfo, wear: f32, rate: f32) {
        i.start_tyre = Some(StartTyre {
            compound: 17,
            age_laps: 0,
            wear_pct: wear,
        });
        i.practice_wear = Some(WearRate {
            compound: 17,
            pct_per_lap: rate,
            laps: 5,
        });
    }

    #[test]
    fn tyres_wear_and_fuel_in_portuguese() {
        let mut i = info();
        com_pneus(&mut i, 0.4, 1.84);
        i.fuel_margin_laps = Some(1.26);
        assert_eq!(
            race_plan(&i, Lingua::PtPt).unwrap(),
            "Plano de corrida: 28 voltas. Partimos com médios novos. Janela de paragem: o ideal é na volta 12, o mais tardar na volta 16. Nos treinos, os médios gastaram 1,8 por cento por volta: na volta 12, a ideal da janela, devem estar perto de 22 por cento. Combustível: chega para a corrida, com 1,3 voltas de margem. Sem chuva prevista."
        );
        // Sem janela: até ao fim da corrida.
        i.pit_window = (0, 0);
        i.fuel_margin_laps = Some(0.2);
        let t = race_plan(&i, Lingua::PtPt).unwrap();
        assert!(
            t.contains("no fim da corrida devem estar perto de 51 por cento.")
                && t.contains("Combustível: à justa para a corrida."),
            "{t}"
        );
        // Chega aos 100 % antes do fim: (100 − 0,4) / 4 = 24,9 → volta 25.
        com_pneus(&mut i, 0.4, 4.0);
        i.fuel_margin_laps = Some(-0.75);
        let t = race_plan(&i, Lingua::PtPt).unwrap();
        assert!(
            t.contains("gastaram 4,0 por cento por volta: a esse ritmo chegam aos 100 por cento na volta 25.")
                && t.contains("faltam 0,8 voltas para chegar ao fim"),
            "{t}"
        );
    }

    #[test]
    fn tyre_and_fuel_lines_only_with_trustworthy_values() {
        let mut i = info();
        i.pit_window = (0, 0);
        i.forecast.clear();
        com_pneus(&mut i, 0.0, 2.0);
        i.start_tyre = Some(StartTyre {
            compound: 16,
            age_laps: 3,
            wear_pct: 5.0,
        });
        // Treinos com outro composto: diz os pneus, não o desgaste.
        assert_eq!(
            race_plan(&i, Lingua::PtPt).unwrap(),
            "Plano de corrida: 28 voltas. Partimos com macios com 3 voltas."
        );
        // Composto que não é do F1 moderno (ex.: F2): nada de pneus.
        i.start_tyre = Some(StartTyre {
            compound: 19,
            age_laps: 1,
            wear_pct: 1.0,
        });
        i.practice_wear = None;
        assert_eq!(
            race_plan(&i, Lingua::PtPt).unwrap(),
            "Plano de corrida: 28 voltas."
        );
        // Margens de combustível estranhas ou não números: nada.
        for m in [f32::NAN, f32::INFINITY, 12.0, -11.0] {
            i.fuel_margin_laps = Some(m);
            assert_eq!(
                race_plan(&i, Lingua::PtPt).unwrap(),
                "Plano de corrida: 28 voltas."
            );
        }
        // Idade impossível: não se diz.
        i.start_tyre = Some(StartTyre {
            compound: 17,
            age_laps: 255,
            wear_pct: 1.0,
        });
        i.fuel_margin_laps = None;
        assert_eq!(
            race_plan(&i, Lingua::PtPt).unwrap(),
            "Plano de corrida: 28 voltas."
        );
        // Margem negativa pequena: falta (não "à justa").
        i.fuel_margin_laps = Some(-0.3);
        assert!(race_plan(&i, Lingua::PtPt).unwrap().ends_with(
            "faltam 0,3 voltas para chegar ao fim: vamos ter de poupar ao longo da corrida."
        ));
        i.fuel_margin_laps = Some(-0.04);
        assert!(
            race_plan(&i, Lingua::PtPt)
                .unwrap()
                .ends_with("Combustível: à justa para a corrida.")
        );
        // Desgaste inválido na grelha: nada de desgaste.
        com_pneus(&mut i, f32::NAN, 2.0);
        i.fuel_margin_laps = None;
        assert_eq!(
            race_plan(&i, Lingua::PtPt).unwrap(),
            "Plano de corrida: 28 voltas. Partimos com médios novos."
        );
        // Ritmo dito 3,6 (de 3,55): as contas com 3,6 dão 101 % no fim → a frase dos 100 %.
        com_pneus(&mut i, 0.4, 3.55);
        assert!(race_plan(&i, Lingua::PtPt).unwrap().contains(
            "gastaram 3,6 por cento por volta: a esse ritmo chegam aos 100 por cento na volta 28."
        ));
        com_pneus(&mut i, 1.0, 0.05);
        assert_eq!(
            race_plan(&i, Lingua::PtPt).unwrap(),
            "Plano de corrida: 28 voltas. Partimos com médios novos."
        );
    }

    #[test]
    fn tyre_and_fuel_lines_in_each_language() {
        let mut i = info();
        com_pneus(&mut i, 0.4, 1.84);
        i.fuel_margin_laps = Some(1.26);
        assert_eq!(
            race_plan(&i, Lingua::EnGb).unwrap(),
            "Race plan: 28 laps. We start on new mediums. Pit window: ideally lap 12, lap 16 at the latest. From our running so far, the mediums were wearing 1.8 per cent a lap: on lap 12, the ideal point in the window, they should be around 22 per cent worn. Fuel: enough for the race, with 1.3 laps in hand. No rain forecast."
        );
        i.start_tyre = Some(StartTyre {
            compound: 7,
            age_laps: 1,
            wear_pct: 0.4,
        });
        i.practice_wear = Some(WearRate {
            compound: 7,
            pct_per_lap: 4.0,
            laps: 3,
        });
        i.fuel_margin_laps = Some(-1.0);
        assert_eq!(
            race_plan(&i, Lingua::EsEs).unwrap(),
            "Plan de carrera: 28 vueltas. Salimos con intermedios con 1 vuelta. Ventana de parada: lo ideal es en la vuelta 12, como muy tarde en la vuelta 16. En los entrenamientos, los intermedios se desgastaron un 4,0 por ciento por vuelta: en la vuelta 12, la ideal de la ventana, deberían rondar el 48 por ciento de desgaste. Combustible: faltan 1,0 vueltas para llegar al final: tendremos que ahorrar durante la carrera. No se espera lluvia."
        );
        i.pit_window = (0, 0);
        i.fuel_margin_laps = Some(0.0);
        assert_eq!(
            race_plan(&i, Lingua::PtBr).unwrap(),
            "Estratégia: 28 voltas. A gente larga com intermediários com 1 volta. Nos treinos, os intermediários gastaram 4,0 por cento por volta: nesse ritmo chegam a 100 por cento na volta 25. Combustível: no limite para a corrida. Sem previsão de chuva."
        );
    }

    #[test]
    fn laps_window_and_dry_forecast() {
        assert_eq!(
            race_plan(&info(), Lingua::PtPt).unwrap(),
            "Plano de corrida: 28 voltas. Janela de paragem: o ideal é na volta 12, o mais tardar na volta 16. Sem chuva prevista."
        );
    }

    #[test]
    fn rain_later_gives_plan_b() {
        let mut i = info();
        i.forecast = vec![(15, 3, 70), (0, 2, 20), (5, 2, 40)];
        let t = race_plan(&i, Lingua::PtPt).unwrap();
        assert!(
            t.contains("chuva daqui a 15 minutos, 70 por cento. Plano B")
                && t.ends_with("intermédios."),
            "{t}"
        );
        i.forecast = vec![(10, 4, 90)];
        assert!(
            race_plan(&i, Lingua::PtPt)
                .unwrap()
                .contains("paramos para pneus de chuva.")
        );
        i.forecast = vec![(0, 3, 80)];
        assert!(
            race_plan(&i, Lingua::PtPt)
                .unwrap()
                .contains("Começamos com chuva")
        );
        i.forecast = vec![(0, 2, 10), (10, 2, 40)];
        assert!(
            race_plan(&i, Lingua::PtPt)
                .unwrap()
                .contains("40 por cento de probabilidade")
        );
    }

    #[test]
    fn a_car_without_intermediates_never_hears_about_them() {
        let mut i = info();
        i.no_inters = true;
        i.forecast = vec![(15, 3, 70)];
        let t = race_plan(&i, Lingua::PtPt).unwrap();
        assert!(t.contains("paramos para pneus de chuva."), "{t}");
        // Só a probabilidade: nem intermédios, nem "sem chuva prevista".
        i.forecast = vec![(0, 2, 10), (10, 2, 40)];
        let t = race_plan(&i, Lingua::PtPt).unwrap();
        assert!(!t.contains("intermédios") && !t.contains("chuva"), "{t}");
    }

    #[test]
    fn race_plan_in_each_language() {
        let mut i = info();
        assert_eq!(
            race_plan(&i, Lingua::EnGb).unwrap(),
            "Race plan: 28 laps. Pit window: ideally lap 12, lap 16 at the latest. No rain forecast."
        );
        i.forecast = vec![(10, 4, 90)];
        i.track_temp_c = 48;
        assert_eq!(
            race_plan(&i, Lingua::EsEs).unwrap(),
            "Plan de carrera: 28 vueltas. Ventana de parada: lo ideal es en la vuelta 12, como muy tarde en la vuelta 16. La previsión da lluvia dentro de 10 minutos, 90 por ciento. Plan B: si empieza a llover, paramos para poner neumáticos de lluvia. Pista caliente, 48 grados: cuida los neumáticos traseros a la salida de las curvas."
        );
        i.forecast = vec![(0, 2, 10), (10, 2, 40)];
        i.track_temp_c = 12;
        i.pit_window = (14, 0);
        assert_eq!(
            race_plan(&i, Lingua::PtBr).unwrap(),
            "Estratégia: 28 voltas. Janela de parada: na volta 14. Há 40 por cento de chance de chuva: se começar, a gente para e coloca intermediários. Pista fria, 12 graus: os pneus vão demorar a esquentar, cuidado nas primeiras voltas."
        );
    }

    #[test]
    fn temperature_and_odd_windows() {
        let mut i = info();
        i.track_temp_c = 48;
        assert!(
            race_plan(&i, Lingua::PtPt)
                .unwrap()
                .contains("Pista quente, 48 graus")
        );
        i.track_temp_c = 12;
        assert!(
            race_plan(&i, Lingua::PtPt)
                .unwrap()
                .contains("Pista fria, 12 graus")
        );
        i.pit_window = (0, 0);
        i.forecast.clear();
        i.track_temp_c = 25;
        assert_eq!(
            race_plan(&i, Lingua::PtPt).unwrap(),
            "Plano de corrida: 28 voltas."
        );
        i.pit_window = (30, 31);
        assert_eq!(
            race_plan(&i, Lingua::PtPt).unwrap(),
            "Plano de corrida: 28 voltas."
        );
        i.pit_window = (14, 0);
        assert!(
            race_plan(&i, Lingua::PtPt)
                .unwrap()
                .contains("Janela de paragem: na volta 14.")
        );
        i.total_laps = 2;
        assert_eq!(race_plan(&i, Lingua::PtPt), None);
    }
}

/// As frases do resumo, do desafio e do plano de corrida nas 4 línguas (tabelas de
/// `docs/localizacao/textos-motor.md`, escritas pela Conta B; PT-PT igual ao de antes).
mod t {
    use crate::lingua::Lingua::{self, EnGb, EsEs, PtBr, PtPt};

    pub fn cabeca(l: Lingua, ended: bool, total: usize, contam: usize) -> String {
        let cabeca = match (l, ended) {
            (PtPt, true) => "Sessão terminada",
            (PtBr, true) => "Sessão encerrada",
            (EsEs, true) => "Sesión terminada",
            (EnGb, true) => "Session over",
            (PtPt | PtBr, false) => "Resumo até agora",
            (EsEs, false) => "Resumen hasta ahora",
            (EnGb, false) => "Summary so far",
        };
        let voltas = match (l, total == 1) {
            (PtPt | PtBr, true) => "volta",
            (PtPt | PtBr, false) => "voltas",
            (EsEs, true) => "vuelta",
            (EsEs, false) => "vueltas",
            (EnGb, true) => "lap",
            (EnGb, false) => "laps",
        };
        match (l, contam) {
            (PtPt | PtBr, 0) => {
                format!("{cabeca}: {total} {voltas}, nenhuma conta para a melhor volta.")
            }
            (PtPt | PtBr, 1) => format!("{cabeca}: {total} {voltas}, 1 conta para a melhor volta."),
            (PtPt | PtBr, v) => {
                format!("{cabeca}: {total} {voltas}, {v} contam para a melhor volta.")
            }
            (EsEs, 0) => {
                format!("{cabeca}: {total} {voltas}, ninguna cuenta para la mejor vuelta.")
            }
            (EsEs, 1) => format!("{cabeca}: {total} {voltas}, 1 cuenta para la mejor vuelta."),
            (EsEs, v) => format!("{cabeca}: {total} {voltas}, {v} cuentan para la mejor vuelta."),
            (EnGb, 0) => format!("{cabeca}: {total} {voltas}, none count towards your best lap."),
            (EnGb, 1) => format!("{cabeca}: {total} {voltas}, 1 counts towards your best lap."),
            (EnGb, v) => format!("{cabeca}: {total} {voltas}, {v} count towards your best lap."),
        }
    }

    pub fn melhor(l: Lingua, n: u8, tempo: &str) -> String {
        match l {
            PtPt => format!("A tua melhor volta foi a volta {n}: {tempo}."),
            PtBr => format!("Sua melhor volta foi a volta {n}: {tempo}."),
            EsEs => format!("Tu mejor vuelta ha sido la vuelta {n}: {tempo}."),
            EnGb => format!("Your best lap was lap {n}: {tempo}."),
        }
    }

    pub fn ideal(l: Lingua, tempo: &str, d: &str) -> String {
        match l {
            PtPt => format!("A volta ideal seria {tempo}: ainda há {d} segundos a ganhar."),
            PtBr => format!("A volta ideal seria {tempo}: ainda dá para ganhar {d} segundos."),
            EsEs => format!("La vuelta ideal sería {tempo}: aún hay {d} segundos por ganar."),
            EnGb => format!("Your ideal lap would be {tempo}: there's still {d} seconds to find."),
        }
    }

    pub fn melhoraste(l: Lingua, d: &str, mudou_condicao: bool) -> String {
        let desde = match (l, mudou_condicao) {
            (PtPt, true) => "desde a primeira volta nestas condições",
            (PtBr, true) => "desde a primeira volta nessas condições",
            (EsEs, true) => "desde la primera vuelta en estas condiciones",
            (EnGb, true) => "since your first lap in these conditions",
            (PtPt | PtBr, false) => "desde a primeira volta que contou",
            (EsEs, false) => "desde la primera vuelta que ha contado",
            (EnGb, false) => "since your first valid lap",
        };
        match l {
            PtPt => format!("Correu bem: melhoraste {d} segundos {desde}."),
            PtBr => format!("Foi bem: você melhorou {d} segundos {desde}."),
            EsEs => format!("Ha ido bien: has mejorado {d} segundos {desde}."),
            EnGb => format!("What went well: you improved by {d} seconds {desde}."),
        }
    }

    pub fn regular(l: Lingua, perto: usize) -> String {
        match l {
            PtPt => format!("Correu bem: {perto} voltas a menos de meio segundo da tua melhor."),
            PtBr => format!("Foi bem: {perto} voltas a menos de meio segundo da sua melhor."),
            EsEs => {
                format!("Ha ido bien: {perto} vueltas a menos de medio segundo de tu mejor vuelta.")
            }
            EnGb => format!("What went well: {perto} laps within half a second of your best."),
        }
    }

    /// Só depois de uma corrida inteira: `voltas` ("2,4") que sobraram, e quantas menos se podem levar.
    pub fn sobrou_combustivel(l: Lingua, voltas: &str, menos: u8) -> String {
        let s = if menos == 1 { "" } else { "s" };
        match l {
            PtPt => format!(
                "Sobraram {voltas} voltas de combustível. Numa corrida igual podes levar menos {menos} volta{s}."
            ),
            PtBr => format!(
                "Sobraram {voltas} voltas de combustível. Numa corrida igual, você pode levar {menos} volta{s} a menos."
            ),
            EsEs => format!(
                "Han sobrado {voltas} vueltas de combustible. En una carrera igual puedes llevar {menos} vuelta{s} menos."
            ),
            EnGb => format!(
                "You finished with {voltas} laps of fuel left. For a race like this you can carry {menos} lap{s} less."
            ),
        }
    }

    /// `n` de `de` metas passadas com menos de 15 % ([`crate::answers::BATTERY_LOW_PCT`]).
    pub fn metas_sem_bateria(l: Lingua, n: u8, de: u8) -> String {
        match l {
            PtPt => format!("Passaste {n} de {de} metas com menos de 15 % da bateria."),
            PtBr => format!("Você passou {n} de {de} vezes na linha com menos de 15 % da bateria."),
            EsEs => format!("Pasaste {n} de {de} veces por meta con menos del 15 % de la batería."),
            EnGb => {
                format!("You crossed the line with less than 15% battery on {n} of {de} laps.")
            }
        }
    }

    pub fn ficou_sem_bateria(l: Lingua, curva: u8, voltas: u8) -> String {
        match l {
            PtPt => format!(
                "Ficaste sem bateria no fim da reta para a curva {curva} em {voltas} voltas."
            ),
            PtBr => format!(
                "Você ficou sem bateria no fim da reta para a curva {curva} em {voltas} voltas."
            ),
            EsEs => format!(
                "Te quedaste sin batería al final de la recta hacia la curva {curva} en {voltas} vueltas."
            ),
            EnGb => format!(
                "You ran out of battery at the end of the straight into Turn {curva} on {voltas} laps."
            ),
        }
    }

    /// "Duas coisas a melhorar." pelo número de conselhos (0: nada).
    pub fn coisas(l: Lingua, n: usize) -> Option<&'static str> {
        Some(match (l, n) {
            (_, 0) => return None,
            (PtPt, 1) => "Uma coisa a melhorar.",
            (PtPt, 2) => "Duas coisas a melhorar.",
            (PtPt, _) => "Três coisas a melhorar.",
            (PtBr, 1) => "Uma coisa para melhorar.",
            (PtBr, 2) => "Duas coisas para melhorar.",
            (PtBr, _) => "Três coisas para melhorar.",
            (EsEs, 1) => "Una cosa que mejorar.",
            (EsEs, 2) => "Dos cosas que mejorar.",
            (EsEs, _) => "Tres cosas que mejorar.",
            (EnGb, 1) => "One thing to work on.",
            (EnGb, 2) => "Two things to work on.",
            (EnGb, _) => "Three things to work on.",
        })
    }

    pub fn objetivo(l: Lingua, tempo: &str) -> String {
        match l {
            PtPt => format!("Objetivo para a próxima sessão: {tempo}."),
            PtBr => format!("Meta para a próxima sessão: {tempo}."),
            EsEs => format!("Objetivo para la próxima sesión: {tempo}."),
            EnGb => format!("Target for your next session: {tempo}."),
        }
    }

    pub fn desafio_ideal(l: Lingua, d: &str) -> String {
        match l {
            PtPt => format!(
                "Desafio nesta pista: a tua volta ideal está {d} segundos abaixo da tua melhor."
            ),
            PtBr => format!(
                "Desafio nesta pista: sua volta ideal está {d} segundos abaixo da sua melhor."
            ),
            EsEs => format!(
                "Reto en este circuito: tu vuelta ideal está {d} segundos por debajo de tu mejor vuelta."
            ),
            EnGb => format!(
                "Challenge at this track: your ideal lap is {d} seconds quicker than your best."
            ),
        }
    }

    pub fn desafio_curva(l: Lingua, c: u8, d: &str) -> String {
        match l {
            PtPt => format!(
                "Desafio nesta pista: onde mais perdes é a curva {c}, cerca de {d} segundos por volta."
            ),
            PtBr => format!(
                "Desafio nesta pista: onde você mais perde é a curva {c}, cerca de {d} segundos por volta."
            ),
            EsEs => format!(
                "Reto en este circuito: donde más pierdes es la curva {c}, unos {d} segundos por vuelta."
            ),
            EnGb => format!(
                "Challenge at this track: where you lose most is Turn {c}, about {d} seconds a lap."
            ),
        }
    }

    pub fn desafio_os_dois(l: Lingua, d: &str, c: u8, d2: &str) -> String {
        match l {
            PtPt => format!(
                "Desafio nesta pista: a tua volta ideal está {d} segundos abaixo da tua melhor. Onde mais perdes é a curva {c}, cerca de {d2} segundos por volta."
            ),
            PtBr => format!(
                "Desafio nesta pista: sua volta ideal está {d} segundos abaixo da sua melhor. Onde você mais perde é a curva {c}, cerca de {d2} segundos por volta."
            ),
            EsEs => format!(
                "Reto en este circuito: tu vuelta ideal está {d} segundos por debajo de tu mejor vuelta. Donde más pierdes es la curva {c}, unos {d2} segundos por vuelta."
            ),
            EnGb => format!(
                "Challenge at this track: your ideal lap is {d} seconds quicker than your best. Where you lose most is Turn {c}, about {d2} seconds a lap."
            ),
        }
    }

    pub fn plano(l: Lingua, total: u8) -> String {
        match l {
            PtPt => format!("Plano de corrida: {total} voltas."),
            PtBr => format!("Estratégia: {total} voltas."),
            EsEs => format!("Plan de carrera: {total} vueltas."),
            EnGb => format!("Race plan: {total} laps."),
        }
    }

    pub fn janela(l: Lingua, ideal: u8, ultima: Option<u8>) -> String {
        match (l, ultima) {
            (PtPt, Some(u)) => format!(
                "Janela de paragem: o ideal é na volta {ideal}, o mais tardar na volta {u}."
            ),
            (PtBr, Some(u)) => {
                format!("Janela de parada: o ideal é na volta {ideal}, no máximo na volta {u}.")
            }
            (EsEs, Some(u)) => format!(
                "Ventana de parada: lo ideal es en la vuelta {ideal}, como muy tarde en la vuelta {u}."
            ),
            (EnGb, Some(u)) => format!("Pit window: ideally lap {ideal}, lap {u} at the latest."),
            (PtPt, None) => format!("Janela de paragem: na volta {ideal}."),
            (PtBr, None) => format!("Janela de parada: na volta {ideal}."),
            (EsEs, None) => format!("Ventana de parada: en la vuelta {ideal}."),
            (EnGb, None) => format!("Pit window: lap {ideal}."),
        }
    }

    pub fn comeca_chuva(l: Lingua) -> &'static str {
        match l {
            PtPt => "Começamos com chuva: atenção à aderência nas primeiras voltas.",
            PtBr => "A gente larga com chuva: atenção à aderência nas primeiras voltas.",
            EsEs => "Salimos con lluvia: cuidado con el agarre en las primeras vueltas.",
            EnGb => "We start in the wet: watch the grip in the first few laps.",
        }
    }

    pub fn chuva_prevista(l: Lingua, m: u8, p: u8, forte: bool) -> String {
        let pneus = match (l, forte) {
            (PtPt, false) => "intermédios",
            (PtBr, false) => "intermediários",
            (EsEs, false) => "intermedios",
            (EnGb, false) => "inters",
            (PtPt | PtBr, true) => "pneus de chuva",
            (EsEs, true) => "neumáticos de lluvia",
            (EnGb, true) => "full wets",
        };
        match l {
            PtPt => format!(
                "A previsão dá chuva daqui a {m} minutos, {p} por cento. Plano B: se começar a chover, paramos para {pneus}."
            ),
            PtBr => format!(
                "A previsão indica chuva daqui a {m} minutos, {p} por cento. Plano B: se começar a chover, a gente para e coloca {pneus}."
            ),
            EsEs => format!(
                "La previsión da lluvia dentro de {m} minutos, {p} por ciento. Plan B: si empieza a llover, paramos para poner {pneus}."
            ),
            EnGb => format!(
                "The forecast shows rain in {m} minutes, {p} per cent. Plan B: if it starts raining, we box for {pneus}."
            ),
        }
    }

    pub fn probabilidade(l: Lingua, p: u8) -> String {
        match l {
            PtPt => format!(
                "Há {p} por cento de probabilidade de chuva: se começar, paramos para intermédios."
            ),
            PtBr => format!(
                "Há {p} por cento de chance de chuva: se começar, a gente para e coloca intermediários."
            ),
            EsEs => format!(
                "Hay un {p} por ciento de probabilidad de lluvia: si empieza, paramos para poner intermedios."
            ),
            EnGb => {
                format!("There's a {p} per cent chance of rain: if it starts, we box for inters.")
            }
        }
    }

    pub fn sem_chuva(l: Lingua) -> &'static str {
        match l {
            PtPt => "Sem chuva prevista.",
            PtBr => "Sem previsão de chuva.",
            EsEs => "No se espera lluvia.",
            EnGb => "No rain forecast.",
        }
    }

    pub fn pista_quente(l: Lingua, t: i8) -> String {
        match l {
            PtPt => {
                format!("Pista quente, {t} graus: poupa os pneus traseiros nas saídas de curva.")
            }
            PtBr => format!(
                "Pista quente, {t} graus: economiza os pneus traseiros nas saídas de curva."
            ),
            EsEs => format!(
                "Pista caliente, {t} grados: cuida los neumáticos traseros a la salida de las curvas."
            ),
            EnGb => format!("Hot track, {t} degrees: look after the rear tyres on corner exits."),
        }
    }

    /// Composto visual no plural, sem e com artigo, na língua da voz. Só F1 moderno; o
    /// resto não se diz.
    fn composto(l: Lingua, c: u8) -> Option<(&'static str, &'static str)> {
        Some(match (c, l) {
            (16, PtPt | PtBr) => ("macios", "os macios"),
            (16, EsEs) => ("blandos", "los blandos"),
            (16, EnGb) => ("softs", "the softs"),
            (17, PtPt | PtBr) => ("médios", "os médios"),
            (17, EsEs) => ("medios", "los medios"),
            (17, EnGb) => ("mediums", "the mediums"),
            (18, PtPt | PtBr) => ("duros", "os duros"),
            (18, EsEs) => ("duros", "los duros"),
            (18, EnGb) => ("hards", "the hards"),
            (7, PtPt) => ("intermédios", "os intermédios"),
            (7, PtBr) => ("intermediários", "os intermediários"),
            (7, EsEs) => ("intermedios", "los intermedios"),
            (7, EnGb) => ("inters", "the inters"),
            (8, PtPt | PtBr) => ("pneus de chuva", "os pneus de chuva"),
            (8, EsEs) => ("neumáticos de lluvia", "los neumáticos de lluvia"),
            (8, EnGb) => ("full wets", "the full wets"),
            _ => return None,
        })
    }

    // Combustível e desgaste (3.13): tabela "Plano de corrida" de `textos-motor.md` (#300).

    pub fn pneus_partida(l: Lingua, c: u8, idade: u8) -> Option<String> {
        let (pneus, _) = composto(l, c)?;
        Some(match (l, idade) {
            (PtPt, 0) => format!("Partimos com {pneus} novos."),
            (PtBr, 0) => format!("A gente larga com {pneus} novos."),
            (EsEs, 0) => format!("Salimos con {pneus} nuevos."),
            (EnGb, 0) => format!("We start on new {pneus}."),
            (PtPt, 1) => format!("Partimos com {pneus} com 1 volta."),
            (PtBr, 1) => format!("A gente larga com {pneus} com 1 volta."),
            (EsEs, 1) => format!("Salimos con {pneus} con 1 vuelta."),
            (EnGb, 1) => format!("We start on {pneus} with 1 lap on them."),
            (PtPt, n) => format!("Partimos com {pneus} com {n} voltas."),
            (PtBr, n) => format!("A gente larga com {pneus} com {n} voltas."),
            (EsEs, n) => format!("Salimos con {pneus} con {n} vueltas."),
            (EnGb, n) => format!("We start on {pneus} with {n} laps on them."),
        })
    }

    pub fn desgaste_ate(l: Lingua, c: u8, d: &str, ideal: Option<u8>, p: u8) -> Option<String> {
        let (_, os) = composto(l, c)?;
        Some(match (l, ideal) {
            (PtPt | PtBr, Some(n)) => format!(
                "Nos treinos, {os} gastaram {d} por cento por volta: na volta {n}, a ideal da janela, devem estar perto de {p} por cento."
            ),
            (EsEs, Some(n)) => format!(
                "En los entrenamientos, {os} se desgastaron un {d} por ciento por vuelta: en la vuelta {n}, la ideal de la ventana, deberían rondar el {p} por ciento de desgaste."
            ),
            (EnGb, Some(n)) => format!(
                "From our running so far, {os} were wearing {d} per cent a lap: on lap {n}, the ideal point in the window, they should be around {p} per cent worn."
            ),
            (PtPt | PtBr, None) => format!(
                "Nos treinos, {os} gastaram {d} por cento por volta: no fim da corrida devem estar perto de {p} por cento."
            ),
            (EsEs, None) => format!(
                "En los entrenamientos, {os} se desgastaron un {d} por ciento por vuelta: al final de la carrera deberían rondar el {p} por ciento de desgaste."
            ),
            (EnGb, None) => format!(
                "From our running so far, {os} were wearing {d} per cent a lap: by the end of the race they should be around {p} per cent worn."
            ),
        })
    }

    pub fn desgaste_cem(l: Lingua, c: u8, d: &str, n: u8) -> Option<String> {
        let (_, os) = composto(l, c)?;
        Some(match l {
            PtPt => format!(
                "Nos treinos, {os} gastaram {d} por cento por volta: a esse ritmo chegam aos 100 por cento na volta {n}."
            ),
            PtBr => format!(
                "Nos treinos, {os} gastaram {d} por cento por volta: nesse ritmo chegam a 100 por cento na volta {n}."
            ),
            EsEs => format!(
                "En los entrenamientos, {os} se desgastaron un {d} por ciento por vuelta: a ese ritmo llegan al 100 por ciento en la vuelta {n}."
            ),
            EnGb => format!(
                "From our running so far, {os} were wearing {d} per cent a lap: at that rate they hit 100 per cent on lap {n}."
            ),
        })
    }

    pub fn combustivel_mais(l: Lingua, d: &str) -> String {
        match l {
            PtPt => format!("Combustível: chega para a corrida, com {d} voltas de margem."),
            PtBr => format!("Combustível: dá para a corrida, com {d} voltas de folga."),
            EsEs => format!("Combustible: suficiente para la carrera, con {d} vueltas de margen."),
            EnGb => format!("Fuel: enough for the race, with {d} laps in hand."),
        }
    }

    pub fn combustivel_justo(l: Lingua) -> &'static str {
        match l {
            PtPt => "Combustível: à justa para a corrida.",
            PtBr => "Combustível: no limite para a corrida.",
            EsEs => "Combustible: justo para la carrera.",
            EnGb => "Fuel: tight for the race.",
        }
    }

    pub fn combustivel_menos(l: Lingua, d: &str) -> String {
        match l {
            PtPt => format!(
                "Combustível: faltam {d} voltas para chegar ao fim: vamos ter de poupar ao longo da corrida."
            ),
            PtBr => format!(
                "Combustível: faltam {d} voltas para chegar ao fim: a gente vai ter que economizar durante a corrida."
            ),
            EsEs => format!(
                "Combustible: faltan {d} vueltas para llegar al final: tendremos que ahorrar durante la carrera."
            ),
            EnGb => {
                format!("Fuel: we're {d} laps short: we'll have to save fuel through the race.")
            }
        }
    }

    pub fn pista_fria(l: Lingua, t: i8) -> String {
        match l {
            PtPt => format!(
                "Pista fria, {t} graus: os pneus vão demorar a aquecer, cuidado nas primeiras voltas."
            ),
            PtBr => format!(
                "Pista fria, {t} graus: os pneus vão demorar a esquentar, cuidado nas primeiras voltas."
            ),
            EsEs => format!(
                "Pista fría, {t} grados: los neumáticos tardarán en calentarse, cuidado en las primeras vueltas."
            ),
            EnGb => format!(
                "Cold track, {t} degrees: the tyres will take a while to warm up, careful in the first few laps."
            ),
        }
    }
}

#[cfg(test)]
mod translated_tips_tests {
    use super::tests::session_summary;
    use super::*;
    use crate::testlaps::{make_lap, spec, track};

    /// Os textos de uma biblioteca gravada (id → texto), do `manifest.json` real.
    fn textos(lingua: &str) -> std::collections::HashMap<String, String> {
        let voz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../voice");
        let m: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(voz.join(lingua).join("manifest.json")).unwrap(),
        )
        .unwrap();
        m["frases"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(id, f)| (id.clone(), f["texto"].as_str().unwrap().to_string()))
            .collect()
    }

    #[test]
    fn corner_tips_come_from_the_recorded_texts_of_each_language() {
        let mut slow = track();
        slow[0] = spec(700.0, 75.0, 2);
        slow[1] = spec(1800.0, 90.0, 3);
        let laps = vec![
            make_lap(1, &slow),
            make_lap(2, &slow),
            make_lap(3, &track()),
        ];
        for (lingua, l, contagem) in [
            ("es-ES", Lingua::EsEs, "Dos cosas que mejorar."),
            ("en-GB", Lingua::EnGb, "Two things to work on."),
            ("pt-BR", Lingua::PtBr, "Duas coisas para melhorar."),
        ] {
            let t = textos(lingua);
            let get = |id: &str| t.get(id).cloned();
            let tr = |m: &str| crate::speech::translated(m, &get);
            let r = session_summary(&laps, &[], &[], true, false, l, &tr);
            let i = r
                .iter()
                .position(|x| x == contagem)
                .unwrap_or_else(|| panic!("{lingua}: {r:?}"));
            for dica in &r[i + 1..i + 3] {
                assert!(
                    !dica.is_empty() && dica.chars().next().unwrap().is_uppercase(),
                    "{lingua}: {dica}"
                );
                if l != Lingua::PtBr {
                    assert!(
                        !dica.contains("trava ") && !dica.contains("leva mais"),
                        "ainda em PT: {dica}"
                    );
                }
            }
            eprintln!("{lingua}: {:?}", &r[i..i + 3]);
        }
    }

    /// O resumo do fim também só diz a diferença para a melhor volta do piloto (e, para travar
    /// mais tarde, 15 m de cada vez): nada de placas em nenhuma língua.
    #[test]
    fn braking_tips_say_only_the_gap_in_every_language() {
        let mut cedo = track();
        cedo[0].decel = 22.0;
        let laps = [
            make_lap(1, &cedo),
            make_lap(2, &cedo),
            make_lap(3, &track()),
        ];
        for (l, dica) in [
            (Lingua::PtPt, "Curva 1: trava 15 metros mais tarde."),
            (Lingua::PtBr, "Curva um, freia quinze metros mais tarde."),
            (Lingua::EsEs, "Curva uno, frena quince metros más tarde."),
            (Lingua::EnGb, "Turn one, brake fifteen metres later."),
        ] {
            let t = textos(l.code());
            let get = |id: &str| t.get(id).cloned();
            let tr = |m: &str| crate::speech::advice_in(m, l, false, &get);
            let r = session_summary(&laps, &[], &[], true, false, l, &tr);
            assert!(r.iter().any(|x| x == dica), "{r:?}");
            for x in &r {
                let x = x.to_lowercase();
                assert!(
                    !["placa", "cartel", "board"].iter().any(|p| x.contains(p)),
                    "{r:?}"
                );
            }
        }
    }
}
