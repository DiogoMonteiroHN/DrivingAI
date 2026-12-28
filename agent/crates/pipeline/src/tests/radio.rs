//! O que o piloto ouve de facto: o agente inteiro com carros à volta, bandeiras e as durações
//! das frases gravadas. **Tudo inventado**: nenhum número vem de sessões reais.

use super::*;

/// O que se ouviu: quando (ms), a frase e se cortou a que estava a ser dita.
pub(super) type Fala = (u64, String, bool);

/// Duração (ms) das frases gravadas (a mais longa das 4 línguas, dos manifestos da voz). As do que uma curva
/// acabou de custar são as das curvas 1 a 3, até quatro décimas: [`super::corrida_inteira`] confere-as.
pub(super) fn dura(texto: &str) -> u64 {
    match texto {
        "Carro do lado esquerdo." => 1_083,
        "Carro do lado direito." => 1_135,
        "Três lado a lado." => 1_059,
        "Ainda lá está." => 681,
        "Livre." => 455,
        "Livre à esquerda." => 1_233,
        "Livre à direita." => 1_179,
        "Carro parado na pista, cuidado." => 1_597,
        "Bandeira vermelha, volta às boxes." => 2_058,
        t if t.ends_with(" Travaste tarde.") => 4_210,
        t if t.ends_with(" Travaste cedo.") => 4_200,
        t if t.ends_with(" Passaste devagar.") => 4_510,
        t if t.ends_with(" Aceleraste tarde.") => 4_560,
        t if t.contains(": mais ") => 2_600,
        _ => 1_900,
    }
}

/// Um carro em relação ao piloto: metros à frente (negativo: atrás), metros para a direita e
/// velocidade (m/s).
pub(super) type Carro = (f32, f32, f32);

/// Corre de 0 a `ate` ms, a 60 Hz: a velocidade do piloto, os carros à volta e os pacotes
/// extra (bandeiras) em cada momento.
pub(super) fn ouve(
    ate: u64,
    eu: impl Fn(u64) -> f32,
    carros: impl Fn(u64) -> Vec<Carro>,
    extra: &[(u64, Vec<u8>)],
) -> Vec<Fala> {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let (base_m, base_l) = two_cars(500.0, 0.0);
    let mut extra = extra.iter().peekable();
    let mut falas = Vec::new();
    for n in 0.. {
        let t = n * 1_000 / 60;
        if t > ate {
            return falas;
        }
        let (Packet::Motion(mut m), Packet::LapData(mut l)) = (base_m.clone(), base_l.clone())
        else {
            unreachable!();
        };
        m.cars[0].world_velocity = [eu(t), 0.0, 0.0];
        for (i, (x, z, v)) in carros(t).into_iter().enumerate() {
            let k = i + 1;
            m.cars[k] = m.cars[0];
            m.cars[k].world_position = [x, 0.0, z];
            m.cars[k].world_velocity = [v, 0.0, 0.0];
            l.cars[k] = l.cars[0];
            l.cars[k].lap_distance_m = 1_000.0 + x;
        }
        let mut dec = Vec::new();
        while let Some((_, b)) = extra.next_if(|e| e.0 <= t) {
            dec.extend(p.on_datagram(b, t));
        }
        for pk in [Packet::LapData(l), Packet::Motion(m)] {
            dec.extend(p.on_packet(&pk, t));
            for d in dec.drain(..) {
                let corta = matches!(d, Decision::Interrupt(_));
                let (Decision::Say(m) | Decision::Interrupt(m)) = d;
                p.set_speech_duration(t, Duration::from_millis(dura(&m.text)));
                falas.push((t, m.text, corta));
            }
        }
    }
    unreachable!()
}

fn textos(falas: &[Fala]) -> Vec<&str> {
    falas.iter().map(|f| f.1.as_str()).collect()
}

pub(super) fn vermelha() -> Vec<u8> {
    let mut b = header(3);
    b.extend(b"RDFL");
    b.resize(45, 0);
    b
}

