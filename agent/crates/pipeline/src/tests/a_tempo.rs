//! Voz a tempo, com o agente inteiro: em corrida as frases acabam antes da travagem e a resposta a
//! um pedido sai logo; em treino e qualificação nada muda. **Tudo sintético.**

use super::cruzamentos::Luta;
use super::*;
use drivingai_engineer::live::HURRIED_KMH;
use drivingai_engineer::{CallTiming, SayWindow};

const CORRIDA: u8 = 15;
const TREINO: u8 = 1;

/// O que se ouviu na volta 2: a distância (m), o relógio (ms) e o texto.
type Ouvida = (f32, u64, String);

fn corre(
    tipo: u8,
    modo: Option<DrivingMode>,
    voltas: u8,
    muda: impl FnMut(&mut Pipeline, u8, f32, u64, &mut drivingai_telemetry_f1::LapData),
) -> (Pipeline, Vec<Ouvida>) {
    corre_a(tipo, modo, voltas, 0, muda)
}

/// Uma volta boa, que fica como referência, e as seguintes iguais (com `a_mais` km/h no
/// velocímetro), numa sessão deste tipo e com este modo (`None`: segue a sessão). `muda` corre antes
/// de cada imagem dessas voltas. Cada frase demora o que o árbitro contou.
fn corre_a(
    tipo: u8,
    modo: Option<DrivingMode>,
    voltas: u8,
    a_mais: u16,
    mut muda: impl FnMut(&mut Pipeline, u8, f32, u64, &mut drivingai_telemetry_f1::LapData),
) -> (Pipeline, Vec<Ouvida>) {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let (mut now, mut last) = (0u64, 0u32);
    let mut ouvidas = Vec::new();
    for n in 1..=voltas {
        p.on_datagram(&session_of_type(tipo), now);
        p.set_driving_mode(modo);
        if n == 1 && tipo == CORRIDA {
            p.on_datagram(&lights(b"LGOT"), now);
        }
        let (pacotes, t) = lap(n, &TRACK, last, now);
        for (ts, b) in pacotes {
            let mut pk = parse(&b).unwrap();
            let mut d = f32::NAN;
            if let Packet::CarTelemetry(t) = &mut pk
                && n > 1
            {
                t.cars[0].speed_kmh += a_mais;
            }
            if let Packet::LapData(l) = &mut pk {
                d = l.cars[0].lap_distance_m;
                (l.cars[0].result_status, l.cars[0].driver_status) = (2, 4);
                if n > 1 {
                    muda(&mut p, n, d, ts, &mut l.cars[0]);
                }
            }
            for x in p.on_packet(&pk, ts) {
                let (Decision::Say(m) | Decision::Interrupt(m)) = x;
                assert_eq!(p.speaking_until_ms, ts + u64::from(m.ms), "{}", m.text);
                ouvidas.push((d, ts, m.text));
            }
            now = ts;
        }
        last = t + u32::from(n);
    }
    (p, ouvidas)
}

/// A resposta a "mais detalhe".
const DETALHE: &str = "Dou-te mais detalhe.";
/// 40 letras, sem gravação: conta-se que dura 2,6 s.
const FRASE: &str = "Uma frase inventada, com quarenta letras";

fn frase(topic: Topic, p: Priority, now: u64) -> Message {
    Message::new("inventada", topic, p, FRASE, now, 60_000)
}

/// Onde se ouve uma frase entregue aos `em` metros da volta 2.
fn onde(tipo: u8, modo: Option<DrivingMode>, topic: Topic, p: Priority, em: f32) -> f32 {
    let mut dada = false;
    let (_, ouvidas) = corre(tipo, modo, 2, |a, _, d, ts, _| {
        if !dada && d >= em {
            dada = true;
            a.arbiter.push(frase(topic, p, ts), &DriverPrefs::default());
        }
    });
    let f: Vec<_> = ouvidas.iter().filter(|o| o.2 == FRASE).collect();
    assert_eq!(f.len(), 1, "{ouvidas:?}");
    f[0].0
}

