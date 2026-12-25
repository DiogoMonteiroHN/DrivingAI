//! Voltas sintéticas com curvas: retas a 300 km/h, travagem, ápice e aceleração.

use super::*;
use crate::testlaps::*;

#[test]
fn finds_the_three_corners_in_order() {
    let lap = make_lap(1, &track());
    let c = detect_corners(&lap);
    assert_eq!(c.len(), 3);
    for (got, want) in c.iter().zip(track()) {
        assert!(
            (got.apex_m - want.apex).abs() < 5.0,
            "ápice {} vs {}",
            got.apex_m,
            want.apex
        );
        assert!((got.min_speed_kmh - want.vmin_kmh).abs() < 3.0);
        assert_eq!(got.apex_gear, want.gear);
        assert!(got.brake_m < got.turn_in_m && got.turn_in_m <= got.apex_m);
        assert!(got.throttle_m > got.apex_m);
        assert!(got.window_m.0 < got.brake_m && got.window_m.1 > got.throttle_m);
    }
    assert_eq!(
        c.iter().map(|x| x.number).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
}

#[test]
fn braking_early_is_told_with_the_boards() {
    let reference = make_lap(1, &track());
    // Volta 2: na curva 1 trava com menos força, logo começa a travar mais cedo.
    let mut t = track();
    t[0].decel = 22.0;
    let lap = make_lap(2, &t);
    let corners = detect_corners(&reference);
    let advice = compare(&lap, &reference, &corners, 50.0);
    assert_eq!(advice[0].corner, 1, "{advice:?}");
    assert!(advice[0].loss_ms > 100.0);
    assert!(matches!(advice[0].findings[0], Finding::BrakesEarly { by_m } if by_m > 50.0));
    let msg = &advice[0].message;
    assert!(msg.starts_with("Curva 1: estás a travar "), "{msg}");
    assert!(msg.contains("Trava "), "{msg}");
    assert!(
        !msg.contains("mais tarde"),
        "a travagem diz-se com distância: {msg}"
    );
}

#[test]
fn slow_apex_and_late_throttle() {
    let reference = make_lap(1, &track());
    let mut t = track();
    t[1].vmin_kmh = 140.0; // curva 2 mais lenta no meio
    let lap = make_lap(2, &t);
    let corners = detect_corners(&reference);
    let advice = compare(&lap, &reference, &corners, 50.0);
    let c2 = advice.iter().find(|a| a.corner == 2).expect("curva 2");
    assert!(
        c2.findings
            .iter()
            .any(|f| matches!(f, Finding::SlowApex { by_kmh } if *by_kmh > 15.0))
    );
    assert!(c2.message.contains("160 km/h"), "{}", c2.message);
}

#[test]
fn same_lap_gives_no_advice() {
    let reference = make_lap(1, &track());
    let lap = make_lap(2, &track());
    let corners = detect_corners(&reference);
    assert!(compare(&lap, &reference, &corners, 30.0).is_empty());
}

#[test]
fn wrong_gear_is_reported() {
    let reference = make_lap(1, &track());
    let mut t = track();
    t[2].gear = 4;
    t[2].vmin_kmh = 110.0;
    let lap = make_lap(2, &t);
    let corners = detect_corners(&reference);
    let a = compare(&lap, &reference, &corners, 10.0);
    let c3 = a.iter().find(|x| x.corner == 3).expect("curva 3");
    assert!(c3.findings.contains(&Finding::Gear {
        yours: 4,
        target: 3
    }));
}

#[test]
fn boards_and_brief() {
    assert_eq!(board_phrase(148.0).unwrap(), "na placa dos 150");
    assert_eq!(board_phrase(104.0).unwrap(), "na placa dos 100");
    assert_eq!(board_phrase(176.0).unwrap(), "a 180 metros");
    assert_eq!(board_phrase(-5.0), None);
    assert_eq!(board_phrase(f32::NAN), None);
    assert_eq!(board_phrase(420.0), None);
    let c = detect_corners(&make_lap(1, &track()));
    let b = corner_brief(&c[0]);
    assert!(b.starts_with("Curva 1: trava "), "{b}");
    assert!(b.contains(", em 2.ª") && b.contains("90 km/h"), "{b}");
}

#[test]
fn bad_data_does_not_panic() {
    let empty = Lap::new(1, 0, true, LEN, vec![]);
    assert!(detect_corners(&empty).is_empty());
    let flat: Vec<Sample> = (0..100)
        .map(|i| Sample {
            distance_m: i as f32 * 40.0,
            time_ms: i * 500,
            speed_kmh: f32::NAN,
            ..Default::default()
        })
        .collect();
    let lap = Lap::new(1, 50_000, true, LEN, flat);
    assert!(detect_corners(&lap).is_empty());
    // Volta sem tempo (incompleta): compare ignora, não falha.
    let reference = make_lap(1, &track());
    let corners = detect_corners(&reference);
    assert!(compare(&empty, &reference, &corners, 0.0).is_empty());
    // Serra: muitas "curvas" seguidas não passam do máximo.
    let saw: Vec<Sample> = (0..4000)
        .map(|i| Sample {
            distance_m: i as f32,
            time_ms: i * 20,
            speed_kmh: if i % 20 < 10 { 200.0 } else { 100.0 },
            ..Default::default()
        })
        .collect();
    let lap = Lap::new(1, 80_000, true, LEN, saw);
    assert_eq!(detect_corners(&lap).len(), MAX_CORNERS);
}

#[test]
#[ignore]
fn print_examples() {
    let reference = make_lap(1, &track());
    let mut t = track();
    t[0].decel = 22.0;
    t[1].vmin_kmh = 140.0;
    t[2].gear = 4;
    let lap = make_lap(2, &t);
    let corners = detect_corners(&reference);
    for c in &corners {
        println!("{c:?}\n  {}", corner_brief(c));
    }
    for a in compare(&lap, &reference, &corners, 30.0) {
        println!("{:.0} ms  {}  {:?}", a.loss_ms, a.message, a.findings);
    }
}

#[test]
fn close_corners_are_measured_on_their_own_apex() {
    let t = vec![
        spec(700.0, 70.0, 2),
        spec(880.0, 150.0, 4),
        spec(3000.0, 120.0, 3),
    ];
    let lap = make_lap(1, &t);
    for k in &detect_corners(&lap) {
        let m = measure_like(&lap, k).unwrap();
        assert!(
            (m.apex_m - k.apex_m).abs() < 5.0,
            "{} vs {}",
            m.apex_m,
            k.apex_m
        );
    }
}

#[test]
fn board_message_never_contradicts_itself() {
    let target = Corner {
        number: 3,
        apex_m: 500.0,
        min_speed_kmh: 100.0,
        apex_gear: 3,
        brake_m: 300.0,
        turn_in_m: 400.0,
        throttle_m: 600.0,
        window_m: (250.0, 700.0),
    };
    for (brake, turn) in [
        (282.0, 400.0),
        (260.0, 360.0),
        (250.0, 400.0),
        (100.0, 400.0),
    ] {
        let mine = Corner {
            brake_m: brake,
            turn_in_m: turn,
            ..target
        };
        let f = findings(&mine, &target);
        let msg = message(&target, &mine, f.first());
        assert!(!msg.contains("dos 100. Trava nos 100"), "{msg}");
        assert!(
            !msg.contains(" a 0 metros") && !msg.contains(" 0 metros"),
            "{msg}"
        );
        if brake <= 285.0 {
            assert!(
                msg.contains("mais tarde") || msg.contains("Trava nos 100"),
                "{msg}"
            );
        }
    }
}

#[test]
fn every_finding_has_its_own_message() {
    let reference = make_lap(1, &track());
    let mut t = track();
    t[0].decel = 22.0;
    t[0].vmin_kmh = 70.0;
    let lap = make_lap(2, &t);
    let corners = detect_corners(&reference);
    let a = &compare(&lap, &reference, &corners, 50.0)[0];
    assert!(a.findings.len() >= 2, "{a:?}");
    assert_eq!(a.findings.len(), a.messages.len());
    assert!(
        a.messages[1].contains("km/h") || a.messages[1].contains("mais cedo"),
        "{a:?}"
    );
}

#[test]
fn lap_metrics_measures_every_reference_corner() {
    let reference = make_lap(1, &track());
    let corners = detect_corners(&reference);
    // A mesma volta: diferenças a zero.
    let same = lap_metrics(&reference, &reference, &corners);
    assert_eq!(same.len(), 3);
    assert_eq!(
        same.iter().map(|m| m.corner).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert!(same.iter().all(|m| m.delta_ms == Some(0)), "{same:?}");
    // Curva 1 mais lenta no ápice: mais tempo nessa curva, as outras iguais.
    let mut slow = track();
    slow[0].vmin_kmh = 70.0;
    let lap = make_lap(2, &slow);
    let m = lap_metrics(&lap, &reference, &corners);
    assert!(m[0].min_speed_kmh < same[0].min_speed_kmh - 10.0);
    assert!(m[0].delta_ms.unwrap() > 50, "{:?}", m[0]);
    assert!(m[1].delta_ms.unwrap().abs() < 20, "{:?}", m[1]);
}

#[test]
fn lap_metrics_skips_what_it_cannot_measure() {
    let reference = make_lap(1, &track());
    let corners = detect_corners(&reference);
    // Uma volta sem amostras perto das curvas (só a reta do início) não inventa nada.
    let partial: Vec<_> = reference
        .samples()
        .iter()
        .copied()
        .filter(|s| s.distance_m < 300.0)
        .collect();
    let lap = drivingai_core::Lap::new(3, 80_000, true, reference.track_length_m, partial);
    assert!(lap_metrics(&lap, &reference, &corners).is_empty());
}

#[test]
fn lap_metrics_never_invents_a_partly_covered_corner() {
    let reference = make_lap(1, &track());
    let corners = detect_corners(&reference);
    // Volta que acaba antes do ápice, ou logo depois, ou que começa a meio da travagem
    // (saída das boxes): a curva 1 fica de fora.
    for (de, ate) in [(0.0, 650.0), (0.0, 720.0), (660.0, 4000.0)] {
        let s: Vec<_> = reference
            .samples()
            .iter()
            .copied()
            .filter(|x| x.distance_m >= de && x.distance_m <= ate)
            .collect();
        let lap = drivingai_core::Lap::new(4, 80_000, true, reference.track_length_m, s);
        let m = lap_metrics(&lap, &reference, &corners);
        assert!(m.iter().all(|x| x.corner != 1), "{de}-{ate}: {m:?}");
    }
}

#[test]
fn lap_metrics_faster_lap_has_a_negative_delta() {
    let reference = make_lap(1, &track());
    let corners = detect_corners(&reference);
    let mut fast = track();
    fast[0].vmin_kmh = 100.0;
    let m = lap_metrics(&make_lap(2, &fast), &reference, &corners);
    assert!(m[0].delta_ms.unwrap() < -20, "{:?}", m[0]);
}

#[test]
fn lap_measures_are_the_same_without_a_made_up_delta() {
    let reference = make_lap(1, &track());
    let corners = detect_corners(&reference);
    let com = lap_metrics(&reference, &reference, &corners);
    let sem = lap_measures(&reference, &corners);
    assert_eq!(sem.len(), 3);
    assert!(sem.iter().all(|m| m.delta_ms.is_none()), "{sem:?}");
    for (a, b) in com.iter().zip(&sem) {
        assert_eq!(
            (a.corner, a.brake_m, a.min_speed_kmh, a.throttle_m),
            (b.corner, b.brake_m, b.min_speed_kmh, b.throttle_m)
        );
    }
}

#[test]
fn renumber_keeps_the_session_numbering() {
    let fixed = detect_corners(&make_lap(1, &track()));
    // Referência nova com uma curva rápida a mais no início (antes da curva 1).
    let mut extra = vec![spec(300.0, 200.0, 6)];
    extra.extend(track());
    let current = detect_corners(&make_lap(2, &extra));
    assert_eq!(current.len(), 4);
    let r = renumber_like(&fixed, &current);
    assert_eq!(
        r.iter().map(|c| c.number).collect::<Vec<_>>(),
        vec![1, 2, 3],
        "a curva a mais fica de fora"
    );
    assert!((r[0].apex_m - 700.0).abs() < 10.0);
}

#[test]
fn renumber_never_gives_two_corners_the_same_number() {
    let fixed = detect_corners(&make_lap(1, &track()));
    // A curva 1 da referência nova parte-se em duas (chicane) a menos de 50 m uma da outra.
    let mut chicane = vec![spec(680.0, 95.0, 2), spec(720.0, 90.0, 2)];
    chicane.extend(track().into_iter().skip(1));
    let current = detect_corners(&make_lap(2, &chicane));
    let r = renumber_like(&fixed, &current);
    let mut nums: Vec<u8> = r.iter().map(|c| c.number).collect();
    let antes = nums.len();
    nums.dedup();
    assert_eq!(nums.len(), antes, "{r:?}");
}

/// A volta com o travão largado entre `de` e `ate` metros (a velocidade continua a cair).
fn com_dois_toques(lap: &Lap, de: f32, ate: f32) -> Lap {
    let mut s = lap.samples().to_vec();
    for x in &mut s {
        if (de..ate).contains(&x.distance_m) {
            x.brake = 0.0;
        }
    }
    Lap::new(lap.number, lap.time_ms, true, LEN, s)
}

#[test]
fn a_second_tap_on_the_brake_is_not_where_the_braking_starts() {
    let seguida = make_lap(1, &track());
    let normal = detect_corners(&seguida);
    let dois = com_dois_toques(&make_lap(2, &track()), 640.0, 665.0);
    let c = detect_corners(&dois);
    assert_eq!(c.len(), 3);
    assert!(
        (c[0].brake_m - normal[0].brake_m).abs() < 2.0,
        "começa a travar aos {} m, não aos {}",
        normal[0].brake_m,
        c[0].brake_m
    );
    // Com ela por referência, as outras voltas continuam a ter a curva 1 medida.
    assert_eq!(lap_measures(&seguida, &c).len(), 3);
    assert_eq!(lap_measures(&dois, &normal), lap_measures(&dois, &c));
}

#[test]
fn braking_for_two_corners_close_together_stays_two_brakings() {
    // Chicane: a segunda travagem começa a menos de 60 m da primeira, mas já a acelerar.
    let mut t = track();
    t[0] = spec(680.0, 90.0, 2);
    t.insert(1, spec(750.0, 60.0, 1));
    let lap = make_lap(1, &t);
    let c = detect_corners(&lap);
    assert_eq!(c.len(), 4, "{c:?}");
    assert!(c[1].brake_m > c[0].apex_m, "{c:?}");
    assert!(c[1].brake_m - c[0].apex_m < 60.0, "{c:?}");
}

/// Uma curva da referência e a mesma medida noutra volta, com estas diferenças.
fn pair(brake: f32, vmin: f32, throttle: f32) -> (Corner, Corner) {
    let target = Corner {
        number: 1,
        apex_m: 1_050.0,
        min_speed_kmh: 100.0,
        apex_gear: 3,
        brake_m: 900.0,
        turn_in_m: 1_000.0,
        throttle_m: 1_150.0,
        window_m: (850.0, 1_250.0),
    };
    let mine = Corner {
        brake_m: target.brake_m + brake,
        min_speed_kmh: target.min_speed_kmh + vmin,
        throttle_m: target.throttle_m + throttle,
        ..target
    };
    (mine, target)
}

#[test]
fn more_than_a_hundred_metres_is_never_advised() {
    let told = |brake, vmin, throttle| {
        let (mine, target) = pair(brake, vmin, throttle);
        let mut f = findings(&mine, &target);
        f.retain(can_be_told);
        f
    };
    // Até aos 100 m diz-se; acima, passa ao problema seguinte da mesma curva.
    assert!(matches!(
        told(-100.0, 0.0, 0.0)[..],
        [Finding::BrakesEarly { .. }]
    ));
    assert!(told(-101.0, 0.0, 0.0).is_empty());
    assert!(matches!(
        told(-150.0, -20.0, 0.0)[..],
        [Finding::SlowApex { .. }]
    ));
    assert!(matches!(
        told(130.0, -20.0, 0.0)[..],
        [Finding::SlowApex { .. }]
    ));
    assert!(matches!(
        told(0.0, 0.0, 100.0)[..],
        [Finding::LateThrottle { .. }]
    ));
    assert!(told(0.0, 0.0, 101.0).is_empty());
    assert!(matches!(
        told(-150.0, 0.0, 60.0)[..],
        [Finding::LateThrottle { .. }]
    ));
}

#[test]
fn a_huge_braking_difference_gives_the_next_finding_or_nothing() {
    let reference = make_lap(1, &track());
    let corners = detect_corners(&reference);
    let metres = |a: &CornerAdvice| {
        a.findings.iter().any(|f| {
            matches!(
                f,
                Finding::BrakesEarly { .. }
                    | Finding::BrakesLate { .. }
                    | Finding::LateThrottle { .. }
            )
        })
    };
    // Trava muito antes na curva 1 (mais de 100 m), com o mesmo ápice: não há nada a dizer.
    let mut t = track();
    t[0].decel = 15.0;
    let lap = make_lap(2, &t);
    let mine = measure_like(&lap, &corners[0]).unwrap();
    assert!(corners[0].brake_m - mine.brake_m > 100.0, "{mine:?}");
    let a = compare(&lap, &reference, &corners, 50.0);
    assert!(a.iter().all(|a| a.corner != 1), "{a:?}");
    // Com o ápice também mais lento, diz-se a velocidade.
    t[0].vmin_kmh = 70.0;
    let a = compare(&make_lap(2, &t), &reference, &corners, 50.0);
    let c1 = a.iter().find(|a| a.corner == 1).expect("curva 1");
    assert!(!metres(c1), "{c1:?}");
    assert!(c1.message.contains("leva mais velocidade"), "{c1:?}");
}

/// Uma volta com a curva 1 a travar tarde (aos ~647 m) e um toque leve no travão antes, que
/// tira `tira` km/h ao carro entre os 585 e os 600 m e o deixa recuperar `ganha`.
fn com_toque_antes(tira: f32, ganha: f32) -> Lap {
    let mut t = track();
    t[0].decel = 60.0;
    let l = make_lap(2, &t);
    let mut s = l.samples().to_vec();
    for x in &mut s {
        if (585.0..600.0).contains(&x.distance_m) {
            x.brake = 0.5;
            x.speed_kmh -= tira * (x.distance_m - 585.0) / 15.0;
        } else if (600.0..646.0).contains(&x.distance_m) {
            x.speed_kmh -= tira - ganha * (x.distance_m - 600.0) / 46.0;
        } else if (646.0..800.0).contains(&x.distance_m) {
            x.speed_kmh = x.speed_kmh.min(300.0 - tira + ganha);
        }
    }
    Lap::new(2, l.time_ms, true, LEN, s)
}

#[test]
fn the_touch_that_counts_is_the_one_near_the_reference() {
    // A referência trava cedo (~574 m). Dois toques: qual é o começo da travagem?
    let mut t = track();
    t[0].decel = 25.0;
    let r = detect_corners(&make_lap(1, &t))[0];
    let mede = |tira, ganha| {
        measure_like(&com_toque_antes(tira, ganha), &r)
            .unwrap()
            .brake_m
    };
    // O primeiro tirou-lhe 60 km/h e o carro pouco recuperou: é a mesma travagem.
    assert!(
        (mede(60.0, 10.0) - 585.0).abs() < 2.0,
        "{}",
        mede(60.0, 10.0)
    );
    // Um toque leve, que quase não tirou velocidade: a travagem é a segunda.
    assert!((mede(12.0, 8.0) - 647.0).abs() < 2.0, "{}", mede(12.0, 8.0));
    // Travou e voltou a ganhar 30 km/h: foi outra curva.
    assert!(
        (mede(80.0, 30.0) - 647.0).abs() < 2.0,
        "{}",
        mede(80.0, 30.0)
    );
}

#[test]
fn a_slow_point_that_is_only_the_way_down_is_not_the_corner() {
    // A referência tem o ponto lento 70 m antes, mas esta volta vai sempre a abrandar até ao
    // dela: mede-se onde ela é mais lenta, não a meio da travagem.
    let l = make_lap(1, &track());
    let real = detect_corners(&l)[0];
    let r = Corner {
        apex_m: real.apex_m - 70.0,
        ..real
    };
    let m = measure_like(&l, &r).unwrap();
    assert_eq!(m.apex_m, real.apex_m);
    // O mesmo com a velocidade a mudar devagar, de um lado e do outro do ponto mais lento.
    let mut s = l.samples().to_vec();
    for x in &mut s {
        let off = (x.distance_m - real.apex_m).abs();
        if off <= 100.0 {
            x.speed_kmh = 100.0 + 0.8 * off;
        }
    }
    let slow = Lap::new(1, l.time_ms, true, LEN, s);
    for off in [-65.0, 65.0] {
        let r = Corner {
            apex_m: real.apex_m + off,
            ..real
        };
        let m = measure_like(&slow, &r).unwrap();
        assert!((m.apex_m - real.apex_m).abs() <= 2.0, "{off}: {}", m.apex_m);
    }
    // Nem um ponto lento que é mais de 20 km/h mais rápido do que o outro.
    let mut s = l.samples().to_vec();
    for x in &mut s {
        if (625.0..640.0).contains(&x.distance_m) {
            x.speed_kmh = 125.0;
        }
    }
    let l = Lap::new(1, l.time_ms, true, LEN, s);
    assert_eq!(measure_like(&l, &r).unwrap().apex_m, real.apex_m);
}
