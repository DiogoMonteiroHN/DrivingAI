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
    p.undo_until(3, 500.0, f32::NEG_INFINITY, 0);
    let depois = format!("{:?}", p.especialistas);
    assert_ne!(antes, depois, "o desgaste das voltas 4 e 5 já não conta");
}

/// Mudou de propósito no P4: uns pneus que não chegam ao fim do stint também são o essencial. As leituras
/// que podem esperar continuam caladas.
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
    assert_eq!(ditas[0], "Poupa os pneus, saídas suaves.");
    for t in &ditas {
        assert!(
            !t.contains("Os pneus estão bem")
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

/// Uma corrida em que o jogo diz o estado do carro a volta toda (4 vezes por segundo), e não só
/// na meta.
struct Continua {
    voltas: u8,
    /// Onde a app abre (volta, metros).
    abre: (u8, f32),
    /// Flashback: de onde e para onde (volta, metros).
    flashback: Option<((u8, f32), (u8, f32))>,
    /// Voltas com Safety Car, a gastar 40 % do normal.
    safety_car: std::ops::Range<u8>,
    /// O primeiro pacote de cada volta ainda traz a distância do fim da anterior.
    atrasada: bool,
}

/// Consumo de uma volta normal e folga à partida (inventados).
const KG: f32 = 2.0;
const FOLGA: f32 = 0.6;

impl Continua {
    fn gasto(&self, volta: u8) -> f32 {
        if self.safety_car.contains(&volta) {
            KG * 0.4
        } else {
            KG
        }
    }

    /// O depósito neste ponto da corrida.
    fn deposito(&self, volta: u8, d: f32) -> f32 {
        let antes: f32 = (1..volta).map(|v| self.gasto(v)).sum();
        let tudo: f32 = (1..=self.voltas).map(|v| self.gasto(v)).sum();
        tudo + FOLGA * KG - antes - self.gasto(volta) * d / LEN
    }

    /// (volta, voltas ditas, voltas que o depósito dá mesmo a ritmo normal).
    fn combustivel(&self) -> Vec<(u8, u32, f32)> {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        let (mut now, mut ditas) = (0u64, Vec::new());
        p.on_datagram(&race_session(self.voltas, 0, 0), now);
        p.on_datagram(&lights(b"LGOT"), now);
        let mut falta = self.flashback;
        let (mut volta, mut d) = self.abre;
        while volta <= self.voltas {
            while d < LEN {
                if let Some((de, para)) = falta
                    && volta == de.0
                    && d >= de.1
                {
                    falta = None;
                    (volta, d) = para;
                    now += 4_000;
                }
                let sc = u8::from(self.safety_car.contains(&volta));
                let sessao = race_session(self.voltas, 0, 0);
                let diz = if self.atrasada && volta > 1 && d == 0.0 {
                    LEN - 5.0
                } else {
                    d
                };
                for b in [
                    radio::com_safety_car(sessao, sc),
                    lap_data(volta, diz, (d * 12.5) as u32, 50_000 + u32::from(volta)),
                    car_status_fuel(16, volta, 100.0, 0.0, self.deposito(volta, d)),
                ] {
                    for dec in p.on_datagram(&b, now) {
                        let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
                        p.set_speech_duration(now, Duration::from_millis(1_500));
                        let dito = (1..=60u8)
                            .find(|&n| drivingai_engineer::StintCall::FuelLaps(n).text() == m.text);
                        if let Some(n) = dito {
                            ditas.push((volta, n.into(), self.deposito(volta, d) / KG));
                        }
                    }
                }
                d += 20.0;
                now += 250;
            }
            (volta, d) = (volta + 1, 0.0);
        }
        ditas
    }
}

const CONTINUA: Continua = Continua {
    voltas: 20,
    abre: (1, 0.0),
    flashback: None,
    safety_car: 0..0,
    atrasada: false,
};

/// "Tens combustível para mais N voltas." nunca promete mais do que há no depósito, aconteça o que
/// acontecer na corrida. (Desde o P4 diz o número verdadeiro, mesmo que faltem menos voltas.)
#[test]
fn the_fuel_number_is_never_more_than_what_is_in_the_tank() {
    let casos = [
        ("sem nada", CONTINUA),
        (
            "flashback a meio da volta 9",
            Continua {
                flashback: Some(((9, 3_900.0), (9, 3_500.0))),
                ..CONTINUA
            },
        ),
        (
            "flashback para o princípio da volta 9",
            Continua {
                flashback: Some(((9, 200.0), (9, 50.0))),
                ..CONTINUA
            },
        ),
        (
            "flashback da volta 10 para o fim da 9",
            Continua {
                flashback: Some(((10, 200.0), (9, 3_900.0))),
                ..CONTINUA
            },
        ),
        (
            "a app abre a meio da volta 9",
            Continua {
                abre: (9, 3_200.0),
                ..CONTINUA
            },
        ),
        (
            "a app abre nos últimos metros da volta 9",
            Continua {
                abre: (9, LEN - 40.0),
                ..CONTINUA
            },
        ),
        (
            "o jogo atrasa-se a repor a distância",
            Continua {
                atrasada: true,
                ..CONTINUA
            },
        ),
        (
            "Safety Car nas voltas 6 a 10",
            Continua {
                safety_car: 6..11,
                ..CONTINUA
            },
        ),
        (
            "Safety Car logo no início",
            Continua {
                safety_car: 2..7,
                ..CONTINUA
            },
        ),
    ];
    for (nome, c) in casos {
        let ditas = c.combustivel();
        assert!(!ditas.is_empty(), "{nome}: nunca fala do combustível");
        for (volta, n, ha) in &ditas {
            assert!(
                *n as f32 <= ha + 0.1,
                "{nome}, volta {volta}: diz {n}, há para {ha:.1}: {ditas:?}"
            );
            assert!(*n as f32 >= ha - 1.7, "{nome}: certo: {ditas:?}");
        }
    }
}
