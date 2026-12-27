//! Uma chicane com duas travagens (tudo sintético): oito voltas a travar no mesmo sítio, uma
//! paragem, e a melhor volta da sessão com o ponto mais lento, ou a travagem que se lê, na
//! segunda parte. Essa volta passa a ser a referência e não pode estragar a medida das outras.

use super::*;
use crate::corners::{CornerMetric, SAME_APEX_M, lap_metrics};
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
            official: &[],
            fuel_left: None,
            energy: None,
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

/// A chicane com um ponto lento só: na primeira parte (o resto já é a acelerar), ou na segunda,
/// com a travagem que se lê também nela ou, se for quase seguida, na primeira. É uma zona de
/// travagem em qualquer dos casos.
const PRIMEIRA: Chicane = Chicane {
    primeira: 690.0,
    v1: 90.0,
    meio: 110.0,
    v2: 110.0,
    segunda: 795.0,
};
const SEGUNDA: Chicane = Chicane {
    primeira: 690.0,
    v1: 130.0,
    meio: 128.0,
    v2: 90.0,
    segunda: 755.0,
};
const SEGUIDA: Chicane = Chicane {
    segunda: 740.0,
    ..SEGUNDA
};
/// Com o carro a acelerar bem pelo meio: duas zonas separadas.
const DUAS: Chicane = Chicane {
    primeira: 690.0,
    v1: 90.0,
    meio: 130.0,
    v2: 95.0,
    segunda: 755.0,
};

/// Um treinador com a numeração oficial inventada (`true`) ou com a da app.
fn treinador(com_numeros: bool) -> LiveCoach {
    let mut coach = LiveCoach::new();
    if com_numeros {
        coach.set_official(oficiais());
    }
    coach
}

/// Número e ponto mais lento de cada curva da referência de agora.
fn curvas(coach: &LiveCoach) -> Vec<(u8, f32)> {
    let c = coach.corners().iter();
    c.map(|c| (c.number, c.apex_m.round())).collect()
}

/// Os números das curvas da chicane (as que se fazem antes dos 1000 m).
fn na_chicane(coach: &LiveCoach) -> Vec<u8> {
    let c = coach.corners().iter().filter(|c| c.apex_m < 1_000.0);
    c.map(|c| c.number).collect()
}

/// O número da curva com o ponto mais lento em `m` metros, se tiver algum.
fn numero_em(coach: &LiveCoach, m: f32) -> Option<u8> {
    let mut c = coach.corners().iter();
    c.find(|c| (c.apex_m - m).abs() < 10.0).map(|c| c.number)
}

/// Os números das outras duas curvas da pista.
fn resto(coach: &LiveCoach) -> Vec<u8> {
    let c = coach.corners().iter().filter(|c| c.apex_m > 1_000.0);
    c.map(|c| c.number).collect()
}

#[test]
fn the_number_stays_when_the_slowest_point_jumps_across_the_chicane() {
    // Cada volta é mais rápida do que a anterior e tem o ponto mais lento do outro lado.
    for (x, y) in [
        (PRIMEIRA, SEGUNDA),
        (SEGUNDA, PRIMEIRA),
        (PRIMEIRA, SEGUIDA),
        (SEGUIDA, PRIMEIRA),
    ] {
        for com_numeros in [true, false] {
            let mut coach = treinador(com_numeros);
            let mut antes = None;
            let mut lento = 0.0;
            for (i, c) in [x, y, x, y].into_iter().enumerate() {
                let l = volta(i as u8 + 1, c, 0.0, 90_000 - i as u32 * 500);
                coach.on_lap_closed(&l, &DriverPrefs::default());
                assert_eq!(coach.reference().unwrap().number, l.number);
                let agora = curvas(&coach);
                let saltou = (agora[0].1 - lento).abs();
                assert!(saltou > 2.0 * SAME_APEX_M, "não saltou: {agora:?}");
                lento = agora[0].1;
                let n = (na_chicane(&coach), resto(&coach));
                assert_eq!((n.0.len(), n.1.len()), (1, 2), "{agora:?}");
                assert_eq!(*antes.get_or_insert(n.clone()), n, "{agora:?}");
            }
        }
    }
}

#[test]
fn a_confirmed_change_of_the_chicane_keeps_the_number_in_every_lap() {
    // Oito voltas com o ponto mais lento na segunda parte, a melhor com ele na primeira, e
    // outras como ela, que confirmam a mudança: as medidas ficam todas na mesma curva.
    for normal in [SEGUNDA, SEGUIDA] {
        for com_numeros in [true, false] {
            let mut coach = treinador(com_numeros);
            let mut voltas = sessao(normal, PRIMEIRA);
            voltas.extend((14..=17).map(|n| volta(n, PRIMEIRA, 0.0, 88_500)));
            let m = mede(&mut coach, &voltas);
            assert_eq!(curvas(&coach)[0].1, 690.0, "a mudança confirmou-se");
            let n = m[1][0].corner;
            for (l, m) in voltas.iter().zip(&m).skip(1) {
                let aqui = m.iter().filter(|m| m.brake_m < 1_000.0);
                let aqui: Vec<u8> = aqui.map(|m| m.corner).collect();
                // A que muda e a que confirma ainda se comparam com a zona de antes, e podem não
                // dar para medir.
                let por_medir = [10, 14].contains(&l.number) && aqui.is_empty();
                assert!(aqui == [n] || por_medir, "volta {}: {m:?}", l.number);
            }
        }
    }
}