/// Trava-se para a curva 1 aos 621 m, a 83 m/s. Entregue aos 500 m, uma frase de 2,6 s acabava já
/// dentro da curva: em corrida espera pela reta seguinte.
#[test]
fn in_a_race_a_phrase_never_runs_into_the_braking() {
    let normal = |tipo, modo| onde(tipo, modo, Topic::Fuel, Priority::Normal, 500.0);
    let d = normal(CORRIDA, None);
    assert!((700.0..900.0).contains(&d), "depois da curva 1: {d}");
    // Com espaço, sai logo.
    let d = onde(CORRIDA, None, Topic::Fuel, Priority::Normal, 300.0);
    assert!((300.0..305.0).contains(&d), "{d}");
    // Treino, treino em modo corrida e corrida em modo qualificação: como sempre.
    for (tipo, modo) in [
        (TREINO, None),
        (TREINO, Some(DrivingMode::Race)),
        (CORRIDA, Some(DrivingMode::Qualifying)),
    ] {
        let d = normal(tipo, modo);
        assert!((500.0..505.0).contains(&d), "{tipo} {modo:?}: {d}");
    }
    // Uma penalização, a chuva e um dano não esperam.
    for (topic, p) in [
        (Topic::TrackLimits, Priority::High),
        (Topic::Safety, Priority::High),
        (Topic::Safety, Priority::Normal),
        (Topic::Tyres, Priority::High),
    ] {
        let d = onde(CORRIDA, None, topic, p, 500.0);
        assert!((500.0..505.0).contains(&d), "{topic:?} {p:?}: {d}");
    }
}

/// Um conselho com janela diz-se desde 600 m antes da travagem. O do treinador de sempre, sem ela,
/// continua a sair da fila a mais de 400 m.
#[test]
fn advice_with_its_own_window_is_said_further_away() {
    let ouve = |com_janela: bool| {
        let mut dada = false;
        let (_, ouvidas) = corre(CORRIDA, None, 2, |a, _, d, ts, _| {
            if !dada && d >= 100.0 {
                dada = true;
                let mut m = frase(Topic::Braking, Priority::Normal, ts);
                m.before_m = Some(621.0);
                if com_janela {
                    m = m.within(SayWindow::before(621.0, LEN));
                }
                a.arbiter.push(m, &DriverPrefs::default());
            }
        });
        ouvidas.iter().find(|o| o.2 == FRASE).map(|o| o.0)
    };
    let d = ouve(true).unwrap();
    assert!((100.0..105.0).contains(&d), "{d}");
    assert_eq!(ouve(false), None);
}

/// A única definição de "em corrida".
#[test]
fn a_race_is_the_session_and_not_the_mode() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    assert!(!p.em_corrida());
    let modos = [
        None,
        Some(DrivingMode::Race),
        Some(DrivingMode::SaveFuel),
        Some(DrivingMode::SaveTyres),
        Some(DrivingMode::Qualifying),
    ];
    for (t, tipo) in [CORRIDA, TREINO, 7, 18].into_iter().enumerate() {
        p.on_datagram(&session_of_type(tipo), t as u64 * 100);
        for modo in modos {
            p.set_driving_mode(modo);
            assert_eq!(
                p.em_corrida(),
                tipo == CORRIDA && modo != Some(DrivingMode::Qualifying),
                "{tipo} {modo:?}"
            );
        }
    }
}

/// Nas boxes não há travagem à espera: o tempo da referência não diz nada.
#[test]
fn in_the_pits_nothing_waits_for_a_braking() {
    let mut dada = false;
    let (_, ouvidas) = corre(CORRIDA, None, 2, |a, _, d, ts, eu| {
        eu.pit_status = 1;
        if !dada && d >= 500.0 {
            dada = true;
            a.arbiter.push(
                frase(Topic::Fuel, Priority::Normal, ts),
                &DriverPrefs::default(),
            );
        }
    });
    let d = ouvidas.iter().find(|o| o.2 == FRASE).unwrap().0;
    assert!((500.0..505.0).contains(&d), "{d}");
}

