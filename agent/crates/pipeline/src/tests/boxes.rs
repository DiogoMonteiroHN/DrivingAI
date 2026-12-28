//! O engenheiro chama o piloto às boxes por iniciativa própria: a volta dita duas voltas antes, a ordem na
//! volta ideal, e outra vez com os pneus gastos. O que ele disse ao rádio manda mais. **Tudo sintético.** A
//! corrida inteira está em [`super::corrida_inteira`].

use super::mudancas::{Cena, Ensaio, cedo};
use super::radio::vermelha;
use super::*;
use crate::conselheiros::{JANELA_DEPOIS, PLANO_VOLTA, TROCA_SEM_PARAGEM};
use drivingai_engineer::car_health::{FRONT_WING, WORN};
use drivingai_engineer::race_follow::{SC_PIT, WINDOW_LAST, WINDOW_OPEN};
use drivingai_engineer::speech::corrida::{BOX_NESTA_VOLTA, FICA_FORA, JA_PARASTE, VER_PAINEL};
use drivingai_engineer::stint::SAVE_TYRES;

const NUNCA: [u8; 0] = [];

/// Uma corrida de 20 voltas com esta janela e este desgaste.
fn corrida(janela: (u8, u8), desgaste: f32) -> Ensaio {
    let mut e = Ensaio::corrida();
    (e.cena.janela, e.cena.desgaste) = (janela, desgaste);
    e
}

/// As voltas em que se ouviu "Box nesta volta.", sempre entre 60 % e 85 % da volta.
fn ordens(e: &Ensaio) -> Vec<u8> {
    let ditas = e.falas.iter().filter(|f| f.2 == BOX_NESTA_VOLTA);
    for (v, d, _) in ditas.clone() {
        assert!((0.60..=0.85).contains(&(d / LEN)), "volta {v}, {d} m");
    }
    ditas.map(|f| f.0).collect()
}

/// As vezes em que se ouviu em que volta se para.
fn anuncios(e: &Ensaio) -> Vec<(u8, &str)> {
    let ditas = e.falas.iter().filter(|f| f.2.starts_with("Paramos na "));
    ditas.map(|f| (f.0, f.2.as_str())).collect()
}

fn pede(e: &mut Ensaio, texto: &str) -> String {
    e.p.on_driver_said(texto, e.now).expect("há resposta")
}

/// Dá as voltas até aos `d` metros da volta `n`.
fn ate(e: &mut Ensaio, de: u8, n: u8, d: f32) {
    e.voltas(de..=n - 1, &TRACK);
    e.troco(n, &TRACK, 0.0..d, |_, _| ());
}

fn acaba(e: &mut Ensaio, n: u8, d: f32) {
    e.troco(n, &TRACK, d..LEN + 1.0, |_, _| ());
}

#[test]
fn he_is_told_the_lap_two_laps_before_and_to_box_on_it() {
    for (janela, ultima) in [((6, 6), &NUNCA[..]), ((6, 8), &[8]), ((6, 20), &[])] {
        let mut e = corrida(janela, 5.0);
        e.voltas(1..=12, &TRACK);
        assert_eq!(
            (anuncios(&e), ordens(&e)),
            (vec![(4, "Paramos na volta 6.")], vec![6]),
            "{janela:?}: {:?}",
            e.falas
        );
        // Na mesma volta não se diz também que a janela abriu, nem depois.
        assert_eq!(e.quando(WINDOW_OPEN), NUNCA, "{janela:?}");
        assert_eq!(e.quando(WINDOW_LAST), ultima, "{janela:?}");
    }
    // Sem janela, ou fora das regras de corrida, nada disto.
    let mut e = corrida((0, 0), 80.0);
    e.voltas(1..=8, &TRACK);
    assert_eq!((anuncios(&e), ordens(&e)), (vec![], vec![]));
    let mut e = corrida((3, 5), 80.0);
    e.p.set_driving_mode(Some(DrivingMode::Qualifying));
    e.voltas(1..=5, &TRACK);
    assert_eq!((anuncios(&e), ordens(&e)), (vec![], vec![]));
    assert_eq!(e.quando(WINDOW_OPEN), [3]);
}

/// Com os pneus gastos repete-se de duas em duas voltas, três vezes no máximo, e nunca nas últimas voltas. "Última
/// volta da janela" também conta como ordem: a seguinte só vem duas voltas depois.
#[test]
fn with_worn_tyres_it_is_repeated_and_then_it_stops() {
    let com = |janela, total: u8, desgaste: f32| {
        let mut e = corrida(janela, desgaste);
        e.cena.total = total;
        e.voltas(1..=total, &TRACK);
        (ordens(&e), e.quando(WINDOW_LAST))
    };
    assert_eq!(com((4, 4), 16, 65.0), (vec![4, 6, 8, 10], vec![]));
    assert_eq!(com((4, 7), 16, 65.0), (vec![4, 6, 9, 11], vec![7]));
    assert_eq!(
        com((4, 4), 9, 65.0),
        (vec![4], vec![]),
        "a 6 já é das últimas"
    );
    assert_eq!(com((4, 4), 16, 55.0), (vec![4], vec![]));
}

