//! Uma chicane com duas travagens (tudo sintético): oito voltas a travar no mesmo sítio, uma
//! paragem, e a melhor volta da sessão com o ponto mais lento, ou a travagem que se lê, na
//! segunda parte. Essa volta passa a ser a referência e não pode estragar a medida das outras.

use super::*;
use crate::corners::{CornerMetric, lap_metrics};
use crate::testlaps::{speed, track};

/// Onde começa a primeira travagem da chicane, em todas as voltas (m).
const TRAVA: f32 = 600.0;

/// A chicane: velocidades (km/h) no fim da primeira travagem, no início da segunda e no fim
/// dela, e onde a primeira acaba e a segunda começa (m).
#[derive(Clone, Copy)]
struct Chicane {
    primeira: f32,
    v1: f32,
    meio: f32,
    v2: f32,
    segunda: f32,
}

/// Mais de 60 m entre as duas travagens, com o carro a acelerar um pouco pelo meio: o ponto
/// mais lento é quase igual nas duas partes.
const LONGE: Chicane = Chicane {
    primeira: 690.0,
    v1: 95.0,
    meio: 110.0,
    v2: 98.0,
    segunda: 755.0,
};
const LONGE_MELHOR: Chicane = Chicane {
    v1: 98.0,
    v2: 95.0,
    ..LONGE
};
/// Menos de 60 m, também a acelerar pelo meio: são duas travagens.
const CURTO: Chicane = Chicane {
    primeira: 715.0,
    v1: 95.0,
    meio: 103.0,
    v2: 98.0,
    segunda: 755.0,
};
const CURTO_MELHOR: Chicane = Chicane {
    v1: 98.0,
    v2: 95.0,
    ..CURTO
};
/// Menos de 60 m: sem o carro ganhar velocidade é uma travagem só; ganhando, são duas.
const PERTO: Chicane = Chicane {
    primeira: 690.0,
    v1: 120.0,
    meio: 119.0,
    v2: 85.0,
    segunda: 740.0,
};
const PERTO_MELHOR: Chicane = Chicane {
    meio: 126.0,
    ..PERTO
};

/// Uma volta com a chicane no lugar da curva 1; `mais` desloca a travagem (m).
fn volta(n: u8, c: Chicane, mais: f32, tempo_ms: u32) -> Lap {
    let resto = &track()[1..];
    let trava = TRAVA + mais;
    let pontos = [
        (trava, 300.0),
        (c.primeira, c.v1),
        (c.segunda, c.meio),
        (795.0, c.v2),
        (1_200.0, 300.0),
    ];
    let mut s = Vec::new();
    let (mut d, mut t) = (0.0f32, 0.0f32);
    while d < LEN {
        let (v, mut trava_a_fundo) = speed(resto, d);
        let mut kmh = v * 3.6;
        let mut acelerador = if trava_a_fundo { 0.0 } else { 1.0 };
        let mut volante = if resto.iter().any(|x| (d - x.apex).abs() < 40.0) {
            0.4
        } else {
            0.0
        };
        if let Some(w) = pontos.windows(2).find(|w| d >= w[0].0 && d < w[1].0) {
            let k = (d - w[0].0) / (w[1].0 - w[0].0);
            kmh = w[0].1 + k * (w[1].1 - w[0].1);
            trava_a_fundo = d < c.primeira || (c.segunda..795.0).contains(&d);
            acelerador = if trava_a_fundo {
                0.0
            } else if d < 840.0 {
                0.5
            } else {
                1.0
            };
            volante = if (670.0..730.0).contains(&d) {
                0.4
            } else if (775.0..820.0).contains(&d) {
                -0.4
            } else {
                0.0
            };
        }
        s.push(Sample {
            distance_m: d,
            time_ms: (t * 1000.0) as u32,
            speed_kmh: kmh,
            throttle: acelerador,
            brake: f32::from(u8::from(trava_a_fundo)),
            steer: volante,
            gear: 3,
        });
        d += kmh / 3.6 / 60.0;
        t += 1.0 / 60.0;
    }
    Lap::new(n, tempo_ms, true, LEN, s)
}

/// O que a app faz no fim de cada volta: mede as curvas com a referência de antes e só depois
/// a troca. Devolve as medidas de cada volta.
fn mede(coach: &mut LiveCoach, voltas: &[Lap]) -> Vec<Vec<CornerMetric>> {
    let prefs = DriverPrefs::default();
    voltas
        .iter()
        .map(|l| {
            let m = match coach.reference() {
                Some(r) => lap_metrics(l, r, coach.corners()),
                None => Vec::new(),
            };
            coach.on_lap_closed(l, &prefs);
            m
        })
        .collect()
}

/// Oito voltas normais, a volta das boxes (não conta) e a melhor; depois mais três normais.
fn sessao(normal: Chicane, melhor: Chicane) -> Vec<Lap> {
    let desvio = |n: u8| f32::from(n % 5) * 4.0 - 8.0;
    let mut v: Vec<Lap> = (1..=8)
        .map(|n| volta(n, normal, desvio(n), 90_000 - u32::from(n) * 10))
        .collect();
    let mut boxes = volta(9, normal, 0.0, 110_000);
    boxes.pit = true;
    v.push(boxes);
    v.push(volta(10, melhor, 0.0, 88_000));
    v.extend((11..=13).map(|n| volta(n, normal, desvio(n), 89_000)));
    v
}

