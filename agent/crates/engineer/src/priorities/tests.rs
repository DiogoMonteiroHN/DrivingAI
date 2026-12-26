//! **Tudo inventado:** seis curvas iguais numa pista de 4 km, com os erros e os tempos postos à mão.

use super::*;
use crate::live::Condition;
use crate::official::OfficialCorner;
use crate::testlaps::{LEN, Spec, make_lap, spec};
use Erro::*;

/// O que o piloto faz mal numa curva.
#[derive(Debug, Clone, Copy)]
enum Erro {
    /// Trava tantos metros antes.
    Cedo(f32),
    /// Trava tantos metros depois, e passa mais devagar.
    Tarde(f32),
    /// Acelera a fundo tantos metros depois.
    Acelera(f32),
    /// Passa tantos km/h mais devagar.
    Devagar(f32),
    Mudanca(i8),
    /// Só perde tempo.
    Nada,
}

/// O número oficial de cada curva, pela ordem na volta.
const NUMEROS: [u8; 6] = [2, 3, 5, 8, 11, 12];

fn onde(numero: u8) -> f32 {
    let i = NUMEROS.iter().position(|n| *n == numero).expect("curva");
    350.0 + 600.0 * i as f32
}

fn pista() -> Vec<Spec> {
    NUMEROS.map(|n| spec(onde(n), 90.0, 2)).to_vec()
}

/// Uma volta com estes erros: (curva, o que faz mal, quanto lhe custa em ms).
fn volta(n: u8, erros: &[(u8, Erro, f32)]) -> Lap {
    volta_em(n, &pista(), erros)
}

fn volta_em(n: u8, pista: &[Spec], erros: &[(u8, Erro, f32)]) -> Lap {
    let base = make_lap(n, pista);
    let mut s = base.samples().to_vec();
    for &(curva, erro, custa) in erros {
        let a = onde(curva);
        let trava = |x: &&Sample| x.brake > 0.0 && (a - 200.0..a).contains(&x.distance_m);
        let b = s.iter().find(trava).expect("travagem").distance_m;
        for x in &mut s {
            let d = x.distance_m;
            match erro {
                Cedo(m) if (b - m..b).contains(&d) => (x.brake, x.throttle) = (1.0, 0.0),
                Tarde(m) if (b..b + m).contains(&d) => (x.brake, x.throttle) = (0.0, 1.0),
                Tarde(_) if (d - a).abs() < 30.0 => x.speed_kmh -= 8.0,
                Acelera(m) if (a..a + 40.0 + m).contains(&d) => x.throttle = 0.5,
                Devagar(v) if (d - a).abs() < 30.0 => x.speed_kmh -= v,
                Mudanca(g) if (d - a).abs() < 40.0 => x.gear = g,
                _ => {}
            }
            // O tempo perde-se aos poucos, do princípio da travagem à saída.
            let parte = ((d - (a - 80.0)) / 120.0).clamp(0.0, 1.0);
            x.time_ms += (parte * custa) as u32;
        }
    }
    let total: f32 = erros.iter().map(|e| e.2).sum();
    Lap::new(n, base.time_ms + total as u32, true, LEN, s)
}

const MACIOS: CarForm = CarForm {
    compound: 16,
    wear_pct: Some(5.0),
    damage_pct: [0; 5],
    brakes_pct: 0,
    puncture_pct: 0,
};

/// Uma corrida em que se ouve logo o que há a dizer.
struct Corrida {
    p: Priorities,
    coach: LiveCoach,
    prefs: DriverPrefs,
    orders: Orders,
    carro: Option<CarForm>,
    perto: Option<bool>,
    faltam: Option<u8>,
    /// O que se diz ouve-se.
    ouve: bool,
    n: u8,
    /// Onde há um carro perto (m).
    sujo: std::ops::Range<f32>,
    /// O que se entregou: volta, metros e o que era.
    ditas: Vec<(u8, f32, PriorityCall)>,
}

impl Corrida {
    fn nova() -> Self {
        let mut coach = LiveCoach::new();
        let curva = |number: u8| OfficialCorner {
            number,
            at_m: onde(number),
        };
        coach.set_official(NUMEROS.map(curva).to_vec());
        let mut prefs = DriverPrefs::default();
        prefs.mode = crate::DrivingMode::Race;
        Self {
            p: Priorities::default(),
            coach,
            prefs,
            orders: Orders::default(),
            carro: Some(MACIOS),
            perto: Some(false),
            faltam: None,
            ouve: true,
            n: 1,
            sujo: 0.0..0.0,
            ditas: Vec::new(),
        }
    }

    fn diz(&mut self, c: PriorityCall, d: f32) {
        // Na meta já é a volta seguinte.
        let lap = self.n + u8::from(d == 0.0);
        let chave = match &c {
            PriorityCall::Announce { .. } => ANNOUNCE_KEY.to_string(),
            PriorityCall::Tip { call, .. } => format!("{CORNER_KEY}{}", call.corner),
            _ => CONFIRM_KEY.to_string(),
        };
        if self.ouve {
            self.p.heard(&chave, lap, d);
        } else {
            self.p.unheard(&chave);
        }
        self.ditas.push((lap, d, c));
    }

    /// O bocado da volta entre estes metros.
    fn troco(&mut self, l: &Lap, metros: std::ops::Range<f32>) {
        let s = l.samples();
        for i in (0..s.len()).step_by(3) {
            let d = s[i].distance_m;
            if !metros.contains(&d) {
                continue;
            }
            let perto = self.sujo.contains(&d);
            if perto {
                self.p.dirty(self.n, d);
            }
            let h = Here {
                d,
                lap: self.n,
                car: self.carro,
                car_near: self.perto.map(|p| p || perto),
                laps_left: self.faltam,
                orders: &self.orders,
            };
            let c = self.p.on_progress(&s[..=i], &h, &self.coach, &self.prefs);
            if let Some(c) = c {
                self.diz(c, d);
            }
        }
    }

    fn fecha(&mut self, l: &Lap) {
        self.fecha_como(l, self.n > 1);
    }

    fn fecha_como(&mut self, l: &Lap, clean: bool) {
        self.coach.on_lap_closed(l, &self.prefs);
        self.faltam = self.faltam.map(|f| f - 1);
        let e = LapEnd {
            lap: l,
            corners: self.coach.corners(),
            clean,
            laps_left: self.faltam,
            car: self.carro,
            car_near: self.perto,
            orders: &self.orders,
        };
        let c = self.p.on_lap(&e, &self.coach, &self.prefs);
        if let Some(c) = c {
            self.diz(c, 0.0);
        }
        self.n += 1;
    }

    fn da(&mut self, erros: &[(u8, Erro, f32)]) {
        let l = volta(self.n, erros);
        self.troco(&l, 0.0..LEN);
        self.fecha(&l);
    }