/// "Box nesta volta." nunca se ouve duas vezes na mesma volta, venha de onde vier.
#[test]
fn it_is_never_said_twice_on_the_same_lap() {
    // Perguntou antes, e a resposta foi essa.
    let mut e = corrida((4, 8), 65.0);
    ate(&mut e, 1, 4, 700.0);
    assert_eq!(pede(&mut e, "Quando paramos?"), BOX_NESTA_VOLTA);
    acaba(&mut e, 4, 700.0);
    e.voltas(5..=6, &TRACK);
    assert_eq!(e.quando(BOX_NESTA_VOLTA), [4, 6], "{:?}", e.falas);
    // Perguntou com a ordem à espera da vez (a voz ocupada): sai uma das duas.
    let mut e = corrida((4, 8), 5.0);
    ate(&mut e, 1, 4, 2_400.0);
    e.p.speaking_until_ms = e.now + 4_000;
    e.troco(4, &TRACK, 2_400.0..2_560.0, |_, _| ());
    assert!(e.p.arbiter.waiting(crate::pedidos::BOX));
    pede(&mut e, "Quando paramos?");
    acaba(&mut e, 4, 2_560.0);
    assert_eq!(e.quando(BOX_NESTA_VOLTA), [4], "{:?}", e.falas);
    // Pediu "box" na volta da ordem, antes e depois de a ouvir: é uma só, e na volta seguinte o lembrete do que
    // pediu, como sempre.
    for d in [700.0, 3_300.0] {
        let mut e = corrida((4, 4), 5.0);
        ate(&mut e, 1, 4, d);
        pede(&mut e, "Box!");
        acaba(&mut e, 4, d);
        e.voltas(5..=7, &TRACK);
        assert_eq!(ordens(&e), [4, 5], "{d}: {:?}", e.falas);
    }
    // O lembrete do que pediu também não se diz a quem já ouviu a resposta.
    let mut e = corrida((0, 0), 5.0);
    ate(&mut e, 1, 3, 700.0);
    pede(&mut e, "Box na próxima volta.");
    acaba(&mut e, 3, 700.0);
    e.troco(4, &TRACK, 0.0..700.0, |_, _| ());
    assert_eq!(pede(&mut e, "Quando paramos?"), BOX_NESTA_VOLTA);
    acaba(&mut e, 4, 700.0);
    assert_eq!(e.quando(BOX_NESTA_VOLTA), [4], "{:?}", e.falas);
}

/// Disse que não para: calam-se logo, saem da fila, e só voltam se ele voltar a pedir.
#[test]
fn who_says_he_stays_out_is_not_called_until_he_asks_again() {
    // Antes da volta ideal, e depois de ouvir a ordem.
    for (volta, d, ouviu) in [(3, 400.0, vec![]), (4, 3_300.0, vec![4])] {
        for t in ["Fico em pista.", "Afinal não paro."] {
            let mut e = corrida((4, 4), 65.0);
            ate(&mut e, 1, volta, d);
            assert_eq!(pede(&mut e, t), FICA_FORA, "{t}");
            acaba(&mut e, volta, d);
            e.voltas(volta + 1..=9, &TRACK);
            assert_eq!(ordens(&e), ouviu, "{t}: {:?}", e.falas);
            // Volta a pedir: ouve o lembrete, e quem não parou volta a ser chamado.
            pede(&mut e, "Box na próxima volta.");
            e.voltas(10..=13, &TRACK);
            assert_eq!(ordens(&e)[ouviu.len()..], [10, 11, 13], "{t}");
        }
    }
    // Com a ordem, ou a volta, ainda à espera de vez: saem da fila no mesmo instante.
    for (volta, d, chave) in [(2, 300.0, PLANO_VOLTA), (4, 2_500.0, crate::pedidos::BOX)] {
        for t in ["Fico em pista.", "Vou parar na volta nove."] {
            let mut e = corrida((4, 8), 5.0);
            e.voltas(1..=volta - 1, &TRACK);
            e.p.speaking_until_ms = e.now + 200_000;
            e.troco(volta, &TRACK, 0.0..d, |_, _| ());
            assert!(e.p.arbiter.waiting(chave), "{chave}");
            pede(&mut e, t);
            assert!(!e.p.arbiter.waiting(chave), "{chave}, {t}");
            e.p.speaking_until_ms = 0;
            acaba(&mut e, volta, d);
            e.voltas(volta + 1..=7, &TRACK);
            // (Na 4 já tinha ouvido a volta, duas antes.)
            assert_eq!(anuncios(&e).len(), usize::from(volta == 4), "{t}");
            assert_eq!(ordens(&e), NUNCA, "{t}: {:?}", e.falas);
        }
    }
    // "Cancela", na volta em que o engenheiro o chamou, é a paragem.
    let mut e = corrida((4, 4), 65.0);
    ate(&mut e, 1, 4, 3_300.0);
    assert_eq!(pede(&mut e, "Cancela."), FICA_FORA);
    e.voltas(5..=7, &TRACK);
    assert_eq!(ordens(&e), [4]);
}

