use super::*;
use crate::testlaps::*;
use crate::{DrivingMode, PrefChange};

mod chicane;

/// Passa as amostras de uma volta ao treinador, de pouco em pouco, como ao vivo.
fn drive(coach: &mut LiveCoach, lap: &Lap, prefs: &DriverPrefs) -> Vec<(f32, Call)> {
    let s = lap.samples();
    let mut out = Vec::new();
    for i in (10..s.len()).step_by(10) {
        for c in coach.on_progress(&s[..i], prefs) {
            out.push((s[i - 1].distance_m, c));
        }
    }
    out
}

fn slow_turn1() -> Lap {
    let mut t = track();
    t[0].decel = 22.0; // trava cedo na curva 1
    make_lap(2, &t)
}

#[test]
fn after_corner_calls_right_at_the_exit() {
    let mut coach = LiveCoach::new();
    assert!(coach.set_reference(make_lap(1, &track())));
    let prefs = DriverPrefs::default();
    let calls = drive(&mut coach, &slow_turn1(), &prefs);
    assert_eq!(calls.len(), 1, "{calls:?}");
    let (at, call) = &calls[0];
    assert_eq!(call.corner, 1);
    assert_eq!(call.topic, Topic::Braking);
    let exit = coach.corners()[0].window_m.1;
    assert!(
        *at >= exit && *at < exit + 60.0,
        "dito à saída: {at} vs {exit}"
    );
}

#[test]
fn before_corner_waits_for_the_next_lap() {
    let mut coach = LiveCoach::new();
    coach.set_reference(make_lap(1, &track()));
    let mut prefs = DriverPrefs::default();
    prefs.apply_command("diz-me antes da curva");
    let lap = slow_turn1();
    assert!(
        drive(&mut coach, &lap, &prefs).is_empty(),
        "nada na própria volta"
    );
    coach.on_lap_closed(&lap, &prefs);
    // Volta seguinte: o aviso vem antes da travagem da curva 1.
    let calls = drive(&mut coach, &make_lap(3, &track()), &prefs);
    let (at, call) = calls.first().expect("aviso antes da curva");
    let c1 = coach.corners()[0];
    assert!(
        *at < c1.brake_m - 100.0,
        "antes da travagem: {at} vs {}",
        c1.brake_m
    );
    assert!(call.text.starts_with("A seguir, curva 1:"), "{}", call.text);
    assert!(
        call.text.contains("da última vez travaste"),
        "{}",
        call.text
    );
}

#[test]
fn muted_topics_are_not_said_but_the_rest_is() {
    let mut coach = LiveCoach::new();
    coach.set_reference(make_lap(1, &track()));
    let mut prefs = DriverPrefs::default();
    prefs.apply_command("não me fales da travagem");
    let mut t = track();
    t[0].decel = 22.0;
    t[1].vmin_kmh = 140.0;
    let calls = drive(&mut coach, &make_lap(2, &t), &prefs);
    assert!(calls.iter().all(|(_, c)| c.topic != Topic::Braking));
    assert!(calls.iter().any(|(_, c)| c.topic == Topic::CornerSpeed));
}

#[test]
fn minimal_detail_says_at_most_one_per_lap() {
    let mut coach = LiveCoach::new();
    coach.set_reference(make_lap(1, &track()));
    let mut prefs = DriverPrefs::default();
    prefs.apply_command("fala menos");
    let mut t = track();
    t[0].decel = 22.0;
    t[1].vmin_kmh = 140.0;
    t[2].vmin_kmh = 100.0;
    assert_eq!(drive(&mut coach, &make_lap(2, &t), &prefs).len(), 1);
}