/// Quanto espera (ms) a resposta a um pedido feito logo a seguir a uma frase, na reta.
fn espera(tipo: u8, pedido: &str) -> (u64, String) {
    let (mut dada, mut quando) = (false, 0);
    let (_, ouvidas) = corre(tipo, None, 2, |a, _, d, ts, _| {
        if !dada && d >= 900.0 {
            dada = true;
            a.arbiter.push(
                frase(Topic::Fuel, Priority::Normal, ts),
                &DriverPrefs::default(),
            );
        }
        if quando == 0 && dada && ts >= a.speaking_until_ms && !a.said.is_empty() {
            quando = ts;
            a.on_driver_said(pedido, ts);
        }
    });
    let f: Vec<_> = ouvidas.iter().filter(|o| o.1 >= quando).collect();
    assert!(quando > 0 && !f.is_empty(), "{ouvidas:?}");
    (f[0].1 - quando, f[0].2.clone())
}

#[test]
fn in_a_race_a_reply_comes_out_at_once() {
    for (pedido, dito) in [("mais detalhe", DETALHE), ("repete", FRASE)] {
        let (ms, texto) = espera(CORRIDA, pedido);
        assert_eq!(texto, dito);
        assert!(ms < 100, "{pedido}: {ms}");
        // Num treino espera os 2,5 s do costume.
        let (ms, texto) = espera(TREINO, pedido);
        assert_eq!(texto, dito);
        assert!((2_400..2_600).contains(&ms), "{pedido}: {ms}");
    }
}

/// Com a voz ocupada durante 20 s, a resposta ainda vale em corrida. Num treino já caducou, como
/// sempre.
#[test]
fn in_a_race_a_reply_is_worth_waiting_for() {
    let ouve = |tipo: u8| {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&session_of_type(tipo), 0);
        p.set_conversation_duration(100, Duration::from_secs(20));
        p.on_driver_said("mais detalhe", 100);
        straight_after(&mut p, 24_000)
    };
    assert_eq!(ouve(CORRIDA), [DETALHE]);
    assert_eq!(ouve(TREINO), [""; 0]);
}

/// O que se repete de segurança ou de regras sai exatamente como num treino, também à segunda vez.
#[test]
fn a_repeated_penalty_is_not_held_back_by_the_race_rules() {
    let quando = |tipo: u8| {
        let (mut dada, mut pedidas) = (false, 0);
        let (_, ouvidas) = corre(tipo, None, 2, |a, _, d, ts, _| {
            if !dada && d >= 100.0 {
                dada = true;
                a.arbiter.push(
                    frase(Topic::TrackLimits, Priority::High, ts),
                    &DriverPrefs::default(),
                );
            }
            // A 121 m da travagem da curva 1 e a 151 m da travagem da curva 2 não cabe.
            if pedidas < 2 && d >= [500.0, 1_600.0][pedidas] {
                pedidas += 1;
                a.on_driver_said("repete", ts);
            }
        });
        let v: Vec<u64> = ouvidas
            .iter()
            .filter(|o| o.2 == FRASE)
            .map(|o| o.1)
            .collect();
        assert_eq!(v.len(), 3, "{ouvidas:?}");
        v
    };
    assert_eq!(quando(CORRIDA), quando(TREINO));
}

/// Um "repete" é sobre o que se acabou de ouvir: passados 15 s já não se diz, também em corrida.
#[test]
fn a_repeat_is_not_worth_waiting_as_long_as_an_answer() {
    let ouve = |ocupada_s: u64| {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&session_of_type(CORRIDA), 0);
        p.on_driver_said("mais detalhe", 100);
        assert_eq!(straight_after(&mut p, 100), [DETALHE]);
        p.set_conversation_duration(10_000, Duration::from_secs(ocupada_s));
        p.on_driver_said("repete", 10_000);
        straight_after(&mut p, 10_000 + ocupada_s * 1_000)
    };
    assert_eq!(ouve(10), [DETALHE]);
    assert_eq!(ouve(16), [""; 0]);
}