/// Pediu outra volta: ouve o lembrete dela, e não a ordem do engenheiro.
#[test]
fn who_asked_for_another_lap_hears_the_reminder_for_it() {
    let mut e = corrida((4, 9), 65.0);
    ate(&mut e, 1, 3, 400.0);
    pede(&mut e, "Vou parar na volta seis.");
    acaba(&mut e, 3, 400.0);
    e.voltas(4..=8, &TRACK);
    // (Na 7 ainda vale o que pediu; duas voltas depois, com os pneus gastos, volta a chamá-lo o engenheiro.)
    assert_eq!(ordens(&e), [6, 7], "{:?}", e.falas);
    e.voltas(9..=11, &TRACK);
    assert_eq!(
        (ordens(&e), e.quando(WINDOW_LAST)),
        (vec![6, 7, 11], vec![9])
    );
    // "Mais uma volta", na volta da ordem: é na seguinte.
    let mut e = corrida((4, 9), 5.0);
    ate(&mut e, 1, 4, 1_000.0);
    assert_eq!(pede(&mut e, "Fico mais uma volta."), FICA_FORA);
    assert_eq!(
        e.p.ultima_resposta(),
        Some("Ficas em pista nesta volta. É na volta 5.")
    );
    acaba(&mut e, 4, 1_000.0);
    e.voltas(5..=5, &TRACK);
    assert_eq!(ordens(&e), [5], "{:?}", e.falas);
    // Dita antes, não muda nada: era sobre essa volta.
    let mut e = corrida((4, 9), 5.0);
    ate(&mut e, 1, 3, 1_000.0);
    pede(&mut e, "Fico mais uma volta.");
    acaba(&mut e, 3, 1_000.0);
    e.voltas(4..=4, &TRACK);
    assert_eq!(ordens(&e), [4], "{:?}", e.falas);
}

/// Já nas boxes, com a bandeira vermelha, ou com o tema dos pneus calado: não se chama.
#[test]
fn he_is_not_called_when_it_makes_no_sense() {
    let mut e = corrida((4, 4), 65.0);
    ate(&mut e, 1, 4, 2_300.0);
    e.cena.boxes = true;
    acaba(&mut e, 4, 2_300.0);
    assert_eq!(ordens(&e), NUNCA);
    let mut e = corrida((4, 4), 65.0);
    ate(&mut e, 1, 4, 2_000.0);
    e.cena.ja = vec![vermelha()];
    acaba(&mut e, 4, 2_000.0);
    assert_eq!(ordens(&e), NUNCA);
    let mut e = corrida((4, 6), 65.0);
    e.p.prefs_mut().mute(Topic::Tyres);
    e.voltas(1..=6, &TRACK);
    assert_eq!((anuncios(&e), ordens(&e)), (vec![], vec![]));
    // A voz não tem a frase gravada: fica a de antes.
    let mut e = corrida((4, 6), 5.0);
    e.p.set_recorded(Recorded::new(|t| t != BOX_NESTA_VOLTA));
    e.voltas(1..=6, &TRACK);
    assert_eq!((ordens(&e), e.quando(WINDOW_OPEN)), (vec![], vec![4]));
    // Com o Safety Car em pista já ouviu que é boa altura: não se lhe fala de uma volta que está para vir.
    let mut e = corrida((6, 8), 5.0);
    e.voltas(1..=2, &TRACK);
    e.cena.sc = 1;
    e.voltas(3..=5, &TRACK);
    assert_eq!((e.quando(SC_PIT), anuncios(&e)), (vec![3], vec![]));
}

/// Um flashback para antes da ordem desfá-la: diz-se outra vez. Para depois dela, não.
#[test]
fn a_flashback_puts_the_order_back() {
    for (volta_a, outra_vez) in [(2_000.0, true), (3_350.0, false)] {
        let mut e = corrida((4, 8), 5.0);
        ate(&mut e, 1, 4, 3_400.0);
        assert_eq!(ordens(&e), [4]);
        e.troco(4, &TRACK, volta_a..LEN + 1.0, |_, _| ());
        assert_eq!(ordens(&e).len(), if outra_vez { 2 } else { 1 }, "{volta_a}");
        assert_eq!(anuncios(&e).len(), 1);
    }
    // Para antes da paragem: a ordem dessa volta volta a valer.
    let mut e = corrida((4, 8), 5.0);
    ate(&mut e, 1, 4, 3_400.0);
    e.cena.boxes = true;
    acaba(&mut e, 4, 3_400.0);
    (e.cena.boxes, e.cena.paragens) = (false, 1);
    e.troco(5, &TRACK, 0.0..400.0, |_, _| ());
    e.cena.paragens = 0;
    e.volta_s -= 80.0;
    e.troco(4, &TRACK, 1_500.0..3_400.0, |_, _| ());
    assert_eq!(ordens(&e), [4, 4], "{:?}", e.falas);
}

