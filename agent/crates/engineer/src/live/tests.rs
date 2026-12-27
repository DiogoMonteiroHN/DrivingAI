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
    assert_eq!(call.text, "Curva 1: trava 15 metros mais tarde.");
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
    assert_eq!(call.text, "A seguir, curva 1: trava 15 metros mais tarde.");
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

/// Um pacote falso com um tempo de volta absurdo não rebenta a conta da volta seguinte.
#[test]
fn an_absurd_reference_time_does_not_overflow() {
    let boa = make_lap(1, &track());
    let len = boa.samples().last().unwrap().distance_m;
    let falsa = Lap::new(1, u32::MAX, true, len, boa.samples().to_vec());
    let mut coach = LiveCoach::new();
    assert!(coach.set_reference(falsa));
    coach.on_lap_closed(&make_lap(2, &track()), &DriverPrefs::default());
    assert_eq!(coach.reference().unwrap().number, 2);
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

/// Em corrida, o limite por volta é o do orçamento (quem o conta é o árbitro, pelo que se ouve), e
/// nenhum conselho vai contra uma ordem em vigor.
#[test]
fn in_a_race_the_orders_and_the_budget_decide() {
    let ditos = |ordens: Option<Orders>, detail: crate::Detail| {
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &track()));
        coach.set_race(ordens.as_ref());
        let mut prefs = DriverPrefs::default();
        (prefs.mode, prefs.detail) = (DrivingMode::Race, detail);
        let mut t = track();
        for c in &mut t {
            c.vmin_kmh *= 0.8;
        }
        t[0].decel = 25.0;
        let lap = make_lap(2, &t);
        let vivo = drive(&mut coach, &lap, &prefs);
        let vivo: Vec<Topic> = vivo.into_iter().map(|c| c.1.topic).collect();
        (vivo, coach.on_lap_closed(&lap, &prefs).len())
    };
    use Topic::{Braking, CornerSpeed};
    // Fora de corrida, com este modo: um por volta.
    assert_eq!(ditos(None, crate::Detail::Normal), (vec![Braking], 1));
    // Em corrida entregam-se todos; o resumo leva os que cabem.
    let sem = Some(Orders::default());
    let todos = vec![Braking, CornerSpeed, CornerSpeed];
    assert_eq!(
        ditos(sem.clone(), crate::Detail::Normal),
        (todos.clone(), 2)
    );
    assert_eq!(ditos(sem, crate::Detail::Minimal), (todos, 1));
    let fuel = Orders {
        fuel: true,
        ..Orders::default()
    };
    assert_eq!(
        ditos(Some(fuel.clone()), crate::Detail::Full).0,
        [CornerSpeed; 3]
    );
    // Nas curvas onde se mandou levantar o pé não se fala de ritmo.
    let lift = Orders {
        lift: vec![1, 3],
        ..fuel
    };
    assert_eq!(
        ditos(Some(lift), crate::Detail::Full),
        (vec![CornerSpeed], 1)
    );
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

/// Curva 1: trava cedo, passa mais devagar e acelera tarde. Curva 2: trava tarde e passa mais
/// devagar, em 3.ª em vez de 4.ª.
fn a_perder_em_tudo() -> Lap {
    let mut t = track();
    t[0].decel = 25.0;
    t[0].vmin_kmh = 75.0;
    t[1].decel = 70.0;
    t[1].vmin_kmh = 120.0;
    t[1].gear = 3;
    make_lap(2, &t)
}

fn tudo() -> DriverPrefs {
    let mut p = DriverPrefs::default();
    p.detail = crate::Detail::Full;
    p
}