    /// As voltas 1 e 2 sem erros, e tantas com estes.
    fn com(erros: &[(u8, Erro, f32)], voltas: usize) -> Self {
        let mut c = Self::nova();
        c.da(&[]);
        c.da(&[]);
        c.mais(erros, voltas);
        c
    }

    fn mais(&mut self, erros: &[(u8, Erro, f32)], voltas: usize) {
        for _ in 0..voltas {
            self.da(erros);
        }
    }

    /// O que se disse, como o piloto o ouviu: a volta e a frase.
    fn frases(&self) -> Vec<(u8, String)> {
        let texto = |c: &PriorityCall| match c {
            PriorityCall::Announce { corner, .. } => format!("anúncio {corner}"),
            PriorityCall::Tip { call, .. } => call.text.clone(),
            PriorityCall::Equal { corner, .. } => format!("igual {corner}"),
            PriorityCall::Better { braking: true, .. } => "boa travagem".into(),
            PriorityCall::Better { .. } => "isso mesmo".into(),
        };
        self.ditas.iter().map(|d| (d.0, texto(&d.2))).collect()
    }

    fn confere(&self, esperado: &[(u8, &str)]) {
        let ditas = self.frases();
        let ditas: Vec<_> = ditas.iter().map(|(n, t)| (*n, t.as_str())).collect();
        assert_eq!(ditas, esperado);
    }
}

const TARDE_NA_8: (u8, Erro, f32) = (8, Acelera(40.0), 200.0);
const ACELERA_8: &str = "A seguir, curva 8: acelera a fundo 40 metros mais cedo.";
const CEDO_NA_8: (u8, Erro, f32) = (8, Cedo(40.0), 200.0);
const MAIS_TARDE_8: &str = "A seguir, curva 8: trava 15 metros mais tarde.";
const TRAVA_TARDE: (u8, Erro, f32) = (8, Tarde(30.0), 200.0);

/// Um erro em 3 de 4 voltas ganha a uma falha isolada maior. O anúncio só sai se for verdade: que é
/// essa a curva onde se perdeu mais, ao todo.
#[test]
fn the_corner_that_goes_wrong_again_and_again_is_the_priority() {
    for (falha, anuncia) in [(300.0, true), (900.0, false)] {
        let mut c = Corrida::com(&[TARDE_NA_8], 1);
        c.da(&[TARDE_NA_8, (3, Nada, falha)]);
        c.confere(&[]);
        c.da(&[TARDE_NA_8]);
        assert_eq!(c.p.current(), Some(8));
        c.da(&[TARDE_NA_8]);
        let mut esperado = vec![(6, "anúncio 8"), (6, ACELERA_8)];
        esperado.drain(..usize::from(!anuncia));
        c.confere(&esperado);
        let (_, d, PriorityCall::Tip { call, window }) = c.ditas.last().unwrap() else {
            panic!("{:?}", c.ditas);
        };
        // Diz-se na reta antes dela: passada a curva 5, e com tempo para acabar antes de travar.
        assert!((onde(5)..onde(8) - 300.0).contains(d), "{d}");
        assert_eq!(call.topic, Topic::Throttle);
        assert_eq!(call.before_m, window.map(|w| w.brake_m));
    }
    // Só duas em quatro: ainda não se sabe se é hábito.
    let mut c = Corrida::com(&[TARDE_NA_8], 2);
    c.mais(&[], 1);
    c.confere(&[]);
}

/// A melhor volta também tem o erro: comparada com ela, a curva não perdia nada.
#[test]
fn a_habit_that_is_also_in_the_best_lap_is_found() {
    let mut c = Corrida::nova();
    c.da(&[(5, Nada, 900.0)]);
    c.da(&[(5, Nada, 600.0)]); // só aqui fez bem a 8
    c.mais(&[TARDE_NA_8], 4);
    let r = c.coach.reference().unwrap();
    assert_ne!(r.number, 2);
    c.confere(&[(6, "anúncio 8"), (6, ACELERA_8)]);
}

/// Pneus gastos ou depósito cheio: pioram as curvas todas, e não é culpa dele.
#[test]
fn what_every_corner_loses_is_not_a_priority() {
    let todas = NUMEROS.map(|n| (n, Acelera(40.0), 150.0));
    Corrida::com(&todas, 6).confere(&[]);
    // Uma que perde mais 200 ms do que as outras é.
    let mut uma = NUMEROS.map(|n| (n, Nada, 150.0));
    uma[3] = (8, Acelera(40.0), 350.0);
    Corrida::com(&uma, 4).confere(&[(6, "anúncio 8"), (6, ACELERA_8)]);
}

/// Atrás de outro carro, ou com um colado atrás, a passagem não conta: só essa curva, não a volta.
#[test]
fn a_pass_with_a_car_close_does_not_count() {
    let corre = |sujo: std::ops::Range<f32>| {
        let mut c = Corrida::nova();
        c.da(&[]);
        c.da(&[]);
        c.sujo = sujo;
        c.mais(&[TARDE_NA_8], 6);
        c
    };
    corre(onde(8) - 150.0..onde(8) - 100.0).confere(&[]);
    // Só na curva seguinte: a 8 conta.
    assert_eq!(corre(onde(11) - 20.0..onde(11) + 50.0).frases()[0].0, 6);
    // Quatro passagens sem ninguém e já se sabe.
    let mut c = corre(onde(8) - 150.0..onde(8) - 100.0);
    c.sujo = 0.0..0.0;
    c.mais(&[TARDE_NA_8], 4);
    assert_eq!(c.frases()[0], (13, "anúncio 8".into()));
}

/// Quando não se sabe onde andam os outros, pedem-se 4 passagens em 5, e "trava mais tarde" nunca se diz.
#[test]
fn without_the_other_cars_it_asks_for_more_and_never_to_brake_later() {
    let corre = |erro| {
        let mut c = Corrida::nova();
        (c.perto, c.carro) = (None, None);
        c.mais(&[], 3);
        c.mais(&[erro], 6);
        c
    };
    assert_eq!(corre(TARDE_NA_8).frases()[0].0, 8);
    corre(CEDO_NA_8).confere(&[]);
    // E sabendo-se, uma volta antes.
    let mut c = Corrida::com(&[], 1);
    c.mais(&[CEDO_NA_8], 4);
    c.confere(&[(7, "anúncio 8"), (7, MAIS_TARDE_8)]);
}

/// "Leva mais velocidade" pede 4 passagens em 5, e uma voz que a tenha.
#[test]
fn more_speed_needs_four_passes_and_the_recording() {
    let lento = (8, Devagar(9.0), 200.0);
    let velocidade = "A seguir, curva 8: leva mais velocidade.";
    Corrida::com(&[lento], 5).confere(&[(7, "anúncio 8"), (7, velocidade)]);
    let mut c = Corrida::nova();
    c.p.set_recorded(Recorded::new(|t| !t.contains("velocidade")));
    c.mais(&[], 2);
    c.mais(&[lento], 5);
    c.confere(&[]);
}