/// Depois da primeira paragem só conta uma janela que não pode ser a antiga. ⚠️ Por confirmar no jogo qual é que
/// ele dá: em cada volta fica na sombra.
#[test]
fn the_second_stop_follows_the_same_rules_if_the_game_gives_a_new_window() {
    let com = |nova: (u8, u8), desde: u8, antes: Option<&str>| {
        let mut e = corrida((4, 5), 5.0);
        ate(&mut e, 1, 3, 400.0);
        if let Some(t) = antes {
            pede(&mut e, t);
        }
        acaba(&mut e, 3, 400.0);
        e.voltas(4..=4, &TRACK);
        e.cena.paragens = 1;
        for n in 5..=16 {
            e.cena.janela = if n >= desde { nova } else { (4, 5) };
            e.volta(n, &TRACK, |_, _| ());
        }
        e
    };
    let mut e = com((11, 13), 6, None);
    assert_eq!(
        (anuncios(&e), ordens(&e)),
        (
            vec![(2, "Paramos na volta 4."), (9, "Paramos na volta 11.")],
            vec![4, 11]
        )
    );
    // "Última volta da janela" ainda é só a da primeira.
    assert_eq!(e.quando(WINDOW_LAST), NUNCA);
    let linhas = e.p.take_shadow();
    let linhas: Vec<_> = linhas.iter().filter(|l| l.rule == JANELA_DEPOIS).collect();
    let voltas: Vec<u8> = linhas.iter().map(|l| l.lap).collect();
    assert_eq!(voltas, (5..=16).collect::<Vec<u8>>(), "uma por volta");
    assert_eq!(
        linhas[0].values,
        [
            ("ideal", 4.0),
            ("ultima", 5.0),
            ("paragens", 1.0),
            ("parou_na", 5.0),
            ("vale", 0.0)
        ]
    );
    assert_eq!(linhas[3].values[0], ("ideal", 11.0));
    assert_eq!(linhas[3].values[4], ("vale", 1.0));
    assert!(linhas.iter().all(|l| l.would_say.is_empty()));
    // A janela antiga, ou perto dela: nada. Quem disse que não parava, e parou, volta a ser chamado.
    for nova in [(4, 5), (8, 9), (0, 0), (18, 19)] {
        assert_eq!(ordens(&com(nova, 6, None)), [4], "{nova:?}");
    }
    assert_eq!(ordens(&com((11, 13), 6, Some("Não vou parar."))), [11]);
}

/// Depois de parar, "quando paramos?", "vou parar" e a janela da app contam com a mesma janela que a voz.
#[test]
fn everything_agrees_about_the_second_window() {
    let mut e = corrida((4, 5), 5.0);
    e.voltas(1..=4, &TRACK);
    e.cena.paragens = 1;
    e.voltas(5..=5, &TRACK);
    assert_eq!(pede(&mut e, "Quando paramos?"), JA_PARASTE);
    assert_eq!(e.p.paragem().unwrap().janela, None);
    e.cena.janela = (12, 14);
    e.voltas(6..=7, &TRACK);
    assert_eq!(pede(&mut e, "Quando paramos?"), "Paramos na volta 12.");
    assert_eq!(e.p.paragem().unwrap().janela, Some((12, 14)));
    pede(&mut e, "Vou parar.");
    assert_eq!(e.p.paragem().unwrap().pedida, Some(12));
}

/// Na volta em que o engenheiro o chama não se fala de curvas nem de pneus, como na volta que ele pede.
#[test]
fn nothing_goes_against_the_order_on_its_lap() {
    let com = |janela: (u8, u8), desgaste: f32| {
        let mut e = corrida(janela, 5.0);
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=6, &cedo());
        e.cena.desgaste = desgaste;
        e.volta(7, &cedo(), |_, _| ());
        let curvas = e
            .falas
            .iter()
            .filter(|f| f.0 == 7 && f.2.contains("urva 1"));
        (curvas.count(), e.quando(WORN), ordens(&e))
    };
    let (curvas, gastos, _) = com((0, 0), 75.0);
    assert!(curvas > 0 && gastos == [7], "{curvas} {gastos:?}");
    assert_eq!(com((7, 9), 75.0), (0, vec![], vec![7]));
    // Perguntou pelos pneus nessa volta: vê os números, e não ouve que os poupe.
    let mut e = corrida((6, 9), 40.0);
    for n in 1..=5 {
        e.volta(n, &TRACK, |_, c| c.desgaste = 5.0 + 5.0 * f32::from(n));
    }
    e.troco(6, &TRACK, 0.0..700.0, |_, _| ());
    assert_ne!(pede(&mut e, "Como estão os pneus?"), SAVE_TYRES);
}

/// "Vou parar" e "vou às boxes" são a resposta natural à ordem: na volta em que o engenheiro o manda parar são
/// para essa volta, antes e depois de a ouvir. Só depois dos 85 %, em que já não dá, é que passam para a seguinte.
#[test]
fn saying_he_stops_on_the_lap_of_the_order_is_about_that_lap() {
    let nesta = "A paragem pede-se no jogo. É nesta volta.";
    for t in ["Vou parar.", "Vou às boxes."] {
        for (d, pedida, escrito, ouviu) in [
            (700.0, 4, nesta, &[4, 5][..]),
            (3_300.0, 4, nesta, &[4, 5]),
            (
                3_800.0,
                5,
                "A paragem pede-se no jogo. É na volta 5.",
                &[4, 5, 6],
            ),
        ] {
            let mut e = corrida((4, 8), 5.0);
            ate(&mut e, 1, 4, d);
            pede(&mut e, t);
            assert_eq!(e.p.ultima_resposta(), Some(escrito), "{t} {d}");
            assert_eq!(e.p.paragem().unwrap().pedida, Some(pedida), "{t} {d}");
            acaba(&mut e, 4, d);
            e.voltas(5..=7, &TRACK);
            // (O lembrete do que pediu ouve-se nessa volta e na seguinte, a quem não parou.)
            assert_eq!(ordens(&e), ouviu, "{t} {d}: {:?}", e.falas);
        }
    }
}