#[test]
fn when_the_chicane_splits_the_number_stays_where_it_was() {
    // Uma zona só com o ponto mais lento na primeira parte (curva 1) ou na segunda (curva 2),
    // e depois duas: a que já tinha número mantém-no, a outra leva o que sobra.
    for (uma, onde, n) in [(PRIMEIRA, 690.0, 1), (SEGUNDA, 795.0, 2)] {
        let mut coach = treinador(true);
        coach.set_reference(volta(1, uma, 0.0, 90_000));
        assert_eq!(na_chicane(&coach), [n]);
        coach.set_reference(volta(2, DUAS, 0.0, 89_500));
        assert_eq!(na_chicane(&coach), [1, 2], "{:?}", curvas(&coach));
        assert_eq!(numero_em(&coach, onde), Some(n));
        // E de duas para uma: fica com o número que esse sítio já tinha.
        coach.set_reference(volta(3, uma, 0.0, 89_000));
        assert_eq!(numero_em(&coach, onde), Some(n));
        assert_eq!(resto(&coach), [3, 4]);
    }
    // Sem tabela, a segunda parte não tem número de sobra: fica de fora, sem empurrar as outras.
    let mut coach = treinador(false);
    coach.set_reference(volta(1, PRIMEIRA, 0.0, 90_000));
    coach.set_reference(volta(2, DUAS, 0.0, 89_500));
    assert_eq!((na_chicane(&coach), resto(&coach)), (vec![1], vec![2, 3]));
    // De duas para uma, nada passa a chamar-se outra coisa.
    let mut coach = treinador(false);
    coach.set_reference(volta(1, DUAS, 0.0, 90_000));
    coach.set_reference(volta(2, PRIMEIRA, 0.0, 89_500));
    assert_eq!((na_chicane(&coach), resto(&coach)), (vec![1], vec![3, 4]));
}

#[test]
fn a_place_already_called_by_a_number_never_gets_another() {
    // As duas partes já se chamaram o mesmo quando eram uma zona só. Separadas, fica com o
    // número a primeira que o teve; a outra fica sem número, não com um novo.
    for (x, y, lento) in [(PRIMEIRA, SEGUNDA, 690.0), (SEGUNDA, PRIMEIRA, 795.0)] {
        let mut coach = treinador(true);
        coach.set_reference(volta(1, x, 0.0, 90_000));
        let n = na_chicane(&coach);
        coach.set_reference(volta(2, y, 0.0, 89_500));
        assert_eq!(na_chicane(&coach), n);
        for i in 3..6 {
            coach.set_reference(volta(i, DUAS, 0.0, 89_000 - u32::from(i)));
            assert_eq!(na_chicane(&coach), n);
            assert_eq!(numero_em(&coach, lento), Some(n[0]));
        }
    }
}

#[test]
fn after_a_split_the_whole_braking_goes_by_its_slowest_point() {
    // O limite da regra (ver `renumber_like`): inteira é a curva 1; separada, a segunda parte leva
    // a 2; inteira outra vez com o ponto mais lento nessa parte, a mesma travagem passa a ser a 2.
    // Aqui trava-se de seguida até à segunda parte.
    const DIRETA: Chicane = Chicane {
        primeira: 770.0,
        v1: 98.0,
        meio: 98.0,
        v2: 90.0,
        segunda: 770.0,
    };
    let duas = Chicane {
        primeira: 680.0,
        ..DUAS
    };
    let trava = |coach: &LiveCoach| (coach.corners()[0].brake_m - TRAVA).abs() < 5.0;
    let mut coach = treinador(true);
    let voltas = [
        (PRIMEIRA, vec![1]),
        (duas, vec![1, 2]),
        (DIRETA, vec![2]),
        (DIRETA, vec![2]),
    ];
    for ((c, n), i) in voltas.into_iter().zip(1u8..) {
        coach.set_reference(volta(i, c, 0.0, 90_000 - u32::from(i) * 500));
        assert_eq!((na_chicane(&coach), resto(&coach)), (n, vec![3, 4]));
        assert!(trava(&coach), "{:?}", coach.corners()[0]);
    }
    // Sem se separar pelo meio, é a 1 até ao fim.
    let mut coach = treinador(true);
    for (c, i) in [PRIMEIRA, DIRETA, DIRETA].into_iter().zip(1u8..) {
        coach.set_reference(volta(i, c, 0.0, 90_000 - u32::from(i) * 500));
        assert_eq!(na_chicane(&coach), [1]);
        assert!(trava(&coach), "{:?}", coach.corners()[0]);
    }
}