/// O pacote de sessão com Safety Car (1), virtual (2) ou nenhum (0).
pub(super) fn com_safety_car(mut b: Vec<u8>, estado: u8) -> Vec<u8> {
    // Depois das 21 zonas dos comissários (48 + 21 × 5): `m_safetyCarStatus`.
    b[153] = estado;
    assert!(matches!(parse(&b), Ok(Packet::Session(s)) if s.safety_car_status == estado));
    b
}

pub(super) const LONGE: Carro = (500.0, 0.0, 50.0);

/// Um carro à roda de trás do piloto, a entrar e a sair do limite do "ao lado" (a zona cega):
/// o piloto ouve o aviso e depois ouve que ele ainda lá está, sem parar.
#[test]
fn a_car_hovering_at_the_rear_wheel_is_never_forgotten() {
    let onda = |t: u64| {
        let x = -5.8 + 0.6 * (t as f32 / 1_000.0 * std::f32::consts::TAU / 2.0).sin();
        vec![(x, 2.0, 50.0)]
    };
    let falas = ouve(60_000, |_| 50.0, onda, &[]);
    let mut antes = 0;
    for (t, ..) in &falas {
        assert!(t - antes <= 13_000, "calado de {antes} a {t}: {falas:?}");
        antes = *t;
    }
    assert!(60_000 - antes <= 13_000, "calado desde {antes}: {falas:?}");
    assert!(falas.len() <= 8, "sem martelar: {falas:?}");
    assert!(!textos(&falas).contains(&"Livre."), "{falas:?}");
}

/// O da esquerda sai e outro chega à direita logo a seguir: não são três lado a lado.
#[test]
fn three_wide_only_with_a_car_on_each_side() {
    let falas = ouve(
        4_000,
        |_| 50.0,
        |t| {
            vec![
                if t < 1_600 { (0.0, -2.0, 50.0) } else { LONGE },
                if t >= 1_750 { (0.0, 2.0, 50.0) } else { LONGE },
            ]
        },
        &[],
    );
    assert_eq!(
        textos(&falas),
        ["Carro do lado esquerdo.", "Carro do lado direito."],
        "{falas:?}"
    );
}

/// Três frases de segurança à frente na fila e um carro ao lado o tempo todo: o aviso espera
/// por elas, não se perde, e "Livre." nunca fala de um carro que não se anunciou.
#[test]
fn a_side_warning_waits_behind_other_safety_calls() {
    let carros = |t: u64| {
        vec![
            if (300..9_300).contains(&t) {
                (-1.0, 2.0, 50.0)
            } else if t < 300 {
                (-40.0, 2.0, 50.0)
            } else {
                (-20.0, 2.0, 50.0)
            },
            // Um carro parado mais à frente.
            (300.0, 0.0, 0.0),
        ]
    };
    let extra = [(0, vermelha()), (0, com_safety_car(session(0, 30), 1))];
    let falas = ouve(14_000, |_| 50.0, carros, &extra);
    let quando = |x: &str| falas.iter().find(|f| f.1 == x).map(|f| f.0);
    let aviso = quando("Carro do lado direito.").unwrap_or_else(|| panic!("perdido: {falas:?}"));
    assert!((300..9_300).contains(&aviso), "{falas:?}");
    if let Some(livre) = quando("Livre.") {
        assert!(aviso < livre, "{falas:?}");
    }
    // As outras também se ouvem.
    assert!(quando("Bandeira vermelha, volta às boxes.").is_some());
    assert!(quando("Safety Car.").is_some(), "{falas:?}");
}

/// À volta dos 40 km/h com um carro ao lado: um aviso inteiro, sem se cortar a si próprio.
#[test]
fn around_the_minimum_speed_the_warning_does_not_stutter() {
    let falas = ouve(
        4_000,
        |t| 11.0 + 0.1 * (t as f32 / 1_000.0 * std::f32::consts::TAU * 3.0).sin(),
        |_| vec![(0.0, -2.0, 11.0)],
        &[],
    );
    assert_eq!(textos(&falas), ["Carro do lado esquerdo."], "{falas:?}");
}