/// Quem ia ouvir a ordem e diz que fica em pista já decidiu: "Janela de paragem aberta." logo a seguir era
/// tornar a falar-lhe do que ele recusou. Com a corrida parada, nada disto se diz.
#[test]
fn the_open_window_is_not_said_right_after_he_refuses_to_stop() {
    for t in ["Fico em pista.", "Afinal não paro."] {
        // Na volta ideal, antes de ouvir a ordem, e na seguinte sem a ter ouvido (a voz esteve ocupada).
        for (volta, d) in [(4, 700.0), (5, 700.0)] {
            let mut e = corrida((4, 8), 5.0);
            e.voltas(1..=3, &TRACK);
            if volta == 5 {
                e.p.speaking_until_ms = e.now + 200_000;
                e.voltas(4..=4, &TRACK);
                e.p.speaking_until_ms = 0;
            }
            e.troco(volta, &TRACK, 0.0..d, |_, _| ());
            assert_eq!(pede(&mut e, t), FICA_FORA);
            acaba(&mut e, volta, d);
            e.voltas(volta + 1..=8, &TRACK);
            assert_eq!(e.quando(WINDOW_OPEN), NUNCA, "{t} {volta}: {:?}", e.falas);
            assert_eq!((ordens(&e), e.quando(WINDOW_LAST)), (vec![], vec![]));
        }
    }
    // Um flashback para antes de o dizer: volta a ser chamado, e não a ouvir que a janela abriu.
    let mut e = corrida((4, 8), 5.0);
    ate(&mut e, 1, 4, 1_500.0);
    pede(&mut e, "Fico em pista.");
    e.troco(4, &TRACK, 1_500.0..1_900.0, |_, _| ());
    e.troco(4, &TRACK, 1_000.0..LEN + 1.0, |_, _| ());
    assert_eq!((ordens(&e), e.quando(WINDOW_OPEN)), (vec![4], vec![]));
    // Bandeira vermelha, na volta ideal e na última da janela: já se manda toda a gente às boxes.
    for (janela, volta) in [((6, 6), 6), ((6, 9), 6), ((3, 6), 6)] {
        let mut e = corrida(janela, 5.0);
        ate(&mut e, 1, volta, 200.0);
        let antes = e.falas.len();
        e.cena.ja = vec![vermelha()];
        acaba(&mut e, volta, 200.0);
        let depois = e.falas[antes..].iter().map(|f| f.2.as_str());
        let planos: Vec<_> = depois
            .filter(|t| [WINDOW_OPEN, WINDOW_LAST, BOX_NESTA_VOLTA].contains(t))
            .collect();
        assert_eq!(planos, [""; 0], "{janela:?}: {:?}", e.falas);
    }
}

/// Dá uma corrida com uma bandeira vermelha a meio da volta 6, e a partida outra vez na 7, com pneus que já lá
/// estavam ou novos. `conta`: o jogo conta a troca como uma paragem.
fn com_vermelha(janela: (u8, u8), novos: bool, conta: bool) -> Ensaio {
    let mut e = corrida(janela, 40.0);
    ate(&mut e, 1, 6, 1_500.0);
    e.cena.ja = vec![vermelha()];
    e.troco(6, &TRACK, 1_500.0..2_500.0, |_, _| ());
    e.cena.boxes = true;
    acaba(&mut e, 6, 2_500.0);
    if novos {
        e.cena.desgaste = 0.0;
        e.cena.paragens = conta.into();
    }
    e.troco(7, &TRACK, 0.0..100.0, |_, _| ());
    e.cena.boxes = false;
    e.cena.ja = vec![lights(b"LGOT")];
    e.troco(7, &TRACK, 100.0..LEN + 1.0, |_, _| ());
    e
}

/// Trocou de pneus com a bandeira vermelha, e o jogo não o contou como uma paragem (⚠️ por confirmar no jogo):
/// não se manda parar quem acabou de receber pneus novos. Com os mesmos pneus, a paragem ainda está por fazer.
#[test]
fn new_tyres_under_a_red_flag_count_as_a_stop() {
    for janela in [(6, 6), (6, 9)] {
        for conta in [false, true] {
            let mut e = com_vermelha(janela, true, conta);
            e.voltas(8..=12, &TRACK);
            let caso = format!("{janela:?} {conta}: {:?}", e.falas);
            assert_eq!(ordens(&e), NUNCA, "{caso}");
            assert_eq!(e.quando(WINDOW_LAST), NUNCA, "{caso}");
            assert_eq!(e.quando(WINDOW_OPEN), NUNCA, "{caso}");
        }
        let e = com_vermelha(janela, false, false);
        assert_eq!(ordens(&e), [7], "{janela:?}: {:?}", e.falas);
    }
    // Fica na sombra se o jogo a contou, com a janela que dá daí em diante; e a quem pergunta responde-se o mesmo.
    let mut e = com_vermelha((6, 9), true, false);
    assert_eq!(pede(&mut e, "Quando paramos?"), JA_PARASTE);
    assert_eq!(e.p.paragem().unwrap().janela, None);
    let sombra = e.p.take_shadow();
    let da = |regra| sombra.iter().filter(move |l| l.rule == regra);
    let troca: Vec<_> = da(TROCA_SEM_PARAGEM).collect();
    assert_eq!(
        (troca.len(), troca[0].lap, &troca[0].values[..]),
        (
            1,
            7,
            &[
                ("antes_pct", 40.0),
                ("agora_pct", 0.0),
                ("paragens", 0.0),
                ("vermelha", 1.0)
            ][..]
        )
    );
    assert_eq!(da(JANELA_DEPOIS).next().unwrap().lap, 7);
    let mut e = com_vermelha((6, 9), true, true);
    assert!(
        e.p.take_shadow()
            .iter()
            .all(|l| l.rule != TROCA_SEM_PARAGEM)
    );
    // Uma janela nova, claramente depois: valem as regras da segunda paragem.
    let mut e = com_vermelha((6, 9), true, false);
    e.cena.janela = (13, 15);
    e.voltas(8..=13, &TRACK);
    assert_eq!(anuncios(&e)[1..], [(11, "Paramos na volta 13.")]);
    assert_eq!(ordens(&e), [13], "{:?}", e.falas);
}

