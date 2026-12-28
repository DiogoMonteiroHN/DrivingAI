//! O que o piloto pede ao rádio, com o agente todo: cada pergunta tem uma resposta que se ouve, e "box"
//! lembra-se na volta certa. As regras puras (o que se percebe, o que se responde) estão nos testes do
//! `voice_request` e do `answers`. **Tudo sintético.**

use super::meta::historico;
use super::mudancas::{Ensaio, cedo};
use super::radio::vermelha;
use super::*;
use drivingai_engineer::car_health::WORN;
use drivingai_engineer::race_follow::{WINDOW_LAST, WINDOW_OPEN};
use drivingai_engineer::speech::corrida::{
    BATERIA_A_MEIO, BATERIA_BAIXA, BATERIA_CHEIA, BOX_NESTA_VOLTA, FICA_FORA, JA_PARASTE,
    MAIS_DE_METADE, MENOS_DE_METADE, PARAGEM_NO_JOGO, PNEUS_BEM, PNEUS_NAO_AGUENTAM,
    SEM_VOLTA_VALIDA, VER_PAINEL,
};
use drivingai_engineer::stint::SAVE_TYRES;
use drivingai_engineer::voice_request::{NOT_UNDERSTOOD, VoiceRequest};
use drivingai_engineer::{Lingua, Question};

const NUNCA: [u8; 0] = [];
const MAIS_TARDE: &str = "A seguir, curva 1: trava 15 metros mais tarde.";
/// Uma pergunta de cada, pela ordem de [`Question::ALL`].
const PERGUNTAS: [&str; 11] = [
    "Quanto combustível tenho?",
    "A quanto está o carro da frente?",
    "A quanto está o carro de trás?",
    "Quanto fiz na última volta?",
    "Qual é a minha melhor volta?",
    "Quando paramos?",
    "Como estão os pneus?",
    "Os pneus aguentam até ao fim?",
    "Como está a bateria?",
    "Onde é que estou a perder tempo?",
    "Quantas voltas faltam?",
];

/// Uma corrida já aos `d` metros da volta `volta`, com esta janela de paragem (0: não há).
fn em(volta: u8, d: f32, janela: (u8, u8)) -> Ensaio {
    let mut e = Ensaio::corrida();
    e.cena.janela = janela;
    e.voltas(1..=volta - 1, &TRACK);
    e.troco(volta, &TRACK, 0.0..d, |_, _| ());
    e
}

/// Continua a volta `volta` a partir dos `d` metros, até à meta.
fn acaba(e: &mut Ensaio, volta: u8, d: f32) {
    e.troco(volta, &TRACK, d..LEN + 1.0, |_, _| ());
}

fn pede(e: &mut Ensaio, texto: &str) -> String {
    e.p.on_driver_said(texto, e.now).expect("há resposta")
}

/// A volta em que o piloto pediu para parar, como a janela a mostra.
fn pedida(e: &Ensaio) -> Option<u8> {
    e.p.paragem().and_then(|p| p.pedida)
}

/// As voltas em que se ouviu "Box nesta volta.", e sempre no sítio certo.
fn lembretes(e: &Ensaio) -> Vec<u8> {
    let ditos = e.falas.iter().filter(|f| f.2 == BOX_NESTA_VOLTA);
    for (v, d, _) in ditos.clone() {
        assert!((0.60..=0.85).contains(&(d / LEN)), "volta {v}, {d} m");
    }
    ditos.map(|f| f.0).collect()
}

#[test]
fn every_question_is_answered_out_loud() {
    for (k, q) in PERGUNTAS.iter().enumerate() {
        let mut e = em(3, 1_900.0, (6, 9));
        let r = pede(&mut e, q);
        assert!(speech_ok(&r), "{q}: {r}");
        assert!(e.p.ultima_resposta().is_some_and(|t| t.len() > 5), "{q}");
        assert_eq!(e.p.snapshot().radio, e.p.ultima_resposta().unwrap());
        e.falas.clear();
        acaba(&mut e, 3, 1_900.0);
        assert!(!e.falas.is_empty(), "{q}: não se ouviu");
        let ouviu = &e.falas[0].2;
        assert_eq!(*ouviu, r, "{q}");
        assert_eq!(Question::ALL.len(), PERGUNTAS.len());
        let p = drivingai_engineer::voice_request::interpret(q, Lingua::PtPt);
        assert_eq!(p, VoiceRequest::Ask(Question::ALL[k]));
    }
}

fn speech_ok(t: &str) -> bool {
    drivingai_engineer::speech::pieces(t).is_some()
}

/// Duas perguntas seguidas: ouvem-se as duas respostas, pela ordem.
#[test]
fn two_questions_in_a_row_get_two_answers() {
    let mut e = em(3, 750.0, (6, 9));
    let a = pede(&mut e, "Quando paramos?");
    let b = pede(&mut e, "Qual é a minha melhor volta?");
    assert_eq!(a, "Paramos na volta 6.");
    e.falas.clear();
    acaba(&mut e, 3, 750.0);
    let ditas: Vec<_> = e.falas.iter().map(|f| f.2.clone()).collect();
    assert_eq!(ditas, [a, b]);
}

/// "Box" diz-se que se pede no jogo, e lembra-se uma vez nesta volta e outra na seguinte. Se ele não parou,
/// fica por aí.
#[test]
fn box_is_remembered_once_a_lap_and_in_two_laps_at_most() {
    let mut e = em(3, 400.0, (0, 0));
    assert_eq!(pede(&mut e, "Box!"), PARAGEM_NO_JOGO);
    assert_eq!(
        e.p.ultima_resposta(),
        Some("A paragem pede-se no jogo. É nesta volta.")
    );
    assert_eq!(pedida(&e), Some(3));
    acaba(&mut e, 3, 400.0);
    e.voltas(4..=6, &TRACK);
    assert_eq!(lembretes(&e), [3, 4], "{:?}", e.falas);
    assert_eq!(e.quando(PARAGEM_NO_JOGO), [3]);
    assert_eq!(pedida(&e), None);
}

/// "Não vou às boxes" sem o princípio é "Vou às boxes": de uma frase que pode vir cortada não se tira nenhuma
/// decisão sobre a paragem. O resto faz-se na mesma.
#[test]
fn a_cut_sentence_never_decides_the_stop() {
    let ordens = [
        "Vou às boxes.",
        "Box.",
        "Vou parar.",
        "Paro na próxima volta.",
        "Vou parar na volta doze.",
        "Fico em pista.",
        "Mais uma volta.",
        "Cancela.",
    ];
    let mut e = em(4, 0.3 * LEN, (0, 0));
    for diz in ordens {
        let r = e.p.on_driver_said_cut(diz, e.now);
        assert_eq!(r.as_deref(), Some(NOT_UNDERSTOOD), "{diz}");
        assert_eq!(pedida(&e), None, "{diz}");
    }
    // A mesma frase inteira vale, e as cortadas também não mudam o que ele já pediu.
    pede(&mut e, "Vou parar na volta seis.");
    for diz in ordens {
        e.p.on_driver_said_cut(diz, e.now);
        assert_eq!(pedida(&e), Some(6), "{diz}");
    }
    for diz in PERGUNTAS {
        let r = e.p.on_driver_said_cut(diz, e.now).expect("há resposta");
        assert_ne!(r, NOT_UNDERSTOOD, "{diz}");
    }
    let r =
        e.p.on_driver_said_cut("Posso pedir a paragem por aqui?", e.now);
    assert_ne!(r.as_deref(), Some(NOT_UNDERSTOOD));
    let r = e.p.on_driver_said_cut("Modo atacar.", e.now);
    assert_eq!(r.as_deref(), Some("Modo atacar."));
}

