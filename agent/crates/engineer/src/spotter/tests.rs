use super::*;

/// Piloto na origem a 50 m/s, virado para +x (direita = +z).
fn me() -> CarPose {
    CarPose {
        pos: [0.0, 0.0, 0.0],
        vel: [50.0, 0.0, 0.0],
        forward: [1.0, 0.0, 0.0],
        right: [0.0, 0.0, 1.0],
    }
}

fn car(x: f32, z: f32, v: f32) -> CarPose {
    CarPose {
        pos: [x, 0.0, z],
        vel: [v, 0.0, 0.0],
        ..me()
    }
}

fn on_track(n: usize) -> Vec<CarLap> {
    vec![
        CarLap {
            active: true,
            in_pits: false,
            lap_distance_m: 1000.0,
            sector: 0,
        };
        n
    ]
}

fn texts(calls: &[SpotCall]) -> Vec<&'static str> {
    calls.iter().map(|c| c.text).collect()
}

/// Corre o spotter de `from` a `to` ms, de 20 em 20 ms, com os mesmos carros.
fn run(s: &mut Spotter, cars: &[CarPose], from: u64, to: u64) -> Vec<&'static str> {
    let laps = on_track(cars.len());
    let mut out = Vec::new();
    let mut t = from;
    while t <= to {
        out.extend(texts(&s.on_motion(0, cars, &laps, t)));
        t += 20;
    }
    out
}

#[test]
fn car_alongside_left_then_three_wide_then_clear() {
    let mut s = Spotter::new();
    assert!(run(&mut s, &[me(), car(-20.0, -2.0, 50.0)], 0, 500).is_empty());
    // Encosta pela esquerda (direita é +z, por isso z negativo é esquerda).
    let calls = run(&mut s, &[me(), car(2.0, -2.0, 50.0)], 520, 1_000);
    assert_eq!(calls, [LEFT]);
    let calls = run(
        &mut s,
        &[me(), car(2.0, -2.0, 50.0), car(-1.0, 2.5, 50.0)],
        1_020,
        1_500,
    );
    assert_eq!(calls, [THREE_WIDE]);
    // O da direita fica para trás: livre à direita.
    let calls = run(
        &mut s,
        &[me(), car(2.0, -2.0, 50.0), car(-9.0, 2.5, 50.0)],
        1_520,
        2_100,
    );
    assert_eq!(calls, [CLEAR_RIGHT]);
    // Ainda lá está, ao fim de 5 s lado a lado (uma vez).
    let calls = run(&mut s, &[me(), car(2.0, -2.0, 50.0)], 2_120, 8_000);
    assert_eq!(calls, [STILL_THERE]);
    let calls = run(&mut s, &[me(), car(30.0, -2.0, 50.0)], 8_020, 9_000);
    assert_eq!(calls, [CLEAR]);
}

#[test]
fn a_flicker_does_not_make_a_call_and_clear_waits() {
    let mut s = Spotter::new();
    // 60 ms ao lado não chega para dizer.
    assert!(run(&mut s, &[me(), car(1.0, 2.0, 50.0)], 0, 60).is_empty());
    assert!(run(&mut s, &[me()], 80, 1_000).is_empty());
    assert_eq!(
        run(&mut s, &[me(), car(1.0, 2.0, 50.0)], 1_020, 1_200),
        [RIGHT]
    );
    // Sai 200 ms e volta: não diz "Livre." pelo meio.
    assert!(run(&mut s, &[me()], 1_220, 1_400).is_empty());
    assert!(run(&mut s, &[me(), car(1.0, 2.0, 50.0)], 1_420, 1_800).is_empty());
}

#[test]
fn cars_in_pits_behind_far_or_on_a_bridge_do_not_count() {
    let mut s = Spotter::new();
    let mut laps = on_track(5);
    laps[1].in_pits = true;
    laps[2].active = false;
    let cars = [
        me(),
        car(1.0, 2.0, 20.0),
        car(1.0, -2.0, 50.0),
        CarPose {
            pos: [0.0, 8.0, 2.0],
            ..me()
        },
        car(0.0, 9.0, 50.0),
    ];
    let mut out = Vec::new();
    for t in (0..1_000).step_by(20) {
        out.extend(s.on_motion(0, &cars, &laps, t));
    }
    assert!(out.is_empty(), "{out:?}");
    // Piloto devagar (boxes, grelha): nada.
    let mut slow = me();
    slow.vel = [5.0, 0.0, 0.0];
    let mut s = Spotter::new();
    assert!(run(&mut s, &[slow, car(1.0, 2.0, 5.0)], 0, 1_000).is_empty());
    // Dados estragados não rebentam.
    let mut bad = me();
    bad.forward = [f32::NAN; 3];
    assert!(run(&mut s, &[bad, car(1.0, 2.0, 50.0)], 1_000, 2_000).is_empty());
    assert!(s.on_motion(7, &[me()], &[], 3_000).is_empty());
}

