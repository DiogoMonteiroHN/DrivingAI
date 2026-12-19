//! Voltas sintéticas com curvas: retas a 300 km/h, travagem, ápice e aceleração.

use super::*;

/// Uma curva para o gerador: ápice (m), velocidade mínima (km/h), mudança e travagem (m/s²).
#[derive(Clone, Copy)]
struct Spec {
    apex: f32,
    vmin_kmh: f32,
    gear: i8,
    decel: f32,
    accel: f32,
}

const LEN: f32 = 4000.0;
const VMAX: f32 = 300.0 / 3.6;

fn spec(apex: f32, vmin_kmh: f32, gear: i8) -> Spec {
    Spec {
        apex,
        vmin_kmh,
        gear,
        decel: 40.0,
        accel: 9.0,
    }
}

fn track() -> Vec<Spec> {
    vec![
        spec(700.0, 90.0, 2),
        spec(1800.0, 160.0, 4),
        spec(3000.0, 120.0, 3),
    ]
}

/// Velocidade (m/s) e se está a travar, na distância `d`.
fn speed(corners: &[Spec], d: f32) -> (f32, bool) {
    let mut v = VMAX;
    let mut braking = false;
    for c in corners {
        let vmin = c.vmin_kmh / 3.6;
        let lim = if d <= c.apex {
            (vmin * vmin + 2.0 * c.decel * (c.apex - d)).sqrt()
        } else {
            (vmin * vmin + 2.0 * c.accel * (d - c.apex)).sqrt()
        };
        if lim < v {
            v = lim;
            braking = d <= c.apex;
        }
    }
    (v, braking)
}

fn make_lap(number: u8, corners: &[Spec]) -> Lap {
    let mut samples = Vec::new();
    let (mut d, mut t) = (0.0f32, 0.0f32);
    let dt = 1.0 / 60.0;
    while d < LEN {
        let (v, braking) = speed(corners, d);
        let near = corners.iter().find(|c| (d - c.apex).abs() < 40.0);
        let gear = near.map_or(if v > 70.0 { 8 } else { 6 }, |c| c.gear);
        samples.push(Sample {
            distance_m: d,
            time_ms: (t * 1000.0) as u32,
            speed_kmh: v * 3.6,
            throttle: if braking {
                0.0
            } else if v < VMAX - 0.5 && near.is_some() {
                0.5
            } else {
                1.0
            },
            brake: if braking { 1.0 } else { 0.0 },
            steer: if near.is_some() { 0.4 } else { 0.0 },
            gear,
        });
        d += v * dt;
        t += dt;
    }
    let total = t - (d - LEN) / VMAX;
    Lap::new(number, (total * 1000.0) as u32, true, LEN, samples)
}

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
    assert_eq!(board_phrase(148.0), "na placa dos 150");
    assert_eq!(board_phrase(104.0), "na placa dos 100");
    assert_eq!(board_phrase(176.0), "a 180 metros");
    assert_eq!(board_phrase(-5.0), "a 0 metros");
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