/// Pedido aos 90 % da volta: já não dá nesta.
#[test]
fn box_too_late_in_the_lap_is_for_the_next_one() {
    let mut e = em(3, 3_600.0, (0, 0));
    pede(&mut e, "Box, box.");
    assert_eq!(
        e.p.ultima_resposta(),
        Some("A paragem pede-se no jogo. É na volta 4.")
    );
    acaba(&mut e, 3, 3_600.0);
    assert_eq!((lembretes(&e).len(), pedida(&e)), (0, Some(4)));
    e.voltas(4..=4, &TRACK);
    assert_eq!(lembretes(&e), [4]);
    // Sem ele parar, perguntar no fim da volta quando é não dá uma ordem que já não se cumpre.
    e.troco(5, &TRACK, 0.0..3_600.0, |_, _| ());
    assert_eq!(pede(&mut e, "Quando paramos?"), VER_PAINEL);
    // Pedido já em cima da hora, mas a tempo: menos de 20 s depois não se repete o que ele disse.
    let mut e = em(3, 3_000.0, (0, 0));
    pede(&mut e, "Box!");
    acaba(&mut e, 3, 3_000.0);
    assert_eq!((lembretes(&e).len(), pedida(&e)), (0, Some(3)));
}

/// "Vou parar" espera pela janela. Se não a há, ou se já abriu, é na volta seguinte.
#[test]
fn wanting_to_stop_waits_for_the_window() {
    let mut e = em(3, 400.0, (5, 8));
    pede(&mut e, "Vou parar.");
    assert_eq!(
        e.p.ultima_resposta(),
        Some(
            "A paragem pede-se no jogo. Janela de paragem: voltas 5 a 8. Diz box se for já nesta volta."
        )
    );
    acaba(&mut e, 3, 400.0);
    // O jogo mudou a janela: vai com ela.
    e.cena.janela = (6, 9);
    e.voltas(4..=6, &TRACK);
    assert_eq!(lembretes(&e), [6], "{:?}", e.falas);
    for janela in [(0, 0), (2, 6)] {
        let mut e = em(3, 400.0, janela);
        pede(&mut e, "Quero parar.");
        assert_eq!(pedida(&e), Some(4), "{janela:?}");
    }
    // Na última volta já não há outra: responde-se, e não se promete nada.
    let mut e = em(3, 400.0, (0, 0));
    e.cena.total = 3;
    e.troco(3, &TRACK, 400.0..600.0, |_, _| ());
    pede(&mut e, "Box na próxima volta.");
    assert_eq!(e.p.ultima_resposta(), Some("A paragem pede-se no jogo."));
    assert_eq!(pedida(&e), None);
}

/// Entrou nas boxes, afinal não para, bandeira vermelha, corrida nova: o pedido acabou.
#[test]
fn what_ends_the_request() {
    let com_pedido = || {
        let mut e = em(3, 400.0, (0, 0));
        pede(&mut e, "Box!");
        e.troco(3, &TRACK, 400.0..1_500.0, |_, _| ());
        assert_eq!(pedida(&e), Some(3));
        e
    };
    let mut e = com_pedido();
    e.troco(3, &TRACK, 1_500.0..1_600.0, |_, c| c.boxes = true);
    assert_eq!(pedida(&e), None);
    e.cena.boxes = false;
    acaba(&mut e, 3, 1_600.0);
    assert_eq!(lembretes(&e), NUNCA);

    let mut e = com_pedido();
    assert_eq!(pede(&mut e, "Afinal não."), FICA_FORA);
    acaba(&mut e, 3, 1_500.0);
    assert_eq!((pedida(&e), lembretes(&e).len()), (None, 0));
    assert_eq!(e.quando(FICA_FORA), [3]);

    let mut e = com_pedido();
    e.cena.ja = vec![vermelha()];
    acaba(&mut e, 3, 1_500.0);
    assert_eq!((pedida(&e), lembretes(&e).len()), (None, 0));

    let mut e = com_pedido();
    let agora = e.now;
    e.p.on_datagram(&with_uid(race_session(20, 0, 0), 43), agora + 100);
    e.p.on_datagram(&with_uid(lights(b"LGOT"), 43), agora + 200);
    for (k, d) in (0..200).map(|k| (k, 20.0 * k as f32)) {
        let t = agora + 300 + 300 * k;
        let b = with_uid(lap_data(1, d, 300 * k as u32, 0), 43);
        for x in e.p.on_datagram(&b, t) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = x;
            assert_ne!(m.text, BOX_NESTA_VOLTA);
        }
    }
    assert_eq!(pedida(&e), None);
}

/// Um flashback para antes do pedido desfá-lo; um para depois dele não.
#[test]
fn a_flashback_only_undoes_a_request_made_after_it() {
    for (volta_a, fica) in [(300.0, false), (900.0, true)] {
        let mut e = em(3, 600.0, (0, 0));
        pede(&mut e, "Box!");
        e.troco(3, &TRACK, 600.0..2_000.0, |_, _| ());
        e.troco(3, &TRACK, volta_a..2_300.0, |_, _| ());
        assert_eq!(pedida(&e).is_some(), fica, "{volta_a}");
        acaba(&mut e, 3, 2_300.0);
        assert_eq!(!lembretes(&e).is_empty(), fica, "{volta_a}");
    }
}

/// A última volta da janela: "para nesta volta" ou "Box nesta volta.", nunca as duas.
#[test]
fn on_the_last_lap_of_the_window_he_hears_only_one_of_them() {
    let mut e = em(3, 400.0, (2, 4));
    pede(&mut e, "Box na próxima volta.");
    acaba(&mut e, 3, 400.0);
    e.voltas(4..=4, &TRACK);
    // (Na 2, a ideal, quem o chamou foi o engenheiro.)
    assert_eq!((e.quando(WINDOW_LAST), lembretes(&e)), (vec![4], vec![2]));
    // O jogo só dá a janela depois do lembrete.
    let mut e = em(4, 400.0, (0, 0));
    pede(&mut e, "Box!");
    e.troco(4, &TRACK, 400.0..LEN + 1.0, |d, c| {
        c.janela = if d > 3_000.0 { (2, 4) } else { (0, 0) };
    });
    assert_eq!((e.quando(WINDOW_LAST).len(), lembretes(&e)), (0, vec![4]));
}

/// Na volta em que ele para, nem conselhos de curva nem de pneus.
#[test]
fn nothing_about_corners_or_tyres_on_the_lap_he_stops() {
    let com = |pedido: Option<&str>| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=5, &cedo());
        e.troco(6, &cedo(), 0.0..800.0, |_, _| ());
        if let Some(t) = pedido {
            pede(&mut e, t);
        }
        e.troco(6, &cedo(), 800.0..LEN + 1.0, |_, _| ());
        e.volta(7, &cedo(), |_, c| c.desgaste = 75.0);
        (e.quando(MAIS_TARDE), e.quando(WORN))
    };
    let sem = {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=7, &cedo());
        e.quando(MAIS_TARDE)
    };
    assert_eq!(sem, [7, 7]);
    assert_eq!(com(None).1, [7]);
    assert_eq!(com(Some("Box na próxima volta.")), (vec![], vec![]));
}