/// Pedido outra vez depois de a curva passar, o conselho já não é sobre a que vem a seguir.
#[test]
fn a_repeated_tip_does_not_call_a_corner_already_behind_the_next_one() {
    const A_SEGUIR: &str = "A seguir, curva 1: trava 15 metros mais cedo.";
    let (mut dada, mut pedida) = (false, false);
    let (_, ouvidas) = corre(CORRIDA, None, 2, |a, _, d, ts, _| {
        if !dada && d >= 250.0 {
            dada = true;
            let mut m = frase(Topic::Braking, Priority::Normal, ts);
            m.key = format!("{CORNER_KEY}1");
            m.text = A_SEGUIR.into();
            m.before_m = Some(621.0);
            a.arbiter.push(m, &DriverPrefs::default());
        }
        if !pedida && d >= 900.0 {
            pedida = true;
            a.on_driver_said("repete", ts);
        }
    });
    let textos: Vec<&str> = ouvidas.iter().map(|o| o.2.as_str()).collect();
    assert_eq!(textos, [A_SEGUIR, "Curva 1: trava 15 metros mais cedo."]);
}

/// Uma resposta que não cabe em reta nenhuma sai na mais comprida: a da meta, logo a seguir à
/// curva 3.
#[test]
fn a_reply_too_long_for_any_straight_goes_out_on_the_longest() {
    let (mut pedida, mut ts0) = (false, 0);
    let (_, ouvidas) = corre(CORRIDA, None, 3, |a, n, d, ts, _| {
        if n == 2 && !pedida && d >= 900.0 {
            (pedida, ts0) = (true, ts);
            a.set_recorded(Recorded::default().with_ms(|_| Some(40_000)));
            a.on_driver_said("mais detalhe", ts);
        }
    });
    let f = ouvidas.iter().find(|o| o.2 == DETALHE);
    let (d, ts, _) = f.unwrap_or_else(|| panic!("{ouvidas:?}"));
    assert!((3_000.0..3_700.0).contains(d), "{d}");
    assert!((20_000..60_000).contains(&(ts - ts0)), "{}", ts - ts0);
}

/// Pedido em corrida: muda o momento do conselho em corrida.
#[test]
fn asking_for_the_exit_in_a_race_changes_the_race() {
    let depois = |tipo: u8| {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&session_of_type(tipo), 0);
        assert_eq!(p.prefs().race_timing, CallTiming::BeforeCorner);
        let r = p.on_driver_said("diz-me à saída da curva", 100);
        assert_eq!(r.as_deref(), Some("Entendido, digo-te à saída da curva."));
        p.prefs().race_timing
    };
    assert_eq!(depois(CORRIDA), CallTiming::AfterCorner);
    assert_eq!(depois(TREINO), CallTiming::BeforeCorner);
}

/// Mais depressa do que na referência chega-se à travagem mais cedo: a frase precisa de mais espaço.
/// Também quando o jogo não diz como está o carro: pode já não travar no mesmo sítio.
#[test]
fn with_more_speed_than_the_reference_it_leaves_more_room() {
    // 2,6 s a 83 m/s são 217 m, e mais 25 m dos 300 ms: cabe desde os 379 m, à justa. Com mais
    // 400 ms, só até aos 345 m.
    let em = |a_mais: u16, sabe: bool| {
        let mut dada = false;
        let (_, ouvidas) = corre_a(CORRIDA, None, 2, a_mais, |a, _, d, ts, _| {
            if !dada && d >= 360.0 {
                dada = true;
                if sabe {
                    a.on_packet(&parse(&car_status(16, 2, 100.0, 1.0)).unwrap(), ts);
                    a.on_packet(&parse(&damage(0, 5.0)).unwrap(), ts);
                }
                a.arbiter.push(
                    frase(Topic::Fuel, Priority::Normal, ts),
                    &DriverPrefs::default(),
                );
            }
        });
        ouvidas.iter().find(|o| o.2 == FRASE).unwrap().0
    };
    let d = em(0, true);
    assert!((360.0..365.0).contains(&d), "{d}");
    for d in [em(HURRIED_KMH as u16 + 1, true), em(0, false)] {
        assert!((700.0..900.0).contains(&d), "{d}");
    }
}

