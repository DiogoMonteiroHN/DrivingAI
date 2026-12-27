use super::*;

mod partida;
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

/// Um carro roda com roda que abre a linha continua lá: "Livre." era a pior frase falsa que se podia
/// dizer. Só quando ele fica mesmo para trás.
#[test]
fn clear_is_never_said_with_a_car_alongside_on_a_wide_line() {
    for (x, lado) in [
        (-1.0, 5.1f32),
        (-1.0, 5.5),
        (-3.0, 7.0),
        (-1.0, 8.0),
        (2.0, 11.5),
    ] {
        for lado in [lado, -lado] {
            let mut s = Spotter::new();
            let perto = [me(), car(-1.0, 3.0 * lado.signum(), 50.0)];
            let aviso = if lado > 0.0 { RIGHT } else { LEFT };
            assert_eq!(run(&mut s, &perto, 0, 4_500), [aviso]);
            let aberto = [me(), car(x, lado, 50.0)];
            let calls = run(&mut s, &aberto, 4_520, 7_500);
            assert!(calls.is_empty(), "{x} {lado}: {calls:?}");
            // Mesmo atrás do piloto, só com 7 m de espaço.
            assert!(run(&mut s, &[me(), car(-6.5, lado, 50.0)], 7_520, 9_000).is_empty());
            let atras = [me(), car(-8.0, lado, 50.0)];
            assert_eq!(run(&mut s, &atras, 9_020, 11_000), [CLEAR], "{x} {lado}");
        }
    }
    // Abre até aos 6,2 m e fecha logo a seguir: nem "Livre." nem o mesmo aviso outra vez.
    let mut s = Spotter::new();
    let a = |z: f32| [me(), car(-1.0, z, 50.0)];
    assert_eq!(run(&mut s, &a(3.0), 0, 3_500), [RIGHT]);
    assert!(run(&mut s, &a(6.2), 3_520, 4_600).is_empty());
    assert!(run(&mut s, &a(3.0), 4_620, 6_000).is_empty());
    // Do outro lado da pista, ou numa pista ao lado, já não conta.
    assert_eq!(run(&mut s, &a(14.0), 6_020, 8_000), [CLEAR]);
}

/// Abriu a linha meio metro à frente e só depois ficou para trás, onde o piloto não o vê: conta para
/// onde foi, e não onde ia ao abrir.
#[test]
fn clear_is_said_when_a_car_on_a_wide_line_drops_back() {
    for lado in [7.0f32, -7.0, 11.0] {
        let mut s = Spotter::new();
        let em = |x: f32, z: f32| [me(), car(x, z, 50.0)];
        run(&mut s, &em(0.5, 3.0 * lado.signum()), 0, 5_000);
        assert!(run(&mut s, &em(0.5, lado), 5_020, 9_000).is_empty());
        assert!(run(&mut s, &em(-6.0, lado), 9_020, 11_000).is_empty());
        assert_eq!(run(&mut s, &em(-20.0, lado), 11_020, 20_000), [CLEAR]);
        // Se seguiu em frente, vê-se; e se passar outra vez ao largo, já não é a mesma luta.
        let mut s = Spotter::new();
        run(&mut s, &em(0.5, 3.0 * lado.signum()), 0, 5_000);
        for (x, ate) in [(0.5, 9_000), (6.5, 11_000), (30.0, 30_000), (-3.0, 33_000)] {
            let de = s.last_ms.unwrap() + 20;
            let calls = run(&mut s, &em(x, lado), de, ate);
            assert!(calls.is_empty(), "{x} {lado}: {calls:?}");
        }
        assert!(run(&mut s, &em(-20.0, lado), 33_020, 40_000).is_empty());
    }
}