/// "Não dá para travar mais tarde na curva 1": havia esse conselho, e larga-se. De outra coisa não havia
/// nenhum, e não se diz que se percebeu.
#[test]
fn a_complaint_about_the_open_advice_drops_it() {
    let com = |queixa: &str| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=6, &cedo());
        e.troco(7, &cedo(), 0.0..1_000.0, |_, _| ());
        assert_eq!(e.quando(MAIS_TARDE), [7]);
        let r = pede(&mut e, queixa);
        e.troco(7, &cedo(), 1_000.0..LEN + 1.0, |_, _| ());
        e.voltas(8..=9, &cedo());
        assert_eq!(e.quando(&r), [7]);
        (r, e.quando(MAIS_TARDE).len())
    };
    for q in [
        "Não dá para travar mais tarde na curva 1.",
        "Não consigo travar mais tarde.",
    ] {
        assert_eq!(com(q), ("Entendido.".to_string(), 1), "{q}");
    }
    for q in [
        "Não dá para travar mais tarde na curva 2.",
        "Os pneus não têm aderência.",
    ] {
        assert_eq!(com(q), (NOT_UNDERSTOOD.to_string(), 2), "{q}");
    }
}

/// "Quando paramos?" diz a volta ideal só até ela chegar; depois de parar, nunca mais.
#[test]
fn the_ideal_lap_is_only_told_before_it() {
    let com = |volta: u8, paragens: u8| {
        let mut e = em(volta, 500.0, (4, 6));
        e.troco(volta, &TRACK, 500.0..600.0, |_, c| c.paragens = paragens);
        pede(&mut e, "Quando paramos?")
    };
    assert_eq!(com(3, 0), "Paramos na volta 4.");
    assert_eq!(com(5, 0), WINDOW_OPEN);
    assert_eq!(com(7, 0), VER_PAINEL);
    for volta in [3, 5] {
        assert_eq!(com(volta, 1), JA_PARASTE);
    }
    // Já disse em que volta para: é essa.
    let mut e = em(3, 500.0, (6, 9));
    pede(&mut e, "Box na próxima volta.");
    assert_eq!(pede(&mut e, "Quando paramos?"), "Paramos na volta 4.");
}

/// A resposta esperou por uma reta e entretanto passou-se a meta: ouve-se o que é verdade agora. O mesmo
/// com "repete", mais tarde.
#[test]
fn an_answer_that_waited_says_what_is_true_now() {
    let mut e = em(3, 3_900.0, (4, 6));
    e.p.set_conversation_duration(e.now, Duration::from_secs(3));
    assert_eq!(pede(&mut e, "Quando paramos?"), "Paramos na volta 4.");
    acaba(&mut e, 3, 3_900.0);
    e.falas.clear();
    e.troco(4, &TRACK, 0.0..600.0, |_, _| ());
    assert_eq!(e.quando("Paramos na volta 4."), NUNCA);
    // (Mudou de propósito: na volta em que o engenheiro o manda parar, a resposta é essa, e não que a janela
    // está aberta.)
    assert_eq!(e.quando(BOX_NESTA_VOLTA), [4], "{:?}", e.falas);
    assert_eq!(
        e.p.ultima_resposta(),
        Some("Janela de paragem: voltas 4 a 6. A paragem é nesta volta.")
    );

    let mut e = em(3, 750.0, (4, 6));
    pede(&mut e, "Quando paramos?");
    acaba(&mut e, 3, 750.0);
    // (Na 2 foi o engenheiro que lho disse.)
    assert_eq!(e.quando("Paramos na volta 4."), [2, 3]);
    // Sem se ouvir mais nada entretanto.
    e.p.prefs_mut().mute(Topic::Tyres);
    e.troco(4, &TRACK, 0.0..750.0, |_, _| ());
    assert_eq!(e.p.on_driver_said("Repete.", e.now), None);
    acaba(&mut e, 4, 750.0);
    assert_eq!(e.quando(WINDOW_OPEN), [4], "{:?}", e.falas);
}

/// Um flashback com a resposta ainda por ouvir: ouve-se na mesma.
#[test]
fn a_flashback_does_not_swallow_the_answer() {
    let mut e = em(3, 1_000.0, (6, 9));
    e.p.set_conversation_duration(e.now, Duration::from_secs(5));
    pede(&mut e, "Quando paramos?");
    e.troco(3, &TRACK, 1_000.0..1_200.0, |_, _| ());
    e.troco(3, &TRACK, 800.0..1_700.0, |_, _| ());
    assert_eq!(e.quando("Paramos na volta 6."), [3], "{:?}", e.falas);
}

#[test]
fn nothing_to_repeat_is_also_answered() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    assert_eq!(p.on_driver_said("Repete.", 0).as_deref(), Some(VER_PAINEL));
    assert_eq!(p.ultima_resposta(), Some("Não há nada para repetir agora."));
}

/// "Os pneus estão bem" só com tudo em ordem.
#[test]
fn the_tyres_are_only_fine_when_everything_is() {
    let com = |muda: fn(&mut super::mudancas::Cena)| {
        let mut e = Ensaio::corrida();
        muda(&mut e.cena);
        e.voltas(1..=1, &TRACK);
        e.troco(2, &TRACK, 0.0..500.0, |_, _| ());
        pede(&mut e, "Como estão os pneus?")
    };
    assert_eq!(com(|_| ()), PNEUS_BEM);
    // Ainda não se mediu quanto se gastam por volta: veem-se os números, e não se dá uma ordem.
    assert_eq!(com(|c| c.desgaste = 50.0), VER_PAINEL);
    assert_eq!(com(|c| c.desgaste = 70.0), WORN);
    let duvida: [fn(&mut super::mudancas::Cena); 5] = [
        |c| c.pneu = 40,
        |c| c.composto = 7,
        |c| c.tempo = 3,
        // O jogo não conta o desgaste, ou não diz como está o carro.
        |c| c.desgaste = 0.0,
        |c| c.estado = false,
    ];
    for (k, muda) in duvida.into_iter().enumerate() {
        assert_eq!(com(muda), VER_PAINEL, "{k}");
    }
}

/// Dá um pacote do estado do carro com esta carga (MJ).
fn bateria(p: &mut Pipeline, mj: f32, now: u64) {
    let Ok(Packet::CarStatus(mut c)) = parse(&car_status(16, 3, 100.0, 1.0)) else {
        unreachable!()
    };
    c.cars[0].ers_store_energy = mj * 1.0e6;
    p.on_packet(&Packet::CarStatus(c), now);
}

#[test]
fn the_battery_answer_follows_the_level() {
    let mut e = em(3, 500.0, (0, 0));
    e.cena.estado = false;
    assert_eq!(pede(&mut e, "Como está a bateria?"), VER_PAINEL);
    for (mj, diz) in [
        (3.8, BATERIA_CHEIA),
        (0.5, BATERIA_BAIXA),
        (2.0, BATERIA_A_MEIO),
        // Nem baixa, nem meio, nem cheia.
        (3.0, MAIS_DE_METADE),
        (1.0, MENOS_DE_METADE),
        // Acima do que o regulamento deixa usar: não se sabe a percentagem.
        (4.5, VER_PAINEL),
    ] {
        bateria(&mut e.p, mj, e.now);
        assert_eq!(pede(&mut e, "Como está a bateria?"), diz, "{mj}");
    }
}