/// "Levanta o pé" não se diz com um carro a menos de 1 s atrás, nem quando o jogo não diz onde andam
/// os outros carros. Num treino, a regra não existe.
#[test]
fn lifting_is_never_asked_with_a_car_close_behind() {
    let diz_em = |game: Game, corrida: bool, metros: f32| {
        let mut b = Luta::nova();
        b.p.set_source(Source {
            game,
            ..Source::default()
        });
        b.corrida = corrida;
        b.ate(10.0);
        // A 30 m/s, 20 m são 0,7 s.
        b.dar(&parse(&telemetry(108.0, 1.0, 0.0, 4, 0.0)).unwrap());
        b.outro = (-metros, 0.0);
        b.ate(12.0);
        let texto = "Levanta o pé antes da curva 8.";
        b.p.arbiter.push(
            Message::new(
                "bateria",
                Topic::Energy,
                Priority::Normal,
                texto,
                b.pc_ms,
                12_000,
            ),
            &DriverPrefs::default(),
        );
        b.ate(18.0);
        let com_ele = b.falas.iter().any(|f| f.texto == texto);
        b.outro = (-90.0, 0.0);
        b.ate(23.0);
        (com_ele, b.falas.iter().any(|f| f.texto == texto))
    };
    let diz = |corrida: bool, metros: f32| diz_em(Game::F1_25, corrida, metros);
    assert_eq!(diz(true, 20.0), (false, true));
    assert_eq!(diz(true, 45.0), (true, true), "longe");
    assert_eq!(diz(false, 20.0), (true, true), "treino");
    for jogo in [Game::IRacing, Game::Acc, Game::Lmu] {
        assert_eq!(diz_em(jogo, true, 45.0), (false, false), "{jogo:?}");
        assert_eq!(diz_em(jogo, false, 45.0), (true, true), "{jogo:?}");
    }
}

/// Um pião, ou o carro parado em pista: não há travagem à espera, e a resposta sai logo.
#[test]
fn a_stopped_car_gets_its_answer_at_once() {
    let (mut p, _) = corre(CORRIDA, None, 2, |_, _, _, _, _| ());
    // A 121 m da travagem da curva 1, onde "Dou-te mais detalhe." não cabe.
    let t0 = p.clock_ms;
    let ouve = |p: &mut Pipeline, t: u64| {
        let mut ditas = Vec::new();
        for b in [
            telemetry(0.0, 0.0, 0.0, 1, 0.0),
            lap_data(3, 500.0, (t - t0) as u32, 60_000),
        ] {
            ditas.extend(p.on_datagram(&b, t));
        }
        ditas.len()
    };
    for k in 1..300 {
        assert_eq!(ouve(&mut p, t0 + k * 20), 0);
    }
    p.on_driver_said("mais detalhe", t0 + 6_000);
    assert_eq!(ouve(&mut p, t0 + 6_000), 1);
}

/// Numa pista comprida, a reta onde a resposta cabe pode só voltar daqui a uma volta inteira: ela
/// ainda vale nessa altura.
#[test]
fn an_answer_lasts_at_least_a_whole_lap() {
    let vale = |volta_ms: u32| {
        let (mut p, _) = corre(CORRIDA, None, 2, |_, _, _, _, _| ());
        let mut referencia = p.coach.reference().unwrap().clone();
        referencia.set_official_time(volta_ms);
        assert!(p.coach.set_reference(referencia));
        p.on_driver_said("mais detalhe", 1_000_000);
        let m = &p.arbiter.pending()[0];
        m.expires_ms - m.created_ms
    };
    assert_eq!(vale(75_000), 90_000);
    assert_eq!(vale(138_000), 148_000);
}