/// O jogo só conta a paragem depois de o carro voltar à pista: é uma, e não duas. E um flashback para antes da
/// troca volta a deixar a paragem por fazer.
#[test]
fn a_stop_counted_late_is_one_stop_and_a_flashback_undoes_it() {
    let paragens = |e: &Ensaio| e.p.corrida_com_trocas().pit_stops;
    let mut e = corrida((4, 8), 40.0);
    e.voltas(1..=3, &TRACK);
    e.cena.boxes = true;
    e.troco(4, &TRACK, 3_500.0..LEN + 1.0, |_, _| ());
    (e.cena.boxes, e.cena.desgaste) = (false, 0.0);
    e.troco(5, &TRACK, 0.0..600.0, |_, _| ());
    assert_eq!(paragens(&e), 1);
    e.cena.paragens = 1;
    acaba(&mut e, 5, 600.0);
    assert_eq!(paragens(&e), 1);
    // Outra troca, voltas depois, com o jogo já a contar: são duas.
    e.voltas(6..=8, &TRACK);
    e.cena.paragens = 2;
    e.voltas(9..=9, &TRACK);
    assert_eq!(paragens(&e), 2);
    // O flashback.
    let mut e = com_vermelha((6, 9), true, false);
    assert_eq!(paragens(&e), 1);
    (e.cena.desgaste, e.cena.boxes) = (40.0, false);
    // (Duas voltas para trás: antes da bandeira.)
    e.volta_s -= 2.0 * e.last as f32 / 1_000.0;
    e.troco(6, &TRACK, 1_000.0..LEN + 1.0, |_, _| ());
    assert_eq!(paragens(&e), 0);
    assert_eq!(ordens(&e), [6], "{:?}", e.falas);
    // Os pneus que se escolhem na grelha não são uma troca.
    let mut e = Ensaio::novo(15);
    (e.cena.janela, e.cena.desgaste) = ((4, 8), 30.0);
    e.troco(1, &TRACK, 0.0..50.0, |_, _| ());
    e.cena.desgaste = 0.0;
    e.troco(1, &TRACK, 50.0..90.0, |_, _| ());
    e.cena.ja = vec![lights(b"LGOT")];
    e.troco(1, &TRACK, 90.0..LEN + 1.0, |_, _| ());
    e.voltas(2..=4, &TRACK);
    assert_eq!((paragens(&e), ordens(&e)), (0, vec![4]), "{:?}", e.falas);
    // O desgaste que desce porque o jogo voltou atrás também não.
    let mut e = corrida((9, 12), 5.0);
    e.volta(1, &TRACK, |d, c| c.desgaste = 5.0 + d / 400.0);
    e.troco(2, &TRACK, 0.0..3_000.0, |d, c| {
        c.desgaste = 15.0 + d / 400.0
    });
    // (O estado dos pneus chega antes do pacote das voltas, que é quem diz para onde se voltou.)
    let mut atras = damage(0, 17.0);
    atras[15..19].copy_from_slice(&(e.volta_s + 20.0).to_le_bytes());
    let agora = e.now + 10;
    e.p.on_datagram(&atras, agora);
    e.troco(2, &TRACK, 1_000.0..LEN + 1.0, |d, c| {
        c.desgaste = 15.0 + d / 400.0
    });
    assert_eq!(paragens(&e), 0);
    assert!(
        e.p.take_shadow()
            .iter()
            .all(|l| l.rule != TROCA_SEM_PARAGEM)
    );
}

/// Pediu uma volta para lá do fim da janela: "para nesta volta" ia contra o que ele escolheu.
#[test]
fn the_last_lap_of_the_window_does_not_go_against_the_lap_he_chose() {
    let mut e = corrida((4, 8), 5.0);
    ate(&mut e, 1, 3, 400.0);
    pede(&mut e, "Vou parar na volta dez.");
    acaba(&mut e, 3, 400.0);
    e.voltas(4..=10, &TRACK);
    assert_eq!((ordens(&e), e.quando(WINDOW_LAST)), (vec![10], vec![]));
    // Já à espera de vez, sai da fila no mesmo instante.
    let mut e = corrida((4, 8), 5.0);
    e.voltas(1..=7, &TRACK);
    e.p.speaking_until_ms = e.now + 200_000;
    e.troco(8, &TRACK, 0.0..700.0, |_, _| ());
    assert!(e.p.arbiter.waiting(crate::PLANO_ULTIMA));
    pede(&mut e, "Vou parar na volta dez.");
    assert!(!e.p.arbiter.waiting(crate::PLANO_ULTIMA));
    // Um flashback para antes de o pedir: a frase ainda está por dizer.
    e.p.speaking_until_ms = 0;
    e.troco(8, &TRACK, 700.0..1_200.0, |_, _| ());
    e.troco(8, &TRACK, 400.0..LEN + 1.0, |_, _| ());
    assert_eq!(e.quando(WINDOW_LAST), [8], "{:?}", e.falas);
}