/// As distâncias são as do último pacote das voltas, dos carros em pista ao lado dele na classificação.
#[test]
fn the_gaps_are_the_ones_of_now() {
    let mut e = em(3, 500.0, (0, 0));
    let com = |e: &mut Ensaio, eu: u8, ms: [u32; 2], boxes: u8| {
        let (_, Packet::LapData(mut l)) = two_cars(0.0, 0.0) else {
            unreachable!()
        };
        l.header = parse(&lap_data(3, 0.0, 0, 0))
            .unwrap()
            .header()
            .copied()
            .unwrap();
        l.header.session_time = e.volta_s + 100.0;
        for (k, lugar) in [(0, eu), (1, eu + 1), (2, eu - 1)] {
            l.cars[k] = l.cars[0];
            l.cars[k].car_position = lugar;
            l.cars[k].current_lap_num = 3;
            l.cars[k].lap_distance_m = 520.0;
            l.cars[k].result_status = 2;
            l.cars[k].pit_status = 0;
        }
        l.cars[0].delta_to_car_in_front_ms = ms[0];
        l.cars[1].delta_to_car_in_front_ms = ms[1];
        l.cars[1].pit_status = boxes;
        e.now += 20;
        e.p.on_packet(&Packet::LapData(l), e.now);
        [1, 2].map(|k| pede(e, PERGUNTAS[k]))
    };
    let frente = "Estás a um segundo e duas décimas do carro da frente.";
    let tras = "Estás a dois segundos e cinco décimas do carro de trás.";
    assert_eq!(com(&mut e, 5, [1_200, 2_500], 0), [frente, tras]);
    // Zero é o jogo a não dizer; e o de trás entrou nas boxes.
    assert_eq!(com(&mut e, 5, [0, 2_500], 1), [VER_PAINEL, VER_PAINEL]);
    // Em primeiro não há ninguém à frente.
    com(&mut e, 1, [0, 2_500], 0);
    pede(&mut e, PERGUNTAS[1]);
    assert_eq!(e.p.ultima_resposta(), Some("Vais em primeiro."));
}

/// O que se mediu era do início da volta: a meio dela já se gastou meia volta de combustível.
#[test]
fn the_fuel_answer_counts_the_part_of_the_lap_already_done() {
    let mut e = Ensaio::corrida();
    // Uma corrida de 15 voltas.
    e.cena.total = 15;
    // 1,5 kg por volta; à partida para a volta 5 restam 12,3 voltas.
    let kg = |v: u8| 1.5 * (12.3 + f32::from(5 - v));
    e.cena.estado = false;
    for v in 1..=5u8 {
        let fim = if v == 5 { 1_000.0 } else { LEN + 1.0 };
        e.cena.ja = vec![car_status_fuel(16, v, 100.0, 1.0, kg(v))];
        // O estado do carro só conta como o do início da volta se vier logo a seguir à meta.
        e.troco(v, &TRACK, 0.0..40.0, |_, _| ());
        e.cena.ja = vec![car_status_fuel(16, v, 100.0, 1.0, kg(v))];
        e.troco(v, &TRACK, 40.0..fim, |_, _| ());
    }
    let r = pede(&mut e, PERGUNTAS[0]);
    assert_eq!(r, "Tens combustível para mais doze voltas.");
    let ecra = e.p.ultima_resposta().unwrap().to_string();
    assert!(["12,0", "12,1"].iter().any(|x| ecra.contains(x)), "{ecra}");
    e.troco(5, &TRACK, 1_000.0..2_000.0, |_, _| ());
    assert_eq!(
        pede(&mut e, PERGUNTAS[0]),
        "Tens combustível para mais onze voltas."
    );
}

/// Sem nenhuma volta acabada ainda não há nenhuma válida. Com a app aberta a meio, não se sabe.
#[test]
fn no_valid_lap_is_only_said_when_every_lap_was_seen() {
    let pergunta = |volta: u8| {
        let mut e = Ensaio::corrida();
        e.troco(volta, &TRACK, 0.0..800.0, |_, _| ());
        [3, 4].map(|k| pede(&mut e, PERGUNTAS[k]))
    };
    assert_eq!(pergunta(1), [SEM_VOLTA_VALIDA; 2]);
    assert_eq!(pergunta(7), [VER_PAINEL; 2]);
}

/// Fora de corrida também se responde, mas não há lembretes nem se inventa uma paragem.
#[test]
fn outside_a_race_box_is_answered_and_not_remembered() {
    let mut e = Ensaio::novo(1);
    e.voltas(1..=1, &TRACK);
    e.troco(2, &TRACK, 0.0..400.0, |_, _| ());
    assert_eq!(pede(&mut e, "Box!"), PARAGEM_NO_JOGO);
    assert_eq!(e.p.ultima_resposta(), Some("A paragem pede-se no jogo."));
    acaba(&mut e, 2, 400.0);
    e.voltas(3..=3, &TRACK);
    assert_eq!(lembretes(&e), NUNCA);
    assert_eq!(e.p.paragem(), None);
}

/// Os jogos de pneus que ele já usou, pelo composto que se vê.
fn jogos(visuais: &[u8]) -> Vec<u8> {
    let mut b = historico(0, &[60_000, 61_000]);
    b[31] = visuais.len() as u8;
    // Depois das 100 voltas (29 + 7 + 100 × 14): volta em que acabou, composto real e visual.
    for (k, v) in visuais.iter().enumerate() {
        b[1436 + 3 * k..1439 + 3 * k].copy_from_slice(&[255, 18, *v]);
    }
    b
}

/// Parou só por um dano e voltou com o mesmo composto: a paragem obrigatória ainda está por fazer, e "Já
/// paraste." soava a feita. O ecrã diz o que falta.
#[test]
fn a_stop_for_damage_is_not_the_compulsory_one() {
    let com = |visuais: &[u8]| {
        let mut e = Ensaio::corrida();
        e.cena.janela = (9, 12);
        e.voltas(1..=2, &TRACK);
        e.cena.paragens = 1;
        e.cena.ja = vec![jogos(visuais)];
        e.troco(3, &TRACK, 0.0..600.0, |_, _| ());
        let falta = e.p.paragem().unwrap().falta_composto;
        // A resposta espera por uma reta: o que se ouve é o mesmo.
        e.p.set_conversation_duration(e.now, Duration::from_secs(3));
        let r = pede(&mut e, "Quando paramos?");
        acaba(&mut e, 3, 600.0);
        assert_eq!(e.quando(&r), [3], "{:?}", e.falas);
        (falta, r, e.p.ultima_resposta().unwrap().to_string())
    };
    let (falta, r, ecra) = com(&[16, 16]);
    assert_eq!((falta, r.as_str()), (true, VER_PAINEL));
    assert_eq!(ecra, "Já paraste. Falta usar outro composto.");
    let (falta, r, ecra) = com(&[16, 18]);
    assert_eq!((falta, r.as_str()), (false, JA_PARASTE));
    assert!(!ecra.contains("composto"), "{ecra}");
}

