//! Um conselheiro que rebenta não cala os outros: em cada momento em que é chamado, desliga-se só ele, o que
//! mandou deixa de valer, fica uma linha no registo, e o carro ao lado e as bandeiras ouvem-se na mesma.
//! **Tudo sintético.** Os erros são de propósito: aparecem na saída dos testes.

use super::mudancas::Ensaio;
use super::radio::vermelha;
use super::*;
use crate::conselheiros::{LEVANTAR, PLANO_VOLTA, Quem};
use crate::pedidos::BOX;
use drivingai_engineer::Lingua;
use drivingai_engineer::car_health::HealthCall;
use drivingai_engineer::race_follow::WINDOW_OPEN;
use drivingai_engineer::speech::corrida::{
    BOX_NESTA_VOLTA, FICA_FORA, PARAGEM_NO_JOGO, VER_PAINEL,
};
use drivingai_engineer::voice_request::NOT_UNDERSTOOD;

/// Os momentos em que se chama um conselheiro.
const MOMENTOS: [&str; 7] = [
    "pacote",
    "progresso",
    "volta",
    "ouvida",
    "por_ouvir",
    "ainda_serve",
    "flashback",
];

/// Uma corrida em que os erros se apanham, como na app.
fn corrida(janela: (u8, u8)) -> Ensaio {
    let mut e = Ensaio::corrida();
    e.cena.janela = janela;
    e.p.conselheiros.rede.apanha = true;
    e
}

fn rebenta(e: &Ensaio, quem: Quem, momento: &'static str) {
    *e.p.conselheiros.rede.rebentar.lock().unwrap() = Some((quem, momento));
}

/// Ainda está para rebentar?
fn por_rebentar(e: &Ensaio) -> bool {
    e.p.conselheiros.rede.rebentar.lock().unwrap().is_some()
}

