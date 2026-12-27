//! Onde a bateria, os pneus, o combustível, os pedidos do piloto e o que uma curva acabou de custar se
//! cruzam, com o agente todo: quem fala primeiro na mesma reta, o que acontece à frase que perde a vez, e as
//! ordens e a paragem a mandarem no que se diz da última curva. **Tudo sintético.**

use super::mudancas::Ensaio;
use super::passagem::{FUNDO, cedo, cedo_no_fim, devagar};
use super::*;
use drivingai_engineer::Detail;
use drivingai_engineer::car_health::SAVE_FUEL;
use drivingai_engineer::energy::OVERTAKE_KEY;
use drivingai_engineer::priorities::SLIP_KEY;
use drivingai_engineer::speech::corrida::{
    BOX_NESTA_VOLTA, OVERTAKE, PARAGEM_NO_JOGO, PNEUS_BEM, POUPA_MAIS, VER_PAINEL,
};
use drivingai_engineer::stint::{REAR_TYRES, SAVE_TYRES};
use drivingai_engineer::voice_request::NOT_UNDERSTOOD;

const CEDO: &str = "Curva 1: mais duas décimas. Travaste cedo.";
const NA_3: &str = "Onde perdeste mais tempo foi na curva 3.";
const MAIS_TARDE_NA_3: &str = "A seguir, curva 3: trava 15 metros mais tarde.";
const DEVAGAR: &str = "Curva 1: mais quatro décimas. Passaste devagar.";
/// Já à saída da curva 1, onde se pode dizer o que ela custou.
const SAIDA_DA_1: f32 = 850.0;
const FIM: f32 = LEN + 1.0;

/// Trava cedo na curva 3.
fn cedo_na_3() -> Corners {
    let mut c = TRACK;
    c[2].3 = 22.0;
    c
}

/// Uma corrida de 20 voltas num carro de 2026. Gasta 2 kg por volta.
struct Tudo {
    e: Ensaio,
    /// O que os pneus gastam por volta (%).
    gasta: f32,
    /// O depósito à partida (kg).
    kg: f32,
    /// A partir desta volta tem o Overtake, dos 200 m em diante.
    overtake: u8,
}

impl Tudo {
    /// Pneus bons, combustível a mais, e sem Overtake.
    fn novo() -> Self {
        Self {
            e: Ensaio::corrida(),
            gasta: 2.0,
            kg: 60.0,
            overtake: u8::MAX,
        }
    }

    fn troco(&mut self, n: u8, c: &Corners, metros: std::ops::Range<f32>) {
        let (andou, kg, tem) = (f32::from(n - 1), self.kg, n >= self.overtake);
        self.e.cena.desgaste = self.gasta * andou;
        self.e.troco(n, c, metros, |d, cena| {
            cena.kg = Some((kg - 2.0 * (andou + d / LEN)).max(0.0));
            cena.bateria = Some((2.4, 1, tem && d > 200.0));
        });
    }

    fn voltas(&mut self, voltas: std::ops::RangeInclusive<u8>, c: &Corners) {
        for n in voltas {
            self.troco(n, c, 0.0..FIM);
        }
    }

    /// A voz está ocupada até se dizer que não (menos de duas voltas).
    fn ocupada(&mut self, sim: bool) {
        let (agora, s) = (self.e.now, if sim { 600 } else { 0 });
        self.e
            .p
            .set_conversation_duration(agora, Duration::from_secs(s));
    }

    fn pede(&mut self, fala: &str) -> String {
        let agora = self.e.now;
        self.e.p.on_driver_said(fala, agora).expect("uma resposta")
    }

    /// Está uma destas à espera da vez?
    fn espera(&self, chave: &str) -> bool {
        self.e.p.arbiter.waiting(chave)
    }

    /// O que se ouviu na volta `n`.
    fn na_volta(&self, n: u8) -> Vec<&str> {
        let ditas = self.e.falas.iter().filter(|f| f.0 == n);
        ditas.map(|f| f.2.as_str()).collect()
    }