/// Antes de parar vê-se só o que o jogo diz.
#[test]
fn the_facts_before_the_stop_come_from_the_game() {
    let com = |visuais: &[u8], tempo: u8, janela: (u8, u8)| {
        let mut e = Ensaio::corrida();
        (e.cena.janela, e.cena.tempo, e.cena.asa) = (janela, tempo, 12);
        e.cena.desgaste = 31.6;
        e.cena.ja = vec![car_setups(31), jogos(visuais)];
        e.troco(1, &TRACK, 0.0..800.0, |_, _| ());
        e.p.paragem().unwrap()
    };
    let p = com(&[16], 0, (5, 8));
    assert_eq!(p.compostos, ["macio"]);
    assert!(p.falta_composto);
    assert_eq!((p.janela, p.pedida), (Some((5, 8)), None));
    assert_eq!((p.gasto, p.dano_asa), (Some(("te", 32)), Some(12)));
    assert_eq!((p.asa, p.proxima_asa), (Some(31), None));
    // Dois compostos, chuva, um jogo sem paragens ou um pneu que não se conhece: não falta nenhum.
    assert_eq!(com(&[16, 18, 16], 0, (5, 8)).compostos, ["macio", "duro"]);
    for (v, tempo, janela) in [
        (&[16, 18][..], 0, (5, 8)),
        (&[16], 3, (5, 8)),
        (&[7], 0, (5, 8)),
        (&[16, 7], 0, (5, 8)),
        (&[16], 0, (0, 0)),
        (&[16, 99], 0, (5, 8)),
        (&[], 0, (5, 8)),
    ] {
        assert!(!com(v, tempo, janela).falta_composto, "{v:?}");
    }
    assert!(com(&[16, 99], 0, (5, 8)).compostos.is_empty());
}

/// "Não paro nesta, paro na próxima": é um pedido, e conta o que ele quer.
#[test]
fn not_this_lap_but_the_next_one_is_a_request() {
    for t in [
        "Não paro nesta, paro na próxima.",
        "Não vou parar nesta volta, vou parar na próxima.",
    ] {
        let mut e = em(3, 400.0, (0, 0));
        assert_eq!(pede(&mut e, t), PARAGEM_NO_JOGO, "{t}");
        assert_eq!(pedida(&e), Some(4), "{t}");
        acaba(&mut e, 3, 400.0);
        e.voltas(4..=4, &TRACK);
        assert_eq!(lembretes(&e), [4], "{t}");
    }
    let mut e = em(3, 400.0, (0, 0));
    assert_eq!(
        pede(&mut e, "Afinal não, vou parar agora."),
        PARAGEM_NO_JOGO
    );
    acaba(&mut e, 3, 400.0);
    assert_eq!((pedida(&e), lembretes(&e)), (Some(3), vec![3]));
}

/// Dizer porque para não é perguntar pelos pneus.
#[test]
fn saying_why_he_stops_is_still_a_request_to_stop() {
    for t in [
        "Os pneus estão gastos, vou às boxes.",
        "Preciso de parar, os pneus estão mortos.",
        "Vamos às boxes.",
        "Vou à boxe.",
    ] {
        let mut e = Ensaio::corrida();
        e.cena.desgaste = 38.0;
        e.voltas(1..=2, &TRACK);
        e.troco(3, &TRACK, 0.0..400.0, |_, _| ());
        assert_eq!(pede(&mut e, t), PARAGEM_NO_JOGO, "{t}");
        assert_eq!(pedida(&e), Some(4), "{t}");
    }
}

/// Dos outros carros só se sabe a distância: nunca se responde com os pneus ou a paragem dele.
#[test]
fn a_question_about_another_car_is_never_answered_with_his_own() {
    let mut e = Ensaio::corrida();
    (e.cena.desgaste, e.cena.janela) = (38.0, (6, 9));
    e.voltas(1..=2, &TRACK);
    e.troco(3, &TRACK, 0.0..500.0, |_, _| ());
    for t in [
        "Como estão os pneus do carro da frente?",
        "Em que estado estão os pneus do de trás?",
        "Quando é que ele entra nas boxes?",
    ] {
        assert_eq!(pede(&mut e, t), VER_PAINEL, "{t}");
        assert_eq!(
            e.p.ultima_resposta(),
            Some("Dos outros carros só sei a distância e as paragens."),
            "{t}"
        );
    }
    // O Safety Car também não é ele: percebe-se, e o jogo não diz quando entra.
    assert_eq!(pede(&mut e, "Quando vai entrar o safety car?"), VER_PAINEL);
    assert_eq!(
        e.p.ultima_resposta(),
        Some("Ainda não sei responder a isso.")
    );
    assert_eq!(pede(&mut e, "Como estão os pneus?"), PNEUS_BEM);
    // Pedir ao engenheiro que peça a paragem: a app não mexe no jogo, e não fica nada pedido.
    let r = pede(&mut e, "Posso pedir para ir às boxes a partir de ti?");
    assert_eq!((r.as_str(), pedida(&e)), (PARAGEM_NO_JOGO, None));
}

/// Falou e não se percebeu nada (microfone calado, reconhecimento que falhou): ouve "Não percebi, podes
/// repetir?", e o que ele tinha pedido antes não muda.
#[test]
fn when_nothing_is_heard_he_is_asked_to_repeat() {
    let mut e = em(3, 400.0, (10, 13));
    pede(&mut e, "Box!");
    assert_eq!(pedida(&e), Some(3));
    e.troco(3, &TRACK, 400.0..700.0, |_, _| ());
    let ouviu = |e: &Ensaio| {
        let falas = e.falas.iter();
        falas.filter(|f| f.2 == NOT_UNDERSTOOD).count()
    };
    assert_eq!(ouviu(&e), 0);
    assert_eq!(e.p.on_driver_not_heard(e.now), NOT_UNDERSTOOD);
    e.troco(3, &TRACK, 700.0..1500.0, |_, _| ());
    assert_eq!(ouviu(&e), 1);
    assert_eq!(pedida(&e), Some(3));
}

/// Falou numa curva, não se percebeu, e repetiu antes da reta: na reta só ouve a resposta ao que se percebeu.
/// Com as duas, ficava sem saber se o "box" tinha valido.
#[test]
fn once_understood_he_is_not_asked_to_repeat() {
    for primeiro in ["", "blá blá blá"] {
        for (diz, ouve) in [
            ("Box!", PARAGEM_NO_JOGO),
            ("Como estão os pneus?", PNEUS_BEM),
        ] {
            let mut e = Ensaio::corrida();
            (e.cena.desgaste, e.cena.janela) = (38.0, (6, 9));
            e.voltas(1..=2, &TRACK);
            e.troco(3, &TRACK, 0.0..560.0, |_, _| ());
            e.falas.clear();
            if primeiro.is_empty() {
                e.p.on_driver_not_heard(e.now);
            } else {
                assert_eq!(pede(&mut e, primeiro), NOT_UNDERSTOOD);
            }
            e.troco(3, &TRACK, 560.0..620.0, |_, _| ());
            assert!(e.falas.is_empty(), "ainda na curva: {:?}", e.falas);
            assert_eq!(pede(&mut e, diz), ouve);
            acaba(&mut e, 3, 620.0);
            assert_eq!(e.quando(NOT_UNDERSTOOD), NUNCA, "{diz}: {:?}", e.falas);
            assert_eq!(e.quando(ouve), [3], "{diz}: {:?}", e.falas);
        }
    }
}