/// Sem se saber como está o carro, mais devagar ou noutra mudança pode ser a asa partida. Acelerar tarde
/// continua a dizer-se.
#[test]
fn without_the_state_of_the_car_it_never_asks_for_speed_or_another_gear() {
    let corre = |erro: Erro| {
        let mut c = Corrida::nova();
        (c.perto, c.carro) = (None, None);
        c.mais(&[], 3);
        c.mais(&[(8, erro, 200.0)], 7);
        c.frases().len()
    };
    assert_eq!(corre(Devagar(9.0)), 0);
    assert_eq!(corre(Mudanca(4)), 0);
    assert!(corre(Acelera(40.0)) > 0);
}

/// Travou uns metros depois do alvo e passou mais devagar por isso: pedir mais velocidade, ou a mudança
/// de quem lá chega mais depressa, era o remédio errado. Travar um nada mais cedo não impede nada.
#[test]
fn braking_too_late_is_not_a_reason_to_ask_for_more_speed() {
    Corrida::com(&[(8, Tarde(10.0), 200.0)], 7).confere(&[]);
    let mut c = Corrida::com(&[(8, Tarde(10.0), 200.0)], 1);
    let l = volta(c.n, &[(8, Tarde(10.0), 200.0)]);
    let place = c.p.sites[3].place;
    let seen = measured(l.samples(), &place).unwrap().1;
    let alvo = c.p.sites[3].passes[0].seen;
    assert!(
        findings(&seen, &alvo)
            .iter()
            .any(|f| matches!(f, Finding::SlowApex { .. }))
    );
    assert!((8.0..15.0).contains(&(seen.brake_m - alvo.brake_m)));
    c.da(&[]);
}

/// Os outros erros têm a frase deles. Travar tarde também faz passar devagar: a causa vem primeiro.
#[test]
fn each_mistake_has_its_own_phrase() {
    for (erro, frase) in [
        (Tarde(30.0), "A seguir, curva 8: trava 30 metros mais cedo."),
        (Mudanca(4), "A seguir, curva 8: faz a curva em 2.ª."),
    ] {
        let c = Corrida::com(&[(8, erro, 200.0)], 4);
        c.confere(&[(6, "anúncio 8"), (6, frase)]);
    }
    // Perde tempo e não se sabe porquê: não há nada a pedir.
    Corrida::com(&[(8, Nada, 300.0)], 6).confere(&[]);
}

/// Só se manda travar onde ele já travou, e mais do que uma vez, com o mesmo carro.
#[test]
fn braking_later_only_where_he_already_braked_twice() {
    let mut c = Corrida::nova();
    c.da(&[]);
    c.da(&[]); // a única boa: a volta 1 não conta
    c.mais(&[CEDO_NA_8], 5);
    c.confere(&[]);
    c.da(&[]);
    c.mais(&[CEDO_NA_8], 1);
    c.confere(&[(9, "anúncio 8"), (9, MAIS_TARDE_8)]);
}

/// Na altura de falar há um carro perto, ou manda-se poupar: "mais tarde" não sai.
#[test]
fn braking_later_is_not_said_with_a_car_close_or_saving() {
    let corre = |muda: fn(&mut Corrida)| {
        let mut c = Corrida::com(&[CEDO_NA_8], 0);
        c.da(&[]);
        c.mais(&[CEDO_NA_8], 3);
        muda(&mut c);
        c.mais(&[CEDO_NA_8], 1);
        c.frases()
    };
    let anuncio = (7, "anúncio 8".to_string());
    assert_eq!(corre(|_| ()), [anuncio.clone(), (7, MAIS_TARDE_8.into())]);
    let calam: [fn(&mut Corrida); 5] = [
        |c| c.perto = Some(true),
        |c| c.orders.fuel = true,
        |c| c.orders.tyres = true,
        |c| c.coach.save_tyres(),
        |c| c.coach.track_changed(),
    ];
    for cala in calam {
        assert_eq!(corre(cala)[..], [anuncio.clone()][..]);
    }
}

/// Passou-se de macios para duros: começa-se do zero, e o alvo é o dos duros.
#[test]
fn another_compound_starts_from_nothing() {
    let mut c = Corrida::com(&[], 1);
    c.mais(&[CEDO_NA_8], 2);
    c.p.new_stint(c.n, 200.0);
    c.carro = Some(CarForm {
        compound: 18,
        wear_pct: Some(0.0),
        ..MACIOS
    });
    // Todas travam cedo: com estes pneus ele nunca travou mais tarde.
    c.mais(&[CEDO_NA_8], 6);
    c.confere(&[]);
    // Outro erro, com o mesmo carro, espera por quatro passagens limpas.
    let mut c = Corrida::com(&[TARDE_NA_8], 2);
    c.p.new_stint(c.n, 200.0);
    c.mais(&[TARDE_NA_8], 3);
    c.confere(&[]);
    c.mais(&[TARDE_NA_8], 2);
    c.confere(&[(9, "anúncio 8"), (9, ACELERA_8)]);
}

/// Com a asa partida não se pede o que só o carro inteiro dava.
#[test]
fn a_broken_wing_silences_what_that_car_cannot_do() {
    let partida = CarForm {
        damage_pct: [80, 0, 0, 0, 0],
        ..MACIOS
    };
    for erro in [Cedo(40.0), Devagar(9.0), Acelera(40.0)] {
        let mut c = Corrida::com(&[], 1);
        c.mais(&[(8, erro, 200.0)], 2);
        c.carro = Some(partida);
        c.coach.set_car(CarChange::Broken);
        c.mais(&[(8, erro, 200.0)], 6);
        c.confere(&[]);
    }
    // Partiu-se com o conselho por dizer: aquele alvo já não é para este carro.
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    assert_eq!(c.p.current(), Some(8));
    c.carro = Some(partida);
    c.da(&[TARDE_NA_8]);
    c.confere(&[(6, "anúncio 8")]);
}