/// "Trava mais tarde" cala-se com um carro logo à frente, também quando se pede outra vez.
#[test]
fn a_repeated_later_braking_still_waits_for_the_car_ahead() {
    const MAIS_TARDE: &str = "Curva 1: trava 15 metros mais tarde.";
    let mut b = Luta::nova();
    b.corrida = true;
    b.ate(10.0);
    b.dar(&parse(&telemetry(108.0, 1.0, 0.0, 4, 0.0)).unwrap());
    let mut m = Message::new(
        format!("{CORNER_KEY}1"),
        Topic::Braking,
        Priority::Normal,
        MAIS_TARDE,
        b.pc_ms,
        10_000,
    );
    m.later_m = Some(22.0);
    b.p.arbiter.push(m, &DriverPrefs::default());
    b.ate_dizer(MAIS_TARDE);
    // Aparece um carro 20 m à frente (0,7 s a 30 m/s).
    b.outro = (20.0, 0.0);
    b.ate(16.0);
    b.p.on_driver_said("repete", b.pc_ms);
    b.ate(22.0);
    assert_eq!(b.vezes(MAIS_TARDE).0, 1, "{:?}", b.falas);
    b.outro = (90.0, 0.0);
    b.ate(26.0);
    assert_eq!(b.vezes(MAIS_TARDE).0, 2, "{:?}", b.falas);
    // E à segunda repetição é igual.
    b.outro = (20.0, 0.0);
    b.p.on_driver_said("repete", b.pc_ms);
    b.ate(32.0);
    assert_eq!(b.vezes(MAIS_TARDE).0, 2, "{:?}", b.falas);
}

/// O pior caso das regras de corrida: 30 travagens e a fila cheia, com respostas que já esperaram o que
/// tinham a esperar e não cabem em reta nenhuma. O agente continua abaixo de 1 % de um núcleo com 600
/// pacotes por segundo (o orçamento de `examples/orcamento.rs`, onde não há corrida).
/// Lento em debug: corre no CI em release (`--ignored`).
#[test]
#[ignore]
fn a_late_reply_does_not_cost_more_than_the_budget() {
    const PISTA_M: f32 = 6_000.0;
    let curvas: Vec<_> = (0..30)
        .map(|i| (150.0 + 200.0 * i as f32, 120.0, 3, 40.0))
        .collect();
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut sessao = session_of_type(CORRIDA);
    sessao[33..35].copy_from_slice(&(PISTA_M as u16).to_le_bytes());
    p.on_datagram(&sessao, 0);
    p.on_datagram(&lights(b"LGOT"), 0);
    p.set_recorded(Recorded::default().with_ms(|_| Some(40_000)));
    let (mut now, mut last) = (0, 0);
    let (mut gasto, mut pacotes) = (Duration::ZERO, 0);
    for n in 1..=3 {
        let (volta, t) = lap_of(PISTA_M, n, &curvas, last, now);
        for (ts, b) in volta {
            if n > 1 {
                for i in 0..drivingai_engineer::arbiter::MAX_QUEUE {
                    let mut m = frase(Topic::Safety, Priority::High, ts).reply();
                    m.key = format!("r{i}");
                    m.created_ms = ts.saturating_sub(30_000);
                    p.arbiter.push(m, &DriverPrefs::default());
                }
                // A voz nunca está ocupada: decide-se em cada pacote.
                p.speaking_until_ms = 0;
            }
            let t = std::time::Instant::now();
            p.on_datagram(&b, ts);
            if n > 1 {
                gasto += t.elapsed();
                pacotes += 1;
            }
            now = ts;
        }
        last = t;
    }
    assert!(
        p.coach.braking_zones().len() >= 25,
        "{:?}",
        p.coach.braking_zones().len()
    );
    let us = gasto.as_secs_f64() * 1e6 / f64::from(pacotes);
    println!("{us:.2} µs por pacote");
    assert!(us < 1e4 / 600.0, "{us:.1} µs por pacote: passa de 1 %");
}