/// Com um carro que trava pior do que na volta de referência não se manda travar mais tarde; com o
/// carro partido, nem levar mais velocidade ou acelerar mais cedo. O resto diz-se. Com outros pneus,
/// só se manda travar mais tarde se a diferença for bem maior do que eles explicam.
#[test]
fn a_worse_car_is_not_asked_for_what_the_better_one_did() {
    let ditos = |car: CarChange, lap: &Lap| {
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &track()));
        assert_eq!(coach.set_car(car), car != CarChange::Same, "ficou agora");
        assert!(!coach.set_car(car));
        let vivo = drive(&mut coach, lap, &tudo()).into_iter().map(|c| c.1);
        let vivo: Vec<Call> = vivo.collect();
        let fim = coach.on_lap_closed(lap, &tudo());
        assert_eq!(vivo.len(), fim.len(), "ao vivo {vivo:?}, no fim {fim:?}");
        vivo.into_iter().map(|c| c.text).collect::<Vec<_>>()
    };
    let lap = a_perder_em_tudo();
    let inteiro = ditos(CarChange::Same, &lap);
    assert_eq!(inteiro[0], "Curva 1: trava 15 metros mais tarde.");
    let tocado = ditos(CarChange::Worse, &lap);
    assert!(tocado[0].starts_with("Curva 1: leva mais velocidade"));
    assert_eq!(ditos(CarChange::Tyres, &lap), inteiro, "mais de 30 m");
    let mut t = track();
    t[0].decel = 30.3; // 25 m mais cedo
    t[0].vmin_kmh = 82.0;
    let pouco = make_lap(2, &t);
    assert_eq!(ditos(CarChange::Same, &pouco)[0], inteiro[0]);
    let duros = ditos(CarChange::Tyres, &pouco);
    assert!(duros[0].starts_with("Curva 1: leva mais velocidade"));
    let partido = ditos(CarChange::Broken, &lap);
    assert_eq!(partido.len(), 1, "{partido:?}");
    assert!(partido[0].starts_with("Curva 2: trava ") && partido[0].ends_with(" mais cedo."));
    assert_eq!([&inteiro[1], &tocado[1]], [&partido[0]; 2]);
    // Perde tempo a sair da curva sem um problema à vista: é o carro, não é a linha.
    let mut t = track();
    t[0].accel = 7.0;
    let lap = make_lap(2, &t);
    let linha = "Curva 1: perdes tempo aqui, segue a linha da referência.";
    assert_eq!(ditos(CarChange::Same, &lap), [linha]);
    assert_eq!(ditos(CarChange::Worse, &lap), [linha]);
    assert_eq!(ditos(CarChange::Broken, &lap), [""; 0]);
}

/// Conduz a volta com um carro logo à frente nos metros de `atras`, como faz o pipeline.
fn drive_behind(
    coach: &mut LiveCoach,
    lap: &Lap,
    prefs: &DriverPrefs,
    atras: std::ops::Range<f32>,
) -> Vec<Call> {
    let s = lap.samples();
    let mut out = Vec::new();
    for i in (10..s.len()).step_by(10) {
        let d = s[i - 1].distance_m;
        if atras.contains(&d) {
            coach.close_behind(d);
        }
        out.extend(coach.on_progress(&s[..i], prefs));
    }
    out
}