/// Falou de parar e não se sabe se para: não se pede nada, e o ecrã diz-lhe com que palavras se percebe. O que
/// ele disse não se escreve.
#[test]
fn an_unsure_stop_tells_him_what_to_say() {
    for (lingua, frases, ecra) in [
        (
            Lingua::PtPt,
            ["Então vou às boxes.", "Só vou às boxes com chuva."],
            "Não percebi se paras. Diz «box» ou «fico em pista».",
        ),
        (
            Lingua::PtBr,
            ["Só vou pro box com chuva.", "Só vou parar com chuva."],
            "Não entendi se você para. Diga \"box\" ou \"fico na pista\".",
        ),
        (
            Lingua::EsEs,
            ["Paro si llueve.", "Solo voy a boxes con lluvia."],
            "No he entendido si paras. Di «box» o «me quedo en pista».",
        ),
        (
            Lingua::EnGb,
            ["I will box this lap.", "I'm in box."],
            "Not sure if you are stopping. Say \"box\" or \"stay out\".",
        ),
    ] {
        for t in frases {
            let mut e = em(3, 400.0, (10, 13));
            e.p.set_language(lingua, Arc::new(|t| Some(t.into())));
            assert_eq!(pede(&mut e, t), NOT_UNDERSTOOD, "{t}");
            assert_eq!(e.p.ultima_resposta(), Some(ecra), "{t}");
            assert_eq!(pedida(&e), None, "{t}");
        }
        // As palavras que se sugerem percebem-se.
        let mut e = em(3, 400.0, (10, 13));
        e.p.set_language(lingua, Arc::new(|t| Some(t.into())));
        let sugere: Vec<&str> = ecra.split(['«', '»', '"']).skip(1).step_by(2).collect();
        assert_eq!(pede(&mut e, sugere[0]), PARAGEM_NO_JOGO, "{lingua:?}");
        assert_eq!(pedida(&e), Some(3), "{lingua:?}");
        assert_eq!(pede(&mut e, sugere[1]), FICA_FORA, "{lingua:?}");
        assert_eq!(pedida(&e), None, "{lingua:?}");
    }
}

/// "Vou parar" depois de "box" é insistir: fica a volta que ele já tinha pedido.
#[test]
fn insisting_with_other_words_keeps_the_lap_he_asked_for() {
    let mut e = em(3, 400.0, (10, 13));
    pede(&mut e, "Box!");
    e.troco(3, &TRACK, 400.0..700.0, |_, _| ());
    pede(&mut e, "Vou parar.");
    assert_eq!(pedida(&e), Some(3));
    assert_eq!(
        e.p.ultima_resposta(),
        Some("A paragem pede-se no jogo. É nesta volta.")
    );
    acaba(&mut e, 3, 700.0);
    assert_eq!(lembretes(&e), [3]);

    let mut e = em(3, 400.0, (10, 13));
    pede(&mut e, "Box na próxima volta!");
    pede(&mut e, "Vou às boxes.");
    assert_eq!(pedida(&e), Some(4));
    // Sem nada pedido antes, espera pela janela. E "box" muda-a sempre.
    let mut e = em(3, 400.0, (10, 13));
    pede(&mut e, "Vou às boxes.");
    assert_eq!(pedida(&e), Some(10));
    pede(&mut e, "Box!");
    assert_eq!(pedida(&e), Some(3));
    // Já não dá para entrar nesta volta: insistir é para a seguinte, e é isso que se escreve.
    e.troco(3, &TRACK, 400.0..3_600.0, |_, _| ());
    pede(&mut e, "Vou parar.");
    assert_eq!(pedida(&e), Some(4));
    assert_eq!(
        e.p.ultima_resposta(),
        Some("A paragem pede-se no jogo. É na volta 4.")
    );
}

/// A resposta a "box" não se perde por ele dizer outra coisa a seguir, nem por já estar nas boxes.
#[test]
fn the_answer_to_box_is_always_heard() {
    for depois in ["Fala mais alto.", "blá blá blá"] {
        let mut e = em(3, 900.0, (0, 0));
        pede(&mut e, "Box!");
        let r = pede(&mut e, depois);
        e.falas.clear();
        acaba(&mut e, 3, 900.0);
        assert_eq!(e.quando(PARAGEM_NO_JOGO), [3], "{depois}: {:?}", e.falas);
        assert_eq!(e.quando(&r), [3], "{depois}");
        assert_eq!(lembretes(&e), [3], "{depois}");
    }
    // "Afinal não" responde ao pedido: só se ouve essa.
    let mut e = em(3, 900.0, (0, 0));
    e.p.set_conversation_duration(e.now, Duration::from_secs(3));
    pede(&mut e, "Box!");
    pede(&mut e, "Afinal não.");
    acaba(&mut e, 3, 900.0);
    assert_eq!(e.quando(PARAGEM_NO_JOGO), NUNCA);
    assert_eq!(e.quando(FICA_FORA), [3]);
    // Já dentro das boxes.
    let mut e = em(3, 400.0, (0, 0));
    e.cena.boxes = true;
    e.troco(3, &TRACK, 400.0..600.0, |_, _| ());
    pede(&mut e, "Box!");
    e.troco(3, &TRACK, 600.0..1_600.0, |_, _| ());
    assert_eq!(e.quando(PARAGEM_NO_JOGO), [3], "{:?}", e.falas);
    // Pedido em pista e ainda por responder quando entra: já lá está.
    let mut e = em(3, 400.0, (0, 0));
    e.p.set_conversation_duration(e.now, Duration::from_secs(5));
    pede(&mut e, "Box!");
    e.troco(3, &TRACK, 400.0..1_600.0, |_, c| c.boxes = true);
    assert_eq!(e.quando(PARAGEM_NO_JOGO), NUNCA);
}

/// As maneiras de desistir: o lembrete não sai contra o que ele quer.
#[test]
fn the_ways_of_giving_up_a_stop() {
    for t in [
        "Não, fico em pista.",
        "Ainda não vou parar.",
        "Não entro nas boxes.",
        "Cancela.",
        "Esquece.",
        "Mudei de ideias, não paro.",
        // Com um motivo que também começa por "não", dizia-se "Não percebi…" e a paragem ficava marcada.
        "Cancela, já não chove.",
        "Afinal não, não tenho danos.",
        "Cancela, afinal não está a chover.",
    ] {
        let mut e = em(3, 400.0, (0, 0));
        pede(&mut e, "Box!");
        e.troco(3, &TRACK, 400.0..1_500.0, |_, _| ());
        assert_eq!(pede(&mut e, t), FICA_FORA, "{t}");
        acaba(&mut e, 3, 1_500.0);
        e.voltas(4..=4, &TRACK);
        assert_eq!((pedida(&e), lembretes(&e).len()), (None, 0), "{t}");
    }
    // Isto não é desistir: fica marcada.
    for t in [
        "Esquece os macios, está a chover.",
        "Esquece, tenho um furo.",
        "Box, não, não tenho pneus.",
    ] {
        let mut e = em(3, 400.0, (0, 0));
        pede(&mut e, "Box!");
        e.troco(3, &TRACK, 400.0..1_500.0, |_, _| ());
        assert_ne!(pede(&mut e, t), FICA_FORA, "{t}");
        assert_eq!(pedida(&e), Some(3), "{t}");
    }
    // Sem nada pedido, "cancela" não se sabe o que é.
    let mut e = em(3, 400.0, (0, 0));
    assert_eq!(pede(&mut e, "Cancela."), NOT_UNDERSTOOD);
    // "Mais uma volta": a paragem passa para a seguinte.
    for t in ["Fico mais uma volta.", "Não paro nesta volta."] {
        let mut e = em(3, 400.0, (0, 0));
        pede(&mut e, "Box!");
        e.troco(3, &TRACK, 400.0..1_500.0, |_, _| ());
        assert_eq!(pede(&mut e, t), FICA_FORA, "{t}");
        assert_eq!(
            e.p.ultima_resposta(),
            Some("Ficas em pista nesta volta. É na volta 4.")
        );
        acaba(&mut e, 3, 1_500.0);
        e.voltas(4..=4, &TRACK);
        assert_eq!(lembretes(&e), [4], "{t}");
    }
}