#[test]
fn side_calls_are_critical_short_and_replace_each_other() {
    let mut s = Spotter::new();
    let laps = on_track(2);
    let mut calls = Vec::new();
    for t in (0..400).step_by(20) {
        calls.extend(s.on_motion(0, &[me(), car(0.0, 2.0, 50.0)], &laps, t));
    }
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].priority, Priority::Critical);
    assert_eq!(calls[0].key, "spotter.lado");
    assert_eq!(calls[0].ttl_ms, SIDE_TTL_MS);
}

fn lap(d: f32, sector: u8) -> CarLap {
    CarLap {
        active: true,
        in_pits: false,
        lap_distance_m: d,
        sector,
    }
}

#[test]
fn stopped_and_slow_cars_ahead_once_per_car() {
    let mut s = Spotter::new();
    let poses = [
        me(),
        car(200.0, 0.0, 1.0),
        car(300.0, 0.0, 20.0),
        car(100.0, 0.0, 49.0),
    ];
    s.on_motion(0, &poses, &on_track(4), 0);
    let laps = [
        lap(1000.0, 0),
        lap(1200.0, 0),
        lap(1300.0, 0),
        lap(1100.0, 0),
    ];
    // O mais perto com aviso: o parado (200 m) antes do lento (300 m); o de 100 m vai rápido.
    let c = s.on_lap_data(0, &laps, 5_000.0, 0);
    assert_eq!(texts(&c), [CAR_STOPPED]);
    assert_eq!(c[0].priority, Priority::Critical);
    let c = s.on_lap_data(0, &laps, 5_000.0, 100);
    assert_eq!(texts(&c), [SLOW_CAR]);
    assert!(s.on_lap_data(0, &laps, 5_000.0, 200).is_empty(), "já dito");
    assert_eq!(
        texts(&s.on_lap_data(0, &laps, 5_000.0, 200 + SAME_CAR_MS)),
        [CAR_STOPPED]
    );
    // Do outro lado da meta também está à frente.
    let mut s = Spotter::new();
    s.on_motion(0, &[me(), car(0.0, 0.0, 0.0)], &on_track(2), 0);
    let c = s.on_lap_data(0, &[lap(4_950.0, 2), lap(80.0, 0)], 5_000.0, 0);
    assert_eq!(texts(&c), [CAR_STOPPED]);
    // Com Safety Car não há "lento"; nas boxes não há nada.
    let mut s = Spotter::new();
    s.set_safety_car(true);
    s.on_motion(0, &[me(), car(0.0, 0.0, 20.0)], &on_track(2), 0);
    assert!(
        s.on_lap_data(0, &[lap(1000.0, 0), lap(1200.0, 0)], 5_000.0, 0)
            .is_empty()
    );
    let mut l = lap(1200.0, 0);
    l.in_pits = true;
    s.set_safety_car(false);
    assert!(
        s.on_lap_data(0, &[lap(1000.0, 0), l], 5_000.0, 0)
            .is_empty()
    );
}

#[test]
fn yellow_flags_by_sector_after_learning_the_sectors() {
    let mut s = Spotter::new();
    s.on_motion(0, &[me()], &on_track(1), 0);
    // Sem setores aprendidos, não se diz em que setor é.
    assert!(s.on_marshal_zones(&[(0.5, 3)], 5_000.0, 0).is_empty());
    s.on_lap_data(0, &[lap(100.0, 0)], 5_000.0, 0);
    s.on_lap_data(0, &[lap(1_700.0, 1)], 5_000.0, 1_000);
    s.on_lap_data(0, &[lap(3_400.0, 2)], 5_000.0, 2_000);
    let z = [(0.0, 1), (0.5, 3), (0.9, 0)];
    let c = s.on_marshal_zones(&z, 5_000.0, 3_000);
    assert_eq!(texts(&c), [YELLOW[1]]);
    assert!(s.on_marshal_zones(&z, 5_000.0, 3_500).is_empty(), "uma vez");
    let c = s.on_marshal_zones(&[(0.1, 3), (0.5, 3)], 5_000.0, 4_000);
    assert_eq!(texts(&c), [YELLOW[0]]);
    let c = s.on_marshal_zones(&[(0.1, 0), (0.5, 1)], 5_000.0, 5_000);
    assert_eq!(texts(&c), [TRACK_CLEAR]);
    // Volta a amarela no setor 2 pouco depois: não se repete (oscila no limite).
    assert!(s.on_marshal_zones(&[(0.5, 3)], 5_000.0, 6_000).is_empty());
    // Com Safety Car, o fim das amarelas não diz "Pista livre.".
    s.set_safety_car(true);
    assert!(s.on_marshal_zones(&[(0.5, 0)], 5_000.0, 7_000).is_empty());
}

#[test]
fn every_spotter_phrase_is_in_the_pt_pt_catalog() {
    let cat = include_str!("../../../../voice/catalog/pt-PT.yaml");
    for (text, id) in PHRASES {
        let line = format!("{{id: {id}, tipo: fim, texto: \"{text}\"}}");
        assert!(cat.contains(&line), "{line}");
        assert_eq!(crate::speech::pieces(text).unwrap(), [id]);
    }
}