/// Três lado a lado; a esquerda fica livre e logo a seguir a direita, com uma bandeira a ser
/// dita: o piloto fica a saber que já não tem ninguém.
#[test]
fn both_sides_clearing_behind_a_flag_is_still_told() {
    let falas = ouve(
        12_000,
        |_| 50.0,
        |t| {
            vec![
                if t < 4_000 {
                    (-2.0, -2.0, 50.0)
                } else {
                    (-30.0, -2.0, 50.0)
                },
                if t < 4_350 {
                    (-2.0, 2.0, 50.0)
                } else {
                    (-30.0, 2.0, 50.0)
                },
            ]
        },
        &[(4_100, vermelha())],
    );
    assert_eq!(
        textos(&falas),
        [
            "Três lado a lado.",
            "Bandeira vermelha, volta às boxes.",
            "Livre."
        ],
        "{falas:?}"
    );
}

/// Um aviso cortado antes de se ouvir o lado não conta como dado.
#[test]
fn a_warning_cut_short_does_not_count_as_heard() {
    let falas = ouve(
        6_000,
        |_| 50.0,
        |t| {
            vec![
                // Sai aos 500 ms e volta aos 2 s, 4 s ao lado.
                if !(500..2_000).contains(&t) {
                    (-3.0, -2.0, 50.0)
                } else {
                    (-20.0, -2.0, 50.0)
                },
                if (600..1_500).contains(&t) {
                    (2.0, 2.0, 50.0)
                } else {
                    (40.0, 2.0, 50.0)
                },
            ]
        },
        &[],
    );
    let voltou = falas.iter().find(|f| f.0 >= 2_000);
    assert_eq!(
        voltou.map(|f| f.1.as_str()),
        Some("Carro do lado esquerdo."),
        "{falas:?}"
    );
    assert!(voltou.unwrap().0 <= 2_400, "{falas:?}");
}

/// "Livre." só com lugar para mudar de linha: nunca com o carro colado ao para-choques.
#[test]
fn clear_is_never_said_with_a_car_on_the_bumper() {
    let falas = ouve(
        20_000,
        |_| 50.0,
        |t| {
            vec![match t {
                0..4_000 => (-3.0, 2.0, 50.0),
                4_000..14_000 => (-5.7, 2.0, 50.0),
                _ => (-9.0, 2.0, 50.0),
            }]
        },
        &[],
    );
    let livre = falas.iter().find(|f| f.1 == "Livre.");
    assert!(livre.is_some_and(|f| f.0 >= 14_000), "{falas:?}");
}

/// Corrida já na volta 3, a ouvir as distâncias. `tras(t)`: a que distância está o carro de
/// trás na pista (m, negativo é atrás) e se já passou para a frente do piloto.
fn com_carro_atras(tras: impl Fn(u64) -> (f32, bool), extra: &[(u64, Vec<u8>)]) -> Vec<Fala> {
    com_carro_atras_a(tras, |_| 800, extra)
}

/// O mesmo, com o tempo (ms) a que o jogo o dá.
pub(super) fn com_carro_atras_a(
    tras: impl Fn(u64) -> (f32, bool),
    tempo: impl Fn(u64) -> u32,
    extra: &[(u64, Vec<u8>)],
) -> Vec<Fala> {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&race_session(20, 0, 0), 0);
    p.on_datagram(&lights(b"LGOT"), 0);
    let mut falas = Vec::new();
    let mut extra = extra.iter().peekable();
    let inicio = 100_000u64;
    for (volta, t0) in [(2u8, inicio - 20), (3, inicio)] {
        for n in 0.. {
            let t = n * 20;
            if t > if volta == 2 { 0 } else { 15_000 } {
                break;
            }
            let (Packet::Motion(mut m), Packet::LapData(mut l)) = two_cars(-300.0, 2.0) else {
                unreachable!();
            };
            let (x, passou) = tras(t);
            m.cars[1].world_position = [x, 0.0, 2.0];
            let d = t as f32 * 0.05;
            for (k, c) in l.cars.iter_mut().take(2).enumerate() {
                c.current_lap_num = volta;
                c.current_lap_time_ms = t as u32;
                c.car_position = if (k == 0) == passou { 6 } else { 5 };
                c.delta_to_car_in_front_ms = if k == 1 { tempo(t) } else { 0 };
                c.lap_distance_m = if k == 0 { d } else { d + x };
            }
            let status = car_status_fuel(16, volta, 100.0, 0.0, 0.0);
            let mut dec = Vec::new();
            while let Some((_, b)) = extra.next_if(|e| volta == 3 && e.0 <= t) {
                dec.extend(p.on_datagram(b, t0 + t));
            }
            for pk in [
                Packet::LapData(l),
                Packet::Motion(m),
                parse(&status).unwrap(),
            ] {
                dec.extend(p.on_packet(&pk, t0 + t));
                for d in dec.drain(..) {
                    let corta = matches!(d, Decision::Interrupt(_));
                    let (Decision::Say(m) | Decision::Interrupt(m)) = d;
                    p.set_speech_duration(t0 + t, Duration::from_millis(dura(&m.text)));
                    falas.push((t, m.text, corta));
                }
            }
        }
    }
    falas
}

