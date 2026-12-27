//! **Tudo inventado:** seis curvas iguais numa pista de 4 km, com os erros e os tempos postos à mão.

use super::*;
use crate::answers::Losses;
use crate::live::Condition;
use crate::official::OfficialCorner;
use crate::testlaps::{LEN, Spec, make_lap, spec};
use Erro::*;

mod desgaste;
mod passagem;

/// O que o piloto faz mal numa curva.
#[derive(Debug, Clone, Copy, PartialEq)]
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
    let erros: Vec<_> = erros.iter().map(|e| (onde(e.0), e.1, e.2)).collect();
    volta_com(n, pista, &erros)
}

/// O mesmo, com cada curva pelo sítio dela (m).
fn volta_com(n: u8, pista: &[Spec], erros: &[(f32, Erro, f32)]) -> Lap {
    let base = make_lap(n, pista);
    let mut s = base.samples().to_vec();
    for &(a, erro, custa) in erros {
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
    /// Já se mandou parar nesta volta.
    boxes: bool,
    /// O que se diz ouve-se.
    ouve: bool,
    n: u8,
    /// Onde há um carro perto (m).
    sujo: std::ops::Range<f32>,
    /// O que se entregou: volta, metros e o que era.
    ditas: Vec<(u8, f32, PriorityCall)>,
    /// Também se diz o que uma curva acabou de custar?
    passa: bool,
    passagens: Vec<(u8, f32, Slip)>,
    /// A linha da sombra com as passagens da última volta que fechou.
    contadas: ShadowLine,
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
            boxes: false,
            ouve: true,
            n: 1,
            sujo: 0.0..0.0,
            ditas: Vec::new(),
            passa: false,
            passagens: Vec::new(),
            contadas: ShadowLine::new(0, "", ""),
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
                box_now: self.boxes,
                orders: &self.orders,
            };
            let c = self.p.on_progress(&s[..=i], &h, &self.coach, &self.prefs);
            let passou = (self.passa).then(|| self.p.slip(&s[..=i], &h, &self.coach, &self.prefs));
            if let Some(c) = c {
                self.diz(c, d);
            } else if let Some(s) = passou.flatten() {
                if self.ouve {
                    self.p.slip_heard(&s, self.n, d);
                }
                self.passagens.push((self.n, d, s));
            }
        }
    }

    /// A volta conta, a primeira também: para se saber o que ele faz bem são precisas duas boas.
    fn fecha(&mut self, l: &Lap) {
        self.fecha_como(l, true);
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
        self.contadas = self.p.uncounted(&e);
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

/// Quem erra cada volta numa curva não tem prioridade nenhuma; mas, se perguntar, sabe-se onde perdeu mais.
#[test]
fn who_never_repeats_a_mistake_can_still_ask_where_he_loses_time() {
    let mut c = Corrida::com(&[], 0);
    assert_eq!(c.p.losses(), [], "ainda só duas voltas");
    c.da(&[(3, Nada, 500.0)]);
    c.da(&[(8, Acelera(40.0), 300.0)]);
    c.da(&[(11, Cedo(40.0), 250.0)]);
    c.da(&[(8, Devagar(6.0), 360.0)]);
    c.confere(&[]);
    assert_eq!(c.p.current(), None);
    let perde = c.p.losses();
    assert_eq!(perde.len(), NUMEROS.len());
    let onde: Vec<u8> = perde.iter().take(3).filter_map(|x| x.0).collect();
    assert_eq!(onde, [8, 3, 11], "{perde:?}");
    // 660 ms em seis voltas.
    assert!((perde[0].1 - 110.0).abs() < 5.0, "{perde:?}");
    // Os pneus gastos pioram as curvas todas: não é onde ele perde.
    let todas = NUMEROS.map(|n| (n, Nada, 150.0));
    let c = Corrida::com(&todas, 4);
    assert!(c.p.losses().iter().all(|x| x.1 < 5.0), "{:?}", c.p.losses());
    // Outra pista, ou um stint novo: volta a contar.
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    assert_eq!(c.p.losses()[0].0, Some(8));
    c.p.new_stint(c.n, 10.0);
    assert_eq!(c.p.losses(), []);
}

/// O que ele perdeu por obrigação não é onde ele perde: uma amarela, um carro à frente, ou a curva onde se lhe
/// pediu para levantar o pé. O que perde nas passagens limpas conta.
#[test]
fn time_lost_on_someone_elses_account_is_not_where_he_loses_it() {
    let pior = |c: &Corrida| c.p.losses()[0];
    let na_11 = (11, Acelera(40.0), 250.0);
    // Em duas voltas passa a curva 3 devagar, com um carro à frente ou uma amarela.
    let com = |suja: bool| {
        let mut c = Corrida::com(&[], 1);
        for n in 0..2 {
            let l = volta(c.n, &[(3, Nada, 900.0), na_11]);
            let aqui = onde(3) - 160.0..onde(3) + 100.0;
            c.sujo = if suja { aqui.clone() } else { 0.0..0.0 };
            c.troco(&l, 0.0..LEN);
            if suja && n == 1 {
                c.p.dirty_by(c.n, onde(3), Why::Ahead);
            }
            c.fecha(&l);
        }
        c.sujo = 0.0..0.0;
        c.mais(&[na_11], 1);
        c
    };
    let (n, ms) = pior(&com(true));
    assert_eq!(n, Some(11), "{:?}", com(true).p.losses());
    assert!((ms - 250.0 * 3.0 / 6.0).abs() < 5.0, "{ms}");
    let tres = com(true).p.losses();
    assert!(tres.iter().all(|z| z.0 != Some(3) || z.1 < 5.0), "{tres:?}");
    // Sem ninguém à volta, foi ele: a 3 é a pior.
    assert_eq!(pior(&com(false)).0, Some(3));

    // Mandou-se levantar o pé antes da 8, e ele levanta.
    let levanta = |ordem: bool| {
        let mut c = Corrida::com(&[], 1);
        if ordem {
            c.orders = Orders {
                fuel: true,
                tyres: false,
                lift: vec![8],
            };
        }
        c.mais(&[(8, Nada, 300.0), (5, Nada, 90.0)], 3);
        c.p.losses()
    };
    assert_eq!(levanta(false)[0].0, Some(8));
    let perde = levanta(true);
    assert_eq!(perde[0].0, Some(5), "{perde:?}");
    assert!(
        perde.iter().all(|z| z.0 != Some(8) || z.1 < 5.0),
        "{perde:?}"
    );
    // Todas as voltas atrás de um carro: não se sabe onde ele perde.
    let mut c = Corrida::nova();
    c.sujo = 0.0..LEN;
    c.mais(&[na_11], 6);
    assert_eq!(c.p.losses(), []);
}

/// A que perde mais é a que perde mais ao todo: uma curva com menos voltas medidas pode ter a média maior.
#[test]
fn the_corner_that_loses_most_is_by_the_total() {
    let mut c = Corrida::com(&[], 1);
    // A 8 perde 200 ms em cinco voltas. A 3 perde 300 em três, e nas outras duas tem um carro à frente.
    for suja in [false, false, false, true, true] {
        let na_3 = if suja { 0.0 } else { 300.0 };
        c.sujo = if suja {
            onde(3) - 100.0..onde(3)
        } else {
            0.0..0.0
        };
        c.da(&[(8, Acelera(40.0), 200.0), (3, Nada, na_3)]);
    }
    let perde = c.p.losses();
    assert_eq!((perde[0].0, perde[1].0), (Some(8), Some(3)), "{perde:?}");
    assert!(
        perde[1].1 > perde[0].1 + 20.0,
        "a média da 3 é maior: {perde:?}"
    );
}

/// A pior zona eram duas curvas que se mediram juntas: diz-se que não tem número, e não que faltam voltas.
#[test]
fn the_worst_place_may_not_be_one_corner() {
    let curvas = [(3, 950.0), (8, 2_150.0), (9, 2_280.0), (12, 3_350.0)];
    let kmh = [90.0, 88.0, 95.0, 90.0];
    let pista = curvas.iter().zip(kmh).map(|(c, v)| spec(c.1, v, 2));
    let pista: Vec<Spec> = pista.collect();
    let mut c = Corrida::nova();
    let oficial = |(number, at_m)| OfficialCorner { number, at_m };
    c.coach.set_official(curvas.map(oficial).to_vec());
    let mut zonas = Vec::new();
    for n in 1..=5 {
        let nas_duas = if n == 2 || n == 3 { 1_900.0 } else { 0.0 };
        // (A 4 é a melhor: passa a ser a referência, e nela são duas.)
        let na_12 = if n <= 3 { 500.0 } else { 0.0 };
        let l = volta_com(
            n,
            &pista,
            &[(2_280.0, Nada, nas_duas), (3_350.0, Nada, na_12)],
        );
        let mut s = l.samples().to_vec();
        // Nas primeiras não larga o travão entre a 8 e a 9: parecem uma só.
        for x in s.iter_mut().filter(|_| n <= 3) {
            if (2_151.0..2_279.0).contains(&x.distance_m) {
                (x.brake, x.throttle) = (0.2, 0.0);
                x.speed_kmh = x.speed_kmh.min(100.0);
            }
        }
        let l = Lap::new(n, l.time_ms, true, LEN, s);
        c.troco(&l, 0.0..LEN);
        c.fecha(&l);
        zonas.push(c.p.losses());
    }
    assert_eq!(zonas[1], [], "ainda só duas voltas");
    let fim = &zonas[4];
    assert_eq!(fim[0].0, None, "{zonas:?}");
    assert_eq!(fim[1].0, Some(12), "{zonas:?}");
    assert!(fim[0].1 > fim[1].1, "{zonas:?}");
    // É o que chega à resposta: a zona à parte, e as curvas que têm número.
    let r = Losses::of(fim).unwrap();
    assert_eq!(
        (r.unnamed, r.worst[0]),
        (Some(fim[0].1), Some((12, fim[1].1)))
    );
    assert_eq!(Losses::of(&fim[1..]).unwrap().unnamed, None);
    assert_eq!(Losses::of(&[]), None);
}

/// Perguntou, e ouviu que é na 8: o anúncio não se repete, e o conselho sai na mesma.
#[test]
fn the_answer_takes_the_place_of_the_announcement() {
    let com = |ouviu: u8, voltas: usize| {
        let mut c = Corrida::com(&[TARDE_NA_8], voltas);
        c.p.answered(ouviu);
        c.mais(&[TARDE_NA_8], 4 - voltas);
        c
    };
    assert_eq!(com(8, 2).p.losses()[0].0, Some(8));
    com(8, 1).confere(&[(6, ACELERA_8)]);
    com(8, 2).confere(&[(6, ACELERA_8)]);
    // Outra curva ainda se anuncia, mas não um minuto depois da resposta.
    com(3, 1).confere(&[(6, "anúncio 8"), (6, ACELERA_8)]);
    com(3, 2).confere(&[(6, ACELERA_8)]);
}

/// A melhor volta também tem o erro: comparada com ela, a curva não perdia nada.
#[test]
fn a_habit_that_is_also_in_the_best_lap_is_found() {
    let mut c = Corrida::nova();
    c.da(&[(5, Nada, 300.0)]);
    c.da(&[(3, Nada, 300.0)]); // só nestas duas fez bem a 8
    c.mais(&[TARDE_NA_8], 4);
    let r = c.coach.reference().unwrap();
    assert!(r.number > 2);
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

/// "Leva mais velocidade" pede o mesmo que os outros erros (3 passagens em 4), e uma voz que a tenha. Sem
/// se saber onde andam os outros carros, 4 em 5.
#[test]
fn more_speed_needs_four_passes_and_the_recording() {
    let lento = (8, Devagar(9.0), 200.0);
    let velocidade = "A seguir, curva 8: leva mais velocidade.";
    Corrida::com(&[lento], 4).confere(&[(6, "anúncio 8"), (6, velocidade)]);
    // Com duas em quatro ainda não se sabe.
    let mut c = Corrida::com(&[lento], 2);
    c.mais(&[], 2);
    c.confere(&[]);
    let mut c = Corrida::nova();
    c.perto = None;
    c.mais(&[], 2);
    c.mais(&[lento], 3);
    c.confere(&[]);
    c.mais(&[lento], 2);
    c.confere(&[(7, "anúncio 8"), (7, velocidade)]);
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
    let l = volta(1, &[]);
    c.troco(&l, 0.0..LEN);
    c.fecha_como(&l, false);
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
    assert_eq!(voltas, [1, 2, 3, 4, 5, 6], "nenhuma a dobrar");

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

/// Duas curvas a 130 m uma da outra, que nas primeiras voltas se leem como uma só: ele leva o travão até à
/// segunda. Depois lê-se cada uma, e a mais lenta tanto pode ser a primeira como a segunda. O erro à saída
/// da segunda leva sempre o número dela.
#[test]
fn the_second_corner_of_a_chicane_keeps_its_own_number() {
    let curvas = [(3, 950.0), (8, 2_150.0), (9, 2_280.0), (12, 3_350.0)];
    for (na_8, na_9) in [(88.0, 95.0), (95.0, 88.0)] {
        let pista = [90.0, na_8, na_9, 90.0];
        let pista: Vec<Spec> = curvas
            .iter()
            .zip(pista)
            .map(|(c, kmh)| spec(c.1, kmh, 2))
            .collect();
        let mut c = Corrida::nova();
        let oficial = |(number, at_m)| OfficialCorner { number, at_m };
        c.coach.set_official(curvas.map(oficial).to_vec());
        for n in 1..=2 {
            let l = volta_com(n, &pista, &[(3_350.0, Nada, 500.0)]);
            let mut s = l.samples().to_vec();
            for x in &mut s {
                if (2_151.0..2_279.0).contains(&x.distance_m) {
                    (x.brake, x.throttle) = (0.2, 0.0);
                    x.speed_kmh = x.speed_kmh.min(100.0);
                }
            }
            let l = Lap::new(n, l.time_ms, true, LEN, s);
            c.troco(&l, 0.0..LEN);
            c.fecha(&l);
        }
        assert_eq!(c.coach.corners().len(), 3, "ainda é uma só");
        for n in 3..=12 {
            let erro = [(2_280.0, Acelera(40.0), if n < 5 { 0.0 } else { 400.0 })];
            let erro = if n < 5 { &[][..] } else { &erro[..] };
            let l = volta_com(n, &pista, erro);
            c.troco(&l, 0.0..LEN);
            c.fecha(&l);
        }
        assert_eq!(c.coach.corners().len(), 4);
        let frase = "Curva 9: acelera a fundo 40 metros mais cedo.";
        c.confere(&[(8, "anúncio 9"), (8, frase), (9, frase)]);
    }
}

/// Duas curvas de agora com o ponto mais lento perto do mesmo sítio: fica com ele a que está mais perto, e
/// não a primeira da volta. A outra ganha um sítio dela.
#[test]
fn each_corner_takes_the_closest_site() {
    let curva = |number: u8, apex_m: f32, window_m: (f32, f32)| Corner {
        number,
        apex_m,
        window_m,
        ..*Corrida::com(&[], 1).coach.corners().first().unwrap()
    };
    let mut p = Priorities::default();
    p.place(&[curva(9, 2_270.0, (2_230.0, 2_400.0))]);
    let duas = [
        curva(8, 2_225.0, (2_050.0, 2_245.0)),
        curva(9, 2_280.0, (2_246.0, 2_420.0)),
    ];
    p.place(&duas);
    let sitios = |p: &Priorities| -> Vec<(u8, f32, bool)> {
        let s = p.sites.iter();
        s.map(|s| (s.place.number, s.place.apex_m, s.known))
            .collect()
    };
    assert_eq!(sitios(&p), [(9, 2_270.0, true), (8, 2_225.0, true)]);
    // Voltou a ler-se só uma, com o ponto mais lento noutro lado: o número diz de qual das duas é.
    p.place(&[curva(8, 2_140.0, (2_050.0, 2_420.0))]);
    assert_eq!(sitios(&p), [(9, 2_270.0, false), (8, 2_225.0, true)]);
    // Duas no mesmo metro têm cada uma o seu; o que não é um número não tem nenhum.
    let mut p = Priorities::default();
    let em = |apex_m: f32| curva(3, apex_m, (900.0, 1_000.0));
    p.place(&[em(950.0), em(950.0), em(f32::INFINITY), em(f32::INFINITY)]);
    assert_eq!(p.sites.len(), 2);
    assert_ne!(p.sites[0].place.apex_m, p.sites[1].place.apex_m);
}

/// Uma zona que veio da volta de antes pode ter lá dentro o ponto mais lento da curva ao lado, lido na de
/// agora: continua a ser a mesma curva em todas as voltas, com as passagens dela.
#[test]
fn a_zone_that_reaches_the_next_corner_is_still_one_place() {
    let coach = Corrida::com(&[], 1).coach;
    let base = coach.corners().first().copied().unwrap();
    let curva = |number: u8, apex_m: f32, window_m: (f32, f32)| Corner {
        number,
        apex_m,
        window_m,
        ..base
    };
    let duas = [
        curva(8, 2_150.0, (2_050.0, 2_215.0)),
        curva(9, 2_210.0, (2_190.0, 2_400.0)),
    ];
    let mut p = Priorities::default();
    for _ in 0..4 {
        p.place(&duas);
        let s = p.sites.iter();
        let sitios: Vec<_> = s.map(|s| (s.place.number, s.known, s.split)).collect();
        assert_eq!(sitios, [(8, true, false), (9, true, false)]);
    }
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

/// Estas curvas, com estes números, numa pista em que só há essas.
fn so_com(curvas: &[(u8, f32)], oficial: bool) -> LiveCoach {
    let mut coach = LiveCoach::new();
    let oficiais = curvas.iter();
    let oficiais = oficiais.map(|&(number, at_m)| OfficialCorner { number, at_m });
    if oficial {
        coach.set_official(oficiais.collect());
    }
    let todas: Vec<Spec> = curvas.iter().map(|c| spec(c.1, 90.0, 2)).collect();
    assert!(coach.set_reference(make_lap(1, &todas)));
    coach
}

/// A reta antes da curva é curta: diz-se na mais próxima antes dela onde caiba, com o número oficial. Os
/// conselhos que são perigosos na curva errada, não.
#[test]
fn a_short_straight_uses_the_one_before() {
    let reta = |oficial| so_com(&[(4, 1_500.0), (5, 1_750.0), (6, 2_000.0)], oficial);
    let coach = reta(true);
    let [quatro, cinco, seis] = coach.corners() else {
        panic!("{:?}", coach.corners());
    };
    let (w, dela) = say_slot(&coach, quatro, 3_000).unwrap();
    assert!(dela && w.brake_m == quatro.brake_m);
    // Antes da 5 não cabe: diz-se antes da 4, e acaba antes de a travar.
    let (w, dela) = say_slot(&coach, cinco, 3_000).unwrap();
    assert!(!dela && w.brake_m == quatro.brake_m);
    // Antes da 6 também só na reta da 4, com duas pelo meio.
    let (w, dela) = say_slot(&coach, seis, 3_000).unwrap();
    assert!(!dela && w.brake_m == quatro.brake_m);
    assert!(say_slot(&coach, seis, 500).unwrap().1);
    let sem = reta(false);
    for c in &sem.corners()[1..] {
        assert_eq!(say_slot(&sem, c, 3_000), None);
    }
    assert_eq!(say_slot(&LiveCoach::new(), cinco, 1), None);

    for curva in [cinco, seis] {
        let p = Priorities {
            sites: vec![Site {
                place: *curva,
                known: true,
                split: false,
                passes: Vec::new(),
            }],
            ..Priorities::default()
        };
        let target = Pass {
            lap: 2,
            stint: 0,
            ms: 3_000.0,
            into_ms: None,
            entry_kmh: None,
            seen: *curva,
            clean: true,
            car: None,
        };
        let cabe = |finding: Finding| {
            let c = Candidate {
                site: 0,
                advice: advice(curva.number, curva, &finding, 200.0),
                finding,
                median_ms: 200.0,
                target,
                brake_m: curva.brake_m,
            };
            p.slot(&c, &coach).map(|s| s.next)
        };
        assert_eq!(cabe(Finding::BrakesLate { by_m: 20.0 }), Some(false));
        assert_eq!(cabe(Finding::SlowApex { by_kmh: 9.0 }), Some(false));
        assert_eq!(cabe(Finding::BrakesEarly { by_m: 20.0 }), None);
        assert_eq!(cabe(Finding::LateThrottle { by_m: 20.0 }), None);
    }
}

/// Com três curvas pelo meio ainda se diz; com quatro já ninguém sabia de qual se fala. E a frase acaba
/// sempre antes de travar para a curva que vem a seguir a essa reta.
#[test]
fn at_most_three_corners_stand_between_the_tip_and_its_corner() {
    let em = |k: u8| (k, 750.0 + 250.0 * f32::from(k));
    let coach = so_com(&[1, 2, 3, 4, 5].map(em), true);
    let onde = |n: usize| say_slot(&coach, &coach.corners()[n - 1], 3_000);
    let da_1 = coach.corners()[0].brake_m;
    assert_eq!(
        onde(1).map(|(w, dela)| (w.brake_m, dela)),
        Some((da_1, true))
    );
    for n in 2..=4 {
        let (w, dela) = onde(n).unwrap();
        assert!(!dela && w.brake_m == da_1, "{n}");
        // Ninguém trava nem curva dentro da janela.
        let livre = |z: &Corner| z.throttle_m < w.from_m || z.brake_m >= w.brake_m;
        assert!(coach.quiet_zones().iter().all(livre), "{n}");
    }
    assert_eq!(onde(5), None);
    // Não cabe em reta nenhuma: dá-se a volta à pista e pára-se.
    for c in coach.corners() {
        assert_eq!(say_slot(&coach, c, 60_000), None);
    }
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
    corre(CEDO_NA_8, 4).confere(&[]);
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

/// Onde o conselho não cabe em lado nenhum, nem se anuncia: dizer só a curva não ajudava, e gastava uma das
/// que há no stint. A vez é logo da seguinte, com as duas vezes dela, e sem mentir: a que mais custa é a outra.
#[test]
fn a_corner_with_no_room_for_the_tip_gives_its_turn() {
    let mut c = Corrida::nova();
    // A frase da 8 não cabe em lado nenhum.
    let longa = |t: &str| Some(if t.contains("urva 8:") { 60_000 } else { 2_500 });
    c.p.set_recorded(Recorded::default().with_ms(longa));
    c.mais(&[], 2);
    let erros = [(8, Acelera(40.0), 400.0), (3, Acelera(40.0), 250.0)];
    c.mais(&erros, 5);
    let tres = "A seguir, curva 3: acelera a fundo 40 metros mais cedo.";
    c.confere(&[(6, tres), (7, tres)]);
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
    c.mais(&[], 2);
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

/// Um conselho que se ouve numa volta para a seguinte (a primeira curva, ou à saída) também se mede.
#[test]
fn the_shadow_also_measures_a_tip_for_the_next_lap() {
    use CallTiming::{AfterCorner, BeforeCorner};
    for (curva, quando) in [(8, BeforeCorner), (2, BeforeCorner), (8, AfterCorner)] {
        let erro = (curva, Acelera(40.0), 300.0);
        let mut c = Corrida::com(&[], 0);
        c.prefs.race_timing = quando;
        c.mais(&[erro], 4);
        let dita = c.ditas.iter().filter(|d| d.1 > 0.0).map(|d| d.0);
        assert_eq!(dita.collect::<Vec<_>>(), [6], "{curva} {quando:?}");
        c.mais(&[], PASSES + 1);
        let linhas = c.p.take_shadow();
        let [l] = &linhas[..] else {
            panic!("{curva} {quando:?}: {linhas:?}");
        };
        let [("antes_ms", antes), ("depois_ms", depois), ..] = l.values[..] else {
            panic!("{l:?}");
        };
        assert_eq!(l.corner, Some(curva));
        // (O da curva 8 dito na reta apanha ainda a passagem má dessa volta.)
        assert!((antes - 300.0).abs() < 5.0 && depois.abs() < 5.0, "{l:?}");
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

/// Uma segunda curva, com outro erro, que só começa a correr mal na volta 4.
const TRAVA_3: &str = "A seguir, curva 3: trava 30 metros mais cedo.";
fn tarde_na_3(custa: f32) -> (u8, Erro, f32) {
    (3, Tarde(30.0), custa)
}

/// O conselho da 8 ouviu-se uma vez, não serviu, e já não se pode dizer a segunda: a vez passa logo a outra
/// curva. Enquanto ficasse aberta, o engenheiro calava-se em todas.
#[test]
fn a_tip_that_can_no_longer_be_repeated_gives_up_its_turn() {
    type Caso = (&'static str, (u8, Erro, f32), fn(&mut Corrida));
    let casos: [Caso; 6] = [
        ("tema calado", TARDE_NA_8, |c| {
            assert!(c.prefs.mute(Topic::Throttle));
        }),
        ("poupa os pneus", TARDE_NA_8, |c| c.orders.tyres = true),
        ("falta combustível", (8, Mudanca(4), 200.0), |c| {
            c.orders.fuel = true;
        }),
        ("em ritmo", (8, Acelera(40.0), 180.0), |c| {
            c.p.set_rhythm(true);
        }),
        ("não cabe", TARDE_NA_8, |c| {
            let longa = |t: &str| Some(if t.contains("urva 8:") { 60_000 } else { 2_500 });
            c.p.set_recorded(Recorded::default().with_ms(longa));
        }),
        ("escorrega", TARDE_NA_8, |c| c.p.set_slipping(8, true)),
    ];
    for (nome, na_8, muda) in casos {
        let erros = [na_8, tarde_na_3(250.0)];
        let mut c = Corrida::com(&[na_8], 1);
        c.mais(&erros, 2);
        assert_eq!(c.p.current(), Some(8), "{nome}");
        c.ditas.clear();
        let l = volta(6, &erros);
        c.troco(&l, 0.0..LEN);
        assert_eq!(c.frases().len(), 1, "{nome}: {:?}", c.frases());
        muda(&mut c);
        c.fecha(&l);
        assert_eq!(c.p.current(), Some(3), "{nome}");
        c.da(&erros);
        let ditas = c.frases();
        assert!(ditas.contains(&(7, TRAVA_3.into())), "{nome}: {ditas:?}");
        assert!(ditas[1..].iter().all(|f| !f.1.contains('8')), "{nome}");
        // Em contrapartida, se nada mudar, diz-se a segunda vez.
        let mut c = Corrida::com(&[na_8], 1);
        c.mais(&erros, 4);
        let da_8 = c
            .frases()
            .iter()
            .filter(|f| f.1.contains("curva 8:"))
            .count();
        assert_eq!(da_8, 2, "{nome}");
    }
}

/// Na reta da curva há sempre um carro perto, e "trava mais tarde" nunca se diz a segunda vez. Uma volta
/// assim não chega para a largar; à terceira passagem má, sim.
#[test]
fn three_bad_passes_without_a_second_chance_are_enough() {
    let corre = |com_carro: usize| {
        let mut c = Corrida::com(&[CEDO_NA_8], 3);
        c.ditas.clear();
        c.da(&[CEDO_NA_8]);
        c.confere(&[(6, MAIS_TARDE_8)]);
        c.perto = Some(true);
        c.mais(&[CEDO_NA_8, tarde_na_3(250.0)], com_carro);
        c
    };
    let mut c = corre(1);
    assert_eq!(c.p.current(), Some(8));
    c.perto = Some(false);
    c.da(&[CEDO_NA_8]);
    c.confere(&[(6, MAIS_TARDE_8), (8, MAIS_TARDE_8)]);
    let mut c = corre(2);
    assert_eq!(c.p.current(), None);
    // A terceira má da 3 dá-lhe a vez.
    c.da(&[CEDO_NA_8, tarde_na_3(250.0)]);
    assert_eq!(c.p.current(), Some(3));
    c.da(&[CEDO_NA_8, tarde_na_3(250.0)]);
    c.confere(&[(6, MAIS_TARDE_8), (10, TRAVA_3)]);
}

/// Já não se pode dizer outra vez, mas a última passagem correu bem: fica, e o elogio ainda sai.
#[test]
fn after_a_good_pass_it_stays_for_the_praise() {
    let mut c = Corrida::com(&[TARDE_NA_8], 3);
    c.ditas.clear();
    c.troco(&volta(6, &[]), 0.0..LEN);
    c.orders.tyres = true;
    c.fecha(&volta(6, &[]));
    assert_eq!(c.p.current(), Some(8));
    c.da(&[]);
    c.confere(&[(6, ACELERA_8), (7, "igual 8")]);
}

/// Uma passagem inventada na mesma curva: a volta, o que perdeu (ms), e onde travou, a velocidade mínima e
/// onde acelerou, a contar de uma igual para todas.
fn passa(lap: u8, perdeu: f32, trava: f32, minima: f32, acelera: f32) -> Pass {
    let seen = Corner {
        number: 8,
        apex_m: 1_100.0,
        min_speed_kmh: 100.0 + minima,
        apex_gear: 3,
        brake_m: 1_000.0 + trava,
        braked: true,
        throttle_m: 1_150.0 + acelera,
        window_m: (950.0, 1_250.0),
    };
    Pass {
        lap,
        stint: 0,
        ms: 5_000.0 + perdeu,
        into_ms: None,
        entry_kmh: None,
        seen,
        clean: true,
        car: Some(MACIOS),
    }
}

/// Os erros que se repetem numa curva com estas passagens.
fn repetidos(passes: &[Pass]) -> Vec<(Finding, f32, Pass, f32)> {
    let site = Site {
        place: passes[0].seen,
        known: true,
        split: false,
        passes: passes.to_vec(),
    };
    let p = Priorities {
        lap: passes.last().unwrap().lap,
        ..Priorities::default()
    };
    p.habits(&site, &[], false)
}

/// Um piloto a sério não falha sempre os mesmos metros: o erro fica ora acima ora abaixo do limite. Vê-se
/// no conjunto das más passagens, mas aí tem de custar mais.
#[test]
fn a_mistake_around_the_limit_counts_when_it_costs_enough() {
    // Duas boas e três más, com estes metros a mais até acelerar a fundo.
    let acelera = |perde: f32, m: [f32; 3]| {
        let mut v = vec![passa(1, 0.0, 0.0, 0.0, 0.0), passa(2, 0.0, 0.0, 0.0, 0.0)];
        v.extend((3..).zip(m).map(|(n, m)| passa(n, perde, 0.0, 0.0, m)));
        let r: Vec<_> = repetidos(&v).into_iter().map(|r| r.0).collect();
        r
    };
    let tarde = |by_m| vec![Finding::LateThrottle { by_m }];
    assert_eq!(acelera(300.0, [30.0, 24.0, 10.0]), tarde(24.0));
    assert_eq!(acelera(200.0, [30.0, 24.0, 10.0]), [], "custa pouco");
    assert_eq!(acelera(300.0, [60.0, 12.0, 10.0]), [], "só numa");
    assert_eq!(acelera(160.0, [30.0, 24.0, 28.0]), tarde(28.0), "em todas");

    let com = |mas: [Pass; 3]| {
        let mut v = vec![passa(1, 0.0, 0.0, 0.0, 0.0), passa(2, 0.0, 0.0, 0.0, 0.0)];
        v.extend(mas);
        let r: Vec<_> = repetidos(&v).into_iter().map(|r| r.0).collect();
        r
    };
    // Uma mudança de caixa não tem meio: tem de se ver nas três.
    let caixa = |quantas: usize| {
        let mut mas = [3, 4, 5].map(|n| passa(n, 300.0, 0.0, 0.0, 0.0));
        for p in mas.iter_mut().rev().take(quantas) {
            p.seen.apex_gear = 4;
        }
        com(mas).len()
    };
    assert_eq!([2, 3].map(caixa), [0, 1]);
    // Numa delas só levantou o pé: onde travou nessa não se compara.
    let cedo = |travou: bool| {
        let mut mas = [-30.0, -20.0, -5.0].map(|m| passa(0, 300.0, m, 0.0, 0.0));
        for (n, p) in (3..).zip(&mut mas) {
            p.lap = n;
        }
        mas[2].seen.braked = travou;
        com(mas)
    };
    assert_eq!(cedo(true), [Finding::BrakesEarly { by_m: 20.0 }]);
    assert_eq!(cedo(false), []);
    // Quem trava tarde passa devagar por isso: nunca "mais velocidade".
    let devagar = |tarde: f32| {
        com([
            passa(3, 300.0, tarde, -9.0, 0.0),
            passa(4, 300.0, tarde, -7.0, 0.0),
            passa(5, 300.0, tarde, -2.0, 0.0),
        ])
    };
    assert_eq!(devagar(0.0), [Finding::SlowApex { by_kmh: 7.0 }]);
    assert_eq!(devagar(10.0), []);
    // Numa trava tarde, noutra passa devagar: ao meio parece um erro que ele só fez uma vez.
    let misturado = [
        passa(3, 300.0, 30.0, -10.0, 0.0),
        passa(4, 300.0, 30.0, 0.0, 0.0),
        passa(5, 300.0, 0.0, -10.0, 0.0),
    ];
    assert_eq!(com(misturado), []);

    // Na corrida: a frase leva os metros do meio, e o que todas as curvas perdem continua a não contar.
    let voltas = |todas: bool| {
        let mut c = Corrida::com(&[], 0);
        for m in [30.0, 24.0, 10.0, 24.0] {
            let erros = NUMEROS.map(|n| (n, Acelera(m), 300.0));
            c.da(if todas { &erros } else { &erros[3..4] });
        }
        c.frases()
    };
    let frase = "A seguir, curva 8: acelera a fundo 25 metros mais cedo.";
    assert_eq!(voltas(false)[1], (6, frase.into()));
    assert_eq!(voltas(true), []);
}

/// O que ele faz bem é o meio das duas melhores passagens: uma só pode ter sido sorte. A perda continua a ser
/// para a melhor.
#[test]
fn what_he_does_well_is_the_middle_of_his_two_best_passes() {
    let boa = passa(2, 20.0, -10.0, 4.0, 6.0);
    let melhor = passa(1, 0.0, 0.0, 0.0, 0.0);
    // Passou uma vez a 100 km/h e outra a 104: com 96 falta-lhe para o meio, e com 98 não.
    for (minima, quantos) in [(-4.0, 1), (-2.0, 0)] {
        let mas = [3, 4, 5].map(|n| passa(n, 300.0, -10.0, minima, 0.0));
        let r = repetidos(&[&[melhor, boa][..], &mas].concat());
        assert_eq!(r.len(), quantos, "{minima}");
        for (f, perda, alvo, _) in &r {
            assert_eq!((alvo.lap, alvo.ms, *perda), (1, 5_000.0, 300.0));
            assert_eq!(alvo.seen.min_speed_kmh, 102.0);
            assert_eq!(*f, Finding::SlowApex { by_kmh: 6.0 });
        }
    }

    // Que passagem faz de segunda melhor: vê-se em onde se manda travar.
    let trava = |outras: &[Pass]| {
        let passes = [&[melhor], outras].concat();
        let s = Site {
            place: melhor.seen,
            known: true,
            split: false,
            passes,
        };
        let c = s.usual(&melhor).seen;
        (c.brake_m, c.min_speed_kmh, c.throttle_m)
    };
    let so_a_melhor = (1_000.0, 100.0, 1_150.0);
    let terceira = passa(3, 40.0, -20.0, 0.0, 0.0);
    assert_eq!(trava(&[terceira, boa]), (995.0, 102.0, 1_153.0));
    assert_eq!(trava(&[]), so_a_melhor);
    let gasto = |wear: f32, damage: u8| {
        Some(CarForm {
            wear_pct: Some(wear),
            damage_pct: [damage, 0, 0, 0, 0],
            ..MACIOS
        })
    };
    // Com a asa partida, com pneus muito mais gastos, suja, ou da mesma volta: não entra.
    let nao = [
        Pass {
            car: gasto(5.0, 80),
            ..boa
        },
        Pass {
            car: gasto(45.0, 0),
            ..boa
        },
        Pass { car: None, ..boa },
        Pass {
            clean: false,
            ..boa
        },
        Pass { lap: 1, ..boa },
    ];
    for p in nao {
        assert_eq!(trava(&[p]), so_a_melhor, "{p:?}");
        assert_eq!(trava(&[p, terceira]).0, 990.0, "{p:?}");
    }
    // Numa travou e na outra só levantou o pé: ao meio disso não há nada.
    let mut levantou = boa;
    levantou.seen.braked = false;
    assert_eq!(trava(&[levantou]), so_a_melhor);
}

/// A sombra diz quantas passagens não contaram e porquê: sem isto não se sabe o que calou o engenheiro numa
/// corrida a sério.
#[test]
fn the_shadow_says_why_the_passes_did_not_count() {
    let valor = |c: &Corrida, nome: &str| {
        let mut v = c.contadas.values.iter();
        v.find(|v| v.0 == nome).map(|v| v.1 as usize)
    };
    let confere = |c: &Corrida, esperado: &[(&str, usize)]| {
        assert_eq!(c.contadas.rule, PASSES_RULE);
        for (nome, v) in &c.contadas.values {
            let e = esperado.iter().find(|e| e.0 == *nome).map_or(0, |e| e.1);
            assert_eq!(*v as usize, e, "{nome}: {:?}", c.contadas);
        }
        assert_eq!(valor(c, "curvas"), Some(6));
    };
    let mut c = Corrida::com(&[], 0);
    confere(&c, &[("curvas", 6), ("contaram", 6)]);
    // Um carro só atrás na 2; um à frente antes da 8, que continua lá na 11 com outro atrás; e uma ordem na 3.
    c.orders = Orders {
        fuel: true,
        tyres: false,
        lift: vec![3],
    };
    let l = volta(3, &[]);
    c.troco(&l, 0.0..onde(2));
    c.p.dirty_by(3, onde(2), Why::Behind);
    c.troco(&l, onde(2)..onde(8) - 150.0);
    c.p.dirty_by(3, onde(8) - 150.0, Why::Ahead);
    for d in [onde(11) - 100.0, onde(11) - 80.0] {
        c.p.dirty_by(3, d, Why::Ahead);
        c.p.dirty_by(3, d, Why::Behind);
    }
    c.fecha(&l);
    let esperado = [
        ("curvas", 6),
        ("contaram", 2),
        ("carro_frente", 2),
        ("carro_atras", 2),
        ("so_carro_atras", 1),
        ("levantar", 1),
    ];
    confere(&c, &esperado);
    assert_eq!(c.contadas.lap, 3);
    // Anulada, com um carro ao lado na 5.
    c.orders = Orders::default();
    let l = volta(4, &[]);
    c.p.dirty_by(4, onde(5), Why::Beside);
    c.p.void_lap(4, 1_000.0);
    (c.carro, c.perto) = (None, None);
    c.fecha_como(&l, false);
    let esperado = [
        ("curvas", 6),
        ("carro_lado", 1),
        ("anulada", 6),
        ("sem_estado_do_carro", 1),
        ("sem_os_outros_carros", 1),
    ];
    confere(&c, &esperado);
    // Safety Car: a volta toda, e não é culpa de ninguém.
    (c.carro, c.perto) = (Some(MACIOS), Some(false));
    let l = volta(5, &[]);
    c.p.dirty(5, onde(2));
    c.fecha_como(&l, false);
    confere(&c, &[("curvas", 6), ("devagar", 1), ("volta_a_parte", 6)]);
    // Só se mede: nada disto fala nem entra nas outras linhas.
    assert!(c.ditas.is_empty() && c.p.take_shadow().is_empty());
}

/// O que se diria a quem fez estas passagens, pela ordem em que se corrige.
fn pedidos(passes: &[Pass]) -> Vec<String> {
    let todos = repetidos(passes).into_iter();
    let texto = todos.map(|(f, perda, alvo, _)| advice(8, &alvo.seen, &f, perda).message);
    texto.map(|t| t.replace("Curva 8: ", "")).collect()
}

/// Só acertou a curva uma vez, e a segunda melhor passagem já traz o erro: os metros são os que faltam para
/// a boa, e não metade.
#[test]
fn who_got_it_right_only_once_hears_every_metre() {
    let com = |trava: f32, minima: f32, acelera: f32| {
        let mas = [2, 3, 4, 5].map(|n| passa(n, 300.0, trava, minima, acelera));
        pedidos(&[&[passa(1, 0.0, 0.0, 0.0, 0.0)][..], &mas].concat())
    };
    assert_eq!(com(30.0, -12.0, 0.0), ["trava 30 metros mais cedo."]);
    assert_eq!(com(60.0, -12.0, 0.0), ["trava 60 metros mais cedo."]);
    assert_eq!(
        com(0.0, 0.0, 50.0),
        ["acelera a fundo 50 metros mais cedo."]
    );
    // Uma só passagem pode ter sido sorte: um atraso pequeno no acelerador ou uns km/h a menos, vistos só
    // contra ela, ainda não chegam.
    assert_eq!(com(0.0, 0.0, 35.0), [""; 0]);
    assert_eq!(com(0.0, -8.0, 0.0), [""; 0]);
    // Com duas boas, chegam.
    let duas = |minima: f32, acelera: f32| {
        let boas = [1, 2].map(|n| passa(n, 0.0, 0.0, 0.0, 0.0));
        let mas = [3, 4, 5].map(|n| passa(n, 300.0, 0.0, minima, acelera));
        pedidos(&[&boas[..], &mas].concat())
    };
    assert_eq!(duas(0.0, 35.0), ["acelera a fundo 35 metros mais cedo."]);
    assert_eq!(duas(-8.0, 0.0), ["leva mais velocidade."]);
    // Mais metros do que os que se dizem: já não é a mesma maneira de fazer a curva.
    assert_eq!(com(0.0, 0.0, 110.0), [""; 0]);
}

/// A melhor passagem travou aos 1000 m e a segunda aos 1018. Nas más trava aos 1014 e passa devagar por isso:
/// "mais velocidade" era o contrário do que ele precisa.
#[test]
fn a_late_second_best_does_not_turn_late_braking_into_slow_corners() {
    let com = |segunda: f32, mas: f32| {
        let boas = [
            passa(1, 0.0, 0.0, 0.0, 0.0),
            passa(2, 60.0, segunda, -2.0, 0.0),
        ];
        let mas = [3, 4, 5].map(|n| passa(n, 400.0, mas, -12.0, 0.0));
        pedidos(&[&boas[..], &mas].concat())
    };
    assert_eq!(com(18.0, 14.0), [""; 0]);
    assert_eq!(com(0.0, 14.0), [""; 0]);
    // Quem trava no sítio passa mesmo devagar.
    assert_eq!(com(18.0, 0.0), ["leva mais velocidade."]);
}

/// Nunca se manda travar mais tarde do que ele travou na melhor passagem, nem a quem já trava depois disso.
#[test]
fn braking_later_never_goes_past_his_best_pass() {
    let com = |segunda: f32, mas: f32| {
        let boas = [
            passa(1, 0.0, 0.0, 0.0, 0.0),
            passa(2, 20.0, segunda, 0.0, 0.0),
        ];
        let mas = [3, 4, 5].map(|n| passa(n, 300.0, mas, 0.0, 0.0));
        pedidos(&[&boas[..], &mas].concat())
    };
    assert_eq!(com(0.0, -20.0), ["trava 15 metros mais tarde."]);
    assert_eq!(com(80.0, 10.0), [""; 0]);
    assert_eq!(com(80.0, -10.0), [""; 0]);
    // Já travou mais tarde do que na melhor, e até duas vezes, mas foi pior.
    let mais_tarde = |mas: f32| {
        let boas = [(1, 0.0, 0.0), (2, 20.0, 18.0), (3, 100.0, 25.0)];
        let boas = boas.map(|(n, perde, trava)| passa(n, perde, trava, 0.0, 0.0));
        let mas = [4, 5, 6].map(|n| passa(n, 300.0, mas, 0.0, 0.0));
        pedidos(&[&boas[..], &mas].concat())
    };
    assert_eq!(mais_tarde(-8.0), [""; 0]);
    assert_eq!(mais_tarde(-20.0), ["trava 15 metros mais tarde."]);
}

/// Um erro que se viu em todas as más passagens passa à frente de outro que só se viu em duas.
#[test]
fn what_was_seen_every_time_comes_first() {
    // Nas três acelera 40 m tarde. Em duas, ou nas três, passa devagar, e trava também tarde ou não.
    let com = |trava: f32, minima: f32| {
        let boas = [1, 2].map(|n| passa(n, 0.0, 0.0, 0.0, 0.0));
        let mas = [(3, -9.0), (4, -8.0), (5, minima)];
        let mas = mas.map(|(n, v)| passa(n, 300.0, trava, v, 40.0));
        pedidos(&[&boas[..], &mas].concat())
    };
    let (trava, velocidade, acelera) = (
        "trava 25 metros mais cedo.",
        "leva mais velocidade.",
        "acelera a fundo 40 metros mais cedo.",
    );
    assert_eq!(com(0.0, 0.0), [acelera, velocidade]);
    assert_eq!(com(25.0, 0.0), [acelera, trava]);
    // Os dois sempre: a causa antes do efeito, como dantes.
    assert_eq!(com(0.0, -8.0), [velocidade, acelera]);
    assert_eq!(com(25.0, -8.0), [trava, acelera]);
}

/// Corrigiu só metade: não se elogia enquanto a curva ainda custar o que fazia dela prioridade, e a segunda
/// vez pede o que falta, e não outra vez o mesmo.
#[test]
fn the_second_time_it_asks_for_what_is_still_missing() {
    let cena = |erro: Erro, custa: f32| {
        let mut c = Corrida::com(&[(8, erro, custa)], 3);
        c.ditas.clear();
        c
    };
    for (antes, depois, primeira, segunda) in [
        (
            Tarde(60.0),
            Tarde(25.0),
            "A seguir, curva 8: trava 60 metros mais cedo.",
            "A seguir, curva 8: trava 25 metros mais cedo.",
        ),
        (
            Acelera(60.0),
            Acelera(30.0),
            "A seguir, curva 8: acelera a fundo 60 metros mais cedo.",
            "A seguir, curva 8: acelera a fundo 30 metros mais cedo.",
        ),
    ] {
        let mut c = cena(antes, 600.0);
        c.mais(&[(8, depois, 300.0)], 2);
        c.confere(&[(6, primeira), (7, segunda)]);
        // Um flashback para antes da curva apaga o que ele tinha melhorado: pede-se outra vez tudo.
        let mut c = cena(antes, 600.0);
        c.da(&[(8, antes, 600.0)]);
        c.ditas.clear();
        c.troco(&volta(7, &[(8, depois, 300.0)]), 0.0..onde(11));
        c.p.on_flashback(7, 10.0);
        c.troco(&volta(7, &[(8, antes, 600.0)]), 10.0..onde(8));
        c.confere(&[(7, primeira), (7, primeira)]);
    }
    // Travou onde se pediu e ainda perde 300 ms: não está bem, e pedir o mesmo não serve de nada.
    let mut c = cena(Tarde(60.0), 600.0);
    c.mais(&[(8, Nada, 300.0)], 4);
    c.confere(&[(6, "A seguir, curva 8: trava 60 metros mais cedo.")]);
    // Perde menos do que o que fazia dela prioridade: melhorou.
    let mut c = cena(Tarde(60.0), 600.0);
    c.mais(&[(8, Nada, 100.0)], 2);
    c.confere(&[
        (6, "A seguir, curva 8: trava 60 metros mais cedo."),
        (7, "boa travagem"),
    ]);
}

/// Ouviu, e na passagem seguinte ainda tem o erro, mas passou muito mais devagar ou perdeu muito mais do que
/// costuma: aconteceu outra coisa. Só se pede outra vez quando houver uma passagem normal com o erro.
#[test]
fn a_pass_that_went_very_wrong_is_not_a_reason_to_ask_again() {
    // A volta 6 é a da primeira vez.
    let corre = |erro: (u8, Erro, f32), na_6: &[(u8, Erro, f32)]| {
        let mut c = Corrida::com(&[erro], 3);
        c.ditas.clear();
        c.da(na_6);
        c.mais(&[erro], 2);
        c.frases().iter().map(|f| f.0).collect::<Vec<_>>()
    };
    let cedo = |na_6: &[(u8, Erro, f32)]| corre(CEDO_NA_8, na_6);
    assert_eq!(cedo(&[CEDO_NA_8]), [6, 7]);
    let devagar = |kmh: f32, ms: f32| [(8, Cedo(20.0), 200.0), (8, Devagar(kmh), ms)];
    assert_eq!(cedo(&devagar(14.0, 900.0)), [6, 8]);
    // Uma das duas coisas chega.
    assert_eq!(cedo(&devagar(7.0, 50.0)), [6, 8]);
    assert_eq!(cedo(&devagar(4.0, 50.0)), [6, 7]);
    assert_eq!(cedo(&[(8, Cedo(40.0), 1_100.0)]), [6, 8]);
    assert_eq!(cedo(&[(8, Cedo(40.0), 900.0)]), [6, 7]);
    // Quem perde sempre muito lá: é o costume dele.
    let muito = (8, Cedo(40.0), 700.0);
    assert_eq!(corre(muito, &[(8, Cedo(40.0), 1_300.0)]), [6, 7]);
    // Passar ainda mais devagar é o próprio erro de quem passa devagar.
    let passa = (8, Devagar(9.0), 250.0);
    assert_eq!(corre(passa, &[(8, Devagar(18.0), 500.0)]), [6, 7]);
    assert_eq!(corre(passa, &[(8, Devagar(18.0), 1_300.0)]), [6, 8]);
    // "Trava mais cedo" repete-se sempre.
    assert_eq!(corre(TRAVA_TARDE, &[(8, Tarde(40.0), 1_300.0)]), [6, 7]);
}

/// Ouviu "leva mais velocidade" (ou a mudança) e na passagem seguinte travou tarde, e foi por isso que passou
/// devagar: pedir-lho outra vez era o remédio contrário. Quando voltar a travar no sítio, já se pode.
#[test]
fn who_brakes_late_after_the_tip_is_not_asked_for_more_speed_again() {
    for (erro, pede) in [
        (Devagar(12.0), "leva mais velocidade."),
        (Mudanca(4), "faz a curva em 2.ª."),
    ] {
        // As voltas 3 a 5 com o erro, e as seguintes também a travar estes metros tarde.
        let corre = |segunda: f32, quando: CallTiming, tarde: &[f32]| {
            let mut c = Corrida::nova();
            c.prefs.race_timing = quando;
            c.da(&[]);
            c.da(&[(8, Tarde(segunda), 50.0)][..usize::from(segunda > 0.0)]);
            c.mais(&[(8, erro, 300.0)], 3);
            c.ditas.clear();
            for &m in tarde {
                let erros = [(8, erro, 300.0), (8, Tarde(m), 0.0)];
                c.da(&erros[..1 + usize::from(m > 0.0)]);
            }
            let ditas = c.frases().into_iter().filter(|f| f.1.contains(pede));
            ditas.map(|f| f.0).collect::<Vec<_>>()
        };
        let antes = |tarde: &[f32]| corre(0.0, CallTiming::BeforeCorner, tarde);
        for m in [0.0, 3.0] {
            assert_eq!(antes(&[m; 3]), [6, 7], "a travar no sítio, {m}");
        }
        for m in [10.0, 30.0] {
            assert_eq!(antes(&[m; 5]), [6], "{m}");
            assert_eq!(antes(&[m, 0.0, 0.0]), [6, 8], "{m}");
        }
        // A segunda melhor passagem travou 18 m tarde: conta o sítio da melhor, e não o meio das duas.
        let antes = |tarde: &[f32]| corre(18.0, CallTiming::BeforeCorner, tarde);
        assert_eq!(antes(&[0.0; 3]), [6, 7]);
        assert_eq!(antes(&[12.0; 5]), [6]);
        // À saída da curva em que travou tarde também não, nem da primeira vez.
        let saida = |tarde: &[f32]| corre(0.0, CallTiming::AfterCorner, tarde);
        assert_eq!(saida(&[0.0; 3]), [6, 7]);
        assert_eq!(saida(&[30.0, 0.0]), [7]);
        assert_eq!(saida(&[0.0, 30.0]), [6]);
    }
}

/// Nas voltas boas só levanta o pé. Depois do conselho tocou no travão, já mais à frente: isso não é travar
/// tarde, e passou devagar na mesma.
#[test]
fn lifting_and_braking_are_not_compared() {
    let mut c = Corrida::nova();
    for n in 1..=8 {
        let erros = [(8, Devagar(12.0), 300.0)];
        let l = volta(n, &erros[..usize::from(n > 2)]);
        let mut s = l.samples().to_vec();
        let na_8 = |x: &&mut Sample| (onde(8) - 200.0..onde(8)).contains(&x.distance_m);
        let levanta = onde(8) - 60.0;
        for x in s.iter_mut().filter(na_8) {
            x.brake = f32::from(n > 5 && x.distance_m > levanta);
        }
        let l = Lap::new(n, l.time_ms, true, LEN, s);
        c.troco(&l, 0.0..LEN);
        c.fecha(&l);
        let p = c.p.sites[3].passes.last().unwrap().seen;
        assert_eq!((p.braked, p.brake_m > levanta), (n > 5, n > 5), "{n}");
    }
    let velocidade = "A seguir, curva 8: leva mais velocidade.";
    c.confere(&[(6, "anúncio 8"), (6, velocidade), (7, velocidade)]);
}

/// Já ouviu o conselho e entretanto fez a curva melhor do que nunca: o elogio e a segunda vez contam com essa.
#[test]
fn after_the_tip_the_target_is_still_his_best_pass() {
    let mut c = Corrida::com(&[TRAVA_TARDE], 3);
    c.ditas.clear();
    c.da(&[]);
    let antes = c.p.open.as_ref().unwrap().c.target;
    // Trava 20 metros mais cedo do que nunca e ganha 200 ms às melhores.
    let mut l = volta(7, &[(8, Cedo(20.0), 0.0)]);
    let mut s = l.samples().to_vec();
    for x in s.iter_mut().filter(|x| x.distance_m > onde(8)) {
        x.time_ms -= 200;
    }
    l = Lap::new(7, l.time_ms - 200, true, LEN, s);
    c.p.open.as_mut().unwrap().judged.clear();
    c.troco(&l, 0.0..LEN);
    c.fecha(&l);
    let alvo = c.p.open.as_ref().unwrap().c.target;
    assert!(alvo.ms < antes.ms - 150.0, "{} {}", alvo.ms, antes.ms);
    assert!((15.0..25.0).contains(&(antes.seen.brake_m - alvo.seen.brake_m)));
    // Volta ao erro: os metros são até essa, e não até onde travava dantes.
    let metros = |c: &Corrida| match c.p.open.as_ref().unwrap().asks().finding {
        Finding::BrakesLate { by_m } => by_m,
        f => panic!("{f:?}"),
    };
    let dantes = metros(&c);
    c.troco(&volta(8, &[TRAVA_TARDE]), 0.0..onde(11));
    let agora = metros(&c);
    assert!((15.0..25.0).contains(&(agora - dantes)), "{dantes} {agora}");
}

/// Já se mandou parar nesta volta: um conselho para a seguinte era para outros pneus.
#[test]
fn nothing_is_asked_for_the_lap_after_the_stop() {
    let corre = |curva: u8, boxes: bool, quando: CallTiming| {
        let erro = (curva, Acelera(40.0), 200.0);
        let mut c = Corrida::com(&[], 0);
        c.prefs.race_timing = quando;
        c.mais(&[erro], 3);
        c.ditas.clear();
        c.boxes = boxes;
        c.da(&[erro]);
        c.ditas.iter().filter(|d| d.1 > 0.0).count()
    };
    use CallTiming::{AfterCorner, BeforeCorner};
    // A primeira curva diz-se antes da meta, para a volta a seguir.
    assert_eq!([false, true].map(|b| corre(2, b, BeforeCorner)), [1, 0]);
    assert_eq!([false, true].map(|b| corre(8, b, AfterCorner)), [1, 0]);
    // A 8 ainda se faz nesta volta.
    assert_eq!([false, true].map(|b| corre(8, b, BeforeCorner)), [1, 1]);
}

/// Uma chicane que se lia como uma curva só custou muito, e depois passou a ler-se como duas. O que lá se
/// perdeu não desaparece: enquanto contar, não é verdade que se perdeu mais noutra curva.
#[test]
fn what_a_chicane_cost_before_it_was_two_corners_still_counts() {
    let curvas = [
        (2, 350.0),
        (3, 950.0),
        (5, 1_550.0),
        (8, 2_150.0),
        (9, 2_280.0),
        (11, 2_850.0),
        (12, 3_450.0),
    ];
    let pista = curvas.map(|c| spec(c.1, 90.0, 2));
    let corre = |na_chicane: f32| {
        let mut c = Corrida::nova();
        let oficial = |(number, at_m)| OfficialCorner { number, at_m };
        c.coach.set_official(curvas.map(oficial).to_vec());
        for n in 1..=6 {
            let erros = match n {
                1 => vec![(350.0, Nada, 2_000.0)],
                2 => vec![(2_280.0, Nada, na_chicane)],
                3 => vec![],
                _ => vec![(3_450.0, Acelera(40.0), 200.0)],
            };
            let mut l = volta_com(n, &pista, &erros);
            if n <= 2 {
                // Leva o travão da 8 até à 9: lê-se uma curva só.
                let mut s = l.samples().to_vec();
                for x in &mut s {
                    if (2_151.0..2_279.0).contains(&x.distance_m) {
                        (x.brake, x.throttle) = (0.2, 0.0);
                        x.speed_kmh = x.speed_kmh.min(95.0);
                    }
                }
                l = Lap::new(n, l.time_ms, true, LEN, s);
            }
            c.troco(&l, 0.0..LEN);
            c.fecha_como(&l, n > 1);
            assert_eq!(c.coach.corners().len(), if n < 3 { 6 } else { 7 }, "{n}");
        }
        assert!(c.p.sites.iter().any(|s| s.split));
        c.frases()
    };
    // Na 12 perdeu 600 ms ao todo.
    assert_eq!(corre(900.0), []);
    assert_eq!(corre(400.0), [(7, "anúncio 12".into())]);
}

/// Fez a curva outra vez mal e já se pedem outros metros: na mesma volta, conta-se de novo onde cabe a frase
/// nova.
#[test]
fn the_new_phrase_has_to_fit_too() {
    let corre = |nova_ms: u32| {
        let mut c = Corrida::com(&[(2, Tarde(60.0), 600.0)], 3);
        // A dos 25 metros só cabe se começar antes da meta.
        let ms = move |t: &str| match t {
            t if t.contains(" 25 ") => Some(2_500),
            t if t.contains(" 35 ") => Some(nova_ms),
            _ => Some(800),
        };
        c.p.set_recorded(Recorded::new(|_| true).with_ms(ms));
        // Na volta 6 passa um carro no fim, e a frase fica por dizer.
        let l = volta(6, &[(2, Tarde(25.0), 300.0)]);
        c.troco(&l, 1.0..onde(12));
        c.fecha(&l);
        let l = volta(7, &[(2, Tarde(45.0), 300.0)]);
        c.troco(&l, 0.0..onde(3));
        let cabe = c.p.open.as_ref().unwrap().slot;
        assert!(cabe.is_some_and(|(n, s)| n == 7 && s.is_some() == (nova_ms < 10_000)));
        c.troco(&l, onde(3)..LEN);
        let ditas = c.frases().into_iter().map(|f| f.1);
        ditas.collect::<Vec<_>>()
    };
    let pede = |m: u8| format!("A seguir, curva 2: trava {m} metros mais cedo.");
    // Ao meio das duas passagens que fez desde que o ouviu.
    assert_eq!(corre(800), [pede(60), pede(35)]);
    assert_eq!(corre(30_000), [pede(60)]);
}