/// Atrás de outro carro trava-se mais cedo de propósito: diz-se o problema seguinte da curva.
#[test]
fn a_corner_behind_another_car_is_not_braked_too_early() {
    let lap = a_perder_em_tudo();
    let novo = || {
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &track()));
        coach
    };
    let (from, to) = novo().corners()[0].window_m;
    for (atras, tema) in [
        // A volta toda, só a chegar à curva, e só até bem antes dela.
        (0.0..4_000.0, Topic::CornerSpeed),
        (from - 90.0..from, Topic::CornerSpeed),
        (0.0..from - 150.0, Topic::Braking),
        (to + 100.0..4_000.0, Topic::Braking),
    ] {
        let mut coach = novo();
        let vivo = drive_behind(&mut coach, &lap, &tudo(), atras.clone());
        assert_eq!((vivo[0].corner, vivo[0].topic), (1, tema), "{atras:?}");
        // No resumo da volta, o mesmo.
        let fim = coach.on_lap_closed(&lap, &tudo());
        let c1 = fim.iter().find(|c| c.corner == 1).expect("curva 1");
        assert_eq!(c1.topic, tema, "{atras:?}");
        // A volta seguinte, sem ninguém à frente, não herda nada.
        let vivo = drive(&mut coach, &lap, &tudo());
        assert_eq!(vivo[0].1.topic, Topic::Braking, "{atras:?}");
    }
    // "Antes da curva": nem o que se mediu atrás de um carro, nem com um à frente na hora de falar.
    let mut antes = tudo();
    antes.apply_command("diz-me antes da curva");
    for (na_volta, a_falar) in [(true, false), (false, true), (false, false)] {
        let metros = |sim: bool| if sim { 0.0..4_000.0 } else { 0.0..0.0 };
        let mut coach = novo();
        drive_behind(&mut coach, &lap, &antes, metros(na_volta));
        coach.on_lap_closed(&lap, &antes);
        let v = drive_behind(&mut coach, &make_lap(3, &track()), &antes, metros(a_falar));
        let livre = !na_volta && !a_falar;
        assert_eq!(v[0].corner, 1);
        assert_eq!(v[0].topic == Topic::Braking, livre, "{v:?}");
        assert_eq!(v[0].later_m.is_some(), livre);
    }
}

/// "Trava mais tarde" que o piloto não segue diz-se duas vezes; depois a vez é de outro conselho.
#[test]
fn braking_later_is_not_repeated_when_it_changes_nothing() {
    let travagem = |decel: f32| {
        let mut t = track();
        t[0].decel = decel;
        t[2].vmin_kmh = 100.0; // e passa devagar na curva 3
        make_lap(2, &t)
    };
    let mut prefs = DriverPrefs::default();
    prefs.detail = crate::Detail::Minimal; // um conselho por volta
    let mut coach = LiveCoach::new();
    coach.set_reference(make_lap(1, &track()));
    // A curva do conselho desta volta, ouvido pelo piloto.
    let volta = |coach: &mut LiveCoach, decel: f32| {
        let lap = travagem(decel);
        let calls = drive(coach, &lap, &prefs);
        assert_eq!(calls.len(), 1, "{calls:?}");
        let c = calls[0].1.clone();
        if let Some(m) = c.later_m {
            coach.later_said(c.corner, m);
        }
        let fim = coach.on_lap_closed(&lap, &prefs);
        assert!(
            c.corner == 1 || fim.iter().all(|c| c.corner != 1),
            "{fim:?}"
        );
        c.corner
    };
    assert_eq!([22.0; 4].map(|d| volta(&mut coach, d)), [1, 1, 3, 3]);
    // Travou 5 m ou mais, mais tarde: vale a pena dizer o resto, outra vez até duas.
    assert_eq!([24.0; 3].map(|d| volta(&mut coach, d)), [1, 1, 3]);
    // Saiu das boxes, ou há outra referência: recomeça.
    coach.out_of_pits();
    assert_eq!([24.0; 3].map(|d| volta(&mut coach, d)), [1, 1, 3]);
    let mut melhor = make_lap(8, &track());
    melhor.time_ms -= 1;
    coach.on_lap_closed(&melhor, &prefs);
    assert_eq!(coach.reference().map(|r| r.number), Some(8));
    assert_eq!([24.0; 3].map(|d| volta(&mut coach, d)), [1, 1, 3]);
    // O que ninguém ouviu (não houve altura) não conta.
    coach.out_of_pits();
    for _ in 0..4 {
        let calls = drive(&mut coach, &travagem(24.0), &prefs);
        assert_eq!(calls[0].1.corner, 1);
        coach.on_lap_closed(&travagem(24.0), &prefs);
    }
}