/// Quem disse que fica em pista não ouve "para nesta volta" na última volta da janela.
#[test]
fn who_stays_out_is_not_told_to_stop_on_the_last_lap_of_the_window() {
    let com = |volta: u8, t: &str| {
        let mut e = em(volta, 1_000.0, (2, 4));
        pede(&mut e, t);
        acaba(&mut e, volta, 1_000.0);
        e.voltas(volta + 1..=5, &TRACK);
        e.quando(WINDOW_LAST)
    };
    assert_eq!(com(3, "Como estão os pneus?"), [4]);
    assert_eq!(com(3, "Não vou parar."), NUNCA);
    // Só falou daquela volta.
    assert_eq!(com(2, "Não paro nesta volta."), [4]);
    // Mudou outra vez de ideias.
    let mut e = em(3, 1_000.0, (2, 4));
    pede(&mut e, "Não vou parar.");
    pede(&mut e, "Box na próxima volta.");
    acaba(&mut e, 3, 1_000.0);
    e.voltas(4..=4, &TRACK);
    let na_ultima = lembretes(&e).into_iter().filter(|v| *v == 4);
    assert_eq!(e.quando(WINDOW_LAST).len() + na_ultima.count(), 1);
}

/// Na última volta da janela calam-se os conselhos das curvas, porque ele vai parar. Se fica em pista, não.
#[test]
fn who_stays_out_still_gets_the_corner_advice() {
    let com = |t: &str| {
        let mut e = Ensaio::corrida();
        e.cena.janela = (4, 7);
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=5, &cedo());
        e.troco(6, &cedo(), 0.0..800.0, |_, _| ());
        pede(&mut e, t);
        e.troco(6, &cedo(), 800.0..LEN + 1.0, |_, _| ());
        e.voltas(7..=7, &cedo());
        e.quando(MAIS_TARDE)
    };
    // O primeiro já estava na fila antes da meta.
    assert_eq!(com("Qual é a minha melhor volta?"), [7]);
    assert_eq!(com("Não vou parar."), [7, 7]);
}

/// Um flashback desfaz o que veio depois, e só isso: o pedido volta a valer.
#[test]
fn a_flashback_brings_back_a_request_undone_after_it() {
    // Entrou nas boxes, bateu, e volta para antes da entrada.
    let mut e = em(3, 400.0, (0, 0));
    pede(&mut e, "Box!");
    e.troco(3, &TRACK, 400.0..3_700.0, |_, _| ());
    e.troco(3, &TRACK, 3_700.0..3_800.0, |_, c| c.boxes = true);
    assert_eq!(pedida(&e), None);
    e.falas.clear();
    e.cena.boxes = false;
    e.troco(3, &TRACK, 1_500.0..LEN + 1.0, |_, _| ());
    assert_eq!((pedida(&e), lembretes(&e)), (Some(3), vec![3]));

    for (volta_a, fica) in [(1_000.0, Some(3)), (300.0, None)] {
        let mut e = em(3, 400.0, (0, 0));
        pede(&mut e, "Box!");
        e.troco(3, &TRACK, 400.0..1_800.0, |_, _| ());
        pede(&mut e, "Afinal não.");
        e.troco(3, &TRACK, 1_800.0..2_000.0, |_, _| ());
        e.troco(3, &TRACK, volta_a..LEN + 1.0, |_, _| ());
        assert_eq!(pedida(&e), fica, "{volta_a}");
        assert_eq!(lembretes(&e).len(), usize::from(fica.is_some()));
    }
}

/// "Poupa os pneus" é uma ordem: não sai como resposta quando já não serve, nem tira conselhos a quem só
/// perguntou.
#[test]
fn asking_about_the_tyres_is_not_an_order_to_save_them() {
    let com = |total: u8, volta: u8, antes: Option<&str>| {
        let mut e = Ensaio::corrida();
        (e.cena.total, e.cena.desgaste) = (total, 50.0);
        e.voltas(1..=volta - 1, &TRACK);
        e.troco(volta, &TRACK, 0.0..500.0, |_, _| ());
        if let Some(t) = antes {
            pede(&mut e, t);
        }
        pede(&mut e, "Como estão os pneus?")
    };
    assert_eq!(com(4, 4, None), VER_PAINEL);
    assert_eq!(com(20, 3, Some("Box!")), VER_PAINEL);

    let conselhos = |pergunta: Option<&str>| {
        let mut e = Ensaio::corrida();
        e.cena.desgaste = 46.0;
        e.voltas(1..=3, &TRACK);
        e.troco(4, &cedo(), 0.0..500.0, |_, _| ());
        if let Some(t) = pergunta {
            pede(&mut e, t);
        }
        e.troco(4, &cedo(), 500.0..LEN + 1.0, |_, _| ());
        e.voltas(5..=9, &cedo());
        e.quando(MAIS_TARDE)
    };
    let sem = conselhos(None);
    assert!(!sem.is_empty());
    assert_eq!(conselhos(Some("Como estão os pneus?")), sem);
}

/// Os pneus gastam-se `por_volta` pontos em cada volta: como o piloto está aos 500 m da volta `volta`.
fn a_gastar(por_volta: f32, volta: u8, total: u8) -> Ensaio {
    let mut e = Ensaio::corrida();
    e.cena.total = total;
    for v in 1..=volta {
        let fim = if v == volta { 500.0 } else { LEN + 1.0 };
        e.cena.desgaste = 3.0 + por_volta * f32::from(v - 1);
        e.troco(v, &TRACK, 0.0..fim, |_, _| ());
    }
    e
}

