//! Uma corrida inteira em bytes (números inventados): os pneus, a energia e o estratega
//! falam, poucas vezes e em nome próprio, e o engenheiro elogia uma volta boa.

use super::*;
use drivingai_engineer::Detail;

/// O que o jogo diz em cada volta, além da condução.
struct Volta {
    curvas: Corners,
    desgaste: f32,
    combustivel: f32,
    /// Tempo (ms) para o carro da frente e do de trás para nós.
    frente: u32,
    tras: u32,
}

/// Dá as voltas; devolve (volta, frase) e o pipeline.
fn corrida(tipo: Vec<u8>, prefs: DriverPrefs, voltas: &[Volta]) -> (Pipeline, Vec<(u8, String)>) {
    let mut p = Pipeline::new(LiveHub::new(), prefs, 25);
    let mut ditas = Vec::new();
    let (mut now, mut last) = (0u64, 0u32);
    p.on_datagram(&tipo, now);
    // Já em andamento: o plano da grelha não entra nesta conta.
    p.on_datagram(&lights(b"LGOT"), now);
    for (i, v) in voltas.iter().enumerate() {
        let n = i as u8 + 1;
        let (pacotes, t) = lap(n, &v.curvas, last, now);
        for (k, (ts, b)) in pacotes.iter().enumerate() {
            let mut dec = Vec::new();
            match parse(b) {
                Ok(Packet::LapData(mut l)) => {
                    for (c, (pos, delta)) in [(5, v.frente), (4, 0), (6, v.tras)].iter().enumerate()
                    {
                        l.cars[c].car_position = *pos;
                        l.cars[c].delta_to_car_in_front_ms = *delta;
                        l.cars[c].result_status = 2;
                        l.cars[c].driver_status = 4;
                    }
                    // Longe do piloto: o spotter não tem nada a dizer.
                    l.cars[1].lap_distance_m = l.cars[0].lap_distance_m + 250.0;
                    l.cars[2].lap_distance_m = l.cars[0].lap_distance_m - 250.0;
                    dec.extend(p.on_packet(&Packet::LapData(l), *ts));
                }
                Ok(pk) => dec.extend(p.on_packet(&pk, *ts)),
                Err(e) => panic!("{e:?}"),
            }
            if k % 30 == 0 {
                dec.extend(p.on_datagram(&car_damage(v.desgaste), *ts));
                let st = car_status_fuel(16, n, 100.0, 0.0, v.combustivel);
                dec.extend(p.on_datagram(&st, *ts));
            }
            for d in dec {
                let (Decision::Say(m) | Decision::Interrupt(m)) = d;
                p.set_speech_duration(*ts, Duration::from_millis(1_500));
                ditas.push((n, m.text));
            }
            now = *ts;
        }
        last = t + i as u32;
    }
    (p, ditas)
}

/// 14 voltas iguais, com 5 % de desgaste e 2 kg por volta, à justa de combustível.
fn voltas() -> Vec<Volta> {
    (0..14u8)
        .map(|i| Volta {
            curvas: TRACK,
            desgaste: 5.0 * f32::from(i),
            combustivel: 28.0 + 1.2 - 2.0 * f32::from(i),
            // O da frente está longe; o de trás aproxima-se a partir da volta 7.
            frente: 20_000,
            tras: if i < 6 {
                6_000
            } else {
                1_900 - 60 * u32::from(i)
            },
        })
        .collect()
}

