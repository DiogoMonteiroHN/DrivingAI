use super::*;

mod pelotao;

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

/// Corre o spotter de `from` a `to` ms, de 20 em 20 ms, com os mesmos carros e um rádio ideal:
/// cada frase começa logo e ninguém a corta.
fn run(s: &mut Spotter, cars: &[CarPose], from: u64, to: u64) -> Vec<&'static str> {
    let laps = on_track(cars.len());
    let mut out = Vec::new();
    let mut t = from;
    while t <= to {
        for c in s.on_motion(0, cars, &laps, Radio::default(), t) {
            s.on_air(&c.message(t), false, t);
            out.push(c.text);
        }
        t += 20;
    }
    out
}

#[test]
fn car_alongside_left_then_three_wide_then_clear() {
    let mut s = Spotter::new();
    assert!(run(&mut s, &[me(), car(-20.0, -2.0, 50.0)], 0, 500).is_empty());
    // Encosta pela esquerda (direita é +z, por isso z negativo é esquerda).
    let calls = run(&mut s, &[me(), car(-2.0, -2.0, 50.0)], 520, 1_000);
    assert_eq!(calls, [LEFT]);
    // Um de cada lado, durante 4 s.
    let calls = run(
        &mut s,
        &[me(), car(-2.0, -2.0, 50.0), car(-1.0, 2.5, 50.0)],
        1_020,
        5_000,
    );
    assert_eq!(calls, [THREE_WIDE]);
    // O da direita fica para trás: livre à direita.
    let calls = run(
        &mut s,
        &[me(), car(-2.0, -2.0, 50.0), car(-9.0, 2.5, 50.0)],
        5_020,
        5_600,
    );
    assert_eq!(calls, [CLEAR_RIGHT]);
    // Ainda lá está, de 10 em 10 s ("Livre à direita." também o disse).
    let calls = run(&mut s, &[me(), car(-2.0, -2.0, 50.0)], 5_620, 15_380);
    assert!(calls.is_empty(), "{calls:?}");
    let calls = run(&mut s, &[me(), car(-2.0, -2.0, 50.0)], 15_400, 30_000);
    assert_eq!(calls, [STILL_THERE; 2]);
    let calls = run(&mut s, &[me(), car(-30.0, -2.0, 50.0)], 30_020, 31_000);
    assert_eq!(calls, [CLEAR]);
}

#[test]
fn a_flicker_does_not_make_a_call_and_clear_waits() {
    let mut s = Spotter::new();
    // 60 ms ao lado não chega para dizer.
    assert!(run(&mut s, &[me(), car(-1.0, 2.0, 50.0)], 0, 60).is_empty());
    assert!(run(&mut s, &[me()], 80, 1_000).is_empty());
    assert_eq!(
        run(&mut s, &[me(), car(-1.0, 2.0, 50.0)], 1_020, 5_000),
        [RIGHT]
    );
    // Sai 200 ms e volta: não diz "Livre." pelo meio.
    assert!(run(&mut s, &[me()], 5_020, 5_200).is_empty());
    assert!(run(&mut s, &[me(), car(-1.0, 2.0, 50.0)], 5_220, 5_600).is_empty());
}

#[test]
fn clear_only_after_a_fight_with_a_car_left_behind() {
    // Passagem rápida (2 s ao lado): o aviso, e mais nada, fique ele à frente ou atrás.
    for fim in [30.0f32, -30.0] {
        let mut s = Spotter::new();
        let calls = run(&mut s, &[me(), car(fim.signum(), -2.0, 50.0)], 0, 2_000);
        assert_eq!(calls, [LEFT]);
        let calls = run(&mut s, &[me(), car(fim, -2.0, 50.0)], 2_020, 9_000);
        assert!(calls.is_empty(), "{calls:?}");
    }
    // Luta de 4 s: se ele seguiu em frente, vê-se; se ficou para trás, diz-se.
    for (fim, esperado) in [(30.0, vec![]), (-30.0, vec![CLEAR])] {
        let mut s = Spotter::new();
        let x = if fim > 0.0 { 2.0 } else { -2.0 };
        assert_eq!(run(&mut s, &[me(), car(x, -2.0, 50.0)], 0, 4_000), [LEFT]);
        let calls = run(&mut s, &[me(), car(fim, -2.0, 50.0)], 4_020, 9_000);
        assert_eq!(calls, esperado);
    }
}