/// Com o desgaste medido, a resposta é a que a regra dos pneus dava agora: conta com a volta em que ele
/// para, e não tira conselhos a quem só perguntou.
#[test]
fn the_tyre_answer_follows_the_rule_that_gives_the_order() {
    const PNEUS: &str = "Como estão os pneus?";
    // 3,5 pontos por volta e 15 voltas pela frente: chegam ao fim com 70 %, se não os poupar.
    let mut e = a_gastar(3.5, 6, 20);
    assert_eq!(pede(&mut e, PNEUS), SAVE_TYRES, "{:?}", e.falas);
    // Com 5 pontos acabavam com 98 %: nem a poupar lá chegam, e o jogo não diz onde se para. A regra não manda
    // poupar por causa de uma paragem que ainda não conhece, e a resposta também não: agora estão bem, e o
    // ecrã diz com quanto acabavam. Se aguentam até ao fim é outra pergunta.
    let mut sem = a_gastar(5.0, 6, 20);
    assert_eq!(pede(&mut sem, PNEUS), PNEUS_BEM);
    let ecra = sem.p.ultima_resposta().unwrap();
    assert!(ecra.contains("A este ritmo, "), "{ecra}");
    assert_eq!(
        pede(&mut sem, "Os pneus aguentam até ao fim?"),
        PNEUS_NAO_AGUENTAM
    );
    assert!(sem.quando(SAVE_TYRES).is_empty(), "{:?}", sem.falas);
    // Para já na próxima: já não há nada para poupar, e nesta volta muito menos.
    pede(&mut e, "Box na próxima volta.");
    assert_ne!(pede(&mut e, "Os pneus aguentam?"), PNEUS_BEM);
    pede(&mut e, "Box!");
    assert_eq!(pede(&mut e, PNEUS), VER_PAINEL);
    // A ordem já se ouviu, e é a última volta.
    let mut e = a_gastar(3.5, 5, 20);
    assert!(!e.quando(SAVE_TYRES).is_empty(), "{:?}", e.falas);
    e.cena.total = 5;
    e.troco(5, &TRACK, 500.0..900.0, |_, _| ());
    assert_eq!(pede(&mut e, PNEUS), VER_PAINEL);

    // Aguentam se chegarem ao fim da corrida com folga; estarem bem agora não chega.
    let mut e = a_gastar(1.0, 6, 20);
    assert_eq!(pede(&mut e, "Os pneus aguentam até ao fim?"), PNEUS_BEM);
    let ecra = e.p.ultima_resposta().unwrap();
    // Na meta o último desgaste que o jogo deu era de 7 %; faltam 15 voltas.
    assert!(
        ecra.ends_with("A este ritmo, 22 % no fim da corrida."),
        "{ecra}"
    );
    let mut e = a_gastar(1.0, 3, 20);
    assert_eq!(pede(&mut e, PNEUS), PNEUS_BEM);
    assert_eq!(pede(&mut e, "Os pneus aguentam até ao fim?"), VER_PAINEL);
}

/// "Quero saber como estão os pneus" é uma pergunta. Com os pneus calados é querer voltar a ouvir falar
/// deles.
#[test]
fn wanting_to_know_is_a_question_unless_the_topic_is_muted() {
    let t = "Quero saber como estão os pneus.";
    for l in [Lingua::PtPt, Lingua::PtBr] {
        let mut e = em(3, 500.0, (0, 0));
        e.p.set_language(l, Arc::new(|t| Some(t.into())));
        assert_eq!(pede(&mut e, t), PNEUS_BEM);
        e.p.prefs_mut().mute(Topic::Tyres);
        let r = pede(&mut e, t);
        assert_ne!(r, PNEUS_BEM);
        assert!(!e.p.prefs().is_muted(Topic::Tyres), "{r}");
    }
}

/// Com o tema dos pneus calado ele nunca ouviu a ordem: perguntar por eles não o obriga a poupá-los.
#[test]
fn the_answer_about_the_tyres_does_not_take_the_corner_advice_away() {
    let com = |pergunta: &str| {
        let mut e = Ensaio::corrida();
        e.p.prefs_mut().mute(Topic::Tyres);
        let mut r = String::new();
        for v in 1..=9u8 {
            e.cena.desgaste = 3.0 + 3.5 * f32::from(v - 1);
            let c = if v < 6 { TRACK } else { cedo() };
            e.troco(v, &c, 0.0..500.0, |_, _| ());
            if v == 6 {
                r = pede(&mut e, pergunta);
            }
            e.troco(v, &c, 500.0..LEN + 1.0, |_, _| ());
        }
        assert_eq!(e.quando(&r).len(), 1, "{r}: {:?}", e.falas);
        (r, e.quando(MAIS_TARDE))
    };
    let (outra, sem) = com("Qual é a minha melhor volta?");
    assert_ne!(outra, SAVE_TYRES);
    assert!(!sem.is_empty());
    assert_eq!(com("Como estão os pneus?"), (SAVE_TYRES.to_string(), sem));
}

/// "Vou parar na volta doze", "daqui a duas voltas", "na última da janela": lembra-se nessa. Uma volta que
/// já não dá não se promete.
#[test]
fn the_lap_he_says_is_the_one_that_is_remembered() {
    for (t, volta) in [
        ("Vou parar na volta cinco.", Some(5)),
        ("Paro na volta 3.", Some(3)),
        ("Vou parar daqui a duas voltas.", Some(5)),
        ("Vou parar na última volta da janela.", Some(8)),
        ("Vou parar na volta dois.", None),
        ("Vou parar na volta vinte e um.", None),
        ("Vou parar daqui a trinta voltas.", None),
    ] {
        let mut e = em(3, 400.0, (5, 8));
        assert_eq!(pede(&mut e, t), PARAGEM_NO_JOGO, "{t}");
        assert_eq!(pedida(&e), volta, "{t}");
        let ecra = e.p.ultima_resposta().unwrap();
        let quando = match volta {
            None => String::new(),
            Some(3) => " É nesta volta.".into(),
            Some(v) => format!(" É na volta {v}."),
        };
        assert_eq!(ecra, format!("A paragem pede-se no jogo.{quando}"));
    }
    let mut e = em(3, 400.0, (0, 0));
    pede(&mut e, "Vou parar daqui a duas voltas.");
    acaba(&mut e, 3, 400.0);
    e.voltas(4..=5, &TRACK);
    assert_eq!(lembretes(&e), [5]);
    // Sem janela não se sabe qual é a última volta dela.
    pede(&mut e, "Vou parar na última volta da janela.");
    assert_eq!(pedida(&e), None);
    // O jogo mudou a janela: vai com ela.
    let mut e = em(3, 400.0, (4, 6));
    pede(&mut e, "Vou parar na última volta da janela.");
    e.cena.janela = (4, 7);
    acaba(&mut e, 3, 400.0);
    assert_eq!(pedida(&e), Some(7));
}

/// "Bateria cheia" é da percentagem que o ecrã mostra, e não do máximo que se viu.
#[test]
fn a_battery_at_seventy_per_cent_is_not_full() {
    for mj in [2.8, 2.85, 2.9, 3.0, 3.2, 3.5] {
        let mut e = em(3, 500.0, (0, 0));
        e.cena.estado = false;
        bateria(&mut e.p, mj, e.now);
        assert_ne!(pede(&mut e, "Como está a bateria?"), BATERIA_CHEIA, "{mj}");
    }
}

/// Texto estragado, muito comprido ou vazio: responde-se que não se percebeu, e nada muda.
#[test]
fn rubbish_from_the_recognition_changes_nothing() {
    let mut e = em(2, 400.0, (0, 0));
    let antes = e.p.prefs().to_text();
    let longo = "box ".repeat(5_000) + &"ã".repeat(5_000);
    for t in ["", " ", "\u{0}\u{7}", "???", "♥♥♥", longo.as_str()] {
        assert_eq!(pede(&mut e, t), NOT_UNDERSTOOD);
    }
    assert_eq!((pedida(&e), e.p.prefs().to_text()), (None, antes));
}