/// "Trava mais tarde" nunca à chuva nem com dano, nem que as passagens boas tenham sido assim.
#[test]
fn braking_later_is_never_said_in_the_rain_or_with_damage() {
    let com = |carro: CarForm, pista: Condition, erro: (u8, Erro, f32)| {
        let mut c = Corrida::nova();
        c.carro = Some(carro);
        c.coach.set_condition(pista);
        c.mais(&[], 3);
        c.mais(&[erro], 4);
        c.frases().len()
    };
    let asa = CarForm {
        damage_pct: [30, 0, 0, 0, 0],
        ..MACIOS
    };
    let travoes = CarForm {
        brakes_pct: 90,
        ..MACIOS
    };
    assert_eq!(com(MACIOS, Condition::Dry, CEDO_NA_8), 2);
    for carro in [asa, travoes] {
        assert_eq!(com(carro, Condition::Dry, CEDO_NA_8), 0, "{carro:?}");
        assert_eq!(com(carro, Condition::Dry, TARDE_NA_8), 2, "{carro:?}");
    }
    // À chuva só "trava mais cedo": a pista pode ir a pior, e o resto era pedir o que ela já não dá.
    for erro in [Cedo(40.0), Devagar(9.0), Acelera(40.0), Mudanca(4)] {
        for pista in [Condition::LightRain, Condition::HeavyRain] {
            assert_eq!(com(MACIOS, pista, (8, erro, 200.0)), 0, "{erro:?}");
        }
    }
    assert_eq!(com(MACIOS, Condition::LightRain, TRAVA_TARDE), 2);
}

/// Diz-se duas vezes, em voltas seguidas, e depois larga-se a curva, calado, até às boxes. A seguinte
/// tem a vez, e não há terceira.
#[test]
fn it_is_said_twice_and_then_another_corner_has_its_turn() {
    let erros = [
        (3, Acelera(40.0), 300.0),
        TARDE_NA_8,
        (12, Acelera(40.0), 170.0),
    ];
    // Tantas curvas a falhar como a acertar: a perda comum é metade da mais pequena.
    let mut c = Corrida::com(&erros, 12);
    let tip = |n: u8| format!("A seguir, curva {n}: acelera a fundo 40 metros mais cedo.");
    let conselhos: Vec<(u8, String)> = c
        .frases()
        .into_iter()
        .filter(|f| f.1.starts_with("A seguir"))
        .collect();
    assert_eq!(conselhos[..2], [(6, tip(3)), (7, tip(3))]);
    assert_eq!(c.p.closed.len() + usize::from(c.p.open.is_some()), 1);
    // As outras duas perdem menos do que 150 ms além da comum: com três a falhar, espera-se.
    assert_eq!(conselhos.len(), 2);
    c.mais(&[TARDE_NA_8, (12, Acelera(40.0), 170.0)], 6);
    let depois: Vec<_> = c.frases().split_off(3);
    assert_eq!(depois.len(), 3, "{depois:?}");
    assert!(depois.iter().skip(1).all(|f| f.1 == tip(8)), "{depois:?}");
    c.mais(&[(12, Acelera(40.0), 170.0)], 8);
    assert_eq!(c.frases().len(), 6, "já houve duas neste stint");
}

/// O que saiu da fila sem se ouvir não gasta nenhuma das duas vezes.
#[test]
fn a_tip_nobody_heard_does_not_count() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.ouve = false;
    c.mais(&[TARDE_NA_8], 3);
    c.confere(&[(6, ACELERA_8), (7, ACELERA_8), (8, ACELERA_8)]);
    c.ditas.clear();
    c.ouve = true;
    c.mais(&[TARDE_NA_8], 4);
    c.confere(&[(9, ACELERA_8), (10, ACELERA_8)]);
}

/// A que começou e foi cortada a meio, sem se repetir, também não.
#[test]
fn a_tip_that_was_cut_short_does_not_count() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    for n in 6..=8 {
        c.da(&[TARDE_NA_8]);
        assert_eq!(c.ditas.len(), 1, "volta {n}");
        c.ditas.clear();
        c.p.unheard("corner.8");
    }
}

/// Uma passagem boa pode ser sorte; duas seguidas, com o pedido feito, merecem um elogio.
#[test]
fn two_good_passes_in_a_row_are_praised_once() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.da(&[]);
    c.confere(&[(6, ACELERA_8)]);
    c.da(&[]);
    c.confere(&[(6, ACELERA_8), (7, "igual 8")]);
    let d = c.ditas.last().unwrap().1;
    assert!((onde(8)..onde(11) - 300.0).contains(&d), "à saída: {d}");
    c.mais(&[], 5);
    assert_eq!(c.ditas.len(), 2);
    // Melhorou só em parte.
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.mais(&[(8, Acelera(5.0), 90.0)], 2);
    c.confere(&[(6, ACELERA_8), (7, "isso mesmo")]);
    let mut c = Corrida::com(&[], 1);
    c.mais(&[CEDO_NA_8], 3);
    c.ditas.clear();
    c.mais(&[(8, Nada, 90.0)], 2);
    c.confere(&[(7, MAIS_TARDE_8), (8, "boa travagem")]);
}

/// Fez o que se lhe pediu e perdeu tempo na mesma: a causa era outra. Não se repete, nem se elogia, e à
/// segunda larga-se a curva.
#[test]
fn what_he_already_did_is_not_asked_again() {
    for (erro, frase) in [
        (Cedo(40.0), MAIS_TARDE_8),
        (Tarde(30.0), "A seguir, curva 8: trava 30 metros mais cedo."),
        (Acelera(40.0), ACELERA_8),
        (Mudanca(4), "A seguir, curva 8: faz a curva em 2.ª."),
    ] {
        let mut c = Corrida::com(&[], 1);
        c.mais(&[(8, erro, 200.0)], 3);
        c.ditas.clear();
        c.da(&[(8, Nada, 200.0)]);
        c.confere(&[(7, frase)]);
        assert_eq!(c.p.current(), Some(8), "uma só pode ter sido azar");
        c.da(&[(8, Nada, 200.0)]);
        c.confere(&[(7, frase)]);
        assert_eq!(c.p.current(), None, "{erro:?}");
        // Fez uma vez e voltou ao mesmo: aí repete-se.
        let mut c = Corrida::com(&[], 1);
        c.mais(&[(8, erro, 200.0)], 3);
        c.ditas.clear();
        c.da(&[(8, Nada, 200.0)]);
        c.mais(&[(8, erro, 200.0)], 2);
        c.confere(&[(7, frase), (9, frase)]);
    }
}

/// Mais tarde do que se pediu para travar mais tarde, ou mais cedo do que se pediu para travar mais
/// cedo, também é tê-lo feito.
#[test]
fn doing_more_than_asked_is_having_done_it() {
    for (erro, demais, frase) in [
        (Cedo(40.0), Tarde(10.0), MAIS_TARDE_8),
        (
            Tarde(30.0),
            Cedo(10.0),
            "A seguir, curva 8: trava 30 metros mais cedo.",
        ),
    ] {
        let mut c = Corrida::com(&[], 1);
        c.mais(&[(8, erro, 200.0)], 3);
        c.ditas.clear();
        c.mais(&[(8, demais, 200.0)], 3);
        c.confere(&[(7, frase)]);
    }
}