/// Perguntou cedo em que volta se para: a resposta não tira o aviso de duas voltas antes. Perguntado já nessas
/// duas voltas, não se diz outra vez.
#[test]
fn asking_early_when_he_stops_does_not_take_the_warning_away() {
    let com = |volta: u8, d: f32| {
        let mut e = corrida((8, 10), 5.0);
        ate(&mut e, 1, volta, d);
        assert_eq!(pede(&mut e, "Quando paramos?"), "Paramos na volta 8.");
        acaba(&mut e, volta, d);
        e.voltas(volta + 1..=8, &TRACK);
        assert_eq!(ordens(&e), [8], "{:?}", e.falas);
        anuncios(&e).iter().map(|a| a.0).collect::<Vec<u8>>()
    };
    assert_eq!(com(2, 700.0), [2, 6]);
    assert_eq!(com(5, 700.0), [5, 6]);
    assert_eq!(com(7, 700.0), [6, 7]);
    // Com o aviso à espera de vez, a resposta é a mesma frase: ouve-se uma.
    let mut e = corrida((8, 10), 5.0);
    e.voltas(1..=5, &TRACK);
    e.p.speaking_until_ms = e.now + 6_000;
    e.troco(6, &TRACK, 0.0..150.0, |_, _| ());
    assert!(e.p.arbiter.waiting(PLANO_VOLTA));
    pede(&mut e, "Quando paramos?");
    acaba(&mut e, 6, 150.0);
    e.voltas(7..=8, &TRACK);
    let voltas: Vec<u8> = anuncios(&e).iter().map(|a| a.0).collect();
    assert_eq!((voltas, ordens(&e)), (vec![6], vec![8]), "{:?}", e.falas);
}

/// Com a volta ideal até à 3, o aviso calhava no instante em que as luzes se apagam. Diz-se na meta da volta 1 ou,
/// se a ideal já é a 2, depois de a partida passar.
#[test]
fn the_lap_is_not_told_in_the_middle_of_the_start() {
    for (janela, volta, na) in [((3, 4), 3, 2), ((2, 4), 2, 1)] {
        let mut e = corrida(janela, 5.0);
        e.voltas(1..=3, &TRACK);
        let aviso = e.falas.iter().find(|f| f.2.starts_with("Paramos na "));
        let (v, d, t) = aviso.unwrap();
        assert_eq!(
            (*v, t.as_str()),
            (na, &*format!("Paramos na volta {volta}."))
        );
        assert!(na == 2 || *d > 1_000.0, "aos {d} m");
        assert_eq!(ordens(&e), [volta], "{:?}", e.falas);
    }
}

/// Na volta da ordem, quem pergunta ouve a ordem: também se o jogo já empurrou a janela, se já não a dá, na segunda
/// paragem e com o Safety Car. Nunca "Paramos na volta 5." nem "Já paraste.".
#[test]
fn every_question_about_stopping_agrees_with_the_order() {
    let perguntas = ["Quando paramos?", "Paro agora?", "Há Safety Car, paro?"];
    let concorda = |e: &mut Ensaio, caso: &str| {
        assert!(e.p.para_nesta_volta(), "{caso}");
        for t in perguntas {
            assert_eq!(pede(e, t), BOX_NESTA_VOLTA, "{caso}: {t}");
            let ecra = e.p.ultima_resposta().unwrap();
            assert!(ecra.ends_with("A paragem é nesta volta."), "{ecra}");
        }
    };
    // Ouviu a ordem, e o jogo passou a janela para a seguinte.
    let mut e = corrida((4, 8), 5.0);
    ate(&mut e, 1, 4, 2_800.0);
    assert_eq!(ordens(&e), [4]);
    e.cena.janela = (5, 8);
    e.troco(4, &TRACK, 2_800.0..3_350.0, |_, _| ());
    concorda(&mut e, "empurrada depois");
    // Empurrada antes de a ouvir: perguntar não lhe tira a ordem.
    let mut e = corrida((4, 8), 5.0);
    e.voltas(1..=3, &TRACK);
    e.cena.janela = (5, 8);
    e.troco(4, &TRACK, 0.0..700.0, |_, _| ());
    concorda(&mut e, "empurrada antes");
    // Na segunda paragem, com a janela a mudar ou a desaparecer.
    for nova in [(12, 13), (0, 0)] {
        let mut e = corrida((4, 5), 5.0);
        e.voltas(1..=4, &TRACK);
        e.cena.paragens = 1;
        e.voltas(5..=5, &TRACK);
        e.cena.janela = (11, 13);
        ate(&mut e, 6, 11, 2_800.0);
        assert_eq!(ordens(&e), [4, 11]);
        e.cena.janela = nova;
        e.troco(11, &TRACK, 2_800.0..3_350.0, |_, _| ());
        concorda(&mut e, "segunda paragem");
    }
    // Com o Safety Car virtual, por ordem do engenheiro ou a pedido dele.
    for pediu in [false, true] {
        let mut e = corrida((4, 8), 5.0);
        e.voltas(1..=3, &TRACK);
        e.cena.sc = 2;
        e.troco(4, &TRACK, 0.0..1_500.0, |_, _| ());
        if pediu {
            pede(&mut e, "Box!");
        }
        assert_eq!(pede(&mut e, "Há Safety Car, paro?"), BOX_NESTA_VOLTA);
    }
}