pub(super) const OITO: &str = "Estás a oito décimas do carro de trás.";

/// Uma distância só vale no momento: cortada pelo próprio carro de que fala, não volta.
#[test]
fn a_gap_cut_by_the_car_it_talks_about_is_not_said_again() {
    let falas = com_carro_atras(
        |t| match t {
            0..1_000 => (-40.0, false),
            1_000..3_000 => (-1.0, false),
            _ => (40.0, true),
        },
        &[],
    );
    assert_eq!(
        textos(&falas),
        [OITO, "Carro do lado direito."],
        "{falas:?}"
    );
}

/// Nem se diz pela primeira vez quando a posição já mudou, ou com esse carro já ao lado.
#[test]
fn a_gap_that_is_no_longer_true_is_never_said() {
    // Sem nada pelo caminho, diz-se (a espera depois da bandeira acaba aos 6 s).
    let extra = [(0, vermelha())];
    let falas = com_carro_atras(|_| (-40.0, false), &extra);
    assert_eq!(textos(&falas)[1..], [OITO], "{falas:?}");
    let falas = com_carro_atras(
        |t| {
            if t < 3_000 {
                (-40.0, false)
            } else {
                (40.0, true)
            }
        },
        &extra,
    );
    assert!(!textos(&falas).contains(&OITO), "passou: {falas:?}");
    let falas = com_carro_atras(
        |t| match t {
            3_000..4_000 => (-1.0, false),
            _ => (-20.0, false),
        },
        &extra,
    );
    assert!(!textos(&falas).contains(&OITO), "esteve ao lado: {falas:?}");
    // O Safety Car saiu enquanto esperava: os carros vão juntar-se.
    let falas = com_carro_atras(
        |_| (-40.0, false),
        &[
            (500, com_safety_car(race_session(20, 0, 0), 1)),
            (0, vermelha()),
        ]
        .into_iter()
        .rev()
        .collect::<Vec<_>>(),
    );
    assert!(textos(&falas).contains(&"Safety Car."), "{falas:?}");
    assert!(!textos(&falas).contains(&OITO), "{falas:?}");
}