/// Curvas inventadas para dar números oficiais à pista dos testes.
fn oficiais() -> Vec<OfficialCorner> {
    [690.0, 795.0, 1_800.0, 3_000.0]
        .into_iter()
        .zip(1..)
        .map(|(at_m, number)| OfficialCorner { number, at_m })
        .collect()
}

#[test]
fn the_best_lap_of_the_session_does_not_spoil_the_chicane() {
    for (nome, normal, melhor) in [
        ("longe", LONGE, LONGE_MELHOR),
        ("curto", CURTO, CURTO_MELHOR),
        ("perto", PERTO, PERTO_MELHOR),
    ] {
        for com_numeros in [false, true] {
            let mut coach = LiveCoach::new();
            if com_numeros {
                coach.set_official(oficiais());
            }
            // Com números oficiais, a zona fica com o da curva mais perto do ponto lento.
            let mut n = None;
            let voltas = sessao(normal, melhor);
            let m = mede(&mut coach, &voltas);
            assert_eq!(coach.reference().unwrap().number, 10, "{nome}: a melhor");
            for (l, medidas) in voltas.iter().zip(&m).skip(1).filter(|(l, _)| !l.pit) {
                let c = medidas[0];
                assert!(
                    (c.brake_m - TRAVA).abs() < 20.0,
                    "{nome}, volta {}: {medidas:?}",
                    l.number
                );
                assert_eq!(
                    *n.get_or_insert(c.corner),
                    c.corner,
                    "{nome}: mudou de número"
                );
                assert_eq!(medidas.len(), 3, "{nome}, volta {}", l.number);
            }
            // E a referência trava onde sempre se travou.
            let r = coach.corners()[0];
            assert!((r.brake_m - TRAVA).abs() < 20.0, "{nome}: {r:?}");
        }
    }
}

#[test]
fn a_chicane_first_seen_by_its_second_part_is_always_measured_there() {
    // A primeira referência já tem o ponto mais lento na segunda parte: as outras medem-se
    // todas aí (o mesmo sítio em todas, que é o que se compara).
    for (normal, melhor) in [(LONGE, LONGE_MELHOR), (CURTO, CURTO_MELHOR)] {
        let mut v = vec![volta(1, melhor, 0.0, 90_000)];
        v.extend((2..=6).map(|n| volta(n, normal, 0.0, 90_000 - u32::from(n) * 10)));
        let mut coach = LiveCoach::new();
        for m in &mede(&mut coach, &v)[1..] {
            assert!((m[0].brake_m - 755.0).abs() < 5.0, "{m:?}");
        }
    }
}

#[test]
fn the_zones_survive_a_shower() {
    // Seco, chuva e seco outra vez: a zona e o costume dela voltam com a referência.
    let mut coach = LiveCoach::new();
    let v = sessao(CURTO, CURTO_MELHOR);
    mede(&mut coach, &v[..10]);
    let antes = coach.braking_zones().to_vec();
    coach.set_condition(Condition::LightRain);
    assert_eq!(coach.braking_zones(), []);
    coach.set_condition(Condition::Dry);
    assert_eq!(coach.braking_zones(), antes);
    for m in mede(&mut coach, &v[10..]) {
        assert!((m[0].brake_m - TRAVA).abs() < 20.0, "{m:?}");
    }
}

#[test]
fn a_much_later_braking_in_the_best_lap_waits_for_another_lap() {
    // Curva 1 da pista dos testes, travada com mais ou menos força: a melhor volta trava mais
    // de 60 m mais tarde do que as quatro antes dela.
    let volta = |n: u8, travagem: f32, tempo_ms: u32| {
        let mut t = track();
        t[0].decel = travagem;
        let mut l = make_lap(n, &t);
        l.time_ms = tempo_ms;
        l
    };
    let mut coach = LiveCoach::new();
    let mut trava_em = |l: &Lap| {
        mede(&mut coach, std::slice::from_ref(l));
        coach.corners()[0].brake_m
    };
    let cedo = (1..=4)
        .map(|n| trava_em(&volta(n, 25.0, 90_000)))
        .last()
        .unwrap();
    assert_eq!(trava_em(&volta(5, 60.0, 88_000)), cedo, "só uma volta");
    let mut boxes = volta(6, 60.0, 110_000);
    boxes.pit = true;
    assert_eq!(trava_em(&boxes), cedo, "a volta das boxes não confirma");
    assert!(
        trava_em(&volta(7, 60.0, 89_000)) > cedo + 60.0,
        "confirmada"
    );
}

#[test]
fn the_session_summary_measures_the_chicane_where_the_session_does() {
    // As voltas normais travam 40 m mais cedo do que a melhor, na primeira parte.
    let mut v: Vec<Lap> = (1..=5)
        .map(|n| volta(n, LONGE, -40.0, 90_000 - u32::from(n) * 10))
        .collect();
    let mut coach = LiveCoach::new();
    mede(&mut coach, &v);
    let fixed = coach.corners().to_vec();
    v.push(volta(6, LONGE_MELHOR, 0.0, 88_000));
    let r = crate::summary::session_summary(
        &v,
        &crate::summary::LapFacts {
            conditions: &[],
            fair: &|_, _, _, a| Some(a),
        },
        &fixed,
        true,
        false,
        crate::lingua::Lingua::PtPt,
        &|m| Some(m.into()),
    );
    let dica = "Curva 1: trava 15 metros mais tarde.";
    assert!(r.iter().any(|t| t == dica), "{r:?}");
}