#[test]
fn clear_waits_until_there_is_room() {
    let mut s = Spotter::new();
    assert_eq!(
        run(&mut s, &[me(), car(-3.0, 2.0, 50.0)], 0, 4_000),
        [RIGHT]
    );
    // A 40 cm do para-choques: já não está ao lado, mas ainda não há lugar.
    assert!(run(&mut s, &[me(), car(-6.0, 2.0, 50.0)], 4_020, 6_000).is_empty());
    assert_eq!(
        run(&mut s, &[me(), car(-8.0, 2.0, 50.0)], 6_020, 7_000),
        [CLEAR]
    );
}

#[test]
fn the_same_car_back_is_not_repeated_but_another_one_is() {
    let ao_lado = [me(), car(-3.0, 2.0, 50.0), car(-40.0, 2.0, 50.0)];
    let fora = [me(), car(-9.0, 2.0, 50.0), car(-40.0, 2.0, 50.0)];
    let outro = [me(), car(-9.0, 2.0, 50.0), car(-3.0, 2.0, 50.0)];
    let inicio = |s: &mut Spotter| {
        assert_eq!(run(s, &ao_lado, 0, 1_000), [RIGHT]);
        assert!(run(s, &fora, 1_020, 3_000).is_empty());
    };
    // Volta 2 s depois: o piloto já sabe.
    let mut s = Spotter::new();
    inicio(&mut s);
    assert!(run(&mut s, &ao_lado, 3_020, 4_000).is_empty());
    // Outro carro do mesmo lado diz-se sempre, e logo.
    let mut s = Spotter::new();
    inicio(&mut s);
    assert_eq!(run(&mut s, &outro, 3_020, 3_140), [RIGHT]);
    // O mesmo carro do outro lado também.
    let mut s = Spotter::new();
    inicio(&mut s);
    let esquerda = [me(), car(-3.0, -2.0, 50.0), car(-40.0, 2.0, 50.0)];
    assert_eq!(run(&mut s, &esquerda, 3_020, 3_140), [LEFT]);
    // E o mesmo carro, do mesmo lado, se passou mais tempo.
    let mut s = Spotter::new();
    inicio(&mut s);
    assert!(run(&mut s, &fora, 3_020, 5_500).is_empty());
    assert_eq!(run(&mut s, &ao_lado, 5_520, 5_640), [RIGHT]);
}

#[test]
fn after_clear_the_same_car_is_a_new_warning() {
    let mut s = Spotter::new();
    let ao_lado = [me(), car(-3.0, 2.0, 50.0)];
    assert_eq!(run(&mut s, &ao_lado, 0, 4_000), [RIGHT]);
    assert_eq!(
        run(&mut s, &[me(), car(-9.0, 2.0, 50.0)], 4_020, 4_800),
        [CLEAR]
    );
    assert_eq!(run(&mut s, &ao_lado, 4_820, 5_000), [RIGHT]);
}

#[test]
fn going_slowly_never_says_clear_and_warns_again() {
    let mut s = Spotter::new();
    let ao_lado = car(-3.0, 2.0, 50.0);
    assert_eq!(run(&mut s, &[me(), ao_lado], 0, 4_000), [RIGHT]);
    // Um gancho muito lento, com o carro ainda lá: "Livre." era mentira.
    let mut devagar = me();
    devagar.vel = [8.0, 0.0, 0.0];
    assert!(run(&mut s, &[devagar, ao_lado], 4_020, 6_000).is_empty());
    assert_eq!(run(&mut s, &[me(), ao_lado], 6_020, 6_200), [RIGHT]);
}