/// Uma curva feita atrás de outro carro na volta anterior continua a sê-lo depois de um flashback a
/// reabrir, mesmo que a volta demore a fechar.
#[test]
fn a_reopened_lap_remembers_the_corners_behind_another_car() {
    for espera in [false, true] {
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &track()));
        let lap = a_perder_em_tudo();
        let prefs = tudo();
        drive_behind(&mut coach, &lap, &prefs, 0.0..1_000.0);
        let fecha = |coach: &mut LiveCoach| {
            if espera {
                // A volta seguinte já começou quando esta fecha.
                coach.on_progress(&make_lap(3, &track()).samples()[..30], &prefs);
            }
            let fim = coach.on_lap_closed(&lap, &prefs);
            fim.iter().find(|c| c.corner == 1).map(|c| c.topic)
        };
        assert_ne!(fecha(&mut coach), Some(Topic::Braking), "{espera}");
        coach.forget_laps_from(2);
        coach.resume_at(3_900.0, 0);
        assert_ne!(fecha(&mut coach), Some(Topic::Braking), "{espera}");
    }
}

/// Atrás de outro carro, primeiro a saída da curva (é onde se passa); a velocidade no meio só se
/// for bem diferente, porque é o da frente que a dita.
#[test]
fn behind_another_car_the_exit_comes_first() {
    let temas = |vmin: f32, saida: bool, atras: bool| {
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &track()));
        let mut t = track();
        t[2].vmin_kmh = vmin;
        let lap = make_lap(2, &t);
        let mut s = lap.samples().to_vec();
        for x in s.iter_mut().filter(|_| saida) {
            // Só volta a acelerar a fundo 80 m depois do ponto mais lento.
            if (3_000.0..3_080.0).contains(&x.distance_m) {
                x.throttle = 0.5;
            }
        }
        let lap = Lap::new(2, lap.time_ms, true, lap.track_length_m, s);
        let metros = if atras { 0.0..4_000.0 } else { 0.0..0.0 };
        let calls = drive_behind(&mut coach, &lap, &tudo(), metros);
        calls.iter().map(|c| c.topic).collect::<Vec<_>>()
    };
    assert_eq!(temas(100.0, true, false), [Topic::CornerSpeed]);
    assert_eq!(temas(100.0, true, true), [Topic::Throttle]);
    assert_eq!(temas(100.0, false, true), [Topic::CornerSpeed]);
    // Faltam 8 km/h, e só 6.
    assert_eq!(temas(112.0, false, true), [Topic::CornerSpeed]);
    assert_eq!(temas(113.7, false, false), [Topic::CornerSpeed]);
    assert_eq!(temas(113.7, false, true), []);
}

/// "Perdes tempo aqui" não diz o que fazer. Em corrida só se diz na meta, se mais nada saiu nessa
/// volta, e nunca atrás de outro carro.
#[test]
fn the_vague_advice_does_not_take_the_turn_of_a_real_one() {
    let mut t = track();
    t[0].accel = 7.0; // perde a sair da curva 1, sem um problema à vista
    let so_vago = make_lap(2, &t);
    t[2].vmin_kmh = 100.0; // e passa devagar na curva 3
    let com_outro = make_lap(2, &t);
    let mut prefs = DriverPrefs::default();
    prefs.mode = DrivingMode::Race;
    // As curvas de que se fala durante a volta, na meta, e na volta seguinte (uma boa).
    let ditos = |lap: &Lap, prefs: &DriverPrefs, atras: std::ops::Range<f32>| {
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &track()));
        let curvas = |v: &[Call]| v.iter().map(|c| c.corner).collect::<Vec<_>>();
        let vivo = drive_behind(&mut coach, lap, prefs, atras);
        let fim = coach.on_lap_closed(lap, prefs);
        let depois = drive(&mut coach, &make_lap(3, &track()), prefs);
        let depois: Vec<Call> = depois.into_iter().map(|c| c.1).collect();
        [curvas(&vivo), curvas(&fim), curvas(&depois)]
    };
    let ninguem = 0.0..0.0;
    assert_eq!(
        ditos(&so_vago, &prefs, ninguem.clone()),
        [vec![], vec![1], vec![]]
    );
    assert_eq!(
        ditos(&com_outro, &prefs, ninguem.clone()),
        [vec![3], vec![3], vec![]]
    );
    assert_eq!(
        ditos(&so_vago, &prefs, 0.0..4_000.0),
        [const { Vec::<u8>::new() }; 3]
    );
    // Fora da corrida há vagas para os dois: diz-se logo.
    let quali = DriverPrefs::default();
    assert_eq!(ditos(&com_outro, &quali, ninguem.clone())[0], [1, 3]);
    // Antes da curva, o mesmo: a vez da volta fica para a curva 3.
    prefs.timing = CallTiming::BeforeCorner;
    assert_eq!(ditos(&com_outro, &prefs, ninguem.clone())[2], [3]);
    assert_eq!(ditos(&so_vago, &prefs, ninguem)[2], [1]);
}