/// Depois do conselho todas as curvas perdem o mesmo (pneus gastos): isso não é desta curva.
#[test]
fn what_every_corner_loses_does_not_make_the_tip_fail() {
    let todas = |ms: f32, na_8: Erro, mais: f32| {
        NUMEROS.map(|n| {
            if n == 8 {
                (n, na_8, ms + mais)
            } else {
                (n, Nada, ms)
            }
        })
    };
    for ms in [120.0, 150.0, 300.0] {
        // Fez o que se pediu: elogia-se, sem dizer que está igual à referência.
        let mut c = Corrida::com(&[TARDE_NA_8], 3);
        c.da(&todas(ms, Acelera(40.0), 200.0));
        c.ditas.clear();
        c.mais(&todas(ms, Nada, 0.0), 2);
        c.confere(&[(7, ACELERA_8), (8, "isso mesmo")]);
        // Não o fez: diz-se a segunda vez, como dantes.
        let mut c = Corrida::com(&[TARDE_NA_8], 3);
        c.ditas.clear();
        c.mais(&todas(ms, Acelera(40.0), 200.0), 3);
        c.confere(&[(6, ACELERA_8), (7, ACELERA_8)]);
    }
}

/// O jogo anulou a volta: o que ele fez nela, antes ou depois disso, não se elogia nem faz repetir o
/// conselho.
#[test]
fn a_lap_the_game_voided_is_never_judged() {
    // A volta 7 vem anulada a partir daqui.
    let corre = |erros: &[(u8, Erro, f32)], anulada: f32| {
        let mut c = Corrida::com(&[TARDE_NA_8], 3);
        c.ditas.clear();
        c.da(erros);
        let l = volta(7, erros);
        c.troco(&l, 0.0..anulada);
        c.p.void_lap(7, anulada);
        c.troco(&l, anulada..LEN);
        c.fecha_como(&l, false);
        c.mais(erros, 2);
        c.frases()
    };
    let (antes, depois) = (onde(5) + 100.0, onde(8) + 60.0);
    for anulada in [antes, depois] {
        // Boa na 6 e na 8, sem se saber da 7: o elogio só na 9, a terceira que conta.
        let esperado = [(6, ACELERA_8.to_string()), (9, "igual 8".into())];
        assert_eq!(corre(&[], anulada), esperado, "{anulada}");
    }
    // Má na 6: a segunda vez sai na 7, já anulada ou não, e nada mais.
    assert_eq!(corre(&[TARDE_NA_8], antes).len(), 2);
    // A má é a anulada: não faz repetir o conselho na seguinte.
    for anulada in [antes, depois] {
        let mut c = Corrida::com(&[TARDE_NA_8], 3);
        c.ditas.clear();
        let l = volta(6, &[TARDE_NA_8]);
        c.troco(&l, 0.0..anulada);
        c.p.void_lap(6, anulada);
        c.troco(&l, anulada..LEN);
        c.fecha_como(&l, false);
        c.troco(&volta(7, &[]), 0.0..onde(8));
        c.confere(&[(6, ACELERA_8)]);
    }
    // Um flashback para antes disso repõe a volta: a passagem volta a contar.
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.da(&[]);
    let l = volta(7, &[]);
    c.troco(&l, 0.0..onde(11));
    c.confere(&[(6, ACELERA_8), (7, "igual 8")]);
    c.p.void_lap(7, onde(11));
    c.p.on_flashback(7, onde(5));
    c.troco(&l, onde(5)..LEN);
    c.confere(&[(6, ACELERA_8), (7, "igual 8"), (7, "igual 8")]);
}

/// Boa, outra vez o erro atrás de um carro (não conta), e boa: as duas últimas passagens não foram as duas
/// boas. Só se elogia à terceira, mesmo que as boas nunca sejam seguidas.
#[test]
fn praise_needs_the_last_two_passes_to_be_good() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.da(&[]);
    c.sujo = onde(8) - 150.0..onde(8) - 100.0;
    c.da(&[TARDE_NA_8]);
    c.sujo = 0.0..0.0;
    c.da(&[]);
    c.confere(&[(6, ACELERA_8)]);
    c.da(&[]);
    c.confere(&[(6, ACELERA_8), (9, "igual 8")]);

    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    for n in 6..=10 {
        let atras = onde(8) - 150.0..onde(8) - 100.0;
        c.sujo = if n % 2 == 0 { 0.0..0.0 } else { atras };
        c.da(&[]);
    }
    c.confere(&[(6, ACELERA_8), (10, "igual 8")]);
}

/// Uma boa e outra má: diz-se outra vez. Duas boas sem ele ter mudado nada: calado.
#[test]
fn luck_is_not_praised() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.da(&[]);
    c.mais(&[TARDE_NA_8], 3);
    c.confere(&[(6, ACELERA_8), (8, ACELERA_8)]);
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.mais(&[(8, Acelera(40.0), 20.0)], 4);
    c.confere(&[(6, ACELERA_8)]);
}

/// Atrás de outro carro depois do conselho: não se sabe se ele o fez. Não se repete, nem se elogia, e ao
/// fim de umas voltas a vez é de outra curva.
#[test]
fn after_the_tip_a_pass_that_does_not_count_is_not_an_answer() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.troco(&volta(6, &[]), 0.0..onde(8) - 200.0);
    c.confere(&[(6, ACELERA_8)]);
    c.sujo = onde(8) - 150.0..onde(8);
    let l = volta(6, &[TARDE_NA_8]);
    c.troco(&l, onde(8) - 200.0..LEN);
    c.fecha(&l);
    c.mais(&[TARDE_NA_8], 5);
    c.confere(&[(6, ACELERA_8)]);
    assert_eq!(c.p.current(), Some(8));
    c.da(&[TARDE_NA_8]);
    assert_eq!(c.p.current(), None);
}