/// O spotter e o árbitro juntos; `diz` devolve o que se ouviu (e se cortou o que se dizia).
struct Voz {
    s: Spotter,
    a: crate::Arbiter,
    ate: u64,
}

impl Voz {
    fn nova() -> Self {
        Voz {
            s: Spotter::new(),
            a: crate::Arbiter::new(),
            ate: 0,
        }
    }

    fn passo(&mut self, cars: &[CarPose], now: u64) -> Option<(String, bool)> {
        use crate::arbiter::Decision;
        let prefs = crate::DriverPrefs::default();
        let radio = Radio::of(&self.a);
        for c in self.s.on_motion(0, cars, &on_track(cars.len()), radio, now) {
            self.a.push(c.message(now), &prefs);
        }
        let estado = crate::DrivingState {
            now_ms: now,
            speaking: now < self.ate,
            ..Default::default()
        };
        if self.ate != 0 && now >= self.ate {
            self.a.finished_speaking(self.ate);
            self.ate = 0;
        }
        let d = self.a.poll(estado, &prefs)?;
        let corta = matches!(d, Decision::Interrupt(_));
        let (Decision::Say(m) | Decision::Interrupt(m)) = d;
        self.s.on_air(&m, corta, now);
        self.ate = now + 1_900;
        Some((m.text, corta))
    }

    fn corre(&mut self, cars: &[CarPose], from: u64, to: u64) -> Vec<(u64, String, bool)> {
        (from..=to)
            .step_by(20)
            .filter_map(|t| self.passo(cars, t).map(|(x, c)| (t, x, c)))
            .collect()
    }

    /// Outra frase de segurança (1,9 s, como as amarelas gravadas).
    fn amarela(&mut self, now: u64) {
        let m = crate::Message::new(
            "spotter.amarela.2",
            crate::Topic::Safety,
            Priority::Critical,
            YELLOW[1],
            now,
            5_000,
        );
        self.a.push(m, &crate::DriverPrefs::default());
    }
}

#[test]
fn a_warning_waits_for_a_flag_and_is_still_said() {
    let ao_lado = [me(), car(-3.0, 2.0, 50.0)];
    let mut v = Voz::nova();
    v.amarela(0);
    assert_eq!(v.passo(&[me()], 0).unwrap().0, YELLOW[1]);
    // O carro chega logo a seguir: diz-se mal acabe a bandeira (na 0.2.2 já tinha caducado).
    let ditas = v.corre(&ao_lado, 20, 4_000);
    assert_eq!(ditas.len(), 1, "{ditas:?}");
    assert_eq!((ditas[0].0, ditas[0].1.as_str()), (1_900, RIGHT));
}

#[test]
fn a_warning_that_came_too_late_is_withdrawn_and_does_not_count() {
    let mut v = Voz::nova();
    v.amarela(0);
    v.passo(&[me()], 0);
    let ao_lado = [me(), car(-3.0, 2.0, 50.0)];
    let fora = [me(), car(-20.0, 2.0, 50.0)];
    // Passou por lá enquanto se dizia a bandeira: já não se avisa de um carro que saiu.
    assert!(v.corre(&ao_lado, 20, 600).is_empty());
    assert!(v.corre(&fora, 620, 2_400).is_empty());
    // Como o piloto não ouviu nada, o mesmo carro a voltar é um aviso novo.
    let ditas = v.corre(&ao_lado, 2_420, 2_600);
    assert_eq!(ditas.len(), 1, "{ditas:?}");
    assert_eq!(ditas[0].1, RIGHT);
}

#[test]
fn half_of_a_waiting_three_wide_left_becomes_the_side_that_stayed() {
    let mut v = Voz::nova();
    v.amarela(0);
    v.passo(&[me()], 0);
    let dois = [me(), car(-3.0, 2.0, 50.0), car(-3.0, -2.0, 50.0)];
    let um = [me(), car(-20.0, 2.0, 50.0), car(-3.0, -2.0, 50.0)];
    assert!(v.corre(&dois, 20, 600).is_empty());
    let ditas = v.corre(&um, 620, 4_000);
    assert_eq!(ditas.len(), 1, "{ditas:?}");
    assert_eq!(ditas[0].1, LEFT);
}