/// Volta 1 boa, volta 2 a travar cedo numa curva, volta 3: o que se ouve (metros, frase).
/// `lado`: onde há um carro ao lado nesta volta; `extra`: um pacote a meio dela.
fn terceira_volta(
    prefs: DriverPrefs,
    curva: usize,
    lado: std::ops::Range<f32>,
    extra: Option<(f32, Vec<u8>)>,
) -> (Pipeline, Vec<(f32, String)>) {
    let mut p = Pipeline::new(LiveHub::new(), prefs, 25);
    p.on_datagram(&session(0, 30), 0);
    let mut cedo = TRACK;
    cedo[curva].3 = 22.0;
    let (mut now, mut last, mut d) = (0u64, 0u32, 0.0f32);
    let mut extra = extra;
    let mut falas = Vec::new();
    for (n, c) in [(1u8, TRACK), (2, cedo), (3, TRACK)] {
        let (pacotes, t) = lap(n, &c, last, now);
        for (ts, b) in pacotes {
            if let Some(x) = dist_of(&b) {
                d = x;
            }
            let mut pk = parse(&b).unwrap();
            if let Packet::Motion(m) = &mut pk {
                for (k, x) in [
                    0.0,
                    if n == 3 && lado.contains(&d) {
                        -1.0
                    } else {
                        -90.0
                    },
                ]
                .into_iter()
                .enumerate()
                {
                    m.cars[k].world_position = [x, 0.0, 2.0 * k as f32];
                    m.cars[k].world_velocity = [50.0, 0.0, 0.0];
                    m.cars[k].forward_dir = [1.0, 0.0, 0.0];
                    m.cars[k].right_dir = [0.0, 0.0, 1.0];
                }
            }
            if let Packet::LapData(l) = &mut pk {
                for c in l.cars.iter_mut().take(2) {
                    (c.result_status, c.driver_status) = (2, 4);
                }
                l.cars[1].lap_distance_m = l.cars[0].lap_distance_m - 1.0;
            }
            let mut dec = Vec::new();
            if n == 3 && extra.as_ref().is_some_and(|e| d >= e.0) {
                dec.extend(p.on_datagram(&extra.take().unwrap().1, ts));
            }
            dec.extend(p.on_packet(&pk, ts));
            for x in dec {
                let (Decision::Say(m) | Decision::Interrupt(m)) = x;
                p.set_speech_duration(ts, Duration::from_millis(dura(&m.text)));
                if n == 3 {
                    falas.push((d, m.text));
                }
            }
            now = ts;
        }
        last = t + u32::from(n);
    }
    (p, falas)
}

/// "A seguir, curva 2: …" só se diz antes da curva 2 e a tempo de a fazer, mesmo que uma frase
/// de segurança a corte ou a faça esperar.
#[test]
fn a_tip_for_the_next_corner_is_never_said_after_it() {
    let mut antes = DriverPrefs::default();
    antes.timing = drivingai_engineer::CallTiming::BeforeCorner;
    let trava = TRACK[1].0 - 200.0;
    let dicas = |lado, extra| -> Vec<f32> {
        let (_, falas) = terceira_volta(antes.clone(), 1, lado, extra);
        falas
            .iter()
            .filter(|f| f.1.starts_with("A seguir, curva 2"))
            .map(|f| f.0)
            .collect()
    };
    let livre = dicas(0.0..0.0, None);
    assert_eq!(livre.len(), 1, "{livre:?}");
    let d = livre[0];
    assert!(d < trava, "{d}");
    // Com Safety Car anda-se devagar: não se diz.
    let sc = com_safety_car(race_session(20, 0, 0), 1);
    assert_eq!(dicas(0.0..0.0, Some((d - 200.0, sc))), [0.0; 0]);
    // Cortada por um carro ao lado, e à espera do fim de uma bandeira.
    for v in [
        dicas(d + 30.0..d + 200.0, None),
        dicas(0.0..0.0, Some((d - 20.0, vermelha()))),
    ] {
        assert!(v.iter().all(|&x| x < trava), "trava em {trava}: {v:?}");
    }
}

/// O que se corta e se repete é a mesma frase: uma vez na transcrição e nas contas.
#[test]
fn a_repeated_phrase_counts_once() {
    let mut ditas = Vec::new();
    for lado in [0.0..0.0, 0.0..4_000.0] {
        // Na volta 2 o piloto trava cedo na curva 1; aqui interessa o conselho dessa volta.
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&session(0, 30), 0);
        let mut cedo = TRACK;
        cedo[0].3 = 22.0;
        let (mut now, mut last) = (0u64, 0u32);
        let (mut vezes, mut corta) = (0, None);
        for (n, c) in [(1u8, TRACK), (2, cedo)] {
            let (pacotes, t) = lap(n, &c, last, now);
            for (ts, b) in pacotes {
                let dec = p.on_datagram(&b, ts);
                if corta.is_some_and(|q| ts >= q) && !lado.is_empty() {
                    corta = None;
                    let m = Message::new(
                        "spotter.teste",
                        Topic::Safety,
                        Priority::Critical,
                        "Carro parado na pista, cuidado.",
                        ts,
                        3_000,
                    );
                    p.arbiter.push(m, &DriverPrefs::default());
                }
                for x in dec {
                    let (Decision::Say(m) | Decision::Interrupt(m)) = x;
                    p.set_speech_duration(ts, Duration::from_millis(dura(&m.text)));
                    if m.text.starts_with("Curva 1:") {
                        vezes += 1;
                        corta = (vezes == 1).then_some(ts + 500);
                    }
                }
                now = ts;
            }
            last = t + u32::from(n);
        }
        ditas.push(vezes);
        let t = p.transcript();
        let dicas = t.iter().filter(|t| t.starts_with("Curva 1:")).count();
        assert_eq!(dicas, 1, "{t:?}");
        let travagem = p.usage().said_count(Topic::Braking);
        assert_eq!(travagem, 1, "cada conselho conta uma vez");
    }
    assert_eq!(ditas, [1, 2], "a cortada diz-se outra vez");
}