/// Um flashback apaga a passagem e o conselho; a curva onde ele cai não conta.
#[test]
fn a_flashback_undoes_what_came_after() {
    // Depois do conselho, e antes da curva: ouviu-se, e é para esta passagem.
    let ate = |para: f32| {
        let mut c = Corrida::com(&[TARDE_NA_8], 3);
        c.ditas.clear();
        let l = volta(6, &[TARDE_NA_8]);
        c.troco(&l, 0.0..onde(11));
        c.confere(&[(6, ACELERA_8)]);
        c.p.on_flashback(6, para);
        c.troco(&l, para..LEN);
        c.fecha(&l);
        c.da(&[TARDE_NA_8]);
        c.frases().iter().map(|f| f.0).collect::<Vec<_>>()
    };
    // Antes do conselho: volta a sair nesta volta, e na seguinte já é a segunda vez.
    assert_eq!(ate(onde(5) - 50.0), [6, 6, 7]);
    // Entre o conselho e a curva.
    assert_eq!(ate(onde(8) - 250.0), [6, 7]);
    // Em cima dela: a passagem não conta, e não se sabe se ele o fez.
    assert_eq!(ate(onde(8) - 20.0), [6]);
    // Já passada: a passagem ficou.
    assert_eq!(ate(onde(8) + 200.0), [6, 7]);

    // Para trás da meta: a volta que a escolheu não aconteceu.
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    assert_eq!(c.p.current(), Some(8));
    c.n = 5;
    c.p.on_flashback(5, 3_900.0);
    assert_eq!(c.p.current(), None);
    c.ditas.clear();
    c.fecha(&volta(5, &[TARDE_NA_8]));
    c.da(&[TARDE_NA_8]);
    // O anúncio tinha-se ouvido depois da meta: também não aconteceu.
    c.confere(&[(6, "anúncio 8"), (6, ACELERA_8)]);
    let site = c.p.site(c.p.current_apex_m().unwrap()).unwrap();
    let voltas: Vec<u8> = site.passes.iter().map(|p| p.lap).collect();
    assert_eq!(voltas, [2, 3, 4, 5, 6], "nenhuma a dobrar");

    // Para antes de sair das boxes: é outra vez o stint de antes, com o que já se tinha dito nele.
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.troco(&volta(6, &[TARDE_NA_8]), 0.0..LEN);
    c.p.new_stint(7, 200.0);
    assert_eq!((c.p.current(), c.p.stint), (None, 1));
    c.p.on_flashback(6, 3_900.0);
    assert_eq!((c.p.current(), c.p.stint), (Some(8), 0));
    c.ditas.clear();
    c.fecha(&volta(6, &[TARDE_NA_8]));
    c.mais(&[TARDE_NA_8], 2);
    c.confere(&[(7, ACELERA_8)]);

    // Para antes do elogio: volta a poder merecê-lo.
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.da(&[]);
    c.troco(&volta(7, &[]), 0.0..onde(11));
    assert_eq!(c.p.current(), None);
    c.p.on_flashback(7, onde(5));
    assert_eq!(c.p.current(), Some(8));
}

/// O flashback também desfaz os anúncios que vieram depois dele: não gastam a vez de outra curva.
#[test]
fn a_flashback_undoes_the_announcements_too() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    let cinco = (5, Acelera(40.0), 300.0);
    // O anúncio da 8 ouviu-se; o conselho não, e a vez passou à 5, que também se anunciou.
    c.ouve = false;
    c.mais(&[TARDE_NA_8, cinco], 2);
    c.p.announced.push((onde(5), 7, 3_900.0));
    assert_eq!(c.p.announced.len(), 2);
    let mut depois = |lap: u8, d: f32| {
        c.p.on_flashback(lap, d);
        c.p.announced.len()
    };
    assert_eq!(depois(7, 3_950.0), 2);
    assert_eq!(depois(7, 100.0), 1);
    // O da 8 ouviu-se ao passar a meta para a volta 6.
    assert_eq!(depois(6, 0.0), 1);
    assert_eq!(depois(5, 3_900.0), 0);
    c.n = 6;
    c.ouve = true;
    c.ditas.clear();
    c.p.on_flashback(1, 0.0);
    c.n = 1;
    c.mais(&[], 2);
    c.mais(&[(11, Acelera(40.0), 200.0)], 4);
    assert_eq!(c.frases()[0], (6, "anúncio 11".into()));
}

/// O anúncio que começou a ouvir-se e foi cortado de vez não conta: pode voltar a sair.
#[test]
fn an_announcement_that_was_cut_short_does_not_count() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.confere(&[(6, "anúncio 8")]);
    assert_eq!(c.p.announced.len(), 1);
    c.p.unheard(ANNOUNCE_KEY);
    assert!(c.p.announced.is_empty());
    // E um que nunca se ouviu não apaga nenhum.
    c.p.heard(ANNOUNCE_KEY, 6, 0.0);
    c.p.new_stint(6, 10.0);
    c.p.unheard(ANNOUNCE_KEY);
    c.p.on_flashback(6, 5.0);
    assert_eq!(c.p.announced.len(), 1);
}

/// A referência mudou a meio e com ela os números: a prioridade continua na mesma curva.
#[test]
fn the_priority_stays_at_the_same_corner_when_the_numbers_change() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    let l = volta(6, &[TARDE_NA_8]);
    c.troco(&l, 0.0..LEN);
    let mut curvas = c.coach.corners().to_vec();
    for k in &mut curvas {
        k.number += 1;
        k.apex_m += 20.0;
    }
    let e = LapEnd {
        lap: &l,
        corners: &curvas,
        clean: true,
        laps_left: None,
        car: c.carro,
        car_near: c.perto,
        orders: &Orders::default(),
    };
    c.p.on_lap(&e, &c.coach, &c.prefs);
    assert_eq!(c.p.current(), Some(9));
    c.n = 7;
    c.troco(&volta(7, &[TARDE_NA_8]), 0.0..LEN);
    c.confere(&[(6, ACELERA_8), (7, &ACELERA_8.replace('8', "9"))]);
}

/// Numa chicane o ponto mais lento salta de um lado para o outro: é a mesma curva.
#[test]
fn a_chicane_whose_slowest_point_jumps_is_one_corner() {
    let c = Corrida::com(&[TARDE_NA_8], 3);
    let mut p = c.p;
    let mut curvas = c.coach.corners().to_vec();
    let antes = p.sites.len();
    // 70 m mais à frente, com quase o mesmo troço.
    curvas[3].apex_m += 70.0;
    p.place(&curvas);
    assert_eq!(p.sites.len(), antes);
    assert_eq!(p.current(), Some(8));
}

/// Sem se saber quantas voltas faltam, fala-se na mesma; sabendo, as duas últimas são caladas.
#[test]
fn the_last_two_laps_are_quiet() {
    let corre = |voltas: Option<u8>| {
        let mut c = Corrida::nova();
        c.faltam = voltas;
        c.mais(&[], 2);
        c.mais(&[TARDE_NA_8], 4);
        c.frases().len()
    };
    assert_eq!(corre(None), 2);
    assert_eq!(corre(Some(8)), 2, "a 6 ainda não é das duas últimas");
    assert_eq!(corre(Some(7)), 0);
}

/// Falta combustível e pediu-se para levantar antes da 8: nessa curva não se fala de ritmo, nem na volta a
/// seguir. As passagens com o pé levantado não contam.
#[test]
fn where_he_was_told_to_lift_there_is_no_other_order() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.orders = Orders {
        fuel: true,
        tyres: false,
        lift: vec![8],
    };
    c.mais(&[TARDE_NA_8], 3);
    c.confere(&[]);
    // O combustível já chega: ainda não na volta seguinte à última vez que se mandou levantar.
    c.orders = Orders::default();
    c.mais(&[TARDE_NA_8], 1);
    c.confere(&[]);
    // Daí em diante, como dantes, quando houver passagens limpas que cheguem.
    c.mais(&[TARDE_NA_8], 4);
    assert_eq!(c.frases()[0], (13, ACELERA_8.into()));
}

