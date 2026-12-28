//! Danos, chuva, penalizações, setup e o resto do que se pergunta, com o agente todo: o que se responde é o que o
//! jogo disse agora, e o que ele não disse diz-se que não se sabe. O que cada frase quer dizer está nos testes do
//! `voice_request`, e o texto das respostas nos do `answers`. **Tudo sintético.**

use super::meta::historico;
use super::mudancas::Ensaio;
use super::*;
use drivingai_engineer::Lingua::{self, EnGb, EsEs, PtBr, PtPt};
use drivingai_engineer::Question;
use drivingai_engineer::car_health::{FRONT_WING, WING_PCT};
use drivingai_engineer::race_follow::SC_PIT;
use drivingai_engineer::speech::corrida::{OVERTAKE, OVERTAKE_FECHADO, VER_PAINEL};
use drivingai_engineer::steward::{LIMITS, PENALTY_5S};
use drivingai_engineer::voice_request::{NOT_UNDERSTOOD, Subject, VoiceRequest, interpret};
use drivingai_telemetry_f1::{Ambiente, Piso, WeatherForecast};

const SEM_DADO: &str = "O jogo não me dá esse dado.";

/// Uma pergunta de cada assunto, pela ordem de [`Subject::ALL`].
const PERGUNTAS: [&str; 26] = [
    "Como está o meu ritmo?",
    "Tenho danos?",
    "Como está o motor?",
    "Vai chover?",
    "Tenho alguma penalização?",
    "Quantos avisos de limites de pista tenho?",
    "Se parar agora, em que lugar saio?",
    "Qual é a temperatura da pista?",
    "Como está a pista?",
    "Como estão os travões?",
    "Quanto fiz no primeiro setor?",
    "Quem tem a volta mais rápida?",
    "Que pneus tenho?",
    "Que pneus devo pôr na paragem?",
    "Quanta asa tenho?",
    "Tenho Overtake?",
    "Em que modo de energia estou?",
    "Há Safety Car?",
    "Há Safety Car, paro?",
    "Como estamos?",
    "Em que mudança faço a curva?",
    "Como está a repartição de travagem?",
    "Quanto diferencial tenho?",
    "O da frente já parou?",
    "Estás a ouvir-me?",
    "O undercut funciona?",
];

/// O que se ouve e o que se vê.
fn pede(e: &mut Ensaio, texto: &str) -> (String, String) {
    let diz = e.p.on_driver_said(texto, e.now).expect("há resposta");
    (diz, e.p.ultima_resposta().unwrap_or_default().to_string())
}

fn ve(e: &mut Ensaio, texto: &str) -> String {
    let (diz, ecra) = pede(e, texto);
    assert_eq!(diz, VER_PAINEL, "{texto}: {ecra}");
    ecra
}

/// Uma corrida aos `d` metros da volta `volta`.
fn em(volta: u8, d: f32, muda: impl FnOnce(&mut Ensaio)) -> Ensaio {
    let mut e = Ensaio::corrida();
    muda(&mut e);
    e.voltas(1..=volta - 1, &TRACK);
    e.troco(volta, &TRACK, 0.0..d, |_, _| ());
    e
}

/// Mais um pacote, mudado, sem o carro andar.
fn manda(e: &mut Ensaio, b: Vec<u8>, muda: impl Fn(&mut Packet)) {
    e.now += 20;
    let s = e.volta_s + 90.0;
    e.dar(0, 0.0, s, b, muda);
}

fn sessao(e: &mut Ensaio, muda: impl Fn(&mut drivingai_telemetry_f1::PacketSession)) {
    let mut b = session_of_type(15);
    b[32] = 20;
    manda(e, b, |pk| {
        let Packet::Session(s) = pk else {
            unreachable!()
        };
        muda(s);
    });
}

/// O pacote das voltas, com o piloto em 5.º e um carro em cada lugar até ao 8.º. Duas vezes: as penalizações só
/// contam assim.
fn voltas(e: &mut Ensaio, volta: u8, muda: impl Fn(&mut [drivingai_telemetry_f1::LapData])) {
    for _ in 0..2 {
        manda(e, lap_data(volta, 2_000.0, 40_000, 83_456), |pk| {
            let Packet::LapData(l) = pk else {
                unreachable!()
            };
            for (i, c) in l.cars.iter_mut().take(8).enumerate() {
                (c.result_status, c.driver_status) = (2, 4);
                c.car_position = [5, 1, 2, 3, 4, 6, 7, 8][i];
            }
            muda(&mut l.cars);
        });
    }
}