    /// As voltas em que se ouviu isto.
    fn quando(&self, texto: &str) -> Vec<u8> {
        self.e.quando(texto)
    }
}

/// A leitura dos pneus, o Overtake e o que a curva 1 custou, todas à espera da reta a seguir a ela. Primeiro a
/// ordem dos pneus, depois a bateria; "Os pneus estão bem." é só uma leitura e cede à bateria. A da curva é a
/// última e nunca leva o último lugar da volta: cala-se, e não conta como dita (o mesmo erro, duas voltas
/// depois, ouve-se).
#[test]
fn three_phrases_for_the_same_straight() {
    let com = |volta: u8, gasta: f32, erro: &Corners, detail: Detail| {
        let mut t = Tudo::novo();
        (t.gasta, t.overtake) = (gasta, volta);
        t.e.p.prefs_mut().detail = detail;
        t.voltas(1..=volta - 1, &TRACK);
        t.ocupada(true);
        t.troco(volta, erro, 0.0..SAIDA_DA_1);
        assert!(t.espera(OVERTAKE_KEY) && t.espera(SLIP_KEY));
        t.ocupada(false);
        t.troco(volta, erro, SAIDA_DA_1..FIM);
        t.voltas(volta + 1..=volta + 1, &TRACK);
        t.voltas(volta + 2..=volta + 2, erro);
        t
    };
    // Na 12, a meio do stint.
    let t = com(12, 2.0, &cedo(), Detail::Normal);
    assert_eq!(t.na_volta(12), [OVERTAKE, PNEUS_BEM], "{:?}", t.e.falas);
    assert_eq!(t.quando(CEDO), [14]);
    // Com cinco lugares por volta cabem as três.
    let t = com(12, 2.0, &cedo(), Detail::Full);
    assert_eq!(t.na_volta(12), [OVERTAKE, PNEUS_BEM, CEDO]);
    assert_eq!(t.quando(CEDO), [12]);
    // Na 5 os pneus já vão a gastar de mais: a ordem deles sai primeiro.
    let t = com(5, 3.5, &devagar(), Detail::Normal);
    let ditas = t.na_volta(5);
    let ditas: Vec<_> = ditas.iter().filter(|x| !x.contains("ritmo")).collect();
    assert_eq!(ditas, [&SAVE_TYRES, &OVERTAKE], "{:?}", t.e.falas);
    assert_eq!(t.quando(DEVAGAR), [7]);
}

/// A voz fica ocupada muito mais do que o Overtake espera (15 s): volta a quem o criou, que o diz logo que pode,
/// porque ainda o tem. Os pneus também se dizem, na meta. A da curva já não vinha a tempo.
#[test]
fn who_loses_the_straight_comes_back_if_still_true() {
    let com = |ainda_tem: bool| {
        let mut t = Tudo::novo();
        t.voltas(1..=11, &TRACK);
        t.overtake = 12;
        t.ocupada(true);
        t.troco(12, &cedo(), 0.0..SAIDA_DA_1);
        assert!(t.espera(SLIP_KEY));
        t.troco(12, &cedo(), SAIDA_DA_1..1_990.0);
        assert!(!t.espera(SLIP_KEY));
        if !ainda_tem {
            t.overtake = u8::MAX;
            t.troco(12, &cedo(), 1_990.0..2_150.0);
        }
        t.ocupada(false);
        t.troco(12, &cedo(), if ainda_tem { 1_990.0 } else { 2_150.0 }..FIM);
        t.voltas(13..=13, &TRACK);
        t
    };
    let t = com(true);
    assert_eq!((t.quando(OVERTAKE), t.quando(CEDO)), (vec![12], vec![]));
    assert_eq!(t.quando(PNEUS_BEM), [13], "{:?}", t.e.falas);
    assert_eq!(com(false).quando(OVERTAKE), [0u8; 0]);
}