/// Começou ou parou de chover: durante umas voltas nenhuma mede bem as outras, e só se fala do que
/// é certo. Acaba mais cedo se houver uma volta perto da referência.
#[test]
fn a_changing_track_silences_the_comparison_for_a_few_laps() {
    let lap = a_perder_em_tudo();
    let mut lenta = lap.clone();
    lenta.time_ms = lap.time_ms + 3_000;
    let volta = |coach: &mut LiveCoach, lap: &Lap| {
        let v = drive(coach, lap, &tudo());
        coach.on_lap_closed(lap, &tudo());
        v.first().map(|c| (c.1.corner, c.1.topic))
    };
    let novo = || {
        let mut coach = LiveCoach::new();
        coach.set_reference(make_lap(1, &track()));
        coach.track_changed();
        coach.on_slow_lap(); // a volta em que mudou
        coach
    };
    let (certo, tudo_dito) = (Some((2, Topic::Braking)), Some((1, Topic::Braking)));
    let mut coach = novo();
    for _ in 0..SETTLE_LAPS {
        assert_eq!(volta(&mut coach, &lenta), certo);
    }
    assert_eq!(volta(&mut coach, &lenta), tudo_dito);
    let mut coach = novo();
    assert_eq!(volta(&mut coach, &make_lap(3, &track())), None);
    assert_eq!(volta(&mut coach, &lenta), tudo_dito);
    // Um flashback para antes da mudança.
    let mut coach = novo();
    coach.track_settled();
    assert_eq!(volta(&mut coach, &lenta), tudo_dito);
}

#[test]
fn only_rain_changes_the_grip() {
    use Condition::{Dry, DryHot, HeavyRain, LightRain};
    assert!(Dry.same_grip(DryHot) && LightRain.same_grip(LightRain));
    for (a, b) in [
        (Dry, LightRain),
        (DryHot, HeavyRain),
        (LightRain, HeavyRain),
    ] {
        assert!(!a.same_grip(b) && !b.same_grip(a), "{a:?} {b:?}");
    }
}

/// Quanto falta para um sítio da pista lê-se na volta de referência, e dá a volta à meta.
#[test]
fn time_to_a_place_comes_from_the_reference_lap() {
    let mut coach = LiveCoach::new();
    assert_eq!(coach.ms_until(100.0, 200.0), None, "sem referência");
    assert_eq!(coach.ms_to_next_brake(100.0), None);
    coach.set_reference(make_lap(1, &track()));
    // A fundo na reta da meta, a 300 km/h: 83,3 m por segundo.
    let ms = coach.ms_until(100.0, 350.0).unwrap();
    assert!(ms.abs_diff(3_000) < 40, "{ms}");
    assert_eq!(coach.ms_until(100.0, 100.0), Some(0));
    // Atravessa a meta.
    let volta = coach.ms_until(3_990.0, 10.0).unwrap();
    assert!(volta.abs_diff(240) < 40, "{volta}");
    // Um sítio que já passou só volta quase uma volta depois.
    let lap_ms = coach.reference().unwrap().time_ms;
    let quase = coach.ms_until(200.0, 100.0).unwrap();
    assert!(quase > lap_ms - 1_300 && quase < lap_ms, "{quase} {lap_ms}");
    // Distâncias fora da volta (antes da meta, na grelha) e lixo.
    assert_eq!(coach.ms_until(-10.0, 10.0), coach.ms_until(3_990.0, 10.0));
    for (d, m) in [
        (f32::NAN, 10.0),
        (10.0, f32::NAN),
        (f32::INFINITY, 10.0),
        (10.0, f32::NEG_INFINITY),
    ] {
        assert_eq!(coach.ms_until(d, m), None);
    }
    assert_eq!(coach.ms_to_next_brake(f32::NAN), None);
}