#[test]
fn the_number_survives_the_rain_and_a_flashback() {
    for com_numeros in [true, false] {
        let mut coach = treinador(com_numeros);
        coach.set_reference(volta(1, SEGUNDA, 0.0, 90_000));
        let n = na_chicane(&coach);
        // À chuva, a referência tem o ponto mais lento do outro lado.
        coach.set_condition(Condition::LightRain);
        coach.set_reference(volta(2, PRIMEIRA, 0.0, 99_000));
        assert_eq!(na_chicane(&coach), n, "chuva");
        assert_eq!(resto(&coach).len(), 2);
        coach.set_condition(Condition::Dry);
        assert_eq!(na_chicane(&coach), n, "seco outra vez");
        // Um flashback apaga as duas; a que sobra para o seco também o tem do outro lado.
        assert_eq!(coach.forget_laps_from(1).len(), 2);
        coach.set_reference_for(Condition::Dry, volta(1, PRIMEIRA, 0.0, 91_000));
        assert_eq!(na_chicane(&coach), n, "flashback");
    }
}

#[test]
fn a_corner_more_or_less_does_not_push_the_app_numbers() {
    // Sem tabela oficial: a referência seguinte trava também aos 300 m, e a outra já não trava
    // na curva 1. As outras curvas continuam com o número que a voz já disse.
    let mut coach = LiveCoach::new();
    coach.set_reference(make_lap(1, &track()));
    let mut mais = vec![spec(300.0, 200.0, 6)];
    mais.extend(track());
    coach.set_reference(make_lap(2, &mais));
    let numeros = |c: &LiveCoach| c.corners().iter().map(|c| c.number).collect::<Vec<_>>();
    assert_eq!(numeros(&coach), [1, 2, 3]);
    assert_eq!(
        coach.braking_zones().len(),
        4,
        "mas não se fala a meio dela"
    );
    let mut lenta = mais.clone();
    lenta[1].decel = 22.0;
    let ditas = drive(&mut coach, &make_lap(3, &lenta), &DriverPrefs::default());
    assert_eq!(ditas[0].1.text, "Curva 1: trava 15 metros mais tarde.");
    coach.set_reference(make_lap(4, &track()[1..]));
    assert_eq!(numeros(&coach), [2, 3]);
}

#[test]
fn a_tip_measured_at_the_other_braking_is_not_said() {
    // O conselho guardado é da segunda travagem da chicane. Se a referência nova tiver a zona (com
    // o mesmo número) na primeira, "trava mais tarde" já não é para ali.
    let mut prefs = DriverPrefs::default();
    prefs.apply_command("diz-me antes da curva");
    let cedo = Chicane {
        segunda: 725.0,
        ..SEGUNDA
    };
    let dica = "A seguir, curva 2: trava 15 metros mais tarde.";
    for (nova, esperado) in [(SEGUNDA, vec![dica]), (PRIMEIRA, vec![])] {
        let mut coach = treinador(true);
        coach.set_reference(volta(1, SEGUNDA, 0.0, 90_000));
        let lenta = volta(2, cedo, 0.0, 91_000);
        assert!(drive(&mut coach, &lenta, &prefs).is_empty());
        coach.on_lap_closed(&lenta, &prefs);
        assert!(coach.on_lap_completed(&volta(3, nova, 0.0, 89_000)));
        assert_eq!(na_chicane(&coach), [2]);
        let ditas = drive(&mut coach, &volta(4, nova, 0.0, 89_000), &prefs);
        let textos: Vec<_> = ditas.iter().map(|(_, c)| c.text.as_str()).collect();
        assert_eq!(textos, esperado);
    }
}

#[test]
fn the_summary_says_the_same_number_and_remembers_the_car_ahead() {
    // A primeira referência tem o ponto mais lento na segunda parte (curva 2); a melhor volta e a
    // que trava cedo têm-no na primeira. O resumo diz o número da sessão; se o piloto ia atrás de
    // outro carro, não lhe manda travar mais tarde.
    let dica = "Curva 2: trava 15 metros mais tarde.";
    let prefs = DriverPrefs::default();
    for atras in [false, true] {
        let mut coach = treinador(true);
        let v = [
            volta(1, SEGUNDA, 0.0, 90_000),
            volta(2, PRIMEIRA, -40.0, 91_000),
            volta(3, PRIMEIRA, 0.0, 88_000),
        ];
        coach.on_lap_closed(&v[0], &prefs);
        let fixed = coach.corners().to_vec();
        let metros = if atras { 0.0..1_000.0 } else { 0.0..0.0 };
        drive_behind(&mut coach, &v[1], &prefs, metros);
        coach.on_lap_closed(&v[1], &prefs);
        coach.on_lap_closed(&v[2], &prefs);
        assert_eq!(numero_em(&coach, 690.0), Some(2));
        let r = crate::summary::session_summary(
            &v,
            &crate::summary::LapFacts {
                conditions: &[],
                fair: &|l, _, c, a| coach.fair_in_lap(l.number, c, CarChange::Same, a),
                official: coach.official(),
                fuel_left: None,
                energy: None,
            },
            &fixed,
            true,
            false,
            crate::lingua::Lingua::PtPt,
            &|m| Some(m.into()),
        );
        assert_eq!(r.iter().any(|t| t == dica), !atras, "{r:?}");
    }
}
