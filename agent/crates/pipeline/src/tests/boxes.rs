//! O engenheiro chama o piloto às boxes por iniciativa própria: a volta dita duas voltas antes, a ordem na
//! volta ideal, e outra vez com os pneus gastos. O que ele disse ao rádio manda mais. **Tudo sintético.** A
//! corrida inteira está em [`super::corrida_inteira`].

use super::mudancas::{Ensaio, cedo};
use super::radio::vermelha;
use super::*;
use crate::conselheiros::{JANELA_DEPOIS, PLANO_VOLTA};
use drivingai_engineer::car_health::WORN;
use drivingai_engineer::race_follow::{SC_PIT, WINDOW_LAST, WINDOW_OPEN};
use drivingai_engineer::speech::corrida::{BOX_NESTA_VOLTA, FICA_FORA, JA_PARASTE};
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