/// Colado atrás do piloto, na mesma linha: ainda não há 7 m.
#[test]
fn clear_waits_for_a_car_tucked_in_behind() {
    let mut s = Spotter::new();
    assert_eq!(
        run(&mut s, &[me(), car(-3.0, 2.0, 50.0)], 0, 4_000),
        [RIGHT]
    );
    assert!(run(&mut s, &[me(), car(-6.2, 0.2, 50.0)], 4_020, 6_000).is_empty());
    assert_eq!(
        run(&mut s, &[me(), car(-7.5, 0.2, 50.0)], 6_020, 7_000),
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

/// Um carro que chegou com o lado já ocupado por outro nunca foi anunciado: sai e volta, é novo.
/// O piloto só ouviu falar do outro, que já viu seguir em frente.
#[test]
fn a_car_that_was_never_announced_is_new_when_it_comes_back() {
    let mut s = Spotter::new();
    let mut anda = |um: f32, dois: f32, de: u64, ate: u64| {
        run(
            &mut s,
            &[me(), car(um, 2.5, 50.0), car(dois, 2.5, 50.0)],
            de,
            ate,
        )
    };
    assert_eq!(anda(-2.0, -8.0, 0, 1_000), [RIGHT]);
    // O segundo encosta com o primeiro ainda lá, e fica atrás 0,6 s.
    assert!(anda(4.0, -2.0, 1_020, 1_300).is_empty());
    assert!(anda(20.0, -8.5, 1_320, 1_900).is_empty());
    assert_eq!(anda(40.0, -1.0, 1_920, 3_000), [RIGHT]);
    // Agora já se falou dele: sai e volta sem se repetir.
    assert!(anda(60.0, -8.5, 3_020, 3_600).is_empty());
    assert!(anda(80.0, -1.0, 3_620, 6_000).is_empty());
}

/// O mesmo sem o lado ficar vazio: o anunciado foi-se embora e ficou outro de que não se falou.
#[test]
fn a_car_left_alone_that_was_never_announced_is_announced() {
    let mut s = Spotter::new();
    let mut anda = |um: f32, dois: f32, de: u64, ate: u64| {
        run(
            &mut s,
            &[me(), car(um, 2.5, 50.0), car(dois, 2.5, 50.0)],
            de,
            ate,
        )
    };
    assert_eq!(anda(-2.0, -8.0, 0, 1_000), [RIGHT]);
    // Com o anunciado ainda lá, cala-se.
    assert!(anda(4.0, -2.0, 1_020, 3_000).is_empty());
    assert!(anda(6.0, -2.0, 3_020, 3_020 + CLEAR_HOLD_MS - 20).is_empty());
    assert_eq!(anda(9.0, -2.0, 3_020 + CLEAR_HOLD_MS, 6_000), [RIGHT]);
}

/// Um carro de que se falou há muito não conta como sabido só porque voltou com o lado ocupado.
#[test]
fn a_car_announced_long_ago_is_new_again() {
    let mut s = Spotter::new();
    let mut anda = |um: f32, dois: f32, de: u64, ate: u64| {
        run(
            &mut s,
            &[me(), car(um, 2.5, 50.0), car(dois, 2.5, 50.0)],
            de,
            ate,
        )
    };
    assert_eq!(anda(-2.0, 40.0, 0, 1_000), [RIGHT]);
    assert!(anda(20.0, 40.0, 1_020, 6_000).is_empty());
    assert_eq!(anda(40.0, -2.0, 6_020, 7_000), [RIGHT]);
    // O primeiro volta com o segundo lá; sai e volta sozinho.
    assert!(anda(-1.0, 4.0, 7_020, 7_300).is_empty());
    assert!(anda(-8.5, 20.0, 7_320, 7_900).is_empty());
    assert_eq!(anda(-1.0, 40.0, 7_920, 9_000), [RIGHT]);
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

/// Uma volta de 5 km: os setores 2 e 3 começam aos 1700 e aos 3400 m.
fn learn_sectors(s: &mut Spotter) {
    for (ms, (d, sector)) in [(1_690.0, 0), (1_700.0, 1), (3_390.0, 1), (3_400.0, 2)]
        .into_iter()
        .enumerate()
    {
        s.on_lap_data(0, &[lap(d, sector)], 5_000.0, &fast, ms as u64);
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
    assert!(s.slow_ahead(), "mas ainda lá estão");
    let longe = [1_000.0, 1_600.0, 1_700.0, 1_100.0].map(|d| lap(d, 0));
    s.on_lap_data(0, &longe, 5_000.0, &fast, 300);
    assert!(!s.slow_ahead());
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

/// Um carro que abranda e fica parado: "Carro lento à frente." não cala "Carro parado…", que é
/// o perigo maior. E só conta como avisado o que o rádio disse.
#[test]
fn a_slow_car_that_stops_is_called_again() {
    let mut s = Spotter::new();
    let laps = [lap(1000.0, 0), lap(1300.0, 0)];
    let mut a_andar = |v: f32, t: u64, ouve: bool, corta: bool| {
        s.on_motion(
            0,
            &[me(), car(300.0, 0.0, v)],
            &on_track(2),
            Radio::default(),
            t,
        );
        let c = s.on_lap_data(0, &laps, 5_000.0, &fast, t);
        for c in c.iter().filter(|_| ouve) {
            s.on_air(&c.message(t), corta, t);
        }
        texts(&c)
    };
    assert_eq!(a_andar(20.0, 0, true, false), [SLOW_CAR]);
    assert!(a_andar(10.0, 500, true, false).is_empty());
    assert_eq!(a_andar(1.0, 1_000, true, false), [CAR_STOPPED]);
    // Uma vez cada um; nem volta a "lento" se o carro se puser a andar.
    assert!(a_andar(1.0, 15_000, true, false).is_empty());
    assert!(a_andar(20.0, 16_000, true, false).is_empty());
    // Passados 30 s, avisa-se outra vez; mas desta ninguém o ouviu.
    assert_eq!(a_andar(1.0, 40_000, false, false), [CAR_STOPPED]);
    assert!(
        a_andar(1.0, 43_900, false, false).is_empty(),
        "ainda espera"
    );
    assert_eq!(a_andar(1.0, 44_000, true, false), [CAR_STOPPED]);
    assert!(a_andar(1.0, 60_000, true, false).is_empty());
}

/// "Carro lento à frente." cortada a meio por outro aviso não foi ouvida.
#[test]
fn a_slow_car_call_cut_short_does_not_count() {
    let mut s = Spotter::new();
    s.on_motion(
        0,
        &[me(), car(300.0, 0.0, 20.0)],
        &on_track(2),
        Radio::default(),
        0,
    );
    let laps = [lap(1000.0, 0), lap(1300.0, 0)];
    let c = s.on_lap_data(0, &laps, 5_000.0, &fast, 0);
    s.on_air(&c[0].message(0), false, 0);
    s.on_air(&s.red_flag().message(300), true, 300);
    let c = s.on_lap_data(0, &laps, 5_000.0, &fast, 320);
    assert_eq!(texts(&c), [SLOW_CAR]);
    // Dita até ao fim, a bandeira seguinte não a apaga.
    s.on_air(&c[0].message(3_000), false, 3_000);
    s.on_air(&s.red_flag().message(9_000), false, 9_000);
    assert!(s.on_lap_data(0, &laps, 5_000.0, &fast, 9_020).is_empty());
}

#[test]
fn yellow_flags_by_sector_after_learning_the_sectors() {
    let mut s = Spotter::new();
    s.on_motion(0, &[me()], &on_track(1), Radio::default(), 0);
    // Sem setores aprendidos, não se diz em que setor é.
    assert!(s.on_marshal_zones(&[(0.5, 3)], 5_000.0, 0).is_empty());
    learn_sectors(&mut s);
    let z = [(0.0, 1), (0.5, 3), (0.9, 0)];
    let c = s.on_marshal_zones(&z, 5_000.0, 3_000);
    assert_eq!(texts(&c), [YELLOW[1]]);
    assert!(s.on_marshal_zones(&z, 5_000.0, 3_500).is_empty(), "uma vez");
    let c = s.on_marshal_zones(&[(0.1, 3), (0.5, 3)], 5_000.0, 4_000);
    assert_eq!(texts(&c), [YELLOW[0]]);
    let apagadas = [(0.1, 0), (0.5, 1)];
    assert!(s.on_marshal_zones(&apagadas, 5_000.0, 5_000).is_empty());
    let c = s.on_marshal_zones(&apagadas, 5_000.0, 4_000 + YELLOW_OFF_MS);
    assert_eq!(texts(&c), [TRACK_CLEAR]);
    // Volta a amarela no setor 2 pouco depois: não se repete (oscila no limite).
    assert!(s.on_marshal_zones(&[(0.5, 3)], 5_000.0, 7_000).is_empty());
    // Com Safety Car, o fim das amarelas não diz "Pista livre.".
    s.set_safety_car(true);
    for t in [8_000, 11_000, 14_000] {
        assert!(s.on_marshal_zones(&[(0.5, 0)], 5_000.0, t).is_empty());
    }
}

/// Do segundo setor, um flashback para o terceiro da volta anterior: o primeiro pacote parece uma
/// passagem de um para o outro, mas o terceiro não começa ali.
#[test]
fn a_flashback_to_the_lap_before_does_not_move_the_sectors() {
    let mut s = Spotter::new();
    learn_sectors(&mut s);
    let amarela = [(0.72, 3)];
    s.on_lap_data(0, &[lap(100.0, 0)], 5_000.0, &fast, 60_000);
    s.on_lap_data(0, &[lap(1_690.0, 0)], 5_000.0, &fast, 80_000);
    s.on_lap_data(0, &[lap(1_710.0, 1)], 5_000.0, &fast, 80_200);
    s.on_lap_data(0, &[lap(2_000.0, 1)], 5_000.0, &fast, 84_000);
    s.on_lap_data(0, &[lap(4_365.0, 2)], 5_000.0, &fast, 86_000);
    s.on_flashback();
    s.on_lap_data(0, &[lap(4_366.0, 2)], 5_000.0, &fast, 86_020);
    let c = s.on_marshal_zones(&amarela, 5_000.0, 87_000);
    assert_eq!(texts(&c), [YELLOW[2]]);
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
        for c in s.on_lap_data(0, &laps, 5_000.0, &fast, t) {
            s.on_air(&c.message(t), false, t);
            all.push(c.text);
        }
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
    // Um segundo de cada; depois, apagada.
    let mut s = Spotter::new();
    learn_sectors(&mut s);
    let mut all = Vec::new();
    for k in 0..14u64 {
        let flag = if k < 8 && k % 2 == 0 { 3 } else { 0 };
        all.extend(texts(&s.on_marshal_zones(
            &[(0.5, flag)],
            5_000.0,
            1_000 * (k + 1),
        )));
    }
    assert_eq!(all, [YELLOW[1], TRACK_CLEAR]);
    // Com Safety Car as amarelas não se dizem (o Safety Car já foi dito).
    let mut s = Spotter::new();
    learn_sectors(&mut s);
    s.set_safety_car(true);
    assert!(
        s.on_marshal_zones(&[(0.1, 3), (0.5, 3)], 5_000.0, 10)
            .is_empty()
    );
}

/// Uma amarela que volta pouco depois de se ouvir "Pista livre." cala-se só enquanto oscila: se
/// fica, o piloto tem de saber dela. E a que ninguém ouviu diz-se outra vez.
#[test]
fn a_yellow_that_comes_back_and_stays_is_said() {
    let com_setores = || {
        let mut s = Spotter::new();
        learn_sectors(&mut s);
        s
    };
    // `ouve`: o que o piloto chega a ouvir.
    let zonas = |s: &mut Spotter, de: u64, ate: u64, acesa: bool, ouve: bool| {
        let mut out = Vec::new();
        for t in (de..ate).step_by(500) {
            let bandeira = if acesa { 3 } else { 0 };
            for c in s.on_marshal_zones(&[(0.5, bandeira)], 5_000.0, t) {
                if ouve {
                    s.on_air(&c.message(t), false, t);
                }
                out.push((t, c.text));
            }
        }
        out
    };
    let mut s = com_setores();
    assert_eq!(
        zonas(&mut s, 1_000, 15_000, true, true),
        [(1_000, YELLOW[1])]
    );
    assert_eq!(
        zonas(&mut s, 15_000, 18_000, false, true),
        [(14_500 + YELLOW_OFF_MS, TRACK_CLEAR)]
    );
    let volta = zonas(&mut s, 18_000, 60_000, true, true);
    assert_eq!(volta, [(18_000 + YELLOW_STAYS_MS, YELLOW[1])]);
    // "Pista livre." por ouvir: ele ainda conta com a amarela, e não se repete.
    let mut s = com_setores();
    zonas(&mut s, 1_000, 15_000, true, true);
    let livre = zonas(&mut s, 15_000, 18_000, false, false);
    assert_eq!(livre.len(), 1, "{livre:?}");
    s.track_clear_unheard();
    assert_eq!(zonas(&mut s, 18_000, 60_000, true, true), []);
    // Caducou na fila: diz-se outra vez.
    let mut s = com_setores();
    zonas(&mut s, 1_000, 2_000, true, false);
    let outra = zonas(&mut s, 2_000, 30_000, true, true);
    assert_eq!(outra, [(1_000 + YELLOW_TTL_MS, YELLOW[1])]);
    // Depois do Safety Car e da "Bandeira verde.", uma que ficou acesa também.
    let mut s = com_setores();
    zonas(&mut s, 1_000, 5_000, true, true);
    s.set_safety_car(true);
    assert_eq!(zonas(&mut s, 5_000, 30_000, true, true), []);
    s.set_safety_car(false);
    let resto = zonas(&mut s, 30_000, 60_000, true, true);
    assert_eq!(resto.len(), 1, "{resto:?}");
    assert!((31_000..=34_000).contains(&resto[0].0), "{resto:?}");
}

/// Uma amarela que apaga um instante e volta é a mesma: nem "Pista livre." nem a amarela outra vez.
/// Só ao fim de uns segundos apagada é que a pista está livre.
#[test]
fn a_yellow_that_blinks_is_one_yellow() {
    // Dois minutos com a amarela acesa e apagada tantos ms; no fim, apaga-se de vez.
    let pisca = |acesa: u64, apagada: u64| {
        let mut s = Spotter::new();
        learn_sectors(&mut s);
        let mut ditas = Vec::new();
        for t in (1_000..140_000u64).step_by(500) {
            let on = t < 121_000 && (t - 1_000) % (acesa + apagada) < acesa;
            for c in s.on_marshal_zones(&[(0.5, if on { 3 } else { 0 })], 5_000.0, t) {
                s.on_air(&c.message(t), false, t);
                ditas.push((t, c.text));
            }
        }
        ditas
    };
    for (acesa, apagada) in [(10_000, 1_000), (3_000, 2_000), (1_000, 1_000)] {
        let ditas = pisca(acesa, apagada);
        let textos: Vec<_> = ditas.iter().map(|d| d.1).collect();
        assert_eq!(
            textos,
            [YELLOW[1], TRACK_CLEAR],
            "{acesa}/{apagada}: {ditas:?}"
        );
        assert_eq!(ditas[0].0, 1_000);
        assert!((121_000..=125_000).contains(&ditas[1].0), "{ditas:?}");
    }
    // Apagada tempo que chegue para se passar por lá: a pista esteve mesmo livre.
    let ditas = pisca(20_000, 20_000);
    let textos: Vec<_> = ditas.iter().map(|d| d.1).collect();
    assert_eq!(textos, [YELLOW[1], TRACK_CLEAR].repeat(3), "{ditas:?}");
}

/// Depois do Safety Car é a "Bandeira verde." que diz que a pista está livre, uma vez só.
#[test]
fn track_clear_is_not_added_to_the_green_flag() {
    let mut s = Spotter::new();
    learn_sectors(&mut s);
    let mut ditas = Vec::new();
    for t in (1_000..90_000u64).step_by(500) {
        let zona = [(0.5, if t < 40_000 { 3 } else { 0 })];
        for c in s.on_marshal_zones(&zona, 5_000.0, t) {
            s.on_air(&c.message(t), false, t);
            ditas.push(c.text);
        }
        s.set_safety_car((5_000..60_000).contains(&t));
    }
    assert_eq!(ditas, [YELLOW[1]]);
}

/// "Repete" depois de uma frase de lado: diz-se o que há agora, nunca o texto de há bocado.
#[test]
fn asked_again_the_sides_are_told_as_they_are_now() {
    let ao_lado = |z: f32| vec![me(), car(-2.0, z, 50.0)];
    let longe = vec![me(), car(-60.0, 2.0, 50.0)];
    let colado = vec![me(), car(-6.5, 2.0, 50.0)];
    for (cena, resposta) in [
        (ao_lado(-2.0), vec![LEFT]),
        (longe.clone(), vec![CLEAR]),
        // Quase ao lado: nem uma coisa nem outra.
        (colado.clone(), vec![]),
    ] {
        let mut s = Spotter::new();
        run(&mut s, &ao_lado(-2.0), 0, 1_000);
        if cena != ao_lado(-2.0) {
            run(&mut s, &longe, 1_020, 2_000);
        }
        run(&mut s, &cena, 2_020, 2_500);
        s.ask_again(2_500);
        assert_eq!(run(&mut s, &cena, 2_520, 9_000), resposta);
    }
    // Enquanto espera a vez, a resposta muda com o que se passa; e não corta nada.
    let mut s = Spotter::new();
    run(&mut s, &ao_lado(-2.0), 0, 1_000);
    run(&mut s, &longe, 1_020, 2_000);
    s.ask_again(2_000);
    let espera = Radio {
        waiting: true,
        saying: false,
    };
    let laps = on_track(2);
    let c = s.on_motion(0, &longe, &laps, Radio::default(), 2_020);
    assert_eq!((c[0].text, c[0].priority), (CLEAR, Priority::High));
    let c = s.on_motion(0, &colado, &laps, espera, 2_040);
    assert_eq!(texts(&c), [""], "já não é verdade");
    // Um aviso novo responde por si.
    assert_eq!(run(&mut s, &ao_lado(2.0), 2_060, 9_000), [RIGHT]);
    // O pedido não fica para sempre.
    let mut s = Spotter::new();
    s.ask_again(0);
    assert!(run(&mut s, &colado, 20, ASKED_MS + 100).is_empty());
    assert!(run(&mut s, &longe, ASKED_MS + 120, ASKED_MS + 900).is_empty());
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

#[test]
fn a_car_close_ahead_is_less_than_a_second_away_on_track() {
    let len = 4_000.0;
    let em = |lap_distance_m: f32| CarLap {
        active: true,
        lap_distance_m,
        ..Default::default()
    };
    // A 60 m/s: até 60 m à frente.
    let perto = |eu: f32, outro: CarLap| close_ahead(0, &[em(eu), outro], len, 60.0);
    assert!(perto(1_000.0, em(1_012.0)) && perto(1_000.0, em(1_060.0)));
    assert!(
        !perto(1_000.0, em(1_061.0)) && !perto(1_000.0, em(990.0)),
        "longe, ou atrás"
    );
    assert!(perto(3_980.0, em(20.0)), "do outro lado da meta");
    let nas_boxes = CarLap {
        in_pits: true,
        ..em(1_012.0)
    };
    let fora = CarLap {
        active: false,
        ..em(1_012.0)
    };
    assert!(!perto(1_000.0, nas_boxes) && !perto(1_000.0, fora));
    assert!(!perto(1_000.0, em(f32::NAN)) && !perto(f32::NAN, em(1_012.0)));
    assert!(!close_ahead(0, &[em(1_000.0)], len, 60.0), "sozinho");
    assert!(!close_ahead(9, &[em(1_000.0)], len, 60.0) && !close_ahead(0, &[], len, 60.0));
    assert!(!close_ahead(0, &[em(1_000.0), em(1_012.0)], 0.0, 60.0));
}

/// A chegar a uma travagem os metros encolhem e o tempo não: um carro a 1,3 s não está perto.
#[test]
fn a_car_close_ahead_can_be_counted_in_time() {
    let em = |lap_distance_m: f32| CarLap {
        active: true,
        lap_distance_m,
        ..Default::default()
    };
    // Uma volta de 4 km: 80 m/s até aos 1000 m, e depois 20 m/s.
    let tempo = |de: f32, ate: f32| {
        let ms = |d: f32| d.min(1_000.0) / 80.0 + (d - 1_000.0).max(0.0) / 20.0;
        let falta = (ms(ate) - ms(de)).rem_euclid(ms(4_000.0));
        (de + ate).is_finite().then_some((falta * 1_000.0) as u32)
    };
    let perto = |eu: f32, outro: CarLap| close_ahead_in_time(0, &[em(eu), outro], tempo);
    // 1,3 s à frente, com 64 m entre os dois: em metros já parecia perto.
    let laps = [em(960.0), em(1_016.0)];
    assert!(close_ahead(0, &laps, 4_000.0, 80.0));
    assert_eq!(perto(960.0, em(1_016.0)), Some(false));
    assert_eq!(perto(960.0, em(1_009.0)), Some(true));
    // À saída é ao contrário: 25 m a 20 m/s são mais de um segundo, e 60 m a 80 m/s são menos.
    assert_eq!(perto(1_500.0, em(1_525.0)), Some(false));
    assert_eq!(perto(100.0, em(160.0)), Some(true));
    assert_eq!(
        perto(3_990.0, em(30.0)),
        Some(true),
        "do outro lado da meta"
    );
    assert_eq!(perto(100.0, em(90.0)), Some(false), "atrás");
    let nas_boxes = CarLap {
        in_pits: true,
        ..em(160.0)
    };
    let fora = CarLap {
        active: false,
        ..em(160.0)
    };
    assert_eq!([nas_boxes, fora].map(|o| perto(100.0, o)), [Some(false); 2]);
    // Não se sabe: sem volta com que o contar, com um carro sem sítio, ou sem o piloto.
    assert_eq!(perto(100.0, em(f32::NAN)), None);
    assert_eq!(close_ahead_in_time(0, &laps, |_, _| None), None);
    assert_eq!(close_ahead_in_time(9, &laps, tempo), None);
    assert_eq!(close_ahead_in_time(0, &laps[..1], tempo), Some(false));
}

#[test]
fn a_car_close_behind_is_less_than_a_second_away_on_track() {
    let len = 4_000.0;
    let em = |lap_distance_m: f32| CarLap {
        active: true,
        lap_distance_m,
        ..Default::default()
    };
    // A 60 m/s: até 60 m atrás.
    let perto = |eu: f32, outro: CarLap| close_behind(0, &[em(eu), outro], len, 60.0);
    assert!(perto(1_000.0, em(988.0)) && perto(1_000.0, em(940.0)));
    assert!(
        !perto(1_000.0, em(939.0)) && !perto(1_000.0, em(1_010.0)),
        "longe, ou à frente"
    );
    assert!(perto(20.0, em(3_980.0)), "do outro lado da meta");
    let nas_boxes = CarLap {
        in_pits: true,
        ..em(988.0)
    };
    let fora = CarLap {
        active: false,
        ..em(988.0)
    };
    assert!(!perto(1_000.0, nas_boxes) && !perto(1_000.0, fora));
    assert!(!perto(1_000.0, em(f32::NAN)) && !perto(f32::NAN, em(988.0)));
    assert!(!close_behind(0, &[em(1_000.0)], len, 60.0), "sozinho");
    assert!(!close_behind(9, &[em(1_000.0)], len, 60.0) && !close_behind(0, &[], len, 60.0));
    assert!(!close_behind(0, &[em(1_000.0), em(988.0)], 0.0, 60.0));
    assert!(!close_behind(0, &[em(1_000.0), em(988.0)], len, f32::NAN));
}