#[test]
fn a_better_lap_becomes_the_reference() {
    let mut coach = LiveCoach::new();
    let prefs = DriverPrefs::default();
    coach.on_lap_closed(&slow_turn1(), &prefs);
    assert_eq!(coach.reference().unwrap().number, 2);
    let summary = coach.on_lap_closed(&make_lap(3, &track()), &prefs);
    assert!(
        summary.is_empty(),
        "a volta mais rápida não tem nada a corrigir"
    );
    assert_eq!(coach.reference().unwrap().number, 3);
    let summary = coach.on_lap_closed(&slow_turn1(), &prefs);
    assert_eq!(summary[0].corner, 1);
    assert_eq!(coach.briefing().len(), 3);
}

#[test]
fn flashback_reevaluates_the_corner() {
    let mut coach = LiveCoach::new();
    coach.set_reference(make_lap(1, &track()));
    let prefs = DriverPrefs::default();
    let lap = slow_turn1();
    let s = lap.samples();
    let exit = coach.corners()[0].window_m.1;
    let past = s.partition_point(|x| x.distance_m < exit + 20.0);
    assert_eq!(coach.on_progress(&s[..past], &prefs).len(), 1);
    // Flashback para antes da curva 1 e volta a passar: volta a avaliar.
    let back = s.partition_point(|x| x.distance_m < 400.0);
    assert!(coach.on_progress(&s[..back], &prefs).is_empty());
    let mut prefs_full = prefs.clone();
    prefs_full.apply_command("mais detalhe");
    assert_eq!(coach.on_progress(&s[..past], &prefs_full).len(), 1);
}

#[test]
fn no_reference_no_calls() {
    let mut coach = LiveCoach::new();
    let lap = make_lap(1, &track());
    assert!(
        coach
            .on_progress(lap.samples(), &DriverPrefs::default())
            .is_empty()
    );
    assert!(coach.briefing().is_empty());
}

#[test]
fn condition_from_f1_weather() {
    assert_eq!(Condition::from_f1(0, 30), Condition::Dry);
    assert_eq!(Condition::from_f1(1, 42), Condition::DryHot);
    assert_eq!(Condition::from_f1(3, 20), Condition::LightRain);
    assert_eq!(Condition::from_f1(4, 20), Condition::HeavyRain);
    assert_eq!(Condition::from_f1(5, 45), Condition::HeavyRain);
    assert!(Condition::HeavyRain.is_wet() && !Condition::DryHot.is_wet());
}

#[test]
fn rain_has_its_own_reference_and_dry_comes_back() {
    let mut coach = LiveCoach::new();
    let prefs = DriverPrefs::default();
    coach.set_reference(make_lap(1, &track()));
    // Começa a chover: a volta seca não serve de referência.
    assert!(coach.set_condition(Condition::HeavyRain));
    assert!(coach.reference().is_none());
    let mut wet = track();
    for c in wet.iter_mut() {
        c.decel = 25.0;
        c.vmin_kmh -= 30.0;
    }
    let wet_lap = make_lap(2, &wet);
    // Uma volta à chuva não é comparada com a seca (não há conselhos absurdos).
    assert!(drive(&mut coach, &wet_lap, &prefs).is_empty());
    coach.on_lap_closed(&wet_lap, &prefs);
    assert_eq!(coach.reference().unwrap().number, 2);
    // Volta o seco: a referência seca regressa.
    assert!(coach.set_condition(Condition::Dry));
    assert_eq!(coach.reference().unwrap().number, 1);
    assert!(!coach.set_condition(Condition::Dry));
    coach.set_condition(Condition::HeavyRain);
    assert_eq!(coach.reference().unwrap().number, 2);
}

#[test]
fn new_reference_mid_lap_with_fewer_corners_does_not_panic() {
    let mut coach = LiveCoach::new();
    coach.set_reference(make_lap(1, &track()));
    let prefs = DriverPrefs::default();
    let lap = make_lap(2, &track());
    let s = lap.samples();
    let end = s.partition_point(|x| x.distance_m < 3900.0);
    coach.on_progress(&s[..end], &prefs);
    coach.set_reference(make_lap(9, &[spec(700.0, 90.0, 2)]));
    coach.on_progress(&s[..end], &prefs);
    coach.on_progress(&s[..10], &prefs);
}

