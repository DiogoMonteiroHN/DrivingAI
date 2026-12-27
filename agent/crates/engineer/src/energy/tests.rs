//! Voltas inventadas na pista dos testes: 4000 m, com curvas aos 700, 1800 e 3000 m.

use super::*;
use crate::corners::detect_corners;
use crate::testlaps::{LEN, Spec, make_lap, spec, speed, track};

const VOLTAS: u8 = 20;

/// Um piloto a dar voltas.
struct Piloto {
    c: EnergyCoach,
    pista: Vec<Spec>,
    /// O que se disse: a volta, onde, e o texto.
    ditas: Vec<(u8, f32, EnergyCall)>,
    sombra: Vec<ShadowLine>,
    /// Ninguém ouve: as frases ficam por dizer.
    surdo: bool,
    /// O Overtake abre aqui, nas voltas que vierem, e fecha ali (ou na meta).
    abre_em: Option<f32>,
    fecha_em: Option<f32>,
    /// O tempo oficial de cada volta chega tantos pontos depois da meta.
    atraso: usize,
    por_fechar: Option<u8>,
}

impl Piloto {
    fn na(pista: Vec<Spec>) -> Self {
        let mut c = EnergyCoach::default();
        let mut curvas = detect_corners(&make_lap(1, &pista));
        for (n, k) in (1u8..).zip(&mut curvas) {
            k.number = n;
        }
        c.set_track(&curvas, &curvas, LEN);
        Self {
            c,
            pista,
            ditas: Vec::new(),
            sombra: Vec::new(),
            surdo: false,
            abre_em: None,
            fecha_em: None,
            atraso: 0,
            por_fechar: None,
        }
    }

    fn novo() -> Self {
        Self::na(track())
    }

    /// Dá a volta `lap`; `muda` mexe no que o jogo diz em cada momento (25 por segundo).
    fn volta(&mut self, lap: u8, mut muda: impl FnMut(&mut EnergyNow)) -> &mut Self {
        let (mut d, mut t) = (0.0f32, 0.0f32);
        let (mut abre, mut fecha) = (self.abre_em, self.fecha_em);
        for i in 0.. {
            if i == self.atraso {
                self.fecha();
            }
            if d >= LEN {
                break;
            }
            if abre.take_if(|a| d >= *a).is_some() {
                self.c.on_overtake(aberto(true));
                self.c.on_overtake(aberto(true));
            }
            if fecha.take_if(|f| d >= *f).is_some() {
                self.c.on_overtake(aberto(false));
            }
            let (v, trava) = speed(&self.pista, d);
            let mut n = EnergyNow {
                lap,
                laps_left: Some(VOLTAS + 1 - lap),
                d,
                t_ms: t * 1_000.0,
                speed_kmh: v * 3.6,
                throttle: if trava { 0.0 } else { 1.0 },
                brake: if trava { 1.0 } else { 0.0 },
                store_j: 2.0e6,
                mode: 1,
                deployed_j: d * 500.0,
                harvested_j: d * 500.0,
                harvest_limit_j: 9.0e6,
                mguk_w: if trava { -200_000.0 } else { 200_000.0 },
                wing_closed: false,
                compound: 16,
                hold: false,
                traffic: false,
                fighting: false,
                chased: false,
                ers_assist: false,
                racing: lap > 1,
            };
            muda(&mut n);
            self.passo(&n);
            d += v * 0.04;
            t += 0.04;
        }
        if self.abre_em.is_some() {
            self.c.on_overtake(aberto(false));
        }
        self.por_fechar = Some(lap);
        if self.atraso == 0 {
            self.fecha();
        }
        self
    }

    fn fecha(&mut self) {
        if let Some(lap) = self.por_fechar.take() {
            self.sombra.extend(self.c.on_lap(lap, lap > 1));
        }
    }

    fn passo(&mut self, n: &EnergyNow) {
        if let Some(call) = self.c.on_now(n) {
            if self.surdo {
                self.c.unheard(call.key());
            } else {
                self.c.heard(call.key(), n.lap);
            }
            self.ditas.push((n.lap, n.d, call));
        }
    }

    fn textos(&self) -> Vec<(u8, String)> {
        self.ditas.iter().map(|(l, _, c)| (*l, c.text())).collect()
    }

    /// As linhas da sombra com este nome: a volta, a curva e a frase.
    fn linhas(&self, regra: &str) -> Vec<&ShadowLine> {
        self.sombra.iter().filter(|l| l.rule == regra).collect()
    }
}

fn aberto(sim: bool) -> Option<Overtake> {
    Some(Overtake {
        available: sim,
        ..Overtake::default()
    })
}