#[test]
fn a_new_side_warning_cuts_the_old_one() {
    let mut v = Voz::nova();
    let um = [me(), car(-3.0, 2.0, 50.0), car(-40.0, -2.0, 50.0)];
    let dois = [me(), car(-3.0, 2.0, 50.0), car(-3.0, -2.0, 50.0)];
    assert_eq!(v.corre(&um, 0, 300).len(), 1);
    // Ainda se está a dizer o da direita: "Três lado a lado." não espera que acabe.
    assert_eq!(
        v.corre(&dois, 320, 1_000),
        [(420, THREE_WIDE.to_string(), true)]
    );
}

#[test]
fn cars_in_pits_behind_far_or_on_a_bridge_do_not_count() {
    let mut s = Spotter::new();
    let mut laps = on_track(6);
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
        car(-7.0, 2.0, 50.0),
    ];
    let mut out = Vec::new();
    for t in (0..1_000).step_by(20) {
        out.extend(s.on_motion(0, &cars, &laps, Radio::default(), t));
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
    assert!(
        s.on_motion(7, &[me()], &[], Radio::default(), 3_000)
            .is_empty()
    );
}

#[test]
fn side_calls_are_critical_short_and_replace_each_other() {
    let mut s = Spotter::new();
    let laps = on_track(2);
    let mut calls = Vec::new();
    // À espera na fila, não se entrega outra vez.
    for t in (0..400).step_by(20) {
        let radio = Radio {
            waiting: !calls.is_empty(),
            saying: false,
        };
        calls.extend(s.on_motion(0, &[me(), car(0.0, 2.0, 50.0)], &laps, radio, t));
    }
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].priority, Priority::Critical);
    assert_eq!(calls[0].key, "spotter.lado");
    assert_eq!(calls[0].ttl_ms, SIDE_TTL_MS);
    assert!(!calls[0].yields);
}

/// Volta de referência a 80 m/s em todo o lado.
fn fast(_: f32) -> Option<f32> {
    Some(80.0)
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
    s.on_motion(0, &poses, &on_track(4), Radio::default(), 0);
    let laps = [
        lap(1000.0, 0),
        lap(1200.0, 0),
        lap(1300.0, 0),
        lap(1100.0, 0),
    ];
    // O mais perto com aviso: o parado (200 m) antes do lento (300 m); o de 100 m vai rápido.
    let c = s.on_lap_data(0, &laps, 5_000.0, &fast, 0);
    assert_eq!(texts(&c), [CAR_STOPPED]);
    assert_eq!(c[0].priority, Priority::Critical);
    let c = s.on_lap_data(0, &laps, 5_000.0, &fast, 100);
    assert_eq!(texts(&c), [SLOW_CAR]);
    assert!(
        s.on_lap_data(0, &laps, 5_000.0, &fast, 200).is_empty(),
        "já dito"
    );
    assert_eq!(
        texts(&s.on_lap_data(0, &laps, 5_000.0, &fast, 200 + SAME_CAR_MS)),
        [CAR_STOPPED]
    );
    // Do outro lado da meta também está à frente.
    let mut s = Spotter::new();
    s.on_motion(
        0,
        &[me(), car(0.0, 0.0, 0.0)],
        &on_track(2),
        Radio::default(),
        0,
    );
    let c = s.on_lap_data(0, &[lap(4_950.0, 2), lap(80.0, 0)], 5_000.0, &fast, 0);
    assert_eq!(texts(&c), [CAR_STOPPED]);
    // Com Safety Car não há "lento"; nas boxes não há nada.
    let mut s = Spotter::new();
    s.set_safety_car(true);
    s.on_motion(
        0,
        &[me(), car(0.0, 0.0, 20.0)],
        &on_track(2),
        Radio::default(),
        0,
    );
    assert!(
        s.on_lap_data(0, &[lap(1000.0, 0), lap(1200.0, 0)], 5_000.0, &fast, 0)
            .is_empty()
    );
    let mut l = lap(1200.0, 0);
    l.in_pits = true;
    s.set_safety_car(false);
    assert!(
        s.on_lap_data(0, &[lap(1000.0, 0), l], 5_000.0, &fast, 0)
            .is_empty()
    );
}