#[test]
fn the_next_braking_is_the_nearest_one_ahead() {
    let mut coach = LiveCoach::new();
    coach.set_reference(make_lap(1, &track()));
    let brakes: Vec<f32> = coach.braking_zones().iter().map(|c| c.brake_m).collect();
    assert_eq!(brakes.len(), 3);
    for (d, i) in [(100.0, 0), (1_200.0, 1), (2_400.0, 2), (3_700.0, 0)] {
        assert_eq!(
            coach.ms_to_next_brake(d),
            coach.ms_until(d, brakes[i]),
            "{d}"
        );
    }
    // Um metro depois de travar, a próxima é a da curva seguinte.
    assert!(coach.ms_to_next_brake(brakes[0] + 1.0) > Some(3_000));
}

#[test]
fn the_longest_straight_counts_only_while_it_is_mostly_ahead() {
    let mut coach = LiveCoach::new();
    assert!(!coach.on_longest_straight(100.0), "sem referência");
    coach.set_reference(make_lap(1, &track()));
    // Da curva 3 (3 000 m), pela meta, à travagem da curva 1: é a mais comprida.
    let saida = coach.braking_zones()[2].throttle_m;
    assert!(coach.on_longest_straight(saida + 2.0));
    assert!(coach.on_longest_straight(3_600.0));
    let travagem = coach.braking_zones()[0].brake_m;
    for d in [100.0, travagem - 50.0, 1_200.0, 2_300.0, 700.0, f32::NAN] {
        assert!(!coach.on_longest_straight(d), "{d}");
    }
    // Quem lá entra ainda tem mais de metade dela pela frente.
    let inteira = coach.ms_to_next_brake(saida + 1.0).unwrap();
    assert!(coach.ms_to_next_brake(3_600.0).unwrap() > inteira / 2);
}

#[test]
fn faster_than_the_reference_or_another_car_means_less_time() {
    let mut coach = LiveCoach::new();
    assert!(!coach.hurried(100.0, 330.0), "sem referência não há medida");
    coach.set_reference(make_lap(1, &track()));
    assert!(!coach.hurried(100.0, 300.0) && !coach.hurried(100.0, 304.0));
    assert!(coach.hurried(100.0, 306.0), "boost ou reboque");
    assert!(!coach.hurried(100.0, f32::NAN) && !coach.hurried(f32::NAN, 306.0));
    coach.set_car(CarChange::Tyres);
    assert!(coach.hurried(100.0, 300.0), "outros pneus");
}

/// Uma volta como as outras, mas começada parado, 200 m atrás da meta, com o relógio a contar das
/// luzes (a volta 1 de uma corrida).
fn partida_parada(number: u8, curvas: &[Spec]) -> Lap {
    const ATRAS: f32 = 200.0;
    const ACELERA: f32 = 9.0;
    let volta = make_lap(number, curvas);
    let mut t = (2.0 * ATRAS / ACELERA).sqrt();
    let mut antes = 0.0;
    let mut s = Vec::new();
    for x in volta.samples() {
        let v = (x.speed_kmh / 3.6).min((2.0 * ACELERA * (x.distance_m + ATRAS)).sqrt());
        t += (x.distance_m - antes) / v;
        antes = x.distance_m;
        s.push(Sample {
            time_ms: (t * 1000.0) as u32,
            speed_kmh: v * 3.6,
            ..*x
        });
    }
    Lap::new(number, s.last().unwrap().time_ms + 10, true, LEN, s)
}