/// Entrega pacotes a horas certas e avança o relógio de 20 em 20 ms.
fn a_horas(pacotes: &[(u64, Packet)], ate: u64) -> Vec<Fala> {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let mut falas = Vec::new();
    let mut pacotes = pacotes.iter().peekable();
    let (relogio, _) = two_cars(500.0, 0.0);
    for t in (0..ate).step_by(20) {
        let mut dec = Vec::new();
        while let Some((_, pk)) = pacotes.next_if(|e| e.0 <= t) {
            dec.extend(p.on_packet(pk, t));
        }
        dec.extend(p.on_packet(&relogio, t));
        for d in dec {
            let corta = matches!(d, Decision::Interrupt(_));
            let (Decision::Say(m) | Decision::Interrupt(m)) = d;
            p.set_speech_duration(t, Duration::from_millis(dura(&m.text)));
            falas.push((t, m.text, corta));
        }
    }
    falas
}

/// "Pista livre." que ainda espera não se diz se a amarela voltou; diz-se quando acabar.
#[test]
fn track_clear_is_not_said_with_the_yellow_back() {
    let (_, Packet::LapData(base)) = two_cars(500.0, 0.0) else {
        unreachable!();
    };
    let setor = |s: u8, d: f32| {
        let mut l = base.clone();
        (l.cars[0].sector, l.cars[0].lap_distance_m) = (s, d);
        Packet::LapData(l)
    };
    let zonas = |amarela: bool| {
        let mut b = session(0, 30);
        // Uma zona de comissários, a partir de meio da volta.
        b[47] = 1;
        b[48..52].copy_from_slice(&0.5f32.to_le_bytes());
        b[52] = if amarela { 3 } else { 1 };
        parse(&b).unwrap()
    };
    let falas = a_horas(
        &[
            (0, setor(0, LEN * 0.3 - 5.0)),
            (100, setor(1, LEN * 0.3)),
            (200, setor(1, LEN * 0.7 - 5.0)),
            (300, setor(2, LEN * 0.7)),
            (1_000, zonas(true)),
            // Acaba e volta antes de haver vez para o dizer.
            (3_000, zonas(false)),
            (4_000, zonas(true)),
            (9_000, zonas(false)),
        ],
        15_000,
    );
    assert_eq!(
        textos(&falas),
        ["Bandeira amarela no setor dois.", "Pista livre."],
        "{falas:?}"
    );
    assert!(falas[1].0 >= 9_000, "{falas:?}");
}