#[test]
fn yellow_flags_by_sector_after_learning_the_sectors() {
    let mut s = Spotter::new();
    s.on_motion(0, &[me()], &on_track(1), Radio::default(), 0);
    // Sem setores aprendidos, não se diz em que setor é.
    assert!(s.on_marshal_zones(&[(0.5, 3)], 5_000.0, 0).is_empty());
    s.on_lap_data(0, &[lap(100.0, 0)], 5_000.0, &fast, 0);
    s.on_lap_data(0, &[lap(1_700.0, 1)], 5_000.0, &fast, 1_000);
    s.on_lap_data(0, &[lap(3_400.0, 2)], 5_000.0, &fast, 2_000);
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
fn the_blue_flag_is_said_when_it_comes_and_not_again_soon() {
    let mut s = Spotter::new();
    let mut blue = |flag, t| s.own_flag(flag, t).map(|c| c.text);
    assert_eq!(blue(0, 0), None);
    assert_eq!(blue(2, 1_000), Some(BLUE));
    assert_eq!(blue(2, 1_500), None, "a mesma");
    // Apaga-se e volta logo (o mesmo carro): calado. Outra, mais tarde: diz-se.
    assert_eq!(blue(1, 5_000), None);
    assert_eq!(blue(2, 8_000), None);
    assert_eq!(blue(-1, 20_000), None);
    assert_eq!(blue(2, 60_000), Some(BLUE));
    // Meio minuto depois ainda lá está: lembra-se (ignorá-la dá penalização).
    assert_eq!(blue(2, 80_000), None);
    assert_eq!(blue(2, 90_000), Some(BLUE));
    // Atrás do Safety Car, ou na grelha e no contrarrelógio, não.
    for (safety_car, quiet) in [(true, false), (false, true)] {
        let mut s = Spotter::new();
        s.set_safety_car(safety_car);
        s.set_quiet_cars(quiet);
        assert_eq!(s.own_flag(2, 0), None);
    }
}

#[test]
fn the_safety_car_coming_in_is_announced() {
    let s = Spotter::new();
    let said = |kind, event| s.safety_car_event(kind, event).map(|c| c.text);
    assert_eq!(said(1, 1), Some(SAFETY_CAR_IN));
    assert_eq!(said(2, 1), Some(VSC_ENDING));
    // A entrada, o fim e o recomeço dizem-se pelo estado da sessão; a volta de formação não.
    for (kind, event) in [(1, 0), (1, 2), (1, 3), (2, 0), (2, 2), (3, 1), (0, 1)] {
        assert_eq!(said(kind, event), None, "{kind} {event}");
    }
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

#[test]
fn a_car_in_a_slow_corner_is_not_a_slow_car() {
    // Piloto a 90 m/s no fim da reta; carro 150 m à frente a 22 m/s numa chicane, onde a
    // referência do piloto também vai a 25 m/s: não é lento.
    let mut s = Spotter::new();
    let mut quick = me();
    quick.vel = [90.0, 0.0, 0.0];
    s.on_motion(
        0,
        &[quick, car(150.0, 0.0, 22.0)],
        &on_track(2),
        Radio::default(),
        0,
    );
    let chicane = |d: f32| Some(if d > 1_100.0 { 25.0 } else { 90.0 });
    let laps = [lap(1000.0, 0), lap(1150.0, 0)];
    assert!(s.on_lap_data(0, &laps, 5_000.0, &chicane, 0).is_empty());
    // Sem referência, nunca é "lento".
    assert!(s.on_lap_data(0, &laps, 5_000.0, &|_| None, 0).is_empty());
    // Onde a referência vai a 80 m/s, 22 m/s é lento.
    let c = s.on_lap_data(0, &laps, 5_000.0, &fast, 0);
    assert_eq!(texts(&c), [SLOW_CAR]);
}

#[test]
fn many_stopped_cars_are_one_call_and_the_grid_is_quiet() {
    let mut s = Spotter::new();
    let mut poses = vec![me()];
    let mut laps = vec![lap(1000.0, 0)];
    for k in 0..5 {
        poses.push(car(40.0 + 8.0 * k as f32, 0.0, 0.0));
        laps.push(lap(1040.0 + 8.0 * k as f32, 0));
    }
    s.on_motion(0, &poses, &on_track(6), Radio::default(), 0);
    let mut all = Vec::new();
    for t in (0..5_000).step_by(50) {
        all.extend(texts(&s.on_lap_data(0, &laps, 5_000.0, &fast, t)));
    }
    assert_eq!(all, [CAR_STOPPED], "um acidente, um aviso");
    // Grelha / volta de formação: nada de carros.
    let mut s = Spotter::new();
    s.set_quiet_cars(true);
    s.on_motion(0, &poses, &on_track(6), Radio::default(), 0);
    assert!(s.on_lap_data(0, &laps, 5_000.0, &fast, 0).is_empty());
    assert!(run(&mut s, &[me(), car(1.0, 2.0, 50.0)], 0, 1_000).is_empty());
}

#[test]
fn an_oscillating_yellow_says_track_clear_once() {
    let mut s = Spotter::new();
    s.on_lap_data(0, &[lap(100.0, 0)], 5_000.0, &fast, 0);
    s.on_lap_data(0, &[lap(1_700.0, 1)], 5_000.0, &fast, 1);
    s.on_lap_data(0, &[lap(3_400.0, 2)], 5_000.0, &fast, 2);
    let mut all = Vec::new();
    for k in 0..8u64 {
        let flag = if k % 2 == 0 { 3 } else { 0 };
        all.extend(texts(&s.on_marshal_zones(
            &[(0.5, flag)],
            5_000.0,
            1_000 * (k + 1),
        )));
    }
    assert_eq!(all, [YELLOW[1], TRACK_CLEAR]);
    // Com Safety Car as amarelas não se dizem (o Safety Car já foi dito).
    let mut s = Spotter::new();
    s.on_lap_data(0, &[lap(100.0, 0)], 5_000.0, &fast, 0);
    s.on_lap_data(0, &[lap(1_700.0, 1)], 5_000.0, &fast, 1);
    s.on_lap_data(0, &[lap(3_400.0, 2)], 5_000.0, &fast, 2);
    s.set_safety_car(true);
    assert!(
        s.on_marshal_zones(&[(0.1, 3), (0.5, 3)], 5_000.0, 10)
            .is_empty()
    );
}

#[test]
fn broken_sectors_and_flashbacks_are_safe() {
    let mut s = Spotter::new();
    s.on_lap_data(0, &[lap(100.0, 255)], 5_000.0, &fast, 0);
    s.on_lap_data(0, &[lap(200.0, 0)], 5_000.0, &fast, 10);
    s.on_lap_data(0, &[lap(300.0, 255)], 5_000.0, &fast, 20);
    // Flashback: o carro parado já avisado volta a poder ser avisado.
    let mut s = Spotter::new();
    s.on_motion(
        0,
        &[me(), car(100.0, 0.0, 0.0)],
        &on_track(2),
        Radio::default(),
        0,
    );
    let laps = [lap(1000.0, 0), lap(1100.0, 0)];
    assert_eq!(
        texts(&s.on_lap_data(0, &laps, 5_000.0, &fast, 0)),
        [CAR_STOPPED]
    );
    assert!(s.on_lap_data(0, &laps, 5_000.0, &fast, 100).is_empty());
    s.on_flashback();
    assert_eq!(
        texts(&s.on_lap_data(0, &laps, 5_000.0, &fast, 200)),
        [CAR_STOPPED]
    );
}