#[test]
fn before_corner_works_for_a_corner_right_after_the_line() {
    let t = vec![
        spec(150.0, 90.0, 2),
        spec(1800.0, 160.0, 4),
        spec(3000.0, 120.0, 3),
    ];
    let mut coach = LiveCoach::new();
    coach.set_reference(make_lap(1, &t));
    let mut prefs = DriverPrefs::default();
    prefs.apply_command("diz-me antes da curva");
    let mut slow = t.clone();
    slow[0].decel = 22.0;
    let lap2 = make_lap(2, &slow);
    // O erro na curva 1 é logo no início; o aviso vem no fim desta mesma volta, antes de
    // cruzar a meta e chegar outra vez à curva 1.
    let calls = drive(&mut coach, &lap2, &prefs);
    let (at, call) = calls
        .iter()
        .find(|(_, c)| c.corner == 1)
        .expect("aviso da curva 1");
    assert!(*at > 3500.0, "dito no fim da volta anterior: {at}");
    assert!(call.text.starts_with("A seguir, curva 1:"));
}

#[test]
fn last_corner_before_the_line_is_not_lost() {
    let mut missed = 0;
    for apex in (3940..3960).map(|a| a as f32) {
        let t = vec![spec(700.0, 90.0, 2), spec(apex, 120.0, 3)];
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &t));
        let mut prefs = DriverPrefs::default();
        prefs.apply_command("diz-me antes da curva");
        let mut slow = t.clone();
        slow[1].decel = 22.0;
        let lap = make_lap(2, &slow);
        drive(&mut coach, &lap, &prefs);
        coach.on_lap_closed(&lap, &prefs);
        let calls = drive(&mut coach, &make_lap(3, &t), &prefs);
        if !calls.iter().any(|(_, c)| c.corner == 2) {
            missed += 1;
        }
    }
    assert_eq!(missed, 0);
}

#[test]
fn muting_the_first_problem_still_says_the_next_one() {
    let mut coach = LiveCoach::new();
    coach.set_reference(make_lap(1, &track()));
    let mut prefs = DriverPrefs::default();
    prefs.apply_command("não me fales da travagem");
    let mut t = track();
    t[0].decel = 22.0;
    t[0].vmin_kmh = 70.0;
    let calls = drive(&mut coach, &make_lap(2, &t), &prefs);
    let c1 = calls.iter().find(|(_, c)| c.corner == 1).expect("curva 1");
    assert_ne!(c1.1.topic, Topic::Braking);
    assert!(!c1.1.text.contains("trava"), "{}", c1.1.text);
}

#[test]
fn a_flashback_forgets_references_from_erased_laps() {
    let mut coach = LiveCoach::new();
    assert!(coach.set_reference(make_lap(3, &track())));
    assert!(
        coach.forget_laps_from(4).is_empty(),
        "a volta 3 continua a existir"
    );
    assert!(coach.reference().is_some());
    assert_eq!(coach.forget_laps_from(3), [Condition::Dry]);
    assert!(coach.reference().is_none() && coach.corners().is_empty());
    // Sem referência, nada a dizer (e nada rebenta).
    assert!(drive(&mut coach, &slow_turn1(), &DriverPrefs::default()).is_empty());
}