/// Uma corrida com um carro ao lado, uma amarela, um flashback, pneus gastos e uma bandeira vermelha. `quem`
/// rebenta logo que chegue o `momento`, da volta 2 em diante.
fn acidentada(rebentar: Option<(Quem, &'static str)>, calado: bool) -> Ensaio {
    let mut e = corrida((4, 9));
    if calado {
        for t in Topic::ALL {
            e.p.prefs_mut().mute(t);
        }
    }
    e.voltas(1..=1, &TRACK);
    if let Some((quem, momento)) = rebentar {
        rebenta(&e, quem, momento);
    }
    e.volta(2, &TRACK, |d, c| {
        c.outro = (2_000.0..2_300.0).contains(&d).then_some((-2.0, -2.0));
    });
    e.volta(3, &TRACK, |d, c| {
        c.amarela = (200.0..1_500.0).contains(&d);
    });
    // Um flashback, com uma frase à espera da vez.
    e.troco(4, &TRACK, 0.0..1_800.0, |d, c| {
        c.desgaste = if d > 1_000.0 { 65.0 } else { 5.0 };
    });
    e.troco(4, &TRACK, 1_200.0..LEN + 1.0, |_, _| ());
    e.volta(5, &TRACK, |d, c| {
        c.outro = (2_000.0..2_300.0).contains(&d).then_some((-2.0, -2.0));
    });
    e.troco(6, &TRACK, 0.0..2_000.0, |_, _| ());
    e.cena.ja = vec![vermelha()];
    e.troco(6, &TRACK, 2_000.0..LEN + 1.0, |_, _| ());
    e
}

#[test]
fn whoever_breaks_is_the_only_one_to_go_silent() {
    // Os avisos: o que se ouve com todos os temas que se podem calar calados.
    let avisos = {
        let e = acidentada(None, true);
        let textos: Vec<String> = e.falas.iter().map(|f| f.2.clone()).collect();
        textos
    };
    let so_avisos = |e: &Ensaio| -> Vec<(u8, String)> {
        let ditas = e.falas.iter().filter(|f| avisos.contains(&f.2));
        ditas.map(|f| (f.0, f.2.clone())).collect()
    };
    let sem = acidentada(None, false);
    let certos = so_avisos(&sem);
    for t in [
        "Carro do lado esquerdo.",
        "Bandeira vermelha, volta às boxes.",
    ] {
        assert!(certos.iter().any(|a| a.1 == t), "{t}: {:?}", sem.falas);
    }
    assert!(certos.iter().any(|a| a.0 == 3), "a amarela: {certos:?}");
    assert_eq!(
        certos.iter().filter(|a| a.1.starts_with("Carro ")).count(),
        2
    );
    for quem in Quem::TODOS {
        for momento in MOMENTOS {
            let caso = format!("{quem:?}, {momento}");
            let mut e = acidentada(Some((quem, momento)), false);
            assert!(!por_rebentar(&e), "{caso}: não chegou a rebentar");
            assert_eq!(so_avisos(&e), certos, "{caso}");
            for outro in Quem::TODOS {
                let desligado = e.p.conselheiros.desligado(outro);
                assert_eq!(desligado, outro == quem, "{caso}: {outro:?}");
            }
            // Uma linha para o registo, e só uma vez.
            let erros = e.p.take_advisor_errors();
            assert_eq!(erros.len(), 1, "{caso}: {erros:?}");
            assert!(erros[0].contains(momento), "{caso}: {erros:?}");
            assert!(e.p.take_advisor_errors().is_empty());
            // Os outros continuam: com as boxes ouve-se a ordem de parar; sem elas, volta a ouvir-se que a
            // janela abriu.
            let (ordem, aberta) = (e.quando(BOX_NESTA_VOLTA), e.quando(WINDOW_OPEN));
            if quem == Quem::Boxes {
                assert!(!aberta.is_empty(), "{caso}: {:?}", e.falas);
            } else {
                assert!(
                    ordem.contains(&4) && aberta.is_empty(),
                    "{caso}: {:?}",
                    e.falas
                );
            }
            // Na sessão seguinte voltam todos.
            let agora = e.now;
            e.p.on_datagram(&with_uid(race_session(20, 4, 9), 77), agora + 100);
            assert!(!e.p.conselheiros.desligado(quem), "{caso}");
        }
    }
}

/// O que o conselheiro das boxes sabe é lido por outros: as prioridades (a volta em que ele para), os pneus, os
/// pedidos, o plano, e o próprio agente em cada pacote. Se a conta dele rebentar aí, desliga-se ele, e não quem
/// perguntou, e o agente continua.
#[test]
fn a_rule_that_breaks_while_another_reads_it_turns_off_its_owner() {
    let leituras = (0..12).chain([40, 41, 42, 900, 901, 902]);
    for n in leituras {
        let mut e = corrida((4, 9));
        e.voltas(1..=3, &TRACK);
        e.p.conselheiros.rede.espera = n.into();
        rebenta(&e, Quem::Boxes, "leitura");
        e.volta(4, &TRACK, |d, c| {
            c.outro = (2_000.0..2_300.0).contains(&d).then_some((-2.0, -2.0));
        });
        assert!(!por_rebentar(&e), "{n}: não chegou a rebentar");
        for outro in Quem::TODOS {
            let desligado = e.p.conselheiros.desligado(outro);
            assert_eq!(desligado, outro == Quem::Boxes, "{n}: {outro:?}");
        }
        let erros = e.p.take_advisor_errors();
        assert_eq!(erros.len(), 1, "{n}: {erros:?}");
        assert!(erros[0].contains("chamada às boxes") && erros[0].contains("leitura"));
        // Já não manda parar, e o resto ouve-se.
        assert!(!e.p.para_nesta_volta() && e.p.volta_da_paragem().is_none());
        assert_eq!(
            e.quando("Carro do lado esquerdo."),
            [4],
            "{n}: {:?}",
            e.falas
        );
        assert_eq!(e.quando(BOX_NESTA_VOLTA), [0u8; 0], "{n}");
    }
    // Rebenta com a ordem já na fila: já não se diz.
    let mut e = corrida((4, 9));
    e.voltas(1..=3, &TRACK);
    e.p.speaking_until_ms = e.now + 200_000;
    e.troco(4, &TRACK, 0.0..2_500.0, |_, _| ());
    assert!(e.p.arbiter.waiting(BOX));
    rebenta(&e, Quem::Boxes, "leitura");
    e.p.speaking_until_ms = 0;
    e.troco(4, &TRACK, 2_500.0..LEN + 1.0, |_, _| ());
    assert_eq!(e.quando(BOX_NESTA_VOLTA), [0u8; 0], "{:?}", e.falas);
    // O que as prioridades sabem, lido por uma pergunta: os pedidos continuam.
    let mut e = corrida((0, 0));
    e.voltas(1..=2, &TRACK);
    rebenta(&e, Quem::Prioridades, "leitura");
    e.troco(3, &TRACK, 0.0..700.0, |_, _| ());
    e.p.on_driver_said("Onde estou a perder tempo?", e.now);
    e.troco(3, &TRACK, 700.0..1_000.0, |_, _| ());
    assert!(e.p.conselheiros.desligado(Quem::Prioridades));
    assert!(!e.p.conselheiros.desligado(Quem::Pedidos));
}

/// Rebenta a esquecer a sessão de antes: a nova começa sem ele, e só sem ele.
#[test]
fn one_that_breaks_when_the_session_changes_is_off_in_the_new_one() {
    for quem in Quem::TODOS {
        let mut e = corrida((4, 9));
        e.voltas(1..=2, &TRACK);
        rebenta(&e, quem, "sessao_nova");
        let agora = e.now;
        e.p.on_datagram(&with_uid(race_session(20, 4, 9), 77), agora + 100);
        for outro in Quem::TODOS {
            assert_eq!(e.p.conselheiros.desligado(outro), outro == quem);
        }
    }
}

/// Este rebenta agora, com um pacote qualquer. (Só com ele: o resto do agente ainda não limpou nada.)
fn rebenta_ja(e: &mut Ensaio, quem: Quem) {
    rebenta(e, quem, "pacote");
    let pacote = parse(&vermelha()).unwrap();
    e.p.conselheiros_pacote(&pacote, e.now);
    assert!(e.p.conselheiros.desligado(quem));
}

/// O que ele tinha mandado já não vale, e o que esperava pela vez não se diz.
#[test]
fn the_orders_of_one_that_broke_do_not_live_on() {
    // Poupar combustível: a ordem e onde levantar o pé são dos pneus e do combustível.
    let mut e = corrida((0, 0));
    e.volta(1, &TRACK, |_, c| c.kg = Some(20.0));
    for n in 2..=5 {
        e.volta(n, &TRACK, |d, c| {
            c.kg = Some(20.0 - 1.6 * (f32::from(n - 1) + d / LEN));
        });
    }
    assert!(
        !e.quando(HealthCall::SaveFuel.text()).is_empty(),
        "{:?}",
        e.falas
    );
    assert!(e.p.conselheiros.ordens.fuel);
    let vale = |m: &str| Message::new(m, Topic::Fuel, Priority::Low, "Uma frase.", 0, 9_999_999);
    e.p.speaking_until_ms = e.now + 60_000;
    e.p.arbiter.push(vale(LEVANTAR), &DriverPrefs::default());
    e.p.conselheiros.ordens.lift.push(3);
    rebenta_ja(&mut e, Quem::Pneus);
    let ordens = &e.p.conselheiros.ordens;
    assert!(!ordens.fuel && ordens.lift.is_empty(), "{ordens:?}");
    assert!(!e.p.arbiter.waiting(LEVANTAR));
    // "Paramos na volta N." e "Box nesta volta.", com as boxes a rebentar antes de se dizerem.
    for (volta, d, chave) in [(2, 300.0, PLANO_VOLTA), (4, 2_500.0, BOX)] {
        let mut e = corrida((4, 9));
        e.voltas(1..=volta - 1, &TRACK);
        e.p.speaking_until_ms = e.now + 200_000;
        e.troco(volta, &TRACK, 0.0..d, |_, _| ());
        assert!(e.p.arbiter.waiting(chave), "{chave}");
        rebenta_ja(&mut e, Quem::Boxes);
        assert!(!e.p.arbiter.waiting(chave), "{chave}");
        assert!(!e.p.para_nesta_volta(), "não manda nada");
    }
}

/// Os pedidos por voz: quem fala ouve sempre alguma coisa, e o ecrã diz, na língua dele, que pararam. A paragem
/// que tinha pedido já não se lembra, e quem o chama é outra vez o engenheiro.
#[test]
fn when_the_requests_break_he_is_told() {
    for momento in ["falou", "progresso"] {
        let mut e = corrida((4, 9));
        e.voltas(1..=1, &TRACK);
        e.troco(2, &TRACK, 0.0..700.0, |_, _| ());
        rebenta(&e, Quem::Pedidos, momento);
        let r = e.p.on_driver_said("Vou parar na volta sete.", e.now);
        let esperada = if momento == "falou" {
            VER_PAINEL
        } else {
            PARAGEM_NO_JOGO
        };
        assert_eq!(r.as_deref(), Some(esperada));
        e.troco(2, &TRACK, 700.0..LEN + 1.0, |_, _| ());
        assert_eq!(e.quando(VER_PAINEL), [2], "{:?}", e.falas);
        assert!(
            e.p.ultima_resposta()
                .unwrap()
                .contains("pedidos por voz pararam")
        );
        // Volta a falar: outra vez o mesmo, e não o silêncio nem "não percebi".
        e.troco(3, &TRACK, 0.0..700.0, |_, _| ());
        assert_eq!(
            e.p.on_driver_said("Box!", e.now).as_deref(),
            Some(VER_PAINEL)
        );
        assert_eq!(
            e.p.on_driver_said("Quando paramos?", e.now).as_deref(),
            Some(VER_PAINEL)
        );
        assert_eq!(e.p.on_driver_not_heard(e.now), NOT_UNDERSTOOD);
        // O que ele muda no engenheiro não depende disto.
        let r = e.p.on_driver_said("Fala menos.", e.now);
        assert_eq!(
            e.p.prefs.detail,
            drivingai_engineer::Detail::Minimal,
            "{r:?}"
        );
        e.troco(3, &TRACK, 700.0..LEN + 1.0, |_, _| ());
        e.voltas(4..=8, &TRACK);
        assert_eq!(e.quando(BOX_NESTA_VOLTA), [4], "{:?}", e.falas);
        assert_eq!(e.p.take_advisor_errors().len(), 1);
    }
    // Em cada língua, e sem o que ele disse.
    for (l, isto, fica) in [
        (Lingua::PtPt, "pedidos por voz pararam", "Fico em pista"),
        (Lingua::PtBr, "Se você pediu uma parada", "Fico na pista"),
        (Lingua::EsEs, "peticiones por voz", "Me quedo en pista"),
        (Lingua::EnGb, "Voice requests", "Stay out"),
    ] {
        let mut e = corrida((0, 0));
        e.p.set_language(l, Arc::new(|t| Some(t.to_string())));
        e.voltas(1..=1, &TRACK);
        rebenta(&e, Quem::Pedidos, "falou");
        assert_eq!(
            e.p.on_driver_said("box", e.now).as_deref(),
            Some(VER_PAINEL)
        );
        assert!(e.p.ultima_resposta().unwrap().contains(isto), "{l:?}");
        let erros = e.p.take_advisor_errors();
        assert!(!erros[0].to_lowercase().contains("box"), "{erros:?}");
        // O ecrã diz com que palavras ainda pode calar o engenheiro, e elas percebem-se.
        assert!(e.p.ultima_resposta().unwrap().contains(fica), "{l:?}");
        assert_eq!(e.p.on_driver_said(fica, e.now).as_deref(), Some(FICA_FORA));
    }
}

/// "Fico em pista" continua a valer com os pedidos parados: o que disse antes, e o que disser depois. Senão o
/// engenheiro mandava-o parar até ao fim, e ele já não o podia calar.
#[test]
fn he_can_still_stay_out_after_the_requests_break() {
    let com = |antes: bool, momento: &'static str| {
        let mut e = corrida((6, 6));
        e.cena.desgaste = 65.0;
        e.troco(1, &TRACK, 0.0..LEN + 1.0, |_, _| ());
        e.troco(2, &TRACK, 0.0..700.0, |_, _| ());
        if antes {
            let r = e.p.on_driver_said("Fico em pista.", e.now);
            assert_eq!(r.as_deref(), Some(FICA_FORA));
        }
        e.troco(2, &TRACK, 700.0..LEN + 1.0, |_, _| ());
        e.voltas(3..=3, &TRACK);
        rebenta(&e, Quem::Pedidos, momento);
        if momento == "falou" {
            e.p.on_driver_said("Quando paramos?", e.now);
        }
        e.voltas(4..=5, &TRACK);
        assert!(e.p.conselheiros.desligado(Quem::Pedidos));
        e
    };
    for momento in ["falou", "progresso", "volta"] {
        let mut e = com(true, momento);
        e.voltas(6..=12, &TRACK);
        assert_eq!(e.quando(BOX_NESTA_VOLTA), [0u8; 0], "{momento}");
    }
    // Não o tinha dito: ouve a ordem, e cala-a nessa altura. Uma frase cortada não chega para isso.
    let mut e = com(false, "progresso");
    e.troco(6, &TRACK, 0.0..3_300.0, |_, _| ());
    assert_eq!(e.quando(BOX_NESTA_VOLTA), [6]);
    let r = e.p.on_driver_said_cut("Fico em pista.", e.now);
    assert_eq!(r.as_deref(), Some(VER_PAINEL));
    let r = e.p.on_driver_said("Fico em pista.", e.now);
    assert_eq!(r.as_deref(), Some(FICA_FORA));
    e.troco(6, &TRACK, 3_300.0..LEN + 1.0, |_, _| ());
    e.voltas(7..=10, &TRACK);
    assert_eq!(e.quando(BOX_NESTA_VOLTA), [6], "{:?}", e.falas);
    // Parou na mesma: a paragem seguinte é outra, e volta a ser chamado.
    (e.cena.paragens, e.cena.desgaste) = (1, 5.0);
    e.voltas(11..=11, &TRACK);
    e.cena.janela = (16, 16);
    e.voltas(12..=16, &TRACK);
    assert_eq!(e.quando(BOX_NESTA_VOLTA), [6, 16], "{:?}", e.falas);
    // Na sessão seguinte não sobra nada disto.
    let mut e = com(true, "falou");
    let agora = e.now;
    e.p.on_datagram(&with_uid(race_session(20, 4, 9), 77), agora + 100);
    assert!(!e.p.conselheiros.pedidos.fica_em(&e.p.corrida_com_trocas()));
}

/// Sem rebentar, nada disto se nota: nenhuma linha no registo, e todos ligados.
#[test]
fn a_race_where_nothing_breaks_leaves_nothing_in_the_log() {
    let mut e = acidentada(None, false);
    assert!(e.p.take_advisor_errors().is_empty());
    for quem in Quem::TODOS {
        assert!(!e.p.conselheiros.desligado(quem));
    }
}