/// Mandou-se poupar combustível, ou levantar o pé naquela curva: o que se perdeu por isso não é um erro dele.
/// "Passaste devagar." ainda se diz de uma curva onde não se pediu nada.
#[test]
fn a_slip_he_was_told_to_make_is_not_said() {
    // Na 6 ouve "Levanta o pé antes da curva 1.", e a ordem fica enquanto faltar combustível.
    let com = |kg: f32, volta: u8, erro: &Corners| {
        let mut t = Tudo::novo();
        t.kg = kg;
        t.voltas(1..=volta - 1, &TRACK);
        t.voltas(volta..=volta, erro);
        let falta = kg < 40.0;
        assert_eq!(!t.quando(SAVE_FUEL).is_empty(), falta);
        let levanta = t.quando("Levanta o pé antes da curva 1.");
        assert_eq!(levanta, vec![6; usize::from(falta && volta > 6)]);
        let ditas = t.e.falas.iter().filter(|f| f.2.contains(": mais "));
        ditas.map(|f| (f.0, f.2.clone())).collect::<Vec<_>>()
    };
    for volta in [5, 10] {
        assert_eq!(com(60.0, volta, &cedo()), [(volta, CEDO.into())]);
        assert_eq!(com(60.0, volta, &devagar()), [(volta, DEVAGAR.into())]);
        assert_eq!(com(39.0, volta, &cedo()), []);
    }
    assert_eq!(com(39.0, 5, &devagar()), [(5, DEVAGAR.into())]);
    assert_eq!(com(39.0, 10, &devagar()), []);
}

/// O mesmo quando a ordem é a resposta a uma pergunta, e ele a ouve com a frase da curva já à espera. E quando
/// se manda poupar os pneus.
#[test]
fn an_order_heard_while_the_slip_waits_takes_it_away() {
    // Ocupada desde a meta da volta 4: ainda não ouviu que falta combustível. Com a ordem já à espera da vez, a
    // frase nem chega à fila; a quem calou o combustível, só a resposta a dá.
    let com = |kg: f32, calado: bool| {
        let mut t = Tudo::novo();
        t.kg = kg;
        if calado {
            t.e.p.prefs_mut().mute(Topic::Fuel);
        }
        t.voltas(1..=3, &TRACK);
        t.ocupada(true);
        t.troco(4, &TRACK, 0.0..FIM);
        t.ocupada(true);
        t.troco(5, &cedo(), 0.0..SAIDA_DA_1);
        assert_eq!(t.espera(SLIP_KEY), kg > 40.0 || calado);
        t.pede("Quanto combustível tenho?");
        t.ocupada(false);
        t.troco(5, &cedo(), SAIDA_DA_1..FIM);
        (t.quando(SAVE_FUEL).len(), t.quando(CEDO))
    };
    for calado in [false, true] {
        assert_eq!(com(60.0, calado), (0, vec![5]));
        assert_eq!(com(39.0, calado), (1, vec![]));
    }
    let pneus = |gasta: f32, erro: &Corners, texto: &str| {
        let mut t = Tudo::novo();
        t.gasta = gasta;
        t.voltas(1..=7, &TRACK);
        t.voltas(8..=8, erro);
        assert_eq!(!t.quando(SAVE_TYRES).is_empty(), gasta > 3.0);
        t.quando(texto)
    };
    assert_eq!(pneus(2.0, &cedo(), CEDO), [8]);
    assert_eq!(pneus(3.5, &cedo(), CEDO), [0u8; 0]);
    // Não travou cedo por eles: passou devagar.
    assert_eq!(pneus(3.5, &devagar(), DEVAGAR), [8]);
}