#[test]
fn a_reference_of_another_condition_can_be_put_back_after_a_flashback() {
    let mut coach = LiveCoach::new();
    let official = [(1, 700.0), (2, 3000.0)].map(|(number, at_m)| OfficialCorner { number, at_m });
    coach.set_official(official.to_vec());
    assert!(coach.set_reference(make_lap(2, &track())));
    coach.set_condition(Condition::LightRain);
    assert!(coach.set_reference(make_lap(3, &track())));
    // As duas eram de voltas apagadas: diz de que condições.
    let mut sem = coach.forget_laps_from(2);
    sem.sort();
    assert_eq!(sem, [Condition::Dry, Condition::LightRain]);
    // A do seco fica guardada, com os números oficiais, sem mexer na de agora (chuva).
    assert!(coach.set_reference_for(Condition::Dry, make_lap(1, &track())));
    assert!(coach.reference().is_none() && coach.corners().is_empty());
    let numeros = |k: &[Corner]| k.iter().map(|c| c.number).collect::<Vec<_>>();
    let (r, k) = coach.reference_for(Condition::Dry).expect("seco");
    assert_eq!((r.number, numeros(k)), (1, vec![1, 2]));
    // Volta o seco: é ela a referência em vigor.
    coach.set_condition(Condition::Dry);
    assert_eq!(coach.reference().map(|r| r.number), Some(1));
    assert_eq!(numeros(coach.corners()), [1, 2]);
}

#[test]
fn saving_fuel_does_not_ask_to_brake_later_but_qualifying_does() {
    let mut t = track();
    t[0].decel = 22.0; // trava cedo na curva 1
    t[1].vmin_kmh = 140.0; // lento no meio da curva 2
    let lap = make_lap(2, &t);
    for (cmd, braking) in [
        ("modo qualificação", true),
        ("vamos poupar combustível", false),
    ] {
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &track()));
        let mut prefs = DriverPrefs::default();
        assert!(
            matches!(prefs.apply_command(cmd), PrefChange::Applied(_)),
            "{cmd}"
        );
        let calls = drive(&mut coach, &lap, &prefs);
        assert_eq!(
            calls.iter().any(|(_, c)| c.topic == Topic::Braking),
            braking,
            "{cmd}: {calls:?}"
        );
        assert!(
            calls.iter().any(|(_, c)| c.topic == Topic::CornerSpeed),
            "{cmd}: a velocidade a meio da curva conta sempre"
        );
    }
}

#[test]
fn race_mode_ignores_small_losses() {
    let mut t = track();
    t[1].vmin_kmh -= 0.5; // perda pequena
    let lap = make_lap(2, &t);
    let mut q = LiveCoach::new();
    q.set_reference(make_lap(1, &track()));
    let mut r = LiveCoach::new();
    r.set_reference(make_lap(1, &track()));
    let mut prefs = DriverPrefs::default();
    let quali = drive(&mut q, &lap, &prefs);
    prefs.mode = DrivingMode::Race;
    let race = drive(&mut r, &lap, &prefs);
    assert!(
        race.iter()
            .all(|(_, c)| c.loss_ms >= DrivingMode::Race.min_loss_ms()),
        "{race:?}"
    );
    assert!(race.len() <= quali.len());
}

#[test]
fn a_braking_zone_without_an_official_number_is_still_a_corner_for_the_voice() {
    // A travagem dos 1800 m não tem curva oficial por perto: fica sem número (e sem
    // conselhos), mas o engenheiro continua a não falar a meio dela.
    let mut coach = LiveCoach::new();
    let official = [(1, 700.0), (2, 3000.0)];
    coach.set_official(
        official
            .map(|(number, at_m)| OfficialCorner { number, at_m })
            .to_vec(),
    );
    assert!(coach.set_reference(make_lap(1, &track())));
    let n: Vec<u8> = coach.corners().iter().map(|c| c.number).collect();
    assert_eq!(n, [1, 2]);
    let meio = |c: &LiveCoach| crate::in_corner(c.braking_zones(), 1790.0);
    assert!(meio(&coach));
    assert!(!crate::in_corner(coach.braking_zones(), 1200.0), "na reta");
    // Muda a condição e volta: as travagens são as da referência que está em vigor.
    coach.set_condition(Condition::HeavyRain);
    assert!(!meio(&coach));
    coach.set_condition(Condition::Dry);
    assert!(meio(&coach));
    // A referência apagada por um flashback não deixa travagens para trás.
    assert_eq!(coach.forget_laps_from(1), [Condition::Dry]);
    assert!(!meio(&coach));
}