/// "Pista livre." que caducou com a voz ocupada ainda faz falta: o piloto continua a pensar que há
/// amarela. Diz-se assim que houver vez, uma vez. Com bandeira vermelha pelo meio, não: já não é verdade.
#[test]
fn track_clear_is_said_even_if_it_had_to_wait() {
    let zonas = |amarela: bool| {
        let mut b = session(0, 30);
        b[47] = 1;
        b[48..52].copy_from_slice(&0.5f32.to_le_bytes());
        b[52] = if amarela { 3 } else { 1 };
        parse(&b).unwrap()
    };
    let (_, Packet::LapData(base)) = two_cars(500.0, 0.0) else {
        unreachable!();
    };
    let setor = |s: u8, d: f32| {
        let mut l = base.clone();
        (l.cars[0].sector, l.cars[0].lap_distance_m) = (s, d);
        Packet::LapData(l)
    };
    let livre = |com_vermelha: bool| {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        p.on_datagram(&session(0, 30), 0);
        let mut falas = Vec::new();
        for t in (0..30_000u64).step_by(20) {
            let mut dec = Vec::new();
            match t {
                0 => dec.extend(p.on_packet(&setor(0, LEN * 0.3 - 5.0), t)),
                100 => dec.extend(p.on_packet(&setor(1, LEN * 0.3), t)),
                200 => dec.extend(p.on_packet(&setor(1, LEN * 0.7 - 5.0), t)),
                300 => dec.extend(p.on_packet(&setor(2, LEN * 0.7), t)),
                5_020 if com_vermelha => dec.extend(p.on_datagram(&vermelha(), t)),
                _ if t >= 1_000 && t % 500 == 0 => dec.extend(p.on_packet(&zonas(t < 4_000), t)),
                _ if t > 300 => dec.extend(p.on_packet(&setor(2, LEN * 0.7), t)),
                _ => {}
            }
            // A voz está ocupada dos 3,9 s aos 12 s.
            if (3_900..12_000).contains(&t) {
                p.speaking_until_ms = 12_000;
            }
            for d in dec {
                let (Decision::Say(m) | Decision::Interrupt(m)) = d;
                falas.push((t, m.text));
            }
        }
        let paragem = falas
            .iter()
            .filter(|f| f.1.starts_with("Bandeira vermelha"));
        assert_eq!(paragem.count(), usize::from(com_vermelha), "{falas:?}");
        falas
            .into_iter()
            .filter(|f| f.1 == "Pista livre.")
            .map(|f| f.0)
            .collect::<Vec<_>>()
    };
    let ditas = livre(false);
    assert_eq!(ditas.len(), 1, "{ditas:?}");
    assert!((12_000..15_000).contains(&ditas[0]), "{ditas:?}");
    assert_eq!(livre(true), [0u64; 0]);
}

/// A bandeira azul que já se apagou não se diz; a seguinte diz-se.
#[test]
fn a_blue_flag_that_is_gone_is_not_said() {
    let azul = |acesa: bool| {
        let Packet::CarStatus(mut c) = parse(&car_status_fuel(16, 1, 100.0, 0.0, 50.0)).unwrap()
        else {
            unreachable!();
        };
        c.cars[0].vehicle_fia_flags = if acesa { 2 } else { 0 };
        Packet::CarStatus(c)
    };
    let falas = a_horas(
        &[
            (0, parse(&vermelha()).unwrap()),
            (500, azul(true)),
            (2_500, azul(false)),
            (8_000, azul(true)),
        ],
        12_000,
    );
    assert_eq!(
        textos(&falas),
        [
            "Bandeira vermelha, volta às boxes.",
            "Bandeira azul, deixa passar."
        ],
        "{falas:?}"
    );
    assert!(falas[1].0 >= 8_000, "{falas:?}");
}

/// Carregar e largar o botão durante um aviso não o dá por acabado: a bandeira espera.
#[test]
fn the_talk_button_does_not_let_a_flag_cut_a_warning() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 30), 0);
    let (mot, laps) = two_cars(0.0, 2.0);
    let mut falas = Vec::new();
    for t in (0..4_000).step_by(20) {
        let mut dec = Vec::new();
        match t {
            400 => p.on_talk(PttEvent::TalkStart, t),
            600 => p.on_talk(PttEvent::TalkEnd { held_ms: 200 }, t),
            620 => dec.extend(p.on_datagram(&vermelha(), t)),
            _ => {}
        }
        dec.extend(p.on_packet(&laps, t));
        dec.extend(p.on_packet(&mot, t));
        for d in dec {
            let corta = matches!(d, Decision::Interrupt(_));
            let (Decision::Say(m) | Decision::Interrupt(m)) = d;
            p.set_speech_duration(t, Duration::from_millis(dura(&m.text)));
            falas.push((t, m.text, corta));
        }
    }
    assert_eq!(
        textos(&falas),
        [
            "Carro do lado direito.",
            "Bandeira vermelha, volta às boxes."
        ],
        "{falas:?}"
    );
    assert!(!falas[1].2, "não corta: {falas:?}");
}