/// "Onde estou a perder tempo?" logo a seguir a ouvir o que a curva 1 custou: a resposta conta com ela, e não lhe
/// diz que perde pouco em todas. Antes de a ouvir, nenhuma se destacava.
#[test]
fn asking_right_after_the_slip_agrees_with_it() {
    const ONDE: &str = "Onde estou a perder tempo?";
    const NA_1: &str = "Onde perdeste mais tempo foi na curva 1.";
    let com = |onde: f32| {
        let mut t = Tudo::novo();
        // Um pouco na curva 3 em duas voltas: não chega para se falar dela.
        let mut na_3 = TRACK;
        na_3[2].1 = 114.0;
        for (n, c) in (1..).zip([TRACK, TRACK, TRACK, na_3, TRACK, na_3]) {
            t.troco(n, &c, 0.0..FIM);
        }
        t.troco(7, &cedo(), 0.0..onde);
        let diz = t.pede(ONDE);
        let ecra = t.e.p.ultima_resposta().unwrap().to_string();
        t.troco(7, &cedo(), onde..FIM);
        t.voltas(8..=8, &TRACK);
        assert_eq!(t.quando(CEDO), [7], "{:?}", t.e.falas);
        // E na meta não se lhe repete.
        assert!(t.quando(NA_1).len() <= 1);
        (diz, ecra)
    };
    let (diz, ecra) = com(300.0);
    assert_eq!(diz, VER_PAINEL);
    assert!(ecra.starts_with("Nenhuma curva se destaca"), "{ecra}");
    let (diz, ecra) = com(1_200.0);
    assert_eq!(diz, NA_1);
    assert!(
        ecra.starts_with("Há pouco perdeste 0,2 s na curva 1."),
        "{ecra}"
    );
    assert!(!ecra.contains("Nenhuma curva"), "{ecra}");
}

/// "Não dá para travar mais tarde na curva 1", a seguir a ouvir que travou cedo lá: percebe-se, e dessa curva não se
/// lhe diz mais. Uma queixa de outra coisa continua a não se perceber.
#[test]
fn a_complaint_about_the_slip_is_understood() {
    let com = |fala: Option<&str>| {
        let mut t = Tudo::novo();
        t.voltas(1..=4, &TRACK);
        t.troco(5, &cedo(), 0.0..1_200.0);
        assert_eq!(t.quando(CEDO), [5]);
        let r = fala.map(|f| t.pede(f));
        t.troco(5, &cedo(), 1_200.0..FIM);
        t.voltas(6..=9, &TRACK);
        t.voltas(10..=10, &cedo());
        (r, t.quando(CEDO))
    };
    assert_eq!(com(None), (None, vec![5, 10]));
    let (r, ditas) = com(Some("Não dá para travar mais tarde na curva 1."));
    assert_eq!((r.as_deref(), ditas), (Some("Entendido."), vec![5]));
    let (r, ditas) = com(Some("Os pneus não têm aderência."));
    assert_eq!((r.as_deref(), ditas), (Some(NOT_UNDERSTOOD), vec![5, 10]));
}