#[test]
fn an_estimated_lap_is_a_reference_only_until_there_is_an_official_one() {
    let mut coach = LiveCoach::new();
    let prefs = DriverPrefs::default();
    let sem_tempo = |n: u8, menos_ms: u32| {
        let mut l = make_lap(n, &track());
        l.time_estimated = true;
        l.time_ms -= menos_ms;
        l
    };
    // Sem mais nenhuma, serve para mostrar as curvas ao piloto.
    coach.on_lap_closed(&sem_tempo(1, 0), &prefs);
    assert_eq!(coach.reference().map(|r| r.number), Some(1));
    // Com tempo oficial, mesmo mais lenta, substitui a estimada.
    coach.on_lap_closed(&slow_turn1(), &prefs);
    assert_eq!(coach.reference().map(|r| r.number), Some(2));
    // Uma estimada nunca tira o lugar a uma oficial, por mais rápida que pareça.
    coach.on_lap_closed(&sem_tempo(3, 1), &prefs);
    assert_eq!(coach.reference().map(|r| r.number), Some(2));
    // Quando o tempo oficial dela chega, já conta como as outras.
    assert!(coach.on_lap_completed(&make_lap(3, &track())));
    assert_eq!(coach.reference().map(|r| r.number), Some(3));
    // A estimada que já era a referência fica só com o tempo certo.
    let mut coach = LiveCoach::new();
    coach.on_lap_closed(&sem_tempo(1, 0), &prefs);
    let mut certa = make_lap(1, &track());
    certa.time_ms += 7;
    assert!(!coach.on_lap_completed(&certa));
    assert_eq!(
        coach.reference().map(|r| (r.time_ms, r.time_estimated)),
        Some((certa.time_ms, false))
    );
}

#[test]
fn a_phrase_that_is_not_recorded_gives_its_turn_to_the_next_one() {
    // Curva 1: trava cedo e passa mais devagar. Curva 3: mais devagar.
    let mut t = track();
    t[0].decel = 30.0;
    t[0].vmin_kmh = 70.0;
    t[2].vmin_kmh = 100.0;
    let lap = make_lap(2, &t);
    let mut prefs = DriverPrefs::default();
    prefs.detail = crate::Detail::Minimal; // um conselho por volta
    let calls = |recorded: Recorded| {
        let mut coach = LiveCoach::new();
        coach.set_recorded(recorded);
        assert!(coach.set_reference(make_lap(1, &track())));
        let live = drive(&mut coach, &lap, &prefs);
        let end = coach.on_lap_closed(&lap, &prefs);
        (live.into_iter().map(|(_, c)| c).collect::<Vec<_>>(), end)
    };
    let (live, end) = calls(Recorded::default());
    assert_eq!((live[0].corner, live[0].topic), (1, Topic::Braking));
    assert_eq!((live.len(), end.len()), (1, 1));
    // Sem a frase da travagem: o problema seguinte da mesma curva.
    let (live, end) = calls(Recorded::new(|t| !t.contains("rava")));
    assert_eq!((live[0].corner, live[0].topic), (1, Topic::CornerSpeed));
    assert_eq!((live.len(), end.len()), (1, 1));
    assert_ne!(end[0].topic, Topic::Braking);
    // Sem nenhuma da curva 1: não gasta o conselho da volta, que fica para a curva 3.
    let (live, end) = calls(Recorded::new(|t| !t.starts_with("Curva 1:")));
    assert_eq!(live.iter().map(|c| c.corner).collect::<Vec<_>>(), [3]);
    assert_eq!(end.iter().map(|c| c.corner).collect::<Vec<_>>(), [3]);
    // Sem gravações, não há conselhos.
    let (live, end) = calls(Recorded::new(|_| false));
    assert!(live.is_empty() && end.is_empty());
}