/// Um motivo para se calar, e o que muda no que o jogo diz.
type Caso = (&'static str, fn(&mut EnergyNow));

/// O Overtake abre aos 100 m destas voltas e fecha na meta.
fn com_overtake(p: &mut Piloto, voltas: std::ops::RangeInclusive<u8>, muda: fn(&mut EnergyNow)) {
    p.abre_em = Some(100.0);
    for n in voltas {
        p.volta(n, muda);
    }
}

#[test]
fn the_percentage_is_of_the_four_megajoules() {
    assert_eq!(battery_pct(0.0), Some(0.0));
    assert_eq!(battery_pct(1.0e6), Some(25.0));
    assert_eq!(battery_pct(4.0e6), Some(100.0));
    for j in [-1.0, 4.1e6, f32::NAN, f32::INFINITY] {
        assert_eq!(battery_pct(j), None, "{j}");
    }
}

#[test]
fn the_straights_go_from_one_corner_to_the_next_braking() {
    let c = detect_corners(&make_lap(1, &track()));
    let r = straights(&c, &c[1..], LEN);
    assert_eq!(r.len(), 3, "{r:?}");
    assert_eq!(r[0].exit, None, "a curva 1 não tem número certo");
    assert_eq!((r[0].to, r[1].exit), (Some(c[1].number), Some(c[1].number)));
    // A da meta: acaba na travagem da primeira curva, na volta seguinte.
    assert_eq!(r[2].to_m, c[0].brake_m + LEN);
    assert!(r[2].holds(3_900.0, LEN) && r[2].holds(100.0, LEN) && !r[2].holds(1_000.0, LEN));
    // Curvas coladas não fazem uma reta, e sem curvas não há nenhuma.
    let perto = detect_corners(&make_lap(
        1,
        &[spec(700.0, 90.0, 2), spec(1_000.0, 90.0, 2)],
    ));
    assert!(
        straights(&perto, &perto, LEN)
            .iter()
            .all(|s| s.len_m() >= STRAIGHT)
    );
    assert!(straights(&[], &[], LEN).is_empty());
}
const STRAIGHT: f32 = sheet::STRAIGHT_M;

// ---- Overtake

#[test]
fn overtake_needs_the_signal_twice_in_a_row() {
    let diz = |sinais: &[bool]| {
        let mut p = Piloto::novo();
        p.volta(2, |_| ());
        for s in sinais {
            p.c.on_overtake(aberto(*s));
        }
        p.volta(3, |_| ());
        p.textos()
    };
    let [uma, nenhuma] = [diz(&[false, true, true]), diz(&[false, true, false])];
    assert_eq!(uma.len(), 1, "{uma:?}");
    assert!(uma[0].1.starts_with("Overtake disponível."), "{uma:?}");
    assert!(nenhuma.is_empty(), "{nenhuma:?}");
}

#[test]
fn an_opening_is_said_once_and_every_other_lap_at_most() {
    let mut p = Piloto::novo();
    com_overtake(&mut p, 2..=6, |_| ());
    let voltas: Vec<u8> = p.ditas.iter().map(|x| x.0).collect();
    assert_eq!(voltas, [2, 4, 6]);
    // Sempre aberto, sem nunca fechar: é uma só abertura.
    let mut p = Piloto::novo();
    for _ in 0..2 {
        p.c.on_overtake(aberto(true));
    }
    for n in 2..=6 {
        p.volta(n, |_| ());
    }
    assert_eq!(p.ditas.len(), 1, "{:?}", p.ditas);
}

#[test]
fn overtake_is_silent_when_it_is_no_use() {
    let casos: [Caso; 4] = [
        ("5 % de bateria", |n| n.store_j = 0.05 * BATTERY_J),
        ("carro ao lado ou amarela", |n| n.hold = true),
        ("Safety Car, boxes ou volta 1", |n| n.racing = false),
        ("bateria que não se sabe", |n| n.store_j = 5.0e6),
    ];
    for (porque, muda) in casos {
        let mut p = Piloto::novo();
        com_overtake(&mut p, 2..=5, muda);
        assert!(p.ditas.is_empty(), "{porque}: {:?}", p.ditas);
    }
    let mut p = Piloto::novo();
    for o in [
        // Desligado pela direção de prova, já em uso, e um carro sem Overtake.
        Some(Overtake {
            available: true,
            disabled: true,
            ..Overtake::default()
        }),
        Some(Overtake {
            available: true,
            active: true,
            ..Overtake::default()
        }),
        None,
    ] {
        for _ in 0..3 {
            p.c.on_overtake(o);
        }
        p.volta(2, |_| ());
        assert!(p.ditas.is_empty(), "{o:?}: {:?}", p.ditas);
        p.c.on_overtake(None);
    }
}

/// Um aviso cortou a frase, e ela já não se repetiu: afinal não a ouviu. Diz-se outra vez, sem esperar pelas voltas
/// que esperava se a tivesse ouvido.
#[test]
fn a_call_that_was_cut_and_dropped_was_not_heard() {
    let mut p = Piloto::novo();
    for _ in 0..2 {
        p.c.on_overtake(aberto(true));
    }
    p.volta(2, |_| ());
    assert_eq!(p.ditas.len(), 1, "{:?}", p.ditas);
    p.volta(3, |_| ());
    assert_eq!(p.ditas.len(), 1, "uma vez por abertura: {:?}", p.ditas);
    p.c.unheard(OVERTAKE_KEY);
    p.volta(4, |_| ());
    let voltas: Vec<u8> = p.ditas.iter().map(|x| x.0).collect();
    assert_eq!(voltas, [2, 4]);
    // O modo esquecido também: sem isto só se repetia na volta 6.
    let mut p = Piloto::novo();
    let forte = |n: &mut EnergyNow| (n.mode, n.store_j) = (3, 3.0e6 - n.d * 100.0);
    p.volta(2, forte).volta(3, forte);
    let [(volta, _, EnergyCall::ForgotMode)] = p.ditas[..] else {
        panic!("{:?}", p.ditas);
    };
    p.c.unheard(MODE_KEY);
    p.volta(4, forte);
    assert_eq!(p.ditas.len(), 2, "dita na volta {volta}: {:?}", p.ditas);
    // O que não é dela não mexe em nada.
    p.c.unheard("outra");
    p.volta(5, forte);
    assert_eq!(p.ditas.len(), 2, "{:?}", p.ditas);
}

/// Usou-o sozinho em duas aberturas seguidas: não precisa que lho digam. À primeira que deixa passar, sim.
#[test]
fn who_uses_it_alone_is_not_told() {
    let mut p = Piloto::novo();
    let usa = Some(Overtake {
        available: true,
        active: true,
        ..Overtake::default()
    });
    let abre = |p: &mut Piloto, n: u8, usou: bool| {
        p.surdo = usou;
        for o in [aberto(false), aberto(true), aberto(true)] {
            p.c.on_overtake(o);
        }
        if usou {
            p.c.on_overtake(usa);
        }
        p.volta(n, |_| ());
        p.c.on_overtake(aberto(false));
    };
    abre(&mut p, 2, true);
    abre(&mut p, 3, true);
    abre(&mut p, 4, false);
    assert!(p.ditas.is_empty(), "já o sabe usar: {:?}", p.ditas);
    abre(&mut p, 5, false);
    assert_eq!(p.ditas.len(), 1, "deixou passar uma: {:?}", p.ditas);
}

/// A reta mais comprida é a da meta (sai-se da curva 3). Com bateria para lá chegar diz-se o sítio.
#[test]
fn the_place_is_said_only_if_the_battery_gets_there() {
    // Desce de 50 % para 20 % ao longo da volta, e gasta 0,8 MJ na reta grande.
    let gasta = |cheia: f32| {
        move |n: &mut EnergyNow| {
            let k = if n.d < 3_100.0 {
                n.d / 3_100.0 * 0.3
            } else {
                0.3
            };
            n.store_j = (cheia - k).max(0.0) * BATTERY_J - (n.d - 3_100.0).max(0.0) * 800.0;
            n.store_j = n.store_j.max(0.0);
        }
    };
    let diz = |cheia: f32| {
        let mut p = Piloto::novo();
        p.volta(2, gasta(0.6)).volta(3, gasta(0.6));
        p.abre_em = Some(800.0);
        p.volta(4, gasta(cheia));
        p.textos().pop().expect("diz sempre que está disponível").1
    };
    assert_eq!(diz(0.6), "Overtake disponível. Usa-o à saída da curva 3.");
    assert_eq!(diz(0.3), "Overtake disponível.", "não chega lá com bateria");
    // Sem nenhuma volta medida não se sabe se chega.
    let mut p = Piloto::novo();
    com_overtake(&mut p, 2..=2, |_| ());
    assert_eq!(p.textos()[0].1, "Overtake disponível.");
}

/// Já vai na reta mais comprida: chega dizer-lhe que o tem.
#[test]
fn no_place_when_he_is_already_there() {
    for (abre, exit) in [(0.0, None), (2_100.0, Some(3)), (3_300.0, None)] {
        let mut p = Piloto::novo();
        p.volta(2, |_| ()).volta(3, |_| ());
        p.abre_em = Some(abre);
        p.volta(4, |_| ());
        let dita = p.ditas.last().map(|x| x.2);
        let certa = Some(EnergyCall::OvertakeAvailable { exit });
        assert_eq!(dita, certa, "{abre}");
    }
}

/// Usou-o em duas voltas parecidas e ganhou na reta mais curta: é essa que se diz, e não a mais comprida.
#[test]
fn the_place_is_where_he_gained_most() {
    let mut p = Piloto::novo();
    // Com o Overtake ligado, a reta depois da curva 2 faz-se mais depressa.
    let usa = |p: &mut Piloto, n: u8| {
        let mut ganho = 0.0f32;
        p.c.on_overtake(aberto(true));
        p.c.on_overtake(Some(Overtake {
            available: true,
            active: true,
            ..Overtake::default()
        }));
        p.volta(n, move |x| {
            if (1_900.0..2_900.0).contains(&x.d) {
                ganho += 4.0;
            }
            x.t_ms -= ganho;
        });
        p.c.on_overtake(aberto(false));
    };
    p.volta(2, |_| ());
    usa(&mut p, 3);
    p.volta(4, |_| ());
    p.abre_em = Some(800.0);
    p.volta(5, |_| ());
    p.abre_em = None;
    let uma = p.textos().pop().unwrap().1;
    assert!(
        uma.ends_with("curva 3."),
        "com uma só volta não se sabe: {uma}"
    );
    usa(&mut p, 6);
    p.abre_em = Some(800.0);
    p.volta(7, |_| ());
    let duas = p.textos().pop().unwrap().1;
    assert!(duas.ends_with("curva 2."), "{duas}");
}

// ---- Modo esquecido

/// Modo forte entre estes metros, a gastar.
fn forte(de: f32, ate: f32) -> impl FnMut(&mut EnergyNow) {
    move |n| {
        if (de..ate).contains(&n.d) {
            n.mode = 3;
        }
        n.store_j = 3.0e6 - n.d * 400.0;
    }
}

#[test]
fn the_strong_mode_left_on_is_said_once_and_not_while_it_helps() {
    let mut p = Piloto::novo();
    p.volta(2, forte(0.0, LEN));
    assert_eq!(p.textos(), [(2, "Volta ao modo de energia médio.".into())]);
    let onde = p.ditas[0].1;
    assert!(onde > 1_800.0, "só depois da segunda travagem: {onde}");
    // Nesse momento a velocidade já quase não subia.
    let v = |d: f32| speed(&track(), d).0 * 3.6;
    assert!(v(onde) - v(onde - v(onde) / 3.6) < FLAT_KMH + 0.5, "{onde}");
    // Continua ligado: repete ao fim de 3 voltas, não antes.
    for n in 3..=8 {
        p.volta(n, forte(0.0, LEN));
    }
    let voltas: Vec<u8> = p.ditas.iter().map(|x| x.0).collect();
    assert_eq!(voltas, [2, 5, 8]);
}

#[test]
fn a_touch_of_boost_is_not_forgotten() {
    // Dois segundos numa reta, uma reta inteira, e uma travagem só.
    for (de, ate) in [(900.0, 1_050.0), (720.0, 1_500.0), (720.0, 1_900.0)] {
        let mut p = Piloto::novo();
        p.volta(2, forte(de, ate));
        assert!(p.ditas.is_empty(), "{de} a {ate}: {:?}", p.ditas);
    }
    // Duas travagens com 150 m entre elas, e depois desliga-o.
    let mut p = Piloto::na(vec![
        spec(1_000.0, 120.0, 3),
        spec(1_250.0, 120.0, 3),
        spec(3_000.0, 120.0, 3),
    ]);
    p.volta(2, forte(700.0, 2_600.0));
    assert!(p.ditas.is_empty(), "{:?}", p.ditas);
    // Com a carga a subir não está a gastar de mais.
    let mut p = Piloto::novo();
    p.volta(2, |n| {
        n.mode = 3;
        n.store_j = 1.0e6 + n.d * 300.0;
    });
    assert!(p.ditas.is_empty(), "{:?}", p.ditas);
}

#[test]
fn the_mode_is_his_choice_near_a_car_and_at_the_end() {
    let casos: [Caso; 7] = [
        ("carro perto, ou não se sabe deles", |n| n.traffic = true),
        ("a atacar ou a defender", |n| n.fighting = true),
        ("carro ao lado ou amarela", |n| n.hold = true),
        ("últimas voltas", |n| n.laps_left = Some(2)),
        ("não se sabe quantas faltam", |n| n.laps_left = None),
        ("ajuda de ERS", |n| n.ers_assist = true),
        ("fora de corrida", |n| n.racing = false),
    ];
    for (porque, muda) in casos {
        let mut p = Piloto::novo();
        p.volta(2, |n| {
            forte(0.0, LEN)(n);
            muda(n);
        });
        assert!(p.ditas.is_empty(), "{porque}: {:?}", p.ditas);
        assert!(!p.c.forgot_mode(), "{porque}");
    }
    // A usar o Overtake, o modo forte é o dele.
    let mut p = Piloto::novo();
    p.c.on_overtake(Some(Overtake {
        available: true,
        active: true,
        ..Overtake::default()
    }));
    p.volta(2, forte(0.0, LEN));
    assert!(p.ditas.is_empty(), "{:?}", p.ditas);
    // Com ele disponível e por usar também, mesmo que já lho tenham dito. Desligado pela direção de prova, não.
    for (disabled, vezes) in [(false, 0), (true, 1)] {
        let mut p = Piloto::novo();
        for _ in 0..2 {
            p.c.on_overtake(Some(Overtake {
                available: true,
                disabled,
                ..Overtake::default()
            }));
        }
        p.volta(2, forte(0.0, LEN)).volta(3, forte(0.0, LEN));
        let modo = p.ditas.iter().filter(|x| x.2 == EnergyCall::ForgotMode);
        assert_eq!(modo.count(), vezes, "{:?}", p.ditas);
    }
}

/// À espera da vez, a frase do modo só é verdade onde o boost já não rende: acaba na travagem, e à saída da curva,
/// com o carro a ganhar velocidade, ainda não voltou a sê-lo.
#[test]
fn a_waiting_mode_call_ends_with_the_straight() {
    let mut pontos = Vec::new();
    Piloto::novo().volta(2, |n| {
        forte(0.0, LEN)(n);
        pontos.push(*n);
    });
    let onde = |mguk_w: f32| {
        let (mut c, mut nasceu, mut valia) = (Piloto::novo().c, None, Vec::new());
        for n in &pontos {
            let n = EnergyNow { mguk_w, ..*n };
            // Ninguém a ouve, e ninguém a devolve: fica à espera.
            nasceu = nasceu.or(c.on_now(&n).map(|_| n.d));
            if c.still_true(MODE_KEY) {
                valia.push(n.d);
            }
        }
        (nasceu.expect("esqueceu-se"), valia)
    };
    let v = |d: f32| speed(&track(), d).0 * 3.6;
    // Sem o jogo dar a potência elétrica (NaN) conta só a velocidade.
    for mguk_w in [200_000.0, f32::NAN] {
        let (nasceu, valia) = onde(mguk_w);
        assert_eq!(valia[0], nasceu);
        assert!(valia.iter().any(|d| *d > 3_100.0), "na reta seguinte");
        for d in valia {
            let subiu = v(d) - v(d - v(d) / 3.6);
            assert!(!speed(&track(), d).1 && subiu < FLAT_KMH + 0.5, "{d}");
        }
    }
    // Sem potência elétrica não há boost: vale a acelerar, um segundo depois de cada curva.
    let (nasceu, valia) = onde(0.0);
    assert!(nasceu < onde(200_000.0).0, "{nasceu}");
    assert!(valia.iter().all(|d| !speed(&track(), *d).1));
}

#[test]
fn one_battery_line_a_lap_and_overtake_first() {
    let mut p = Piloto::novo();
    p.volta(2, |_| ());
    // O Overtake fecha antes de o modo forte ser esquecido, mas nessa volta já se disse uma frase.
    (p.abre_em, p.fecha_em) = (Some(100.0), Some(1_000.0));
    p.volta(3, forte(0.0, LEN));
    (p.abre_em, p.fecha_em) = (None, None);
    p.volta(4, forte(0.0, LEN));
    let t = p.textos();
    assert_eq!(t.len(), 2, "{t:?}");
    assert!(t[0].0 == 3 && t[0].1.starts_with("Overtake disponível."));
    assert_eq!(t[1], (4, MODO_MEDIO.to_string()));
}

#[test]
fn what_was_not_heard_is_offered_again_while_it_is_true() {
    let mut p = Piloto::novo();
    p.surdo = true;
    p.volta(2, forte(0.0, 2_500.0));
    assert!(p.ditas.len() > 1, "volta a oferecer-se");
    assert!(p.ditas.iter().all(|x| x.1 < 2_500.0), "já o mudou");
    assert!(!p.c.still_true(MODE_KEY));
}

/// Depois de um flashback cala-se até fechar uma volta limpa, e o que se apagou não conta.
#[test]
fn a_flashback_keeps_it_quiet_until_a_clean_lap() {
    let mut p = Piloto::novo();
    p.volta(2, |n| n.store_j = 0.1 * BATTERY_J)
        .volta(3, |n| n.store_j = 0.1 * BATTERY_J);
    assert_eq!((p.c.facts().lines, p.c.facts().low), (2, 2));
    p.c.on_flashback(3, 500.0);
    assert_eq!((p.c.facts().lines, p.c.facts().low), (1, 1));
    p.volta(3, forte(0.0, LEN));
    assert!(p.ditas.is_empty(), "{:?}", p.ditas);
    p.volta(4, forte(0.0, LEN));
    assert_eq!(p.ditas.len(), 1, "{:?}", p.ditas);
}

/// As fichas das retas que o flashback desfez deitam-se fora, também a que passou a meta e acabou depois desse sítio.
#[test]
fn a_flashback_drops_the_sheets_it_undid() {
    let fica = |volta: u8, d: f32| {
        let mut p = Piloto::novo();
        p.volta(2, |_| ()).volta(3, |_| ()).volta(4, |_| ());
        p.c.on_flashback(volta, d);
        let f = p.c.sheets().iter().map(|s| (s.lap, s.straight.to.unwrap()));
        f.collect::<Vec<_>>()
    };
    // As retas acabam na travagem das curvas 2, 3 e, já na volta seguinte, 1.
    let duas = [(2, 2), (2, 3), (2, 1)];
    assert_eq!(fica(3, 2_500.0), [&duas[..], &[(3, 2)]].concat());
    assert_eq!(fica(3, 1_000.0), duas);
    assert_eq!(fica(3, 300.0), duas[..2]);
}

/// O tempo oficial da volta pode chegar uns pacotes depois da meta: a reta que a passa mede-se na mesma, com o tempo
/// certo, e a carga do princípio da volta não se perde.
#[test]
fn a_late_lap_time_loses_nothing() {
    let corre = |atraso: usize| {
        let mut p = Piloto::na(reta_antes_da_meta());
        p.atraso = atraso;
        for n in 2..=5 {
            p.volta(n, |_| ());
        }
        p.abre_em = Some(100.0);
        p.volta(6, |_| ());
        let da_meta = p.c.sheets().iter().filter(|s| s.straight.to_m > LEN);
        (da_meta.cloned().collect::<Vec<_>>(), p.textos())
    };
    let (certas, ditas) = corre(0);
    assert_eq!(certas.len(), 4, "{certas:?}");
    let s = &certas[0];
    // De metro a metro, à velocidade do meio de cada um.
    let troco = (s.straight.from_m as usize..s.end_m as usize).map(|m| {
        let v = speed(&reta_antes_da_meta(), (m as f32 + 0.5) % LEN).0;
        1_000.0 / v
    });
    let tempo: f32 = troco.sum();
    assert!((s.time_ms - tempo).abs() < 10.0, "{} {tempo}", s.time_ms);
    assert!(ditas[0].1.ends_with("curva 2."), "{ditas:?}");
    let tempos = |f: &[StraightSheet]| f.iter().map(|s| (s.lap, s.time_ms)).collect::<Vec<_>>();
    for atraso in [5, 60] {
        let (fichas, d) = corre(atraso);
        assert_eq!((tempos(&fichas), d), (tempos(&certas), ditas.clone()));
    }
}

// ---- Ficou sem bateria (sombra)

/// Na reta da meta (depois da curva 3) a bateria acaba aos `onde` metros e o carro perde `kmh` por cada 100 m
/// daí em diante. Os outros sítios têm bateria.
fn acaba(onde: f32, kmh: f32) -> impl FnMut(&mut EnergyNow) {
    move |n| {
        if n.d >= onde && n.brake == 0.0 {
            n.store_j = 50_000.0;
            n.mguk_w = 0.0;
            n.speed_kmh -= (n.d - onde) / 100.0 * kmh;
        }
    }
}

/// Uma pista com a reta grande antes da meta, para a ficha fechar na mesma volta.
fn reta_antes_da_meta() -> Vec<Spec> {
    vec![
        spec(700.0, 90.0, 2),
        spec(1_800.0, 160.0, 4),
        spec(3_700.0, 120.0, 3),
    ]
}

#[test]
fn running_out_twice_in_three_laps_stays_in_shadow() {
    assert_eq!(
        RAN_OUT,
        Voice::Shadow,
        "ainda não se fez a análise das voltas guardadas"
    );
    let mut p = Piloto::na(reta_antes_da_meta());
    p.volta(2, |_| ());
    for n in 3..=6 {
        p.volta(n, acaba(3_000.0, 0.0));
    }
    assert!(p.ditas.is_empty(), "{:?}", p.ditas);
    let l = p.linhas(STRAIGHT_KEY);
    assert_eq!(l.len(), 4, "uma por volta: {l:?}");
    // O tempo é o mesmo da volta em que chegou: não perdeu nada, não se diria nada.
    assert!(l.iter().all(|l| l.would_say.is_empty()), "{l:?}");
    assert_eq!(p.c.facts().ran_out, Some((3, 4)));
}

/// Duas passagens para a conta: a que perde tempo e a que não perde.
fn ficha(lap: u8, sem_bateria_desde: Option<f32>, cai_kmh_por_100m: f32) -> StraightSheet {
    let s = Straight {
        from_m: 1_000.0,
        to_m: 1_800.0,
        exit: Some(4),
        to: Some(5),
    };
    let mut points = Vec::new();
    let (mut d, mut ms) = (995.0f32, 0.0f32);
    while d < 1_830.0 {
        let vazia = sem_bateria_desde.is_some_and(|x| d >= x);
        let desde = sem_bateria_desde.unwrap_or(d);
        let mut v = 200.0 + (d.min(desde) - 995.0) * 0.12;
        v -= (d - desde).max(0.0) / 100.0 * cai_kmh_por_100m;
        if sem_bateria_desde.is_none() {
            v = v.min(296.0);
        }
        points.push(Point {
            d,
            ms,
            speed_kmh: v,
            throttle: if d < 1_780.0 { 1.0 } else { 0.0 },
            brake: if d < 1_790.0 { 0.0 } else { 0.8 },
            store_j: if vazia {
                40_000.0
            } else {
                1.0e6 - (d - 995.0) * 800.0
            },
            mguk_w: if vazia { 0.0 } else { 300_000.0 },
            mode: 2,
            wing_closed: d < 1_200.0,
            overtake: false,
            traffic: false,
        });
        ms += 5.0 * 3_600.0 / v;
        d += 5.0;
    }
    StraightSheet::of(s, lap, 16, &points).expect("uma reta inteira")
}

#[test]
fn a_sheet_says_what_happened_on_the_straight() {
    let s = ficha(3, Some(1_500.0), 4.0);
    assert_eq!(s.end_m, 1_790.0);
    assert!((s.exit_kmh - 200.6).abs() < 0.1, "{}", s.exit_kmh);
    assert_eq!(s.no_power_from_m, Some(1_500.0));
    assert_eq!(s.without_power_m(), 290.0);
    assert!(s.ran_out() && s.flat_out && !s.traffic);
    assert!(s.lost_alone_ms > 0.0);
    // Um metro da asa fechada a mais ou a menos é do passo dos pontos.
    assert!(
        (s.wing_closed_m - 200.0).abs() <= 5.0,
        "{}",
        s.wing_closed_m
    );
    assert!((s.spent_j - (s.store_in_j - s.store_out_j)).abs() < 1.0 && s.harvested_j == 0.0);
    let cheia = ficha(4, None, 0.0);
    assert_eq!(cheia.no_power_from_m, None);
    assert!(!cheia.ran_out() && cheia.lost_alone_ms == 0.0);
    assert!(s.slower_ms(&cheia) > 0.0 && cheia.slower_ms(&s) < 0.0);
}

/// Sem potência elétrica a grande velocidade, mas com bateria: é o regulamento, não acabou.
#[test]
fn no_power_with_charge_left_is_not_an_empty_battery() {
    let mut s = ficha(3, Some(1_500.0), 4.0);
    s.store_dry_j = 1.5e6;
    assert!(!s.ran_out());
    // Acabou já perto da travagem, ou levantou o pé a meio: também não conta.
    let mut s = ficha(3, Some(1_700.0), 4.0);
    assert!(!s.ran_out(), "{}", s.without_power_m());
    s = ficha(3, Some(1_500.0), 4.0);
    s.flat_out = false;
    assert!(!s.ran_out());
}

/// O pedal treme uma vez a meio da reta: continua sem potência desde o mesmo sítio. Se a potência volta a sério, não.
#[test]
fn a_blink_does_not_break_the_dry_stretch() {
    let s = Straight {
        from_m: 0.0,
        to_m: 400.0,
        exit: None,
        to: None,
    };
    let com = |muda: fn(&mut Point)| {
        let pontos = (0..=80).map(|k| {
            let mut p = Point {
                d: k as f32 * 5.0,
                ms: k as f32 * 75.0,
                speed_kmh: 240.0,
                throttle: 1.0,
                brake: 0.0,
                store_j: 0.0,
                mguk_w: if k < 20 { 300_000.0 } else { 0.0 },
                mode: 1,
                wing_closed: false,
                overtake: false,
                traffic: false,
            };
            muda(&mut p);
            p
        });
        let pontos: Vec<Point> = pontos.collect();
        StraightSheet::of(s, 2, 16, &pontos)
            .unwrap()
            .no_power_from_m
    };
    assert_eq!(com(|_| ()), Some(100.0));
    let treme = |p: &mut Point| {
        if p.d == 200.0 {
            p.throttle = 0.6;
        }
    };
    assert_eq!(com(treme), Some(100.0));
    let volta = |p: &mut Point| {
        if (200.0..=240.0).contains(&p.d) {
            p.mguk_w = 300_000.0;
        }
    };
    assert_eq!(com(volta), Some(245.0));
    // Com potência até ao fim.
    assert_eq!(com(|p| p.mguk_w = 300_000.0), None);
}

#[test]
fn a_sheet_with_a_hole_does_not_count() {
    let s = Straight {
        from_m: 0.0,
        to_m: 400.0,
        exit: None,
        to: None,
    };
    let p = |d: f32| Point {
        d,
        ms: d * 15.0,
        speed_kmh: 240.0,
        throttle: 1.0,
        brake: 0.0,
        store_j: 1.0e6,
        mguk_w: 1.0e5,
        mode: 1,
        wing_closed: false,
        overtake: false,
        traffic: false,
    };
    let boa: Vec<Point> = (0..=80).map(|k| p(k as f32 * 5.0)).collect();
    assert!(StraightSheet::of(s, 2, 16, &boa).is_some());
    let mut buraco = boa.clone();
    buraco.drain(20..30);
    let mut sem_canal = boa.clone();
    sem_canal[40].store_j = f32::NAN;
    let mut curta = boa.clone();
    curta.truncate(60);
    let mut travou = boa.clone();
    travou[40].brake = 1.0;
    for (nome, x) in [
        ("buraco", buraco),
        ("canal", sem_canal),
        ("curta", curta),
        ("travou", travou),
    ] {
        assert!(StraightSheet::of(s, 2, 16, &x).is_none(), "{nome}");
    }
    assert!(StraightSheet::of(s, 2, 16, &[]).is_none());
}

/// Quem não repete as voltas não tem uma parecida: conta o que perdeu na própria passagem.
#[test]
fn an_irregular_driver_does_not_need_an_equal_lap() {
    let [a, b] = [ficha(3, Some(1_300.0), 9.0), ficha(4, Some(1_300.0), 9.0)];
    let r = RanOut::of(&[&a, &b]).expect("ficou sem bateria");
    assert_eq!((r.laps, r.lost_like_ms), (2, None));
    assert!(r.lost_alone_ms >= LOST_MS && r.speaks(), "{r:?}");
    // Uma vez só, ou há mais de três voltas: ainda não.
    assert!(!RanOut::of(&[&b]).unwrap().speaks());
    let velha = ficha(1, Some(1_300.0), 9.0);
    assert!(!RanOut::of(&[&velha, &b]).unwrap().speaks());
    // Contra uma volta parecida em que chegou.
    let mut cheia = ficha(2, None, 0.0);
    let r = RanOut::of(&[&cheia, &a, &b]).unwrap();
    assert!(r.lost_like_ms.unwrap() > r.lost_alone_ms, "{r:?}");
    // Com um carro perto ou outros pneus, essa volta não serve.
    cheia.traffic = true;
    assert_eq!(RanOut::of(&[&cheia, &a, &b]).unwrap().lost_like_ms, None);
    // Na última já chegou: nada a dizer.
    assert_eq!(RanOut::of(&[&a, &b, &cheia]), None);
}

/// Quando a análise o confirmar: uma vez por volta e duas vezes por corrida em cada reta.
#[test]
fn when_it_speaks_it_is_twice_a_race_per_straight() {
    let mut p = Piloto::na(reta_antes_da_meta());
    p.c.voice = Voice::Speaks;
    p.volta(2, |_| ());
    // A cair 12 km/h por cada 100 m sem bateria: o tempo tem de acompanhar.
    for n in 3..=8 {
        let mut muda = acaba(2_700.0, 12.0);
        let mut extra = 0.0f32;
        let mut antes = 0.0f32;
        p.volta(n, |x| {
            let v0 = x.speed_kmh;
            muda(x);
            extra += (x.d - antes).max(0.0) * 3_600.0 * (1.0 / x.speed_kmh - 1.0 / v0);
            antes = x.d;
            x.t_ms += extra;
        });
    }
    let ditas = p.textos();
    let frase = "Guarda energia na reta para a saída da curva 2.";
    assert_eq!(ditas, [(5, frase.into()), (6, frase.into())]);
}

// ---- O resto da sombra

#[test]
fn a_battery_always_low_never_speaks_and_the_facts_say_it() {
    let mut p = Piloto::novo();
    for n in 1..=6 {
        p.volta(n, |x| {
            x.store_j = 0.1 * BATTERY_J;
            x.harvested_j = 5.0e6;
        });
    }
    assert!(p.ditas.is_empty(), "{:?}", p.ditas);
    let l = p.linhas(LOW_RULE);
    let voltas: Vec<u8> = l.iter().map(|l| l.lap).collect();
    assert_eq!(voltas, [1, 2, 3, 4, 5, 6]);
    assert_eq!(l[0].would_say, "Bateria baixa, recupera energia.");
    assert!(l[0].values.contains(&("pct", 10.0)), "{:?}", l[0].values);
    assert_eq!(
        p.c.facts(),
        EnergyFacts {
            lines: 6,
            low: 6,
            ran_out: None
        }
    );
    // Três metas quase sem bateria, com margem no limite: levantar onde o carro já não ganha velocidade.
    let r = p.linhas(HARVEST_RULE);
    assert!(!r.is_empty());
    assert!(
        r.iter()
            .all(|l| l.lap >= 3 && l.would_say.starts_with("Levanta o pé antes da curva"))
    );
}

#[test]
fn the_rest_is_only_measured() {
    // Asa disponível e fechada na segunda reta, e o de trás com Overtake.
    let mut p = Piloto::novo();
    p.volta(2, |n| {
        n.wing_closed = (1_000.0..1_300.0).contains(&n.d);
        n.chased = true;
    })
    .volta(3, |_| ());
    let asa = p.linhas(WING_RULE);
    assert_eq!((asa.len(), asa[0].corner), (1, Some(1)), "{asa:?}");
    assert!((asa[0].values[0].1 - 300.0).abs() < 10.0 && asa[0].would_say.is_empty());
    let d = p.linhas(DEFEND_RULE);
    assert_eq!(
        (d.len(), d[0].would_say.as_str()),
        (1, "Defende o interior.")
    );

    // Sempre no máximo que se viu, e a travar não sobe.
    let mut p = Piloto::novo();
    p.volta(2, |n| n.store_j = 3.9e6);
    let cheia = p.linhas(FULL_RULE);
    assert_eq!(cheia.len(), 1, "{cheia:?}");
    assert_eq!(cheia[0].would_say, "Bateria cheia, podes gastar.");

    // Duas voltas para o fim, com mais do que costuma gastar numa.
    let mut p = Piloto::novo();
    for n in 15..=VOLTAS {
        p.volta(n, |x| x.store_j = 3.0e6);
    }
    let sobra = p.linhas(SPARE_RULE);
    let voltas: Vec<u8> = sobra.iter().map(|l| l.lap).collect();
    assert_eq!(voltas, [VOLTAS - 2, VOLTAS - 1]);
    assert_eq!(
        sobra[0].would_say,
        "Modo de energia máximo a partir da curva 3."
    );
    assert!(p.ditas.is_empty(), "{:?}", p.ditas);
}

/// Gastou o dobro numa reta e fez o mesmo tempo, duas vezes.
#[test]
fn boost_that_gives_nothing_is_measured() {
    let mut p = Piloto::novo();
    for n in 2..=5 {
        let gasta = if n < 4 { 300.0 } else { 900.0 };
        p.volta(n, |x| {
            x.store_j = 3.0e6 - (x.d - 720.0).clamp(0.0, 800.0) * gasta
        });
    }
    let l = p.linhas(BOOST_RULE);
    assert_eq!(l.len(), 1, "à segunda: {l:?}");
    assert_eq!((l[0].lap, l[0].corner), (5, Some(1)));
    assert_eq!(
        l[0].would_say,
        "Guarda energia na reta para a saída da curva 1."
    );
}

#[test]
fn the_distance_to_overtake_is_written_down() {
    let mut p = Piloto::novo();
    p.volta(2, |_| ());
    p.passo(&EnergyNow {
        lap: 3,
        d: 1_000.0,
        ..p.c.now.unwrap()
    });
    for (m, sim) in [(400, false), (300, false), (0, true)] {
        p.c.on_overtake(Some(Overtake {
            available: sim,
            distance_m: m,
            ..Overtake::default()
        }));
    }
    p.volta(3, |_| ());
    let l = p.linhas(DISTANCE_RULE);
    let v: Vec<f32> = l.iter().map(|l| l.values[0].1).collect();
    assert_eq!(v, [400.0, 0.0], "{l:?}");
    assert!(l.iter().all(|l| l.would_say.is_empty()));
}

/// Com a ajuda de ERS o jogo gere a bateria: não se mede o que se lhe diria, mas os factos ficam.
#[test]
fn with_the_assist_only_the_facts_stay() {
    let mut p = Piloto::na(reta_antes_da_meta());
    for n in 2..=6 {
        p.volta(n, |x| {
            acaba(2_700.0, 0.0)(x);
            x.ers_assist = true;
            if x.d > 3_600.0 {
                x.store_j = 0.1 * BATTERY_J;
            }
        });
    }
    assert!(
        p.sombra
            .iter()
            .all(|l| l.would_say.is_empty() || l.rule == LOW_RULE)
    );
    assert_eq!(p.c.facts().ran_out, Some((3, 5)));
}

/// A referência mudou um pouco: as retas são as mesmas, e o que se mediu continua a servir.
#[test]
fn a_new_reference_keeps_what_was_measured() {
    let mut p = Piloto::novo();
    p.volta(2, |_| ()).volta(3, |_| ());
    let antes = p.c.sheets().len();
    assert!(antes >= 5, "{antes}");
    let mut c = detect_corners(&make_lap(2, &track()));
    for k in &mut c {
        k.brake_m -= 12.0;
        k.throttle_m += 9.0;
    }
    p.c.set_track(&c, &c, LEN);
    assert_eq!(p.c.sheets().len(), antes);
    // Já não há a curva 2: as duas retas dela são outra.
    let sem: Vec<Corner> = c
        .iter()
        .filter(|k| k.apex_m < 1_700.0 || k.apex_m > 1_900.0)
        .copied()
        .collect();
    p.c.set_track(&sem, &sem, LEN);
    assert!(p.c.sheets().len() < antes);
    p.volta(4, |_| ());
    // Outra pista: nada serve.
    p.c.set_track(&c, &c, LEN + 500.0);
    assert!(p.c.sheets().is_empty());
}

#[test]
fn a_new_session_starts_from_nothing() {
    let mut p = Piloto::novo();
    p.volta(2, |n| n.store_j = 0.0);
    p.c.new_session();
    assert_eq!(p.c.facts(), EnergyFacts::default());
    assert!(p.c.sheets().is_empty() && p.c.last_lap(3).is_none());
}

/// O que gastou "na última volta" é da que acabou agora, também com uma carga impossível na meta. Sem ela medida, a de
/// antes não serve.
#[test]
fn the_last_lap_is_never_an_older_one() {
    let mut p = Piloto::novo();
    for lap in 2..=4 {
        p.volta(lap, |n| {
            n.deployed_j = f32::from(lap) * 1.0e6;
            n.harvested_j = 1.0e6;
            if lap == 3 {
                n.store_j = 4.4e6;
            }
        });
        assert_eq!(p.c.last_lap(lap + 1), Some((f32::from(lap) * 1.0e6, 1.0e6)));
    }
    assert_eq!(p.c.last_lap(6), None);
    // Mas uma volta sem se saber a carga não é uma meta contada.
    assert_eq!(p.c.facts().lines, 2);
}