/// Do "box" até às boxes não se fala de curvas, nem do que uma acabou de custar, mesmo que a frase já estivesse à
/// espera. Não conta como dita: se ele afinal não parou, o mesmo erro ouve-se na volta 7.
#[test]
fn nothing_about_the_last_corner_on_the_way_to_the_pits() {
    let com = |pede_aos: Option<f32>| {
        let mut t = Tudo::novo();
        t.voltas(1..=4, &TRACK);
        t.ocupada(true);
        let onde = pede_aos.unwrap_or(SAIDA_DA_1);
        t.troco(5, &cedo(), 0.0..onde);
        if pede_aos.is_some() {
            t.pede("Box nesta volta.");
        }
        t.troco(5, &cedo(), onde..onde.max(SAIDA_DA_1) + 20.0);
        assert_eq!(t.espera(SLIP_KEY), pede_aos.is_none());
        t.ocupada(false);
        t.troco(5, &cedo(), onde.max(SAIDA_DA_1) + 20.0..FIM);
        t.voltas(6..=6, &TRACK);
        t.voltas(7..=7, &cedo());
        let na_5 = |x: &str| t.na_volta(5).contains(&x);
        assert_eq!(na_5(PARAGEM_NO_JOGO), pede_aos.is_some());
        assert_eq!(na_5(BOX_NESTA_VOLTA), pede_aos.is_some());
        t.quando(CEDO)
    };
    assert_eq!(com(None), [5]);
    assert_eq!(com(Some(300.0)), [7]);
    assert_eq!(com(Some(SAIDA_DA_1)), [7]);
    // Uma das últimas curvas espera pela meta, e a volta a seguir é aquela em que para.
    let no_fim = |para: bool| {
        let mut t = Tudo::novo();
        t.voltas(1..=4, &FUNDO);
        t.troco(5, &cedo_no_fim(), 0.0..2_000.0);
        if para {
            t.pede("Box na próxima volta.");
        }
        t.troco(5, &cedo_no_fim(), 2_000.0..FIM);
        t.voltas(6..=6, &FUNDO);
        t.quando("Curva 3: mais duas décimas. Travaste cedo.")
    };
    assert_eq!((no_fim(false), no_fim(true)), (vec![6], vec![]));
}

/// O mesmo quando é o engenheiro que diz "Última volta da janela: para nesta volta.": nessa volta já não se fala do
/// que uma curva custou. Com a janela a acabar uma volta depois, ouve-se.
#[test]
fn nothing_about_the_last_corner_on_the_last_lap_of_the_window() {
    let com = |ultima: u8| {
        let mut t = Tudo::novo();
        t.e.cena.janela = (3, ultima);
        t.voltas(1..=4, &TRACK);
        t.voltas(5..=5, &cedo());
        let para = "Última volta da janela: para nesta volta.";
        assert_eq!(
            t.quando(para).len(),
            usize::from(ultima == 5),
            "{:?}",
            t.e.falas
        );
        t.quando(CEDO)
    };
    assert_eq!(com(5), [0u8; 0]);
    assert_eq!(com(6), [5]);
}

/// A curva onde ele perde mais, com um conselho que a ordem dos pneus cala: a ordem só nasce na meta, com o estado
/// do carro, um instante depois de a volta fechar. Não se anuncia uma curva que ficava sem conselho.
#[test]
fn a_corner_is_not_announced_when_the_tyres_shut_its_advice() {
    let com = |gasta: f32| {
        let mut t = Tudo::novo();
        t.gasta = gasta;
        t.voltas(1..=8, &TRACK);
        t.voltas(9..=13, &cedo_na_3());
        (
            t.quando(SAVE_TYRES),
            t.quando(NA_3),
            t.quando(MAIS_TARDE_NA_3),
        )
    };
    assert_eq!(com(2.0), (vec![], vec![12], vec![12, 13]));
    assert_eq!(com(2.4), (vec![12], vec![], vec![]));
}

/// O mesmo com a ordem já à espera da vez quando a volta fecha, seja ela qual for.
#[test]
fn an_order_in_the_queue_already_counts_on_the_line() {
    use crate::especialistas::{COMBUSTIVEL, STINT};
    let com = |ordem: Option<(&str, Topic, &str)>| {
        let mut t = Tudo::novo();
        t.voltas(1..=8, &TRACK);
        t.voltas(9..=10, &cedo_na_3());
        t.ocupada(true);
        t.troco(11, &cedo_na_3(), 0.0..FIM);
        if let Some((chave, tema, texto)) = ordem {
            let m = Message::new(chave, tema, Priority::Normal, texto, t.e.now, 60_000);
            t.e.p.arbiter.push(m, &DriverPrefs::default());
        }
        t.troco(12, &cedo_na_3(), 0.0..60.0);
        t.ocupada(false);
        t.troco(12, &cedo_na_3(), 60.0..FIM);
        (t.quando(NA_3), t.quando(MAIS_TARDE_NA_3))
    };
    assert_eq!(com(None), (vec![12], vec![12]));
    for ordem in [
        (COMBUSTIVEL, Topic::Fuel, SAVE_FUEL),
        (COMBUSTIVEL, Topic::Fuel, POUPA_MAIS),
        (STINT, Topic::Tyres, SAVE_TYRES),
        (STINT, Topic::Tyres, REAR_TYRES),
    ] {
        assert_eq!(com(Some(ordem)), (vec![], vec![]), "{ordem:?}");
    }
    // Uma leitura não é uma ordem.
    let leitura = (STINT, Topic::Tyres, PNEUS_BEM);
    assert_eq!(com(Some(leitura)), com(None));
}