#[test]
fn a_tip_for_a_corner_has_a_place_to_be_said() {
    let len = 5_000.0;
    // Travagem aos 1 600 m: de 400 a 100 m antes.
    for (d, tarde) in [(1_250.0, false), (1_500.0, false), (1_501.0, true)] {
        assert_eq!(too_late_for(1_600.0, d, len), tarde, "{d}");
    }
    assert!(too_late_for(1_600.0, 1_700.0, len), "já passou");
    // Logo a seguir à meta: diz-se no fim da volta anterior.
    assert!(!too_late_for(80.0, 4_800.0, len));
    assert!(too_late_for(80.0, 4_990.0, len) && too_late_for(80.0, 200.0, len));
    // Sem distância ou sem pista não se sabe: não se cala por isso.
    assert!(!too_late_for(80.0, f32::NAN, len) && !too_late_for(80.0, 10.0, 0.0));
}

/// Conduz a volta com `not_racing` nos metros de `devagar`, como faz o pipeline.
fn drive_slow_in(
    coach: &mut LiveCoach,
    lap: &Lap,
    prefs: &DriverPrefs,
    devagar: std::ops::Range<f32>,
) -> Vec<Call> {
    let s = lap.samples();
    let mut out = Vec::new();
    for i in (10..s.len()).step_by(10) {
        let d = s[i - 1].distance_m;
        if devagar.contains(&d) {
            coach.not_racing(d);
        }
        out.extend(coach.on_progress(&s[..i], prefs));
    }
    out
}

#[test]
fn a_corner_driven_slowly_on_purpose_is_not_judged() {
    let (from, to) = {
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &track()));
        coach.corners()[0].window_m
    };
    let mut before = DriverPrefs::default();
    before.apply_command("diz-me antes da curva");
    for (devagar, conta) in [
        // Toda a curva, só o princípio dela, e só até um pouco antes.
        (from - 50.0..to + 50.0, false),
        (0.0..from + 30.0, false),
        (0.0..from - 20.0, true),
    ] {
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &track()));
        let calls = drive_slow_in(
            &mut coach,
            &slow_turn1(),
            &DriverPrefs::default(),
            devagar.clone(),
        );
        assert_eq!(calls.len(), usize::from(conta), "{devagar:?}: {calls:?}");
        // Na volta seguinte já se julga (o que se marcou era da outra).
        let calls = drive(&mut coach, &slow_turn1(), &DriverPrefs::default());
        assert_eq!(calls.len(), 1, "{devagar:?}: {calls:?}");
        // Quem os quer antes da curva também não os ouve na volta seguinte.
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &track()));
        drive_slow_in(&mut coach, &slow_turn1(), &before, devagar.clone());
        assert_eq!(coach.pending_before.len(), usize::from(conta));
    }
}

#[test]
fn a_lap_through_the_pits_has_no_summary() {
    let mut before = DriverPrefs::default();
    before.apply_command("diz-me antes da curva");
    for prefs in [DriverPrefs::default(), before] {
        for pit in [false, true] {
            let mut coach = LiveCoach::new();
            coach.set_reference(make_lap(1, &track()));
            let mut lap = slow_turn1();
            lap.pit = pit;
            let calls = coach.on_lap_closed(&lap, &prefs);
            assert_eq!(calls.is_empty(), pit, "{calls:?}");
            assert!(!pit || coach.pending_before.is_empty());
        }
    }
}

#[test]
fn a_lap_behind_the_safety_car_teaches_nothing() {
    let mut coach = LiveCoach::new();
    coach.on_slow_lap();
    assert!(coach.reference().is_none());
    coach.set_reference(make_lap(1, &track()));
    let antes = coach.corners().to_vec();
    drive(&mut coach, &slow_turn1(), &DriverPrefs::default());
    coach.on_slow_lap();
    assert_eq!(coach.corners(), antes);
    // A volta seguinte começa do princípio.
    let calls = drive(&mut coach, &slow_turn1(), &DriverPrefs::default());
    assert_eq!(calls.len(), 1, "{calls:?}");
}