/// À saída da curva, para a volta seguinte, se ele o pediu. "Mais tarde" não: ainda há outras curvas antes
/// de lá voltar.
#[test]
fn at_the_exit_if_he_asked_for_it() {
    let corre = |erro| {
        let mut c = Corrida::nova();
        c.prefs.race_timing = CallTiming::AfterCorner;
        c.mais(&[], 3);
        c.mais(&[erro], 7);
        c
    };
    let c = corre(TARDE_NA_8);
    let frase = "Curva 8: acelera a fundo 40 metros mais cedo.";
    c.confere(&[(7, "anúncio 8"), (7, frase), (8, frase)]);
    for (_, d, x) in &c.ditas[1..] {
        assert!((onde(8)..onde(11) - 300.0).contains(d), "{d}");
        assert!(matches!(x, PriorityCall::Tip { window: None, .. }));
    }
    corre(CEDO_NA_8).confere(&[]);
}

/// "Só o essencial" não anuncia, e a primeira curva depois da meta também não: o conselho vem logo.
#[test]
fn when_there_is_no_announcement() {
    let mut c = Corrida::nova();
    c.prefs.detail = Detail::Minimal;
    c.mais(&[], 2);
    c.mais(&[TARDE_NA_8], 4);
    c.confere(&[(6, ACELERA_8)]);
    // O conselho da primeira começa a dizer-se antes da meta.
    let primeira = (2, Acelera(40.0), 200.0);
    let frase = ACELERA_8.replace('8', "2");
    let mut c = Corrida::com(&[primeira], 4);
    c.confere(&[(6, &frase)]);
    assert!(c.ditas[0].1 > onde(12), "{:?}", c.ditas);
    c.da(&[primeira]);
    c.confere(&[(6, &frase), (7, &frase)]);
}

/// A reta antes da curva é curta: diz-se na anterior, com uma só curva pelo meio e com o número oficial.
/// Os conselhos que são perigosos na curva errada, não.
#[test]
fn a_short_straight_uses_the_one_before() {
    let reta = |oficial: bool| {
        let mut coach = LiveCoach::new();
        if oficial {
            coach.set_official(vec![
                OfficialCorner {
                    number: 4,
                    at_m: 1_500.0,
                },
                OfficialCorner {
                    number: 5,
                    at_m: 1_750.0,
                },
                OfficialCorner {
                    number: 6,
                    at_m: 2_000.0,
                },
            ]);
        }
        let curtas = [1_500.0, 1_750.0, 2_000.0].map(|a| spec(a, 90.0, 2));
        assert!(coach.set_reference(make_lap(1, &curtas)));
        coach
    };
    let coach = reta(true);
    let [quatro, cinco, seis] = coach.corners() else {
        panic!("{:?}", coach.corners());
    };
    let (w, dela) = say_slot(&coach, quatro, 3_000).unwrap();
    assert!(dela && w.brake_m == quatro.brake_m);
    // Antes da 5 não cabe: diz-se antes da 4, e acaba antes de a travar.
    let (w, dela) = say_slot(&coach, cinco, 3_000).unwrap();
    assert!(!dela && w.brake_m == quatro.brake_m);
    // Antes da 6 havia duas pelo meio.
    assert_eq!(say_slot(&coach, seis, 3_000), None);
    assert!(say_slot(&coach, seis, 500).unwrap().1);
    let sem = reta(false);
    assert_eq!(say_slot(&sem, &sem.corners()[1], 3_000), None);
    assert_eq!(say_slot(&LiveCoach::new(), cinco, 1), None);

    let p = Priorities {
        sites: vec![Site {
            place: *cinco,
            known: true,
            passes: Vec::new(),
        }],
        ..Priorities::default()
    };
    let target = Pass {
        lap: 2,
        stint: 0,
        ms: 3_000.0,
        seen: *cinco,
        clean: true,
        car: None,
    };
    let cabe = |finding: Finding| {
        let c = Candidate {
            site: 0,
            advice: advice(5, cinco, &finding, 200.0),
            finding,
            median_ms: 200.0,
            target,
            brake_m: cinco.brake_m,
        };
        p.slot(&c, &coach).map(|s| s.next)
    };
    assert_eq!(cabe(Finding::BrakesLate { by_m: 20.0 }), Some(false));
    assert_eq!(cabe(Finding::BrakesEarly { by_m: 20.0 }), None);
    assert_eq!(cabe(Finding::LateThrottle { by_m: 20.0 }), None);
}

/// Entre a curva de antes e a do conselho ele faz outra, que a melhor volta não tem (lá mal se travou):
/// "a seguir" só depois dela.
#[test]
fn next_is_only_said_after_every_corner_he_takes() {
    let boa = [1_000.0, 2_500.0].map(|a| spec(a, 90.0, 2)).to_vec();
    let mut dele = boa.clone();
    dele.insert(1, spec(2_050.0, 200.0, 5));
    let mut coach = LiveCoach::new();
    let prefs = DriverPrefs::default();
    coach.on_lap_closed(&make_lap(1, &boa), &prefs);
    let ultima = coach.corners()[1];
    let abre = |c: &LiveCoach| say_slot(c, &ultima, 2_000).expect("cabe").0.from_m;
    let antes = abre(&coach);
    assert!(antes < 1_900.0, "{antes}");
    coach.on_lap_closed(&make_lap(2, &dele), &prefs);
    assert_eq!(coach.reference().unwrap().number, 1);
    let saida = crate::corners::detect_corners(&make_lap(2, &dele))[1].throttle_m;
    assert!(abre(&coach) > saida, "{} {saida}", abre(&coach));
    // Já não a faz há três voltas: volta tudo ao que era.
    for n in 3..=5 {
        let mut l = make_lap(n, &boa);
        l.time_ms += 100;
        coach.on_lap_closed(&l, &prefs);
    }
    assert_eq!(abre(&coach), antes);
}