fn amostra(min: u8, tempo: u8, pct: u8) -> WeatherForecast {
    WeatherForecast {
        session_type: 15,
        time_offset_min: min,
        weather: tempo,
        track_temperature: 30,
        track_temperature_change: 0,
        air_temperature: 22,
        air_temperature_change: 0,
        rain_percentage: pct,
    }
}

/// Cada assunto tem a sua chave, e a resposta de um nunca aparece no lugar da de outro.
#[test]
fn every_subject_has_its_own_answer() {
    let mut chaves = std::collections::BTreeSet::new();
    for (t, s) in PERGUNTAS.iter().zip(Subject::ALL) {
        assert_eq!(
            interpret(t, PtPt),
            VoiceRequest::Ask(Question::Other(s)),
            "{t}"
        );
        let mut e = em(2, 300.0, |_| ());
        pede(&mut e, t);
        let fila = e.p.arbiter.pending().iter();
        let k = fila.map(|m| &m.key).find(|k| k.starts_with("voice_reply"));
        let k = k.unwrap_or_else(|| panic!("{t}: sem resposta"));
        assert!(chaves.insert(k.clone()), "{t}: {k}");
        assert_eq!(e.p.pergunta_da_chave(k), Some(Question::Other(s)));
    }
}

/// Antes de o jogo dizer alguma coisa, com outro jogo, ou a ver outro carro: nada do que se responde é um facto.
#[test]
fn what_the_game_did_not_say_is_never_a_fact() {
    fn vazio(_: &mut Ensaio) {}
    fn outro_jogo(e: &mut Ensaio) {
        e.p.set_source(Source {
            game: Game::IRacing,
            ..Source::default()
        });
        // Os zeros dos pacotes traduzidos não são "sem danos" nem "sem penalizações".
        voltas(e, 1, |_| ());
        manda(e, damage(0, 0.0), |_| ());
        sessao(e, |_| ());
    }
    fn a_assistir(e: &mut Ensaio) {
        voltas(e, 1, |_| ());
        manda(e, damage(0, 0.0), |_| ());
        sessao(e, |s| s.is_spectating = true);
    }
    type Caso = (&'static str, fn(&mut Ensaio));
    let casos: [Caso; 3] = [
        ("vazio", vazio),
        ("outro jogo", outro_jogo),
        ("a assistir", a_assistir),
    ];
    let nunca = [
        "sem ",
        "não está a",
        "disponível",
        "não há safety",
        "%",
        "°c",
    ];
    for (nome, prepara) in casos {
        let mut e = Ensaio::novo(15);
        prepara(&mut e);
        for (t, s) in PERGUNTAS.iter().zip(Subject::ALL) {
            if nome == "vazio"
                && matches!(
                    s,
                    Subject::Rain
                        | Subject::Track
                        | Subject::TrackTemp
                        | Subject::SafetyCar
                        | Subject::StopNow
                )
            {
                continue; // O ensaio já mandou um pacote de sessão.
            }
            let (_, ecra) = pede(&mut e, t);
            assert!(!ecra.is_empty(), "{nome}: {t}");
            let ecra = ecra.to_lowercase();
            assert!(
                !nunca.iter().any(|n| ecra.contains(n)),
                "{nome}: {t} {ecra}"
            );
        }
        assert_eq!(ve(&mut e, "Tenho danos?"), SEM_DADO, "{nome}");
        assert_eq!(ve(&mut e, "Tenho alguma penalização?"), SEM_DADO, "{nome}");
    }
}

#[test]
fn damage_is_said_only_when_the_engineer_would_say_it() {
    let com = |asa: u8, travoes: u8| {
        em(2, 1_000.0, |e| {
            (e.cena.asa, e.cena.travoes) = (asa, travoes)
        })
    };
    let t = "Como está a asa da frente?";
    let (diz, ecra) = pede(&mut com(WING_PCT, 0), t);
    assert_eq!(diz, FRONT_WING);
    assert!(ecra.contains(&format!("{WING_PCT} % (esquerda)")), "{ecra}");
    let pouco = ve(&mut com(WING_PCT - 1, 0), t);
    assert!(pouco.starts_with("Dano na asa da frente"), "{pouco}");
    let nada = ve(&mut com(0, 0), t);
    assert_eq!(nada, "Sem danos na asa da frente nem no resto do carro.");
    let outro = ve(&mut com(0, 14), t);
    assert_eq!(
        outro,
        "Sem danos na asa da frente. Outros danos: travões 14 %."
    );
    // Uma percentagem impossível estraga o pacote todo.
    assert_eq!(ve(&mut com(0, 201), t), SEM_DADO);
}

/// A chuva é a da previsão do jogo para esta sessão, e "sem chuva prevista" só com previsão.
#[test]
fn rain_comes_from_the_forecast_of_this_session() {
    let com = |tempo: u8, previsao: &[WeatherForecast]| {
        let mut e = em(2, 1_000.0, |_| ());
        let previsao = previsao.to_vec();
        sessao(&mut e, move |s| {
            s.weather = tempo;
            s.weather_forecast.clone_from(&previsao);
        });
        pede(&mut e, "Vai chover?")
    };
    let seco = [amostra(0, 0, 0), amostra(15, 1, 5), amostra(30, 2, 20)];
    assert_eq!(
        com(0, &seco),
        (
            VER_PAINEL.into(),
            "Sem chuva prevista nos próximos 30 minutos (até 20 % de probabilidade).".into()
        )
    );
    assert_eq!(
        com(0, &[amostra(5, 1, 0), amostra(15, 3, 60)]),
        (
            "Chuva dentro de 15 minutos.".into(),
            "Chuva prevista daqui a 15 min (60 % de probabilidade).".into()
        )
    );
    assert_eq!(
        com(0, &[amostra(5, 1, 0), amostra(45, 3, 60)]).0,
        VER_PAINEL
    );
    // A da sessão seguinte não é a desta.
    let mut outra = amostra(10, 4, 90);
    outra.session_type = 16;
    let sem = "Não está a chover. O jogo não deu a previsão.";
    assert_eq!(com(0, &[outra]).1, sem);
    assert_eq!(com(0, &[]).1, sem);
    assert_eq!(
        com(4, &[amostra(10, 4, 90), amostra(20, 1, 10)]),
        (
            "Chuva forte.".into(),
            "Está a chover com força. Pela previsão do jogo, para daqui a 20 minutos.".into()
        )
    );
}

#[test]
fn penalties_and_limits_are_the_ones_the_game_counts() {
    let mut e = em(3, 1_000.0, |_| ());
    assert_eq!(ve(&mut e, PERGUNTAS[4]), "Sem penalizações.");
    voltas(&mut e, 3, |c| {
        (c[0].penalties_s, c[0].corner_cutting_warnings) = (5, 2)
    });
    assert_eq!(pede(&mut e, PERGUNTAS[4]).0, PENALTY_5S);
    let (diz, ecra) = pede(&mut e, PERGUNTAS[5]);
    assert_eq!(
        (diz.as_str(), ecra.as_str()),
        (LIMITS[1], "Avisos de limites de pista: 2.")
    );
    voltas(&mut e, 3, |c| {
        (c[0].penalties_s, c[0].unserved_stop_go) = (5, 1);
    });
    assert_eq!(
        ve(&mut e, PERGUNTAS[4]),
        "Penalização de tempo: 5 s. Stop-go por cumprir: 1."
    );
    // Um pacote sozinho não chega, como para o aviso que o engenheiro dá.
    manda(&mut e, lap_data(3, 2_000.0, 40_000, 83_456), |pk| {
        let Packet::LapData(l) = pk else {
            unreachable!()
        };
        l.cars[0].penalties_s = 60;
    });
    assert!(!ve(&mut e, PERGUNTAS[4]).contains("60"));
}

#[test]
fn the_rejoin_place_is_the_one_the_game_predicts() {
    let mut e = em(3, 1_000.0, |_| ());
    voltas(&mut e, 3, |_| ());
    sessao(&mut e, |s| s.pit_stop_rejoin_position = 9);
    assert_eq!(
        ve(&mut e, PERGUNTAS[6]),
        "O jogo prevê que voltes à pista em 9.º lugar. Agora vais em 5.º."
    );
    sessao(&mut e, |s| s.pit_stop_rejoin_position = 0);
    assert_eq!(ve(&mut e, PERGUNTAS[6]), SEM_DADO);
}

#[test]
fn the_car_is_shown_as_it_is_now() {
    let mut e = em(3, 1_000.0, |_| ());
    manda(&mut e, telemetry(200.0, 1.0, 0.0, 6, 0.0), |pk| {
        if let Packet::CarTelemetry(t) = pk {
            t.cars[0].brakes_temperature = [481, 492, 611, 622];
        }
    });
    let travoes = ve(&mut e, PERGUNTAS[9]);
    assert!(
        travoes
            .starts_with("Travões (esquerda / direita): frente 611 / 622 °C, trás 481 / 492 °C."),
        "{travoes}"
    );
    assert!(travoes.ends_with("Dano nos travões: 0 %."), "{travoes}");
    manda(&mut e, car_status(16, 6, 100.0, 1.0), |pk| {
        if let Packet::CarStatus(c) = pk {
            c.cars[0].front_brake_bias = 57;
        }
    });
    assert_eq!(
        ve(&mut e, PERGUNTAS[21]),
        "Repartição de travagem agora: 57 % à frente."
    );
    manda(&mut e, car_setups(31), |_| ());
    assert_eq!(
        ve(&mut e, PERGUNTAS[22]),
        "Diferencial agora: 60 % com acelerador, 55 % sem acelerador."
    );
    assert_eq!(
        ve(&mut e, PERGUNTAS[14]),
        "Asa da frente agora: 31. Asa de trás: 20."
    );
    assert_eq!(
        ve(&mut e, PERGUNTAS[12]),
        "Pneus: macio (C3), com 6 voltas."
    );
    // Os travões não vêm há muito tempo: já não se sabe.
    e.now += 6_000;
    manda(&mut e, damage(0, 0.0), |_| ());
    assert_eq!(ve(&mut e, PERGUNTAS[9]), "Dano nos travões: 0 %.");
}

/// A volta mais rápida só se diz com as voltas de todos os que correm.
#[test]
fn the_fastest_lap_needs_everyone() {
    let mut e = em(3, 1_000.0, |_| ());
    voltas(&mut e, 3, |_| ());
    manda(&mut e, historico(0, &[84_000, 83_000]), |_| ());
    for carro in 1..=6 {
        manda(&mut e, historico(carro, &[85_000]), |_| ());
    }
    assert_eq!(
        ve(&mut e, PERGUNTAS[11]),
        "Ainda não sei qual é a volta mais rápida."
    );
    manda(&mut e, historico(7, &[85_000]), |_| ());
    assert_eq!(
        ve(&mut e, PERGUNTAS[11]),
        "Volta mais rápida até agora: 1:23,000. É tua."
    );
    manda(&mut e, historico(4, &[85_000, 82_500]), |_| ());
    let t = ve(&mut e, PERGUNTAS[11]);
    assert!(
        t.starts_with("Volta mais rápida até agora: 1:22,500. Não é tua."),
        "{t}"
    );
    // Os setores são os da última volta dele, e os da melhor.
    let t = ve(&mut e, PERGUNTAS[10]);
    assert!(t.contains("Última volta: 20,000 / 21,000 / 42,000."), "{t}");
}

#[test]
fn the_stops_of_the_cars_around_are_counted_even_in_the_pits() {
    let mut e = em(3, 1_000.0, |_| ());
    voltas(&mut e, 3, |c| {
        // O 4.º está nas boxes; o 6.º já parou uma vez.
        c[4].pit_status = 1;
        c[5].num_pit_stops = 1;
    });
    assert_eq!(
        ve(&mut e, PERGUNTAS[23]),
        "Carro da frente: ainda não parou, está nas boxes agora. Carro de trás: 1 paragem. Quando vão parar, o jogo não diz."
    );
}

/// "Paro com o Safety Car?" ouve o que o engenheiro diria sozinho, com as mesmas condições, e uma vez só.
#[test]
fn the_safety_car_answer_follows_the_same_rule() {
    let com = |volta: u8, sc: u8, paragens: u8| {
        let mut e = em(volta, 1_000.0, |e| {
            (e.cena.janela, e.cena.paragens) = ((8, 11), paragens);
        });
        sessao(&mut e, |s| {
            (s.pit_stop_window_ideal_lap, s.pit_stop_window_latest_lap) = (8, 11);
            s.safety_car_status = sc;
        });
        e
    };
    let t = PERGUNTAS[18];
    let mut e = com(6, 1, 0);
    assert_eq!(pede(&mut e, t).0, SC_PIT);
    // O aviso que esperava pela vez não se ouve outra vez.
    e.falas.clear();
    e.troco(6, &TRACK, 1_000.0..LEN + 1.0, |_, c| c.sc = 1);
    assert_eq!(e.quando(SC_PIT).len(), 1, "{:?}", e.falas);

    let longe = ve(&mut com(2, 1, 0), t);
    assert!(longe.starts_with("Safety Car em pista."), "{longe}");
    assert!(ve(&mut com(6, 2, 0), t).starts_with("Virtual Safety Car."));
    assert!(ve(&mut com(6, 1, 1), t).starts_with("Safety Car em pista."));
    let sem = pede(&mut com(6, 0, 0), t);
    assert_eq!(sem.0, "Paramos na volta 8.");
    assert!(sem.1.starts_with("Não há Safety Car."), "{sem:?}");
    assert_eq!(ve(&mut com(6, 0, 0), PERGUNTAS[17]), "Não há Safety Car.");
}

/// O Overtake é o do motor da bateria: o que o jogo diz, sem o que a direção de prova desligou, e só enquanto o
/// pacote chega.
#[test]
fn overtake_is_the_one_the_engineer_follows() {
    let t = PERGUNTAS[15];
    let com = |tem: bool| em(3, 1_000.0, |e| e.cena.bateria = Some((2.0, 1, tem)));
    let mut e = com(true);
    e.falas.clear();
    assert_eq!(pede(&mut e, t).0, OVERTAKE);
    // Uma vez só: a resposta e o aviso são a mesma frase.
    e.troco(3, &TRACK, 1_000.0..LEN + 1.0, |_, _| ());
    assert_eq!(e.quando(OVERTAKE).len(), 1, "{:?}", e.falas);
    let mut e = com(false);
    assert_eq!(pede(&mut e, t).0, OVERTAKE_FECHADO);
    assert_eq!(ve(&mut e, PERGUNTAS[16]), "Modo de energia agora: médio.");
    let mut e = com(true);
    manda(&mut e, lights(b"OVDI"), |_| ());
    assert_eq!(pede(&mut e, t).0, OVERTAKE_FECHADO);
    // O pacote deixou de vir.
    let mut e = com(true);
    e.now += 2_500;
    manda(&mut e, damage(0, 0.0), |_| ());
    assert_eq!(ve(&mut e, t), SEM_DADO);
    // Um carro de 2025 tem DRS, e não Overtake.
    let mut e = Ensaio::novo(15);
    manda(&mut e, with_formula(session_of_type(15), 0), |_| ());
    voltas(&mut e, 1, |_| ());
    manda(&mut e, car_status(16, 1, 100.0, 1.0), |pk| {
        if let Packet::CarStatus(c) = pk {
            c.cars[0].drs_allowed = true;
        }
    });
    assert_eq!(
        ve(&mut e, t),
        "Este carro não tem Overtake. DRS disponível."
    );
}

/// Duas curvas perguntadas de seguida: vê-se a última, e "repete" repete essa.
#[test]
fn the_corner_is_the_one_he_asked_for() {
    let mut e = em(3, 200.0, |_| ());
    let um = ve(&mut e, "Onde travo na curva 1?");
    let dois = ve(&mut e, "E em que mudança faço a curva 2?");
    assert!(
        um.starts_with("Curva 1: na tua volta de referência travas "),
        "{um}"
    );
    assert!(um.contains("em 2.ª, a 9"), "{um}");
    assert!(
        dois.starts_with("Curva 2:") && dois.contains("em 4.ª"),
        "{dois}"
    );
    e.falas.clear();
    e.troco(3, &TRACK, 200.0..1_500.0, |_, _| ());
    assert_eq!(e.quando(VER_PAINEL), [3], "{:?}", e.falas);
    e.p.on_driver_said("Repete.", e.now);
    assert_eq!(e.p.ultima_resposta(), Some(dois.as_str()));
    assert_eq!(
        ve(&mut e, "Onde travo na curva 19?"),
        "Curva 19: não está na tua volta de referência."
    );
    let mut e = Ensaio::corrida();
    e.troco(1, &TRACK, 0.0..500.0, |_, _| ());
    assert_eq!(
        ve(&mut e, "Onde travo na curva 1?"),
        "Curva 1: ainda não há uma volta de referência."
    );
}

/// Os outros jogos dizem se chove e como está o piso: isso também se responde.
#[test]
fn other_games_answer_what_they_publish() {
    let mut e = Ensaio::novo(15);
    e.p.set_source(Source {
        game: Game::IRacing,
        ..Source::default()
    });
    let a = Ambiente {
        session_uid: 42,
        chuva: Some(true),
        piso: Some(Piso::Humido),
        pista_c: Some(24.0),
        ar_c: Some(18.0),
        ..Ambiente::default()
    };
    e.now += 20;
    e.p.on_packet(&Packet::Ambiente(a), e.now);
    assert_eq!(
        ve(&mut e, "Vai chover?"),
        "Está a chover. O jogo não deu a previsão."
    );
    assert_eq!(
        ve(&mut e, "Como está a pista?"),
        "Pista húmida. Pista: 24 °C. Ar: 18 °C."
    );
    assert_eq!(
        pede(&mut e, "Qual é a temperatura da pista?").0,
        "Pista a 24 graus."
    );
}

/// Nas quatro línguas ouve-se o mesmo, e o ecrã está na língua do piloto.
#[test]
fn every_language_gets_the_same_facts() {
    let casos: [(Lingua, &str, &str); 4] = [
        (
            PtPt,
            "Tenho danos?",
            "Dano na asa da frente: 30 % (esquerda), 0 % (direita).",
        ),
        (
            PtBr,
            "Tenho algum dano?",
            "Dano na asa dianteira: 30 % (esquerda), 0 % (direita).",
        ),
        (
            EsEs,
            "¿Tengo daños?",
            "Daños en el alerón delantero: 30 % (izquierda), 0 % (derecha).",
        ),
        (
            EnGb,
            "Do I have any damage?",
            "Front wing damage: 30% (left), 0% (right).",
        ),
    ];
    for (l, t, ecra) in casos {
        let mut e = em(2, 1_000.0, |e| {
            e.cena.asa = 30;
            e.p.set_language(l, Arc::new(|t| Some(t.into())));
        });
        assert_eq!(pede(&mut e, t), (FRONT_WING.to_string(), ecra.to_string()));
    }
}

/// Uma pergunta não decide nada, e uma ordem com as mesmas palavras continua a ser uma ordem.
#[test]
fn a_question_never_changes_the_stop() {
    let mut e = em(3, 400.0, |e| e.cena.janela = (10, 13));
    let pedida = |e: &Ensaio| e.p.paragem().and_then(|p| p.pedida);
    for t in PERGUNTAS {
        let (diz, _) = pede(&mut e, t);
        assert_ne!(diz, NOT_UNDERSTOOD, "{t}");
        assert_eq!(pedida(&e), None, "{t}");
    }
    pede(&mut e, "Está a chover, box!");
    assert_eq!(pedida(&e), Some(3));
    for t in PERGUNTAS {
        pede(&mut e, t);
        assert_eq!(pedida(&e), Some(3), "{t}");
    }
}

/// O que o jogo deixou de mandar há mais de 5 segundos já não se diz: a asa podia estar trocada entretanto.
#[test]
fn what_stopped_arriving_is_no_longer_a_fact() {
    const PASSA_MS: u64 = 6_000;
    // O `damage` traz os danos, o `car_status` a repartição e o modo de energia, o `car_setups` as asas e o
    // diferencial.
    type Caso = (&'static str, fn() -> Vec<u8>);
    let casos: [Caso; 5] = [
        (PERGUNTAS[1], || damage(0, 0.0)),
        (PERGUNTAS[21], || car_status(16, 6, 100.0, 1.0)),
        (PERGUNTAS[16], || car_status(16, 6, 100.0, 1.0)),
        (PERGUNTAS[14], || car_setups(31)),
        (PERGUNTAS[22], || car_setups(31)),
    ];
    for (t, pacote) in casos {
        let mut e = em(3, 1_000.0, |e| e.cena.bateria = Some((2.0, 1, false)));
        manda(&mut e, pacote(), |pk| {
            if let Packet::CarStatus(c) = pk {
                c.cars[0].front_brake_bias = 57;
            }
        });
        assert_ne!(ve(&mut e, t), SEM_DADO, "{t}");
        // Os outros pacotes continuam a chegar.
        e.now += PASSA_MS;
        voltas(&mut e, 3, |_| ());
        sessao(&mut e, |_| ());
        assert_eq!(ve(&mut e, t), SEM_DADO, "{t}");
    }
}

/// O que é de outro carro não se responde com o do piloto: com a asa dele partida, uma penalização dele e a altura
/// boa para ele parar, nada disso se ouve quando pergunta por outro.
#[test]
fn a_question_about_another_car_never_gets_the_drivers_facts() {
    let mut e = em(6, 1_000.0, |e| {
        (e.cena.asa, e.cena.janela) = (30, (8, 11));
    });
    sessao(&mut e, |s| {
        (s.pit_stop_window_ideal_lap, s.pit_stop_window_latest_lap) = (8, 11);
        s.safety_car_status = 1;
    });
    voltas(&mut e, 6, |c| c[0].penalties_s = 5);
    // Perguntado por ele, é isto que se ouve.
    assert_eq!(pede(&mut e, "Tenho danos?").0, FRONT_WING);
    assert_eq!(pede(&mut e, "Tenho alguma penalização?").0, PENALTY_5S);
    assert_eq!(pede(&mut e, "Paro com o Safety Car?").0, SC_PIT);
    for t in [
        "O carro à minha frente tem danos?",
        "O Hamilton partiu a asa?",
        "Quem foi penalizado?",
        "O Verstappen foi penalizado?",
        "Alguém tem penalização?",
        "Quem vai parar com o Safety Car?",
        "O da frente vai parar com o Safety Car?",
    ] {
        let (diz, ecra) = pede(&mut e, t);
        assert!(
            ![FRONT_WING, PENALTY_5S, SC_PIT, NOT_UNDERSTOOD].contains(&diz.as_str()),
            "{t}: {diz}"
        );
        assert!(
            !ecra.contains("30 %") && !ecra.contains("5 s"),
            "{t}: {ecra}"
        );
    }
}

/// Uma ordem com uma pergunta: pede-se para repetir. Responder só à pergunta deixava-o a pensar que a paragem estava
/// pedida.
#[test]
fn an_order_with_a_question_is_asked_again() {
    let mut e = em(3, 400.0, |e| e.cena.janela = (10, 13));
    for t in [
        "Vou às boxes e que pneus ponho?",
        "Vou às boxes que pneus ponho?",
        "Vou parar na próxima volta e vai chover?",
    ] {
        assert_eq!(pede(&mut e, t).0, NOT_UNDERSTOOD, "{t}");
        assert_eq!(e.p.paragem().and_then(|p| p.pedida), None, "{t}");
    }
    // Esta não pergunta nada: manda, e diz porquê. Sem dizer a volta, é a da janela.
    pede(&mut e, "Tenho danos e vou às boxes.");
    assert_eq!(e.p.paragem().and_then(|p| p.pedida), Some(10));
}

/// "Overtake disponível." é um convite a atacar: como o aviso, não se ouve com Safety Car. "Overtake indisponível."
/// não convida a nada, e ouve-se sempre.
#[test]
fn only_an_available_overtake_waits_for_a_clear_track() {
    let t = PERGUNTAS[15];
    let com = |tem: bool| {
        let mut e = em(3, 1_000.0, |e| e.cena.bateria = Some((2.0, 1, tem)));
        sessao(&mut e, |s| s.safety_car_status = 1);
        pede(&mut e, t)
    };
    assert_eq!(com(true).0, VER_PAINEL);
    assert_eq!(com(false).0, OVERTAKE_FECHADO);
}