#[test]
fn tyres_energy_and_strategist_speak_a_few_times_in_a_race() {
    let (p, ditas) = corrida(race_session(14, 0, 0), DriverPrefs::default(), &voltas());
    let quando = |parte: &str| -> Vec<u8> {
        ditas
            .iter()
            .filter(|d| d.1.contains(parte))
            .map(|d| d.0)
            .collect()
    };
    assert_eq!(quando("Poupa os pneus"), [4], "{ditas:?}");
    // 50 % ao começar a 11: a duas voltas do limite. O aviso dos 60 % (na 13) não repete.
    assert_eq!(quando("Pneus gastos"), [11], "{ditas:?}");
    // Sobra meia volta: à justa, de 4 em 4 voltas (a primeira medida é na 4, que já fala dos
    // pneus).
    assert_eq!(
        quando("Tens combustível para mais"),
        [5, 9, 13],
        "{ditas:?}"
    );
    let distancias = quando("do carro de trás.");
    assert!((1..=4).contains(&distancias.len()), "{ditas:?}");
    // Uma corrida calma: poucas frases destes três em 14 voltas.
    assert!(ditas.len() <= 12, "{ditas:?}");
    // Tudo gravado, e cada um em nome próprio na equipa.
    for (_, t) in &ditas {
        assert!(drivingai_engineer::speech::pieces(t).is_some(), "{t}");
    }
    let equipa = p.snapshot().team;
    for (id, texto) in [
        ("pneus", "Pneus gastos, estamos a perder aderência."),
        ("energia", "Tens combustível para mais"),
        ("estratega", "do carro de trás."),
    ] {
        let l = equipa
            .iter()
            .find(|l| l.id == id)
            .unwrap_or_else(|| panic!("{id}: {equipa:?}"));
        assert!(l.text.contains(texto), "{id}: {}", l.text);
    }
    // Outra corrida a seguir: os tetos e os pneus começam do zero.
    let mut p = p;
    p.on_datagram(&with_uid(race_session(14, 0, 0), 77), 3_600_000);
    p.on_datagram(&with_uid(lap_data(1, 10.0, 200, 0), 77), 3_600_020);
    assert_eq!(
        format!("{:?}", p.especialistas),
        format!("{:?}", crate::especialistas::Especialistas::default())
    );
}

#[test]
fn a_flashback_goes_through_to_the_specialists() {
    let (mut p, _) = corrida(
        race_session(14, 0, 0),
        DriverPrefs::default(),
        &voltas()[..5],
    );
    let antes = format!("{:?}", p.especialistas);
    p.undo_until(3, 500.0);
    let depois = format!("{:?}", p.especialistas);
    assert_ne!(antes, depois, "o desgaste das voltas 4 e 5 já não conta");
}

#[test]
fn only_the_essential_keeps_the_worn_tyres_warning() {
    let mut prefs = DriverPrefs::default();
    prefs.detail = Detail::Minimal;
    let (_, ditas) = corrida(race_session(14, 0, 0), prefs, &voltas());
    let ditas: Vec<&str> = ditas.iter().map(|d| d.1.as_str()).collect();
    assert!(
        ditas.contains(&"Pneus gastos, estamos a perder aderência."),
        "{ditas:?}"
    );
    for t in &ditas {
        assert!(
            !t.contains("Poupa os pneus")
                && !t.contains("Tens combustível")
                && !t.contains("Estás a"),
            "{ditas:?}"
        );
    }
}

#[test]
fn outside_a_race_they_stay_quiet() {
    // Treino livre (`m_sessionType` 1) com um número de voltas: os mesmos números, sem corrida.
    let mut treino = race_session(14, 0, 0);
    treino[35] = 1;
    let (_, ditas) = corrida(treino, DriverPrefs::default(), &voltas());
    for (_, t) in &ditas {
        assert!(
            !t.contains("Poupa os pneus")
                && !t.contains("Tens combustível")
                && !t.contains("do carro"),
            "{ditas:?}"
        );
    }
}

#[test]
fn a_better_lap_after_a_few_is_praised() {
    // As três primeiras mais lentas numa curva; a quarta é a melhor.
    let mut lenta = TRACK;
    lenta[1].1 = 150.0;
    let v: Vec<Volta> = [lenta, lenta, lenta, TRACK, TRACK]
        .into_iter()
        .map(|curvas| Volta {
            curvas,
            desgaste: 0.0,
            combustivel: 0.0,
            frente: 0,
            tras: 0,
        })
        .collect();
    let (_, ditas) = corrida(session(0, 30), DriverPrefs::default(), &v);
    let boas: Vec<u8> = ditas
        .iter()
        .filter(|d| d.1 == drivingai_engineer::praise::GOOD_LAP)
        .map(|d| d.0)
        .collect();
    assert_eq!(boas, [5], "logo a seguir à quarta: {ditas:?}");
}