/// Disse que fica em pista: ninguém o chama na volta 8, e a resposta não lho promete. "Mais uma volta" não muda
/// a volta ideal. Com a bandeira vermelha, a janela já não diz quando se para.
#[test]
fn an_answer_never_promises_a_call_that_will_not_come() {
    for t in ["Quando paramos?", "Paro agora?", "Há Safety Car, paro?"] {
        let mut e = corrida((8, 11), 5.0);
        ate(&mut e, 1, 5, 700.0);
        pede(&mut e, "Fico mais uma volta.");
        assert_eq!(pede(&mut e, t), "Paramos na volta 8.");
        pede(&mut e, "Fico em pista.");
        assert_eq!(pede(&mut e, t), VER_PAINEL, "{t}");
        let ecra = e.p.ultima_resposta().unwrap();
        assert!(
            ecra.ends_with("voltas 8 a 11. Disseste que ficas em pista."),
            "{ecra}"
        );
        // (Com o Safety Car também: nem "boa altura para parar".)
        for (janela, sc) in [((6, 9), 0), ((7, 9), 0), ((6, 9), 1)] {
            let mut e = corrida(janela, 5.0);
            ate(&mut e, 1, 6, 200.0);
            e.cena.sc = sc;
            e.cena.ja = vec![vermelha()];
            e.troco(6, &TRACK, 200.0..1_500.0, |_, _| ());
            assert_eq!(pede(&mut e, t), VER_PAINEL, "{t} {janela:?}");
            let ecra = e.p.ultima_resposta().unwrap();
            assert!(
                ecra.ends_with("Bandeira vermelha: corrida parada."),
                "{ecra}"
            );
        }
    }
}

/// Cortou a frase para perguntar o que ela dizia: ouve-a do princípio uma vez, e não outra vez como resposta.
#[test]
fn who_cuts_a_phrase_to_ask_about_it_hears_it_once() {
    type Muda = fn(&mut Cena);
    let casos: [(&str, &str, Muda); 4] = [
        (BOX_NESTA_VOLTA, "Paro agora?", |_| ()),
        (BOX_NESTA_VOLTA, "Quando paramos?", |_| ()),
        (SC_PIT, "Paro com o Safety Car?", |c| c.sc = 1),
        (FRONT_WING, "Tenho danos?", |c| c.asa = 40),
    ];
    for (frase, pergunta, muda) in casos {
        let mut e = corrida((4, 8), 5.0);
        e.voltas(1..=3, &TRACK);
        muda(&mut e.cena);
        // Carrega no botão assim que ela começa, e larga-o um segundo depois.
        let mut d = 0.0;
        while e.quando(frase).is_empty() {
            e.troco(4, &TRACK, d..d + 20.0, |_, _| ());
            d += 20.0;
            assert!(d < LEN, "{frase}: {:?}", e.falas);
        }
        e.p.on_button(true, e.now);
        e.troco(4, &TRACK, d..d + 60.0, |_, _| ());
        e.p.on_button(false, e.now);
        assert_eq!(pede(&mut e, pergunta), frase);
        acaba(&mut e, 4, d + 60.0);
        // (A cortada, e do princípio.)
        assert_eq!(e.quando(frase), [4, 4], "{pergunta} {:?}", e.falas);
    }
}

/// Quem abandonou, foi desclassificado ou está a ver outro carro já não para: nem ordem, nem janela.
#[test]
fn who_is_out_of_the_race_is_not_called() {
    for (estado, a_assistir) in [(3, false), (4, false), (5, false), (7, false), (2, true)] {
        let caso = format!("{estado} {a_assistir}");
        for (janela, volta) in [((4, 6), 4), ((3, 4), 4)] {
            let mut e = corrida(janela, 5.0);
            e.voltas(1..=2, &TRACK);
            // (Com a de 4 a acabar, a ordem da 3 não se ouviu.)
            e.p.speaking_until_ms = e.now + 200_000;
            e.voltas(3..=3, &TRACK);
            e.p.speaking_until_ms = 0;
            (e.cena.estado_dele, e.cena.a_assistir) = (estado, a_assistir);
            e.falas.clear();
            e.troco(volta, &TRACK, 0.0..2_600.0, |_, _| ());
            assert_ne!(pede(&mut e, "Há Safety Car, paro?"), BOX_NESTA_VOLTA);
            e.p.arbiter.clear();
            acaba(&mut e, volta, 2_600.0);
            for frase in [BOX_NESTA_VOLTA, WINDOW_OPEN, WINDOW_LAST] {
                assert_eq!(e.quando(frase), NUNCA, "{caso}: {:?}", e.falas);
            }
        }
    }
    // Deixou de ver o outro carro: volta a ser chamado.
    let mut e = corrida((4, 6), 5.0);
    e.cena.a_assistir = true;
    e.voltas(1..=3, &TRACK);
    e.cena.a_assistir = false;
    e.voltas(4..=4, &TRACK);
    assert_eq!(ordens(&e), [4], "{:?}", e.falas);
}