/// Antes da curva não cabe, mas à saída dela sim: diz-se aí, para a volta seguinte. "Trava mais tarde"
/// não: ainda há outras curvas antes de lá voltar.
#[test]
fn a_tip_with_no_room_before_the_corner_is_said_at_the_exit() {
    let corre = |erro: (u8, Erro, f32), voltas: usize| {
        let mut c = Corrida::nova();
        let ms = |t: &str| {
            Some(if t.starts_with("A seguir") {
                60_000
            } else {
                2_500
            })
        };
        c.p.set_recorded(Recorded::default().with_ms(ms));
        c.mais(&[], 3);
        c.mais(&[erro], voltas);
        c
    };
    let frase = "Curva 8: acelera a fundo 40 metros mais cedo.";
    let mut c = corre(TARDE_NA_8, 6);
    c.confere(&[(7, "anúncio 8"), (7, frase), (8, frase)]);
    for (_, d, x) in &c.ditas[1..] {
        assert!((onde(8)..onde(11) - 300.0).contains(d), "{d}");
        assert!(matches!(x, PriorityCall::Tip { window: None, .. }));
    }
    // Já se disse as duas vezes: larga-se, como sempre.
    assert_eq!(c.p.current(), None);
    c.mais(&[TARDE_NA_8], 2);
    assert_eq!(c.ditas.len(), 3);
    corre(CEDO_NA_8, 4).confere(&[(7, "anúncio 8")]);
}

/// Em ritmo não se interrompe um piloto por pouco: menos de 200 ms não é prioridade.
#[test]
fn in_rhythm_a_small_loss_is_not_worth_it() {
    for (custa, ritmo, diz) in [
        (180.0, false, true),
        (180.0, true, false),
        (220.0, true, true),
    ] {
        let mut c = Corrida::nova();
        c.p.set_rhythm(ritmo);
        c.mais(&[], 2);
        c.mais(&[(8, Acelera(40.0), custa)], 4);
        assert_eq!(!c.ditas.is_empty(), diz, "{custa} {ritmo}");
    }
    // Entrou em ritmo com o conselho por dizer: espera. Saiu dele: diz-se.
    let pouco = (8, Acelera(40.0), 180.0);
    let mut c = Corrida::com(&[pouco], 3);
    c.ditas.clear();
    c.p.set_rhythm(true);
    let l = volta(6, &[pouco]);
    c.troco(&l, 0.0..LEN);
    c.confere(&[]);
    c.p.set_rhythm(false);
    c.fecha(&l);
    c.da(&[pouco]);
    c.confere(&[(7, ACELERA_8)]);
}

/// Onde não cabe em reta nenhuma fica só o anúncio, e a vez passa à curva seguinte.
#[test]
fn a_corner_with_no_room_for_the_tip_is_only_announced() {
    let mut c = Corrida::nova();
    // A frase da 8 não cabe em lado nenhum.
    let longa = |t: &str| Some(if t.contains("urva 8:") { 60_000 } else { 2_500 });
    c.p.set_recorded(Recorded::default().with_ms(longa));
    c.mais(&[], 2);
    let erros = [(8, Acelera(40.0), 400.0), (3, Acelera(40.0), 250.0)];
    c.mais(&erros, 5);
    let tres = "A seguir, curva 3: acelera a fundo 40 metros mais cedo.";
    c.confere(&[(6, "anúncio 8"), (7, tres)]);
}

/// O piloto queixou-se do conselho, ou o pneu já escorrega lá.
#[test]
fn a_complaint_and_a_slipping_tyre_silence_that_corner() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    assert!(!c.p.drop_corner(Some(3), Topic::Throttle));
    assert!(!c.p.drop_corner(Some(8), Topic::Braking));
    assert!(c.p.drop_corner(None, Topic::Throttle));
    assert!(!c.p.drop_corner(None, Topic::Throttle));
    c.mais(&[TARDE_NA_8], 4);
    c.confere(&[]);
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.p.set_slipping(8, true);
    c.mais(&[TARDE_NA_8], 1);
    c.confere(&[]);
    c.p.set_slipping(8, false);
    c.mais(&[TARDE_NA_8], 2);
    c.confere(&[(8, ACELERA_8)]);
}

/// Mudou a pista (chuva): esquecem-se também as passagens.
#[test]
fn another_track_condition_forgets_everything() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.coach.set_condition(Condition::LightRain);
    c.p.new_condition();
    assert_eq!(c.p.current(), None);
    c.da(&[]);
    c.mais(&[TRAVA_TARDE], 3);
    assert_eq!(c.p.current(), Some(8));
}

/// A sombra guarda o que a curva perdia antes e depois, e o mesmo da segunda candidata, que não se disse.
#[test]
fn the_shadow_measures_what_the_tip_was_worth() {
    let erros = [(3, Acelera(40.0), 300.0), TARDE_NA_8];
    let mut c = Corrida::com(&erros, 3);
    assert_eq!(c.p.current(), Some(3));
    c.mais(&[(3, Acelera(20.0), 100.0), TARDE_NA_8], 4);
    let linhas = c.p.take_shadow();
    let [l] = &linhas[..] else {
        panic!("{linhas:?}");
    };
    assert_eq!((l.rule, l.corner, l.lap), (SHADOW_RULE, Some(3), 9));
    let valores = [
        ("antes_ms", 300.0),
        ("depois_ms", 100.0),
        ("segunda_antes_ms", 200.0),
        ("segunda_depois_ms", 200.0),
        ("segunda_curva", 8.0),
    ];
    for ((nome, v), (esperado, e)) in l.values.iter().zip(valores) {
        assert_eq!(*nome, esperado);
        assert!((v - e).abs() < 5.0, "{nome}: {v}");
    }
    assert_eq!(l.values.len(), 5);
    // A 3 ficou resolvida, e a 8 já teve a vez dela: só contam as passagens de antes disso.
    assert_eq!(l.would_say, "");
    assert!(c.p.take_shadow().is_empty());
    let mut c = Corrida::com(&erros, 3);
    c.mais(&[(3, Nada, 200.0), TARDE_NA_8], 1);
    c.p.finish();
    let frase = "Curva 8: acelera a fundo 40 metros mais cedo.";
    assert_eq!(c.p.take_shadow()[0].would_say, frase);
    // A corrida acaba logo a seguir: conta-se com as passagens que há; sem nenhuma, não se escreve.
    for (voltas, n) in [(0, 0), (1, 1)] {
        let mut c = Corrida::com(&[TARDE_NA_8], 3);
        c.mais(&[TARDE_NA_8], voltas);
        c.p.finish();
        assert_eq!(c.p.take_shadow().len(), n);
    }
}

/// O que se guarda tem limite, por muito comprida que a corrida seja.
#[test]
fn what_is_kept_has_a_limit() {
    let mut p = Priorities::default();
    for n in 0..500_u16 {
        for d in 0..40_u16 {
            p.dirty(n as u8, f32::from(d) * 100.0);
        }
    }
    assert!(p.dirt.len() <= MAX_DIRT);
    p.dirty(1, f32::NAN);
    let mut c = Corrida::nova();
    for _ in 0..80 {
        let l = volta(c.n, &[]);
        c.fecha(&l);
    }
    assert!(c.p.sites.iter().all(|s| s.passes.len() <= MAX_PASSES));
    assert_eq!(c.p.sites.len(), 6);
}