/// Quem ouve o pedido e continua a não chegar ao fim ouve isso mesmo, e não a mesma frase até à última volta. É a
/// mesma ordem. Sem áudio, fica a de sempre.
#[test]
fn who_does_not_save_fuel_hears_it_is_not_enough() {
    let com = |gravada: bool| {
        let mut t = Tudo::novo();
        let r = Recorded::new(move |x| gravada || x != POUPA_MAIS);
        t.e.p.set_recorded(r);
        t.kg = 37.0;
        t.voltas(1..=12, &TRACK);
        assert!(t.e.p.conselheiros.ordens.fuel);
        (t.quando(SAVE_FUEL), t.quando(POUPA_MAIS))
    };
    let (primeira, depois) = com(true);
    let (sempre, nunca) = com(false);
    assert_eq!((primeira.len(), depois.len() >= 2), (1, true));
    assert_eq!(sempre, [primeira, depois].concat());
    assert_eq!(nunca, [0u8; 0]);
}

/// Um flashback para antes das três, ditas ou ainda à espera. A da curva já não aconteceu: não se diz, nem se
/// repete a pedido, e a resposta a quem pergunta não fala dela. Da bateria não se diz nada até fechar essa volta;
/// depois, só se tiver o Overtake outra vez, e passadas duas voltas se já o tinha ouvido.
#[test]
fn a_flashback_undoes_the_three() {
    let com = |ditas: bool, volta_a_ter: bool| {
        let mut t = Tudo::novo();
        t.e.p.prefs_mut().detail = Detail::Full;
        t.voltas(1..=11, &TRACK);
        t.overtake = 12;
        t.ocupada(true);
        t.troco(12, &cedo(), 0.0..500.0);
        t.ocupada(!ditas);
        t.troco(12, &cedo(), 500.0..if ditas { 2_500.0 } else { SAIDA_DA_1 });
        let tres = [OVERTAKE, PNEUS_BEM, CEDO];
        if ditas {
            assert_eq!(t.na_volta(12), tres);
        } else {
            let fila = t.e.p.arbiter.pending().iter();
            assert_eq!(fila.filter(|m| tres.contains(&m.text.as_str())).count(), 3);
        }
        t.e.falas.clear();
        t.overtake = if volta_a_ter { 12 } else { u8::MAX };
        t.troco(12, &TRACK, 400.0..420.0);
        assert!(!t.espera(SLIP_KEY));
        assert!(!t.e.p.said.iter().any(|s| tres.contains(&s.text.as_str())));
        t.ocupada(false);
        t.pede("Onde estou a perder tempo?");
        let ecra = t.e.p.ultima_resposta().unwrap();
        assert!(!ecra.contains("Há pouco"), "{ecra}");
        t.e.cena.repete = true;
        t.troco(12, &TRACK, 420.0..FIM);
        t.voltas(13..=14, &TRACK);
        assert_eq!(t.quando(CEDO), [0u8; 0], "{:?}", t.e.falas);
        t.quando(OVERTAKE)
    };
    for ditas in [true, false] {
        assert_eq!(com(ditas, true), [if ditas { 14 } else { 13 }]);
        assert_eq!(com(ditas, false), [0u8; 0], "{ditas}");
    }
}