/// Com a volta 1 de uma corrida como referência, a reta da meta conta-se com o carro já lançado: nem
/// a espera pelas luzes nem o arranque entram na conta. Nunca se diz que há mais tempo do que há.
#[test]
fn a_standing_start_does_not_make_the_first_straight_longer() {
    // Trava-se perto da meta: só há o fim de uma volta e o princípio da outra.
    let mut curvas = track();
    curvas[0].apex = 200.0;
    let (mut parado, mut lancado) = (LiveCoach::new(), LiveCoach::new());
    assert!(parado.set_reference(partida_parada(1, &curvas)));
    assert!(lancado.set_reference(make_lap(2, &curvas)));
    let trava = lancado.braking_zones()[0].brake_m;
    assert!((100.0..140.0).contains(&trava), "{trava}");
    for d in [3_700.0, 3_960.0, 3_990.0, 5.0, 60.0] {
        let ha = lancado.ms_to_next_brake(d).unwrap();
        let conta = parado.ms_to_next_brake(d).unwrap();
        assert!(
            conta <= ha + 40 && conta + 100 >= ha,
            "{d}: {conta} em vez de {ha}"
        );
        // Um sítio depois da primeira travagem, na volta que vem.
        let (ha, conta) = (
            lancado.ms_until(d, 1_200.0).unwrap(),
            parado.ms_until(d, 1_200.0).unwrap(),
        );
        assert!(conta <= ha + 40 && conta + 300 >= ha, "{d}: {conta} {ha}");
    }
    // Longe da meta, tanto faz.
    assert!(
        parado
            .ms_until(1_000.0, 1_500.0)
            .unwrap()
            .abs_diff(lancado.ms_until(1_000.0, 1_500.0).unwrap())
            < 40
    );
}

/// O tempo da volta fica pronto quando muda a referência ou as travagens: nunca é o de outra.
#[test]
fn the_lap_clock_always_belongs_to_the_reference_in_use() {
    let certo = |c: &LiveCoach, quando: &str| {
        let r = c.reference();
        let t = r.map_or_else(Timing::default, |r| Timing::of(r, c.braking_zones()));
        assert_eq!(c.timing, t, "{quando}");
        assert_eq!(c.ms_to_next_brake(100.0).is_some(), r.is_some(), "{quando}");
    };
    let p = DriverPrefs::default();
    let mut c = LiveCoach::new();
    certo(&c, "sem referência");
    c.on_lap_closed(&make_lap(1, &track()), &p);
    certo(&c, "primeira volta");
    // Trava-se sempre no mesmo sítio, até uma volta melhor travar a primeira curva noutro. Só quando
    // outra volta (mais lenta: a referência fica) faz o mesmo é que a travagem muda.
    for n in [2, 3] {
        c.on_lap_closed(&make_lap(n, &track()), &p);
    }
    let travava = c.braking_zones()[0].brake_m;
    let mut tarde = track();
    tarde[0].decel = 200.0;
    c.on_lap_closed(&make_lap(4, &tarde), &p);
    certo(&c, "outra referência");
    assert_eq!(c.braking_zones()[0].brake_m, travava);
    tarde[2].accel = 8.0;
    c.on_lap_closed(&make_lap(5, &tarde), &p);
    certo(&c, "outra travagem");
    assert_ne!(c.braking_zones()[0].brake_m, travava);
    assert_eq!(c.reference().unwrap().number, 4);
    let mut oficial = c.reference().unwrap().clone();
    oficial.time_estimated = true;
    assert!(c.set_reference(oficial.clone()));
    oficial.time_estimated = false;
    oficial.time_ms += 500;
    c.on_lap_completed(&oficial);
    assert_eq!(c.reference().unwrap().time_ms, oficial.time_ms);
    certo(&c, "tempo oficial");
    c.set_condition(Condition::HeavyRain);
    certo(&c, "chuva");
    c.set_condition(Condition::Dry);
    certo(&c, "seco outra vez");
    c.forget_laps_from(0);
    certo(&c, "flashback");
}
