//! As prioridades do stint com o agente todo: numa corrida ouve-se uma curva de cada vez, e só onde o
//! piloto perde tempo de forma repetida. São os cenários de [`super::justo`] e de [`super::mudancas`]
//! (que lá se fazem com o treinador, fora de corrida) e os das regras novas. As regras puras estão nos
//! testes do `priorities.rs`. **Tudo sintético.**

use super::cruzamentos::ESQUERDA;
use super::mudancas::{Cena, Ensaio, cedo};
use super::radio::vermelha;
use super::*;
use drivingai_engineer::priorities::{PASSES_RULE, SHADOW_RULE};
use drivingai_engineer::speech::corrida::VER_PAINEL;
use drivingai_engineer::stint::{REAR_TYRES, SAVE_TYRES};
use drivingai_engineer::{CallTiming, Detail};

const MAIS_TARDE: &str = "A seguir, curva 1: trava 15 metros mais tarde.";
const MAIS_VELOCIDADE: &str = "A seguir, curva 1: leva mais velocidade.";
const TRAVA_ANTES: &str = "A seguir, curva 1: trava 30 metros mais cedo.";
const NUNCA: [u8; 0] = [];

/// O que se faz à cena, e o nome disso.
type Mudanca = (&'static str, fn(&mut Cena));

/// Passa devagar na curva 1.
fn devagar() -> Corners {
    let mut c = TRACK;
    c[0].1 = 70.0;
    c
}

/// Trava tarde demais para a curva 1 e passa lá devagar.
const TARDE_DEMAIS: Corners = [(700.0, 66.0, 2, 70.0), TRACK[1], TRACK[2]];

/// Três voltas boas (a primeira não conta) e as outras com o erro, até à curva 1 da volta `ate`, com
/// `muda` a mexer na cena.
fn corre_ate(ate: u8, erro: &Corners, mut muda: impl FnMut(u8, f32, &mut Cena)) -> Ensaio {
    let mut e = Ensaio::corrida();
    for n in 1..=ate {
        let c = if n <= 3 { &TRACK } else { erro };
        let fim = if n == ate { 1_000.0 } else { LEN + 1.0 };
        e.troco(n, c, 0.0..fim, |d, cena| muda(n, d, cena));
    }
    e
}

/// Sem mais nada, a travagem da curva 1 é prioridade ao fechar a volta 6, e diz-se logo na 7.
fn corre(muda: impl FnMut(u8, f32, &mut Cena)) -> Ensaio {
    corre_ate(7, &cedo(), muda)
}

/// As frases sobre curvas que se ouviram.
fn de_curvas(e: &Ensaio) -> Vec<(u8, &str)> {
    let c = e.falas.iter().filter(|f| f.2.contains("urva "));
    c.map(|f| (f.0, f.2.as_str())).collect()
}

#[test]
fn a_repeated_mistake_is_told_twice_on_the_straight_before_it() {
    // A segunda vez é no fim da volta 7: a reta da curva 1 começa antes da meta.
    let e = corre_ate(10, &cedo(), |_, _, _| ());
    assert_eq!(de_curvas(&e), [(7, MAIS_TARDE), (7, MAIS_TARDE)]);
    // Na reta que acaba na travagem dele, a mais de segundo e meio dela.
    let trava = 700.0 - 150.0;
    for f in e.falas.iter().filter(|f| f.2 == MAIS_TARDE) {
        let falta = (trava - f.1).rem_euclid(LEN);
        assert!((250.0..=600.0).contains(&falta), "{falta} m antes");
    }
}

/// Quem erra cada volta numa curva não ouve conselhos: não há nada que se repita. Só ouve o que a pior lhe
/// custou. Se perguntar onde perde tempo, sabe-se, e é o que ouve; o ecrã diz as outras.
#[test]
fn who_never_repeats_a_mistake_can_ask_where_he_loses_time() {
    const ONDE: &str = "Onde é que estou a perder tempo?";
    const CUSTOU: (u8, &str) = (5, "Curva 1: mais cinco décimas. Passaste devagar.");
    let mais_devagar = |k: usize, kmh: f32| {
        let mut c = TRACK;
        c[k].1 -= kmh;
        c
    };
    let mut e = Ensaio::corrida();
    e.voltas(1..=2, &TRACK);
    assert_eq!(e.p.on_driver_said(ONDE, e.now).unwrap(), VER_PAINEL);
    let ecra = e.p.ultima_resposta().unwrap();
    assert!(ecra.starts_with("Ainda não há voltas"), "{ecra}");
    e.voltas(3..=3, &TRACK);
    for (n, k, kmh) in [(4, 1, 15.0), (5, 0, 25.0), (6, 2, 10.0), (7, 1, 9.0)] {
        e.voltas(n..=n, &mais_devagar(k, kmh));
    }
    e.troco(8, &TRACK, 0.0..300.0, |_, _| ());
    assert_eq!(de_curvas(&e), [CUSTOU], "{:?}", e.falas);
    let r = e.p.on_driver_said(ONDE, e.now).unwrap();
    assert_eq!(r, "Onde perdeste mais tempo foi na curva 1.");
    let ecra = e.p.ultima_resposta().unwrap();
    assert!(
        ecra.contains("curva 1 (") && ecra.contains("curva 2 ("),
        "{ecra}"
    );
    e.troco(8, &TRACK, 300.0..LEN + 1.0, |_, _| ());
    assert_eq!(de_curvas(&e), [CUSTOU, (8, r.as_str())]);
    // Num treino quem compara é o treinador: não há esta conta.
    let mut e = Ensaio::novo(1);
    e.voltas(1..=5, &TRACK);
    assert_eq!(e.p.on_driver_said(ONDE, e.now).unwrap(), VER_PAINEL);
}

/// Uma volta com uma amarela na curva 2, ou preso lá atrás de um carro, não é onde ele perde tempo: a resposta é
/// a curva onde perde um pouco em todas.
#[test]
fn slowing_down_for_a_flag_or_a_car_is_not_where_he_loses_time() {
    let mut dele = TRACK;
    dele[2].1 -= 12.0;
    let mut lenta = dele;
    lenta[1].1 = 90.0;
    let com = |amarela: bool, carro: bool| {
        let mut e = Ensaio::corrida();
        e.cena.zona = 1_600.0 / LEN;
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=4, &dele);
        e.volta(5, &lenta, |d, c| {
            let la = (1_250.0..2_000.0).contains(&d);
            c.amarela = amarela && la;
            c.outro = (carro && la).then_some((12.0, 0.0));
        });
        (e.cena.amarela, e.cena.outro) = (false, None);
        e.voltas(6..=7, &dele);
        e.troco(8, &dele, 0.0..300.0, |_, _| ());
        e.p.on_driver_said("Onde perco tempo?", e.now).unwrap()
    };
    let na = |n: u8| format!("Onde perdeste mais tempo foi na curva {n}.");
    assert_eq!(com(true, false), na(3));
    assert_eq!(com(false, true), na(3));
    // Sozinho e sem bandeira, foi ele.
    assert_eq!(com(false, false), na(2));
}

/// A resposta e o anúncio da meta são a mesma frase: nunca dão curvas diferentes. O que ele perdeu atrás de um
/// carro na curva 3 não faz dela a que se anuncia, se nas passagens limpas perde mais na 1.
#[test]
fn the_answer_and_the_announcement_name_the_same_corner() {
    let mut presa = TRACK;
    presa[2].1 = 40.0;
    let mut anunciou = 0;
    for na_3 in [107.0f32, 109.0, 111.0] {
        for na_1 in [45.0f32, 50.0] {
            for (carro, ma, pergunta) in
                [(true, 5u8, 8u8), (true, 6, 9), (false, 5, 8), (false, 6, 9)]
            {
                let mut erro = TRACK;
                erro[2].1 = na_3;
                let mut muito_ma = erro;
                (muito_ma[0].1, muito_ma[0].3) = (na_1, 70.0);
                let mut e = Ensaio::corrida();
                e.voltas(1..=3, &TRACK);
                for n in 4..=10u8 {
                    let atras = carro && n == 4;
                    let c = match n {
                        _ if atras => presa,
                        _ if n == ma => muito_ma,
                        _ => erro,
                    };
                    let muda = |d: f32, c: &mut Cena| {
                        let la = atras && (2_400.0..3_400.0).contains(&d);
                        c.outro = la.then_some((12.0, 0.0));
                    };
                    let onde = if n == pergunta { 300.0 } else { 0.0 };
                    e.troco(n, &c, 0.0..onde, muda);
                    if n == pergunta {
                        e.p.on_driver_said("Onde perco tempo?", e.now);
                    }
                    e.troco(n, &c, onde..LEN + 1.0, muda);
                }
                let ditas = e.falas.iter().filter(|f| f.2.starts_with("Onde perd"));
                let mut quais: Vec<&str> = ditas.map(|f| f.2.as_str()).collect();
                anunciou += usize::from(quais.len() > 1);
                quais.dedup();
                assert!(
                    quais.len() == 1,
                    "{na_3} {na_1} {carro} {ma} {pergunta}: {:?}",
                    e.falas
                );
            }
        }
    }
    // (Também há corridas em que se anuncia, e não só a resposta.)
    assert!(anunciou > 0);
}

/// Com um erro que se repete, o ecrã de quem pergunta também diz o que fazer; e a curva que ouviu já não lhe é
/// anunciada na meta. O conselho sai na mesma.
#[test]
fn the_answer_says_what_to_do_and_replaces_the_announcement() {
    const ONDE: &str = "Onde perco tempo?";
    let mut e = corre_ate(6, &cedo(), |_, _, _| ());
    e.troco(6, &cedo(), 1_000.0..LEN + 1.0, |_, _| ());
    e.troco(7, &cedo(), 0.0..30.0, |_, _| ());
    e.p.on_driver_said(ONDE, e.now);
    let ecra = e.p.ultima_resposta().unwrap();
    assert!(
        ecra.ends_with(" Curva 1: trava 15 metros mais tarde."),
        "{ecra}"
    );
    // (A primeira curva da volta nunca se anuncia.)
    let mut erro = TRACK;
    erro[2].1 = 100.0;
    let com = |pergunta: bool| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=4, &TRACK);
        e.voltas(5..=6, &erro);
        e.troco(7, &erro, 0.0..300.0, |_, _| ());
        if pergunta {
            e.p.on_driver_said(ONDE, e.now);
        }
        e.troco(7, &erro, 300.0..LEN + 1.0, |_, _| ());
        e.voltas(8..=8, &erro);
        let onde = e.quando("Onde perdeste mais tempo foi na curva 3.");
        (onde, e.quando("A seguir, curva 3: leva mais velocidade."))
    };
    assert_eq!(com(false), (vec![8], vec![8]));
    assert_eq!(com(true), (vec![7], vec![8]));
}

/// O carro já não é o das voltas boas: não se manda travar mais tarde. Nem se pede velocidade com a asa
/// partida.
#[test]
fn a_worse_car_than_in_the_good_laps_is_never_told_to_brake_later() {
    let com = |erro: &Corners, ate: u8, muda: fn(&mut Cena)| {
        let e = corre_ate(ate, erro, |n, _, c| {
            if n > 3 {
                muda(c);
            }
        });
        de_curvas(&e).iter().map(|f| f.0).collect::<Vec<_>>()
    };
    let quase: fn(&mut Cena) = |c| (c.asa, c.desgaste, c.pneu) = (8, 20.0, 20);
    assert_eq!(com(&cedo(), 7, quase), [7], "pouco diferente");
    let piores: [Mudanca; 7] = [
        ("asa", |c| c.asa = 80),
        ("um toque", |c| c.asa = 12),
        ("gastos", |c| c.desgaste = 75.0),
        ("duros", |c| c.composto = 18),
        // Parou de chover, a pista ainda está molhada: o jogo diz tempo seco.
        ("intermédios", |c| (c.tempo, c.composto) = (2, 7)),
        ("travões", |c| c.travoes = 90),
        ("furo", |c| c.pneu = 100),
    ];
    for (nome, muda) in piores {
        assert_eq!(com(&cedo(), 7, muda), NUNCA, "{nome}");
    }
    assert_eq!(com(&devagar(), 8, piores[0].1), NUNCA, "velocidade");
}

/// Voltas boas já com a asa assim servem. Uma em que ela se partiu a meio, não: o resto foi com a asa
/// inteira. "Trava mais tarde" é que nunca, com ela partida.
#[test]
fn good_laps_with_the_same_damage_are_a_fair_target() {
    let partida = |erro: &Corners, volta: u8, onde: f32| {
        let e = corre_ate(8, erro, |n, d, c| {
            if (n, d) >= (volta, onde) {
                c.asa = 80;
            }
        });
        de_curvas(&e).iter().map(|f| f.0).collect::<Vec<_>>()
    };
    assert_eq!(partida(&devagar(), 1, 0.0), [7, 8]);
    for onde in [1_050.0, 3_500.0] {
        assert_eq!(partida(&devagar(), 3, onde), NUNCA, "{onde}");
    }
    assert_eq!(partida(&cedo(), 1, 0.0), NUNCA);
}

/// O carro da volta já se conhece, ou não: um desgaste que o jogo não diz não é igual a nenhum.
#[test]
fn an_unknown_car_is_not_the_same_car() {
    let e = corre(|n, _, c| {
        c.desgaste = if n <= 3 { f32::NAN } else { 75.0 };
    });
    assert_eq!(e.quando(MAIS_TARDE), NUNCA, "{:?}", e.falas);
    let e = corre(|n, _, c| (c.estado, c.asa) = (n > 3, 80));
    assert_eq!(e.quando(MAIS_TARDE), NUNCA, "{:?}", e.falas);
}

/// Atrás de outro carro, a dobrá-lo, com um colado atrás ou lado a lado, trava-se mais cedo de propósito.
#[test]
fn passes_with_another_car_around_do_not_count() {
    let com = |x: f32, z: f32, dobrado: bool| {
        let e = corre(|n, d, c| {
            c.dobrado = dobrado;
            // Lado a lado só um bocado: senão o resto não se dizia por outra razão.
            let la = z == 0.0 || (300.0..720.0).contains(&d);
            c.outro = (n > 3 && la).then_some((x, z));
        });
        if z != 0.0 {
            assert!(!e.quando(ESQUERDA).is_empty(), "{:?}", e.falas);
        }
        e.quando(MAIS_TARDE)
    };
    assert_eq!(com(400.0, 0.0, false), [7], "longe");
    for (x, z, dobrado) in [
        (12.0, 0.0, false),
        (12.0, 0.0, true),
        (-12.0, 0.0, false),
        (-2.0, -2.0, false),
    ] {
        assert_eq!(com(x, z, dobrado), NUNCA, "{x} {z} {dobrado}");
    }
    let e = corre_ate(8, &devagar(), |n, _, c| {
        c.outro = (n > 3).then_some((12.0, 0.0));
    });
    assert_eq!(de_curvas(&e), [], "velocidade");
}

/// Um carro a 1,3 s não muda nada na travagem dele, por mais que os metros encolham quando os dois travam. A
/// menos de um segundo, sim.
#[test]
fn a_car_more_than_a_second_ahead_does_not_spoil_the_pass() {
    // A quantos metros vai um carro que passou `ms` antes pelos mesmos sítios.
    let volta = lap(4, &cedo(), 0, 0).0;
    let volta = volta.iter().filter_map(|p| Some((p.0, dist_of(&p.1)?)));
    let volta: Vec<_> = volta.collect();
    let a_frente = |d: f32, ms: u64| {
        let i = volta.partition_point(|x| x.1 < d);
        let la = volta.partition_point(|x| x.0 < volta[i].0 + ms);
        volta[la].1 - d
    };
    for (ms, dito) in [(1_300, &[7][..]), (700, &[])] {
        let mut perto = 0;
        let e = corre(|n, d, c| {
            // Do princípio da travagem ao fim da curva 1. (Na reta, 1,3 s são mais metros.)
            let la = n > 3 && (400.0..1_000.0).contains(&d);
            c.outro = la.then(|| (a_frente(d, ms), 0.0));
            if ms > 1_000 && c.outro.is_some_and(|o| o.0 < 80.0) {
                perto += 1;
            }
        });
        assert!(ms < 1_000 || perto > 0);
        assert_eq!(e.quando(MAIS_TARDE), dito, "{ms}: {:?}", e.falas);
    }
}

/// É prioridade, mas na hora de o dizer há um carro logo à frente ou logo atrás: fica para a volta
/// seguinte.
#[test]
fn braking_later_is_never_said_with_a_car_close() {
    for x in [12.0, -12.0] {
        let e = corre_ate(9, &cedo(), |n, d, c| {
            c.outro = (n == 7 && d < 1_000.0).then_some((x, 0.0));
        });
        let ditas = e.falas.iter().filter(|f| f.2 == MAIS_TARDE);
        let ditas: Vec<_> = ditas.map(|f| (f.0, f.1 > 1_000.0)).collect();
        assert_eq!(ditas, [(7, true), (8, true)], "{x}: {:?}", e.falas);
    }
}

/// A voz tem frases curtas: cabem na reta mesmo que esperem pela vez.
fn frases_curtas(e: &mut Ensaio) {
    e.p.set_recorded(Recorded::new(|_| true).with_ms(|_| Some(800)));
}

/// O conselho está à espera de vez e alguma coisa muda: já não é para este carro, ou para esta pista.
#[test]
fn advice_waiting_when_something_changes_is_dropped() {
    let espera = |muda: fn(&mut Cena)| {
        let mut e = Ensaio::corrida();
        frases_curtas(&mut e);
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=6, &cedo());
        let agora = e.now;
        e.p.set_conversation_duration(agora, Duration::from_millis(100));
        e.troco(7, &cedo(), 0.0..50.0, |_, _| ());
        assert!(e.p.arbiter.waiting("corner.1"), "{:?}", e.falas);
        let mut ja = false;
        e.troco(7, &cedo(), 50.0..1_000.0, |_, c| {
            if !std::mem::replace(&mut ja, true) {
                muda(c);
            }
        });
        e.quando(MAIS_TARDE).len()
    };
    assert_eq!(espera(|_| ()), 1);
    let coisas: [Mudanca; 8] = [
        ("asa", |c| c.asa = 15),
        ("chuva", |c| c.tempo = 4),
        ("amarela", |c| c.amarela = true),
        ("vermelha", |c| c.ja.push(vermelha())),
        ("Safety Car", |c| c.sc = 1),
        ("boxes", |c| c.boxes = true),
        ("à frente", |c| c.outro = Some((12.0, 0.0))),
        ("ao lado", |c| c.outro = Some((-2.0, -2.0))),
    ];
    for (nome, muda) in coisas {
        assert_eq!(espera(muda), 0, "{nome}");
    }
}

/// O conselho espera pela vez e entretanto ouve-se "poupa os pneus": já não se diz.
#[test]
fn advice_waiting_when_an_order_is_heard_is_dropped() {
    let espera = |antes: &str| {
        let mut e = Ensaio::corrida();
        frases_curtas(&mut e);
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=6, &cedo());
        let m = Message::new(
            "pneus.stint",
            Topic::Tyres,
            Priority::High,
            antes,
            e.now,
            60_000,
        );
        e.p.arbiter.push(m, &DriverPrefs::default());
        e.troco(7, &cedo(), 0.0..100.0, |_, _| ());
        assert_eq!(e.quando(antes), [7], "{:?}", e.falas);
        assert_eq!(e.quando(MAIS_TARDE), NUNCA);
        e.p.arbiter.waiting("corner.1")
    };
    assert!(espera("Uma frase inventada."));
    assert!(!espera(SAVE_TYRES));
}

/// A frase está a ser dita, a asa parte-se e um aviso corta-a: não volta a dizer-se. Nem quando o piloto
/// pede para repetir.
#[test]
fn advice_being_said_when_the_wing_breaks_is_not_said_again() {
    let cortada = |asa: u8| {
        let mut e = Ensaio::corrida();
        frases_curtas(&mut e);
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=6, &cedo());
        e.troco(7, &cedo(), 0.0..1_000.0, |d, c| {
            if d > 5.0 {
                c.asa = asa;
            }
            c.outro = (20.0..40.0).contains(&d).then_some((0.0, -2.0));
        });
        assert_eq!(e.quando(ESQUERDA).len(), 1, "{:?}", e.falas);
        e.quando(MAIS_TARDE).len()
    };
    assert_eq!([0, 12, 80].map(cortada), [2, 1, 1]);
    // À saída da curva, para o piloto poder pedir outra vez.
    let repete = |asa: u8| {
        let mut e = Ensaio::corrida();
        e.p.prefs_mut().race_timing = CallTiming::AfterCorner;
        e.voltas(1..=4, &TRACK);
        e.voltas(5..=7, &devagar());
        let mut pediu = false;
        e.volta(8, &devagar(), |d, c| {
            if d >= 1_300.0 {
                c.asa = asa;
            }
            c.repete = d >= 2_100.0 && !std::mem::replace(&mut pediu, d >= 2_100.0);
        });
        e.quando("Curva 1: leva mais velocidade.").len()
    };
    assert_eq!([repete(0), repete(30)], [2, 1]);
}

/// A curva 1 não melhora: a vez é de outra. São duas por stint; a terceira só depois de uma paragem. E a
/// que nunca se disse conta voltas já deste stint.
#[test]
fn two_corners_a_stint_twice_each() {
    let cedo_na = |k: usize| {
        let mut c = TRACK;
        // (Em ritmo, menos de 200 ms não se diz: na curva 2 é preciso travar ainda mais cedo.)
        c[k].3 = if k == 1 { 17.0 } else { 22.0 };
        c
    };
    let mut e = Ensaio::corrida();
    e.cena.total = 0;
    e.voltas(1..=3, &TRACK);
    e.voltas(4..=8, &cedo_na(0));
    e.voltas(9..=13, &cedo_na(2));
    e.voltas(14..=17, &cedo_na(1));
    e.volta(18, &cedo_na(1), |d, c| c.boxes = d > 3_800.0);
    e.volta(19, &cedo_na(1), |d, c| {
        (c.boxes, c.paragens) = (d < 200.0, 1);
    });
    e.voltas(20..=23, &cedo_na(1));
    e.troco(24, &cedo_na(1), 0.0..1_700.0, |_, _| ());
    let mais_tarde = |n: u8| format!("A seguir, curva {n}: trava 15 metros mais tarde.");
    let ditas: Vec<_> = e.falas.iter().filter(|f| f.2.contains("urva ")).collect();
    let ditas: Vec<_> = ditas.iter().map(|f| (f.0, f.2.clone())).collect();
    assert_eq!(
        ditas,
        [
            (7, mais_tarde(1)),
            (7, mais_tarde(1)),
            (12, mais_tarde(3)),
            (13, mais_tarde(3)),
            // Os mesmos pneus, já noutro stint: da volta 20 à 23.
            (24, "Onde perdeste mais tempo foi na curva 2.".into()),
            (24, mais_tarde(2)),
        ]
    );
    // O que valeram os dois do primeiro stint mede-se em sombra, com as quatro passagens seguintes: em
    // duas ainda travou cedo, e nas outras duas já não.
    let sombra = e.p.take_shadow();
    let sombra = sombra.iter().filter(|l| l.rule == SHADOW_RULE);
    let curvas: Vec<_> = sombra.clone().map(|l| l.corner).collect();
    assert_eq!(curvas, [Some(1), Some(3)]);
    for l in sombra {
        let (antes, depois) = (l.values[0], l.values[1]);
        assert_eq!((antes.0, depois.0), ("antes_ms", "depois_ms"));
        assert!(antes.1 > 250.0 && (depois.1 - antes.1 / 2.0).abs() < 1.0);
    }
}

/// Macios e depois duros: com os duros só se pede o que já se fez com os duros.
#[test]
fn after_a_stop_for_other_tyres_the_old_passes_do_not_count() {
    let mut e = Ensaio::corrida();
    e.voltas(1..=3, &TRACK);
    e.volta(4, &TRACK, |d, c| c.boxes = d > 3_800.0);
    e.volta(5, &TRACK, |d, c| {
        (c.boxes, c.paragens, c.composto) = (d < 200.0, 1, 18);
    });
    e.voltas(6..=10, &cedo());
    assert_eq!(de_curvas(&e), [], "{:?}", e.falas);
    e.voltas(11..=12, &TRACK);
    e.voltas(13..=15, &cedo());
    e.troco(16, &cedo(), 0.0..1_000.0, |_, _| ());
    assert_eq!(e.quando(MAIS_TARDE), [16], "{:?}", e.falas);
}

/// À chuva, o que se fez a seco não conta; nem o contrário. E à chuva nunca se manda travar mais tarde.
#[test]
fn rain_starts_everything_again() {
    let mut e = Ensaio::corrida();
    e.voltas(1..=3, &TRACK);
    e.volta(4, &cedo(), |d, c| c.tempo = if d < 3_300.0 { 0 } else { 3 });
    e.voltas(5..=6, &TRACK);
    e.voltas(7..=10, &cedo());
    assert_eq!(e.p.condition(), Condition::LightRain);
    assert_eq!(e.quando(MAIS_TARDE), NUNCA, "{:?}", e.falas);
    // Com o que se fez a seco era prioridade logo na 8; com o da chuva, só na 12.
    let mut e = Ensaio::corrida();
    e.voltas(1..=3, &TRACK);
    e.volta(4, &TRACK, |d, c| c.tempo = if d < 3_300.0 { 0 } else { 3 });
    e.voltas(5..=9, &devagar());
    assert_eq!(e.quando(MAIS_VELOCIDADE), NUNCA, "{:?}", e.falas);

    // Parou de chover e a pista ainda está molhada.
    let mut e = Ensaio::corrida();
    e.voltas(1..=3, &TRACK);
    e.volta(4, &cedo(), |d, c| {
        c.tempo = if (500.0..3_700.0).contains(&d) { 3 } else { 2 };
    });
    let mut humida = cedo();
    humida[1].1 = 120.0;
    e.voltas(5..=8, &humida);
    assert_eq!(de_curvas(&e), [], "{:?}", e.falas);
    e.voltas(9..=10, &TRACK);
    e.voltas(11..=13, &cedo());
    e.troco(14, &cedo(), 0.0..1_000.0, |_, _| ());
    assert_eq!(e.quando(MAIS_TARDE), [14], "{:?}", e.falas);
}

/// A pista a andar à volta dos 35 °C não faz recomeçar nada.
#[test]
fn a_track_around_35_degrees_changes_nothing() {
    let e = corre(|_, d, c| {
        c.pista_c = if d > 2_000.0 { 35 } else { 34 };
    });
    assert_eq!(e.quando(MAIS_TARDE), [7], "{:?}", e.falas);
}

/// À chuva, com pneus de seco e depois com intermédios: cada um mede-se com os seus.
#[test]
fn intermediates_are_measured_with_intermediates() {
    let mut boa = TRACK;
    boa[1].1 = 145.0;
    let perde = [TARDE_DEMAIS[0], boa[1], boa[2]];
    let mut e = Ensaio::corrida();
    e.volta(1, &TRACK, |d, c| c.tempo = if d < 3_300.0 { 0 } else { 3 });
    e.voltas(2..=2, &TRACK);
    e.volta(3, &TRACK, |d, c| c.boxes = d > 3_800.0);
    e.volta(4, &boa, |d, c| {
        (c.boxes, c.paragens, c.composto) = (d < 200.0, 1, 7);
    });
    e.voltas(5..=6, &boa);
    e.voltas(7..=12, &perde);
    let curvas = de_curvas(&e);
    assert_eq!(curvas, [(10, TRAVA_ANTES), (11, TRAVA_ANTES)]);
}

/// Com amarela no setor da curva abranda-se por obrigação: essas passagens não contam, e enquanto lá
/// estiver não se fala dela.
#[test]
fn a_yellow_flag_at_the_corner() {
    let com = |voltas: std::ops::RangeInclusive<u8>, ate: u8| {
        let e = corre_ate(ate, &cedo(), |n, d, c| {
            c.amarela = voltas.contains(&n) && (200.0..1_200.0).contains(&d);
        });
        assert!(!e.quando("Bandeira amarela no setor um.").is_empty());
        e.quando(MAIS_TARDE)
    };
    assert_eq!(com(4..=7, 7), NUNCA);
    // Só a da volta 5 não conta: fica para a volta seguinte.
    assert_eq!(com(5..=5, 8), [8]);
}

/// Com bandeira vermelha, ou atrás do Safety Car, anda-se devagar: nada conta até recomeçar, e não se
/// fala de curvas.
#[test]
fn a_red_flag_and_a_safety_car() {
    let com = |mostra: fn(&mut Cena), acaba: fn(&mut Cena)| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        let (mut mostrada, mut acabou) = (false, false);
        for n in 4..=9 {
            let fim = if n == 9 { 1_000.0 } else { LEN + 1.0 };
            e.troco(n, &cedo(), 0.0..fim, |d, c| {
                if (n, d) >= (4, 600.0) && !std::mem::replace(&mut mostrada, true) {
                    mostra(c);
                }
                if n == 6 && !std::mem::replace(&mut acabou, true) {
                    acaba(c);
                }
            });
        }
        e.quando(MAIS_TARDE)
    };
    assert_eq!(com(|_| (), |_| ()), [7, 7]);
    // Contam as voltas 6, 7 e 8. As luzes apagam-se outra vez: é corrida.
    let luzes: fn(&mut Cena) = |c| c.ja.push(lights(b"LGOT"));
    assert_eq!(com(|c| c.ja.push(vermelha()), luzes), [9]);
    assert_eq!(com(|c| c.sc = 1, |c| c.sc = 0), [9]);
}

/// Nas boxes e na volta de saída nada conta. O stint é outro: volta a contar-se do princípio, mas o alvo
/// pode ser do anterior, com pneus iguais.
#[test]
fn the_lap_out_of_the_pits_does_not_count() {
    let mut e = Ensaio::corrida();
    e.voltas(1..=3, &TRACK);
    e.voltas(4..=5, &cedo());
    e.volta(6, &cedo(), |d, c| c.boxes = d > 3_800.0);
    e.volta(7, &cedo(), |d, c| {
        (c.boxes, c.paragens) = (d < 200.0, 1);
    });
    e.voltas(8..=11, &cedo());
    e.troco(12, &cedo(), 0.0..1_000.0, |_, _| ());
    // Quatro voltas limpas: da 8 à 11.
    assert_eq!(e.quando(MAIS_TARDE), [12], "{:?}", e.falas);
}

/// Os outros jogos não dizem como está o carro nem onde andam os outros: pedem-se mais passagens e nunca
/// se manda travar mais tarde. O resto diz-se.
#[test]
fn without_the_other_cars_braking_later_is_never_said() {
    let outro_jogo = |erro: &Corners| {
        let mut e = Ensaio::corrida();
        e.p.set_source(Source {
            game: Game::Acc,
            ..Source::default()
        });
        e.cena.estado = false;
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=9, erro);
        e
    };
    let e = outro_jogo(&cedo());
    assert_eq!(de_curvas(&e), [], "{:?}", e.falas);
    // Mais devagar também pode ser a asa partida, e aqui não se sabe.
    let e = outro_jogo(&devagar());
    assert_eq!(de_curvas(&e), [], "{:?}", e.falas);
    let e = outro_jogo(&TARDE_DEMAIS);
    let curvas = de_curvas(&e);
    assert_eq!(curvas, [(8, TRAVA_ANTES), (9, TRAVA_ANTES)]);
}

/// Depois de "Poupa os pneus" não se pede o que os gasta, até haver outros. Passar nas boxes sem parar
/// (uma penalização) não os troca.
#[test]
fn after_saving_the_tyres_nothing_that_wears_them_is_asked() {
    let mut e = Ensaio::corrida();
    e.voltas(1..=2, &TRACK);
    let m = Message::new(
        "pneus.stint",
        Topic::Tyres,
        Priority::Low,
        SAVE_TYRES,
        e.now,
        60_000,
    );
    e.p.arbiter.push(m, &DriverPrefs::default());
    e.voltas(3..=3, &TRACK);
    assert_eq!(e.quando(SAVE_TYRES), [3]);
    e.voltas(4..=7, &cedo());
    assert_eq!(e.quando(MAIS_TARDE), NUNCA, "{:?}", e.falas);
    e.volta(8, &TRACK, |d, c| c.boxes = d > 3_800.0);
    e.volta(9, &TRACK, |d, c| c.boxes = d < 200.0);
    e.voltas(10..=14, &cedo());
    assert_eq!(e.quando(MAIS_TARDE), NUNCA, "{:?}", e.falas);
}

/// Um flashback para a volta anterior não esquece que a curva se fez atrás de outro carro.
#[test]
fn a_flashback_into_the_previous_lap_remembers_who_was_ahead() {
    for atras in [false, true] {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=5, &cedo());
        let (antes_s, antes_last) = (e.volta_s, e.last);
        e.volta(6, &cedo(), |d, c| {
            c.outro = (atras && d < 1_000.0).then_some((12.0, 0.0));
        });
        e.troco(7, &TRACK, 0.0..150.0, |_, _| ());
        (e.volta_s, e.last) = (antes_s, antes_last);
        let antes = e.quando(MAIS_TARDE).len();
        assert_eq!(antes, usize::from(!atras), "{:?}", e.falas);
        e.falas.clear();
        e.troco(6, &cedo(), 3_900.0..LEN + 1.0, |_, _| ());
        e.voltas(7..=7, &cedo());
        // O que se disse antes dele desfez-se: diz-se outra vez.
        let ditas = e.quando(MAIS_TARDE).len();
        assert_eq!(ditas, usize::from(!atras), "{:?}", e.falas);
    }
}

/// Nas duas últimas voltas já não se fala de curvas. Sem se saber quantas são, fala-se na mesma.
#[test]
fn the_last_two_laps_are_quiet() {
    let com = |total: u8| corre(|_, _, c| c.total = total).quando(MAIS_TARDE);
    assert_eq!([com(0), com(9)], [[7], [7]]);
    assert_eq!(com(8), NUNCA);
}

/// Já se mandou parar nesta volta: o conselho para a seguinte era para outros pneus, e não se diz. Se ele
/// não parar, diz-se depois.
#[test]
fn nothing_is_asked_for_the_lap_after_the_stop() {
    let com = |ultima: u8| {
        let mut e = Ensaio::corrida();
        e.cena.janela = (2, ultima);
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=8, &cedo());
        let manda = e.quando("Última volta da janela: para nesta volta.");
        assert_eq!(manda, [ultima], "{:?}", e.falas);
        // A segunda vez diz-se logo no fim da volta, para a seguinte. Aqui não: só já na outra volta.
        let ditas = e.falas.iter().filter(|f| f.2 == MAIS_TARDE);
        ditas.map(|f| (f.0, f.1 > 1_000.0)).collect::<Vec<_>>()
    };
    assert_eq!(com(5), [(7, false), (7, true)]);
    assert_eq!(com(7), [(7, false), (8, false)]);
}

/// "Diz-me à saída" vale para as prioridades: diz-se à saída da curva, para a volta seguinte. "Trava mais
/// tarde" não se diz lá. Fora de corrida fica como estava. (O que uma curva acabou de custar é sempre lá.)
#[test]
fn told_after_the_corner_when_the_driver_asks() {
    let com = |erro: &Corners| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        let (agora, fora) = (e.now, e.p.prefs().timing);
        assert!(
            e.p.on_driver_said("diz-me à saída da curva", agora)
                .is_some()
        );
        assert_eq!(e.p.prefs().race_timing, CallTiming::AfterCorner);
        assert_eq!(e.p.prefs().timing, fora);
        e.voltas(4..=10, erro);
        let ditas = e.falas.iter().filter(|f| f.2.contains("urva 1"));
        let ditas = ditas.map(|f| (f.0, (700.0..1_000.0).contains(&f.1), f.2.clone()));
        ditas.collect::<Vec<_>>()
    };
    let custou = "Curva 1: mais quatro décimas. Passaste devagar.".to_string();
    let frase = "Curva 1: leva mais velocidade.".to_string();
    assert_eq!(
        com(&devagar()),
        [
            (5, true, custou),
            (7, true, frase.clone()),
            (8, true, frase)
        ]
    );
    assert_eq!(com(&cedo()), []);
}

/// À primeira vez diz-se o que a curva custou; quando já se repete, na meta, onde se perdeu mais, e na reta
/// o que fazer. "Só o essencial" só diz o que fazer. Quando ele a faz bem duas vezes seguidas, ouve-o uma
/// vez, à saída.
#[test]
fn from_the_announcement_to_the_praise() {
    let mut erro = TRACK;
    erro[2].1 = 100.0;
    let corre = |detail: Detail| {
        let mut e = Ensaio::corrida();
        e.p.prefs_mut().detail = detail;
        e.voltas(1..=4, &TRACK);
        e.voltas(5..=7, &erro);
        e.voltas(8..=10, &TRACK);
        let ditas = e.falas.iter().filter(|f| f.2.contains("urva "));
        ditas.map(|f| (f.0, f.2.clone())).collect::<Vec<_>>()
    };
    let conselho = (8, "A seguir, curva 3: leva mais velocidade.".to_string());
    let elogio = (9, "Curva 3: muito bem, igual à referência.".to_string());
    let anuncio = (8, "Onde perdeste mais tempo foi na curva 3.".to_string());
    let custou = "Curva 3: mais três décimas. Passaste devagar.";
    assert_eq!(
        corre(Detail::Normal),
        [
            (5, custou.into()),
            anuncio,
            conselho.clone(),
            elogio.clone()
        ]
    );
    assert_eq!(corre(Detail::Minimal), [conselho, elogio]);
}

/// A melhor volta da corrida ainda travou cedo na curva da prioridade: diz-se também isso. Com um carro
/// perto, só o elogio.
#[test]
fn the_best_lap_with_a_braking_priority_open() {
    let mut melhor = cedo();
    melhor[1].1 = 185.0;
    melhor[2].1 = 140.0;
    let com = |perto: bool, boa: &Corners| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=7, &TRACK);
        e.voltas(8..=10, &cedo());
        // Na 11 já ouviu o conselho uma vez.
        e.volta(11, boa, |d, c| {
            c.outro = (perto && d > 3_500.0).then_some((12.0, 0.0));
        });
        e.troco(12, &TRACK, 0.0..2_000.0, |_, _| ());
        assert_eq!(e.quando(MAIS_TARDE).first(), Some(&11), "{:?}", e.falas);
        let ditas = e.falas.iter().filter(|f| f.2.starts_with("Boa volta"));
        ditas.map(|f| f.2.clone()).collect::<Vec<_>>()
    };
    let mas = "Boa volta! Mas ainda há tempo na travagem da curva 1.";
    assert_eq!(com(false, &melhor), [mas]);
    assert_eq!(com(true, &melhor), ["Boa volta!"]);
    // Se nessa volta já não travou cedo, não falta nada.
    melhor[0] = TRACK[0];
    assert_eq!(com(false, &melhor), ["Boa volta!"]);
}

/// O elogio que já diz a curva da prioridade cala o anúncio dela, que ainda espera pelo estado do carro: senão
/// ouvia a mesma curva três vezes na mesma volta, com o conselho.
#[test]
fn the_praise_that_names_the_corner_replaces_the_announcement() {
    // Trava cedo na 3, e na 11 faz as outras duas melhor do que nunca.
    let mut erro = TRACK;
    erro[2].3 = 18.0;
    let mut melhor = erro;
    melhor[0].1 += 8.0;
    melhor[1].1 += 16.0;
    let mut e = Ensaio::corrida();
    e.voltas(1..=8, &TRACK);
    e.voltas(9..=10, &erro);
    e.voltas(11..=11, &melhor);
    e.voltas(12..=12, &[melhor[0], melhor[1], TRACK[2]]);
    let da_3: Vec<_> = e.falas.iter().filter(|f| f.2.contains("curva 3")).collect();
    let da_3: Vec<_> = da_3.iter().map(|f| (f.0, f.2.as_str())).collect();
    assert_eq!(
        da_3,
        [
            (12, "Boa volta! Mas ainda há tempo na travagem da curva 3."),
            (12, "A seguir, curva 3: trava 15 metros mais tarde."),
        ]
    );
}

/// Um aviso sai no mesmo sítio com e sem um conselho a tocar: corta-o. E com um carro lento ou parado mais
/// à frente não se manda travar mais tarde, nem depois do aviso.
#[test]
fn advice_never_delays_a_warning() {
    // Na volta 7 passa-se alguma coisa aos `onde` metros. Só com o vício de antes há conselho.
    let sai = |vicio: &Corners, texto: &str, onde: f32, muda: fn(&mut Cena)| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=6, vicio);
        e.troco(7, &cedo(), 0.0..1_000.0, |d, c| {
            if d >= onde {
                muda(c);
            }
        });
        let ditas = e.falas.iter().filter(|f| f.0 == 7);
        let ditas: Vec<_> = ditas.map(|f| (f.1, f.2.clone())).collect();
        let aviso = ditas.iter().find(|f| f.1 == texto);
        let aviso = aviso.unwrap_or_else(|| panic!("{ditas:?}")).0;
        let conselho = ditas.iter().filter(|f| f.1 == MAIS_TARDE);
        (aviso, conselho.map(|f| f.0).collect::<Vec<_>>())
    };
    let lento: fn(&mut Cena) = |c| (c.outro, c.outro_ms) = (Some((330.0, 0.0)), 25.0);
    let casos: [Mudanca; 2] = [
        ("Carro lento à frente.", lento),
        ("Começa a chover.", |c| c.tempo = 3),
    ];
    for (texto, muda) in casos {
        let (com, conselhos) = sai(&cedo(), texto, 20.0, muda);
        let (sem, nenhum) = sai(&TRACK, texto, 20.0, muda);
        // (O pacote da sessão, que diz que chove, vem de meio em meio segundo: 42 m.)
        assert!(
            (com - sem).abs() < 42.0 && nenhum.is_empty(),
            "{texto} {com} {sem}"
        );
        assert!(
            com < 60.0 && conselhos.len() == 1 && conselhos[0] < com,
            "{texto} {conselhos:?}"
        );
    }
    // O aviso já se ouviu na volta 6 e o carro continua lá: o conselho nem começa.
    for (ms, dito) in [(25.0, 0), (80.0, 1)] {
        let e = corre(|n, d, c| {
            c.outro_ms = ms;
            c.outro = ((n, d) >= (6, 3_700.0)).then_some((330.0, 0.0));
        });
        let lentos = e.quando("Carro lento à frente.");
        assert_eq!(lentos, [6][..1 - dito], "{:?}", e.falas);
        assert_eq!(e.quando(MAIS_TARDE).len(), dito, "{:?}", e.falas);
    }
}

/// Uma frase que pode esperar, entregue a `d` metros da volta `n`: onde se começa a dizer nessa volta.
fn onde_sai(e: &mut Ensaio, n: u8, c: &Corners, d: f32) -> Option<f32> {
    const FRASE: &str = "Uma frase inventada.";
    e.p.set_recorded(Recorded::new(|_| true).with_ms(|_| Some(1_900)));
    e.troco(n, c, 0.0..d, |_, _| ());
    let m = Message::new("x", Topic::Fuel, Priority::Low, FRASE, e.now, 60_000);
    e.p.arbiter.push(m, &DriverPrefs::default());
    e.troco(n, c, d..LEN + 1.0, |_, _| ());
    let dita = e.falas.iter().find(|f| f.2 == FRASE)?;
    assert_eq!(dita.0, n);
    Some(dita.1)
}

/// Começou a chover e ainda não há volta de referência à chuva: o que pode esperar cala-se nas travagens
/// de antes, e com mais folga.
#[test]
fn when_the_rain_starts_it_still_keeps_quiet_in_the_braking_zones() {
    let com = |tempo: u8, d: f32| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        e.volta(4, &TRACK, |d, c| {
            c.tempo = if d < 3_300.0 { 0 } else { tempo }
        });
        assert_eq!(e.p.coach.reference().is_none(), tempo == 3);
        onde_sai(&mut e, 5, &TRACK, d).expect("sai nessa volta")
    };
    for d in [450.0, 640.0, 1_700.0] {
        let (seco, chuva) = (com(0, d), com(3, d));
        assert!(
            seco > d + 50.0 && (chuva - seco).abs() < 5.0,
            "{d}: {seco} {chuva}"
        );
    }
    // Longe da curva 2 cabe; mais perto já só cabe a seco.
    assert!(com(0, 1_200.0) < 1_210.0 && com(3, 1_200.0) < 1_210.0);
    assert!(com(0, 1_540.0) < 1_550.0 && com(3, 1_540.0) > 1_800.0);
}

/// Ele trava antes da referência: o que pode esperar acaba antes de ele travar, não antes de ela o fazer.
#[test]
fn a_phrase_that_can_wait_ends_before_his_own_braking() {
    // Trava aos 556 m; a referência, aos 621 m. A frase leva 158 m a dizer.
    let trava = 556.0;
    for d in [300.0, 380.0, 420.0, 435.0] {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=5, &cedo());
        let onde = onde_sai(&mut e, 6, &cedo(), d).expect("sai nessa volta");
        assert!(onde + 158.0 < trava || onde > 700.0, "{d}: {onde}");
    }
}

/// A última volta em que a pista ainda está a mudar também não conta, por ser ela a acabar com isso.
#[test]
fn the_last_lap_of_a_changing_track_does_not_count() {
    // Mais de 1 % mais lentas do que a primeira volta inteira à chuva.
    let mut boa = TRACK;
    boa[1].1 = 110.0;
    let erro = [TARDE_DEMAIS[0], boa[1], boa[2]];
    // A pista muda até à volta 7. Só depois é que uma passagem boa serve de alvo.
    let com = |boas: u8| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        e.volta(4, &TRACK, |d, c| c.tempo = if d < 3_300.0 { 0 } else { 3 });
        e.voltas(5..=5, &TRACK);
        e.voltas(6..=boas, &boa);
        e.voltas(boas + 1..=boas + 4, &erro);
        e.quando(TRAVA_ANTES)
    };
    assert_eq!(com(7), NUNCA);
    assert_eq!([com(8), com(9)], [[12], [13]]);
}

/// O jogo anulou a volta: o que ele fez nela não se elogia, e um conselho não se repete por causa dela.
#[test]
fn a_voided_lap_is_not_judged() {
    let mut erro = TRACK;
    erro[2].1 = 100.0;
    const IGUAL: &str = "Curva 3: muito bem, igual à referência.";
    const CONSELHO: &str = "A seguir, curva 3: leva mais velocidade.";
    // As voltas 8 e 9 vêm anuladas a partir daqui.
    let com = |desde: f32, na_8: &Corners| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=4, &TRACK);
        e.voltas(5..=7, &erro);
        for (n, c) in [(8, na_8), (9, &TRACK), (10, &TRACK), (11, &TRACK)] {
            e.volta(n, c, |d, cena| cena.anulada = n < 10 && d >= desde);
        }
        (e.quando(IGUAL), e.quando(CONSELHO))
    };
    assert_eq!(com(LEN * 2.0, &TRACK), (vec![9], vec![8]));
    for desde in [500.0, 3_400.0] {
        assert_eq!(com(desde, &TRACK), (vec![11], vec![8]), "{desde}");
        assert_eq!(com(desde, &erro), (vec![11], vec![8]), "{desde}");
    }
    assert_eq!(com(LEN * 2.0, &erro).1, [8, 9]);
    // Boa na 8, e na 9, anulada antes da curva: à saída dela ainda não se elogia. E a segunda vez de um
    // conselho, no fim da volta em que a curva 1 correu mal, não sai por causa de uma volta anulada.
    let mut e = Ensaio::corrida();
    e.voltas(1..=4, &TRACK);
    e.voltas(5..=7, &erro);
    e.voltas(8..=8, &TRACK);
    e.volta(9, &TRACK, |d, c| c.anulada = d >= 500.0);
    assert_eq!(e.quando(IGUAL), NUNCA, "{:?}", e.falas);
    let e = corre_ate(8, &cedo(), |n, d, c| c.anulada = n == 7 && d >= 100.0);
    assert_eq!(e.quando(MAIS_TARDE), [7], "{:?}", e.falas);
}

/// O anúncio que se ouve em cima da meta conta como dito, mesmo que o jogo ainda não tenha dado os metros
/// da volta nova.
#[test]
fn an_announcement_on_the_line_is_not_said_again() {
    let mut erro = TRACK;
    erro[2].3 = 22.0;
    let com = |atrasada: bool| {
        let mut e = Ensaio::corrida();
        e.cena.meta_atrasada = atrasada;
        e.voltas(1..=3, &TRACK);
        // Com um carro perto na reta antes dela, o conselho fica por dizer.
        for n in 4..=9 {
            e.volta(n, &erro, |d, c| {
                c.outro = (n > 6 && (2_000.0..2_950.0).contains(&d)).then_some((12.0, 0.0));
            });
        }
        e.quando("Onde perdeste mais tempo foi na curva 3.")
    };
    assert_eq!(com(false), com(true));
    assert_eq!(com(true).len(), 1);
}

/// Entrou nas boxes e voltou atrás com um flashback para antes da entrada: não foi uma paragem, e o stint
/// é o mesmo.
#[test]
fn a_flashback_out_of_the_pits_is_not_a_stop() {
    let com = |boxes: bool| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=5, &cedo());
        e.troco(6, &cedo(), 0.0..3_900.0, |d, c| {
            c.boxes = boxes && d > 3_800.0
        });
        e.cena.boxes = false;
        e.troco(6, &cedo(), 3_000.0..LEN + 1.0, |_, _| ());

        e.voltas(7..=11, &cedo());
        e.quando(MAIS_TARDE)
    };
    assert_eq!(com(false), [7, 7]);
    // (A volta 6 fica marcada como volta de boxes e não conta.)
    assert_eq!(com(true), [8, 8]);
}

/// "Boa volta! Mas ainda há tempo na travagem da curva 1." também é um pedido: segue as regras dos
/// conselhos. Quando já não se pode pedir, fica só "Boa volta!".
#[test]
fn the_best_lap_only_asks_for_what_can_still_be_asked() {
    let mut melhor = cedo();
    melhor[1].1 = 185.0;
    melhor[2].1 = 140.0;
    let com = |total: u8, muda: fn(&mut Ensaio), depois: fn(f32, &mut Cena)| {
        let mut e = Ensaio::corrida();
        e.cena.total = total;
        e.voltas(1..=7, &TRACK);
        e.voltas(8..=10, &cedo());
        muda(&mut e);
        e.voltas(11..=11, &melhor);
        // As outras duas continuam bem: nenhuma acabou de custar tempo.
        e.volta(12, &[TRACK[0], melhor[1], melhor[2]], depois);
        let ditas = e.falas.iter().filter(|f| f.2.starts_with("Boa volta"));
        ditas.map(|f| (f.0, f.2.clone())).collect::<Vec<_>>()
    };
    let mas = "Boa volta! Mas ainda há tempo na travagem da curva 1.".to_string();
    let boa = "Boa volta!".to_string();
    let nada: fn(&mut Ensaio) = |_| ();
    assert_eq!(com(20, nada, |_, _| ()), [(12, mas.clone())]);
    // Na 11 ouviu-se "Poupa os pneus".
    let poupa: fn(&mut Ensaio) = |e| {
        let m = Message::new(
            "pneus.stint",
            Topic::Tyres,
            Priority::High,
            SAVE_TYRES,
            e.now,
            60_000,
        );
        e.p.arbiter.push(m, &DriverPrefs::default());
    };
    assert_eq!(com(20, poupa, |_, _| ()), [(12, boa.clone())]);
    // Só falta mais uma volta.
    assert_eq!(com(14, nada, |_, _| ()), [(12, mas.clone())]);
    assert_eq!(com(13, nada, |_, _| ()), [(12, boa.clone())]);
    // Está à espera da vez e sai o Safety Car, ou há amarela.
    let sc = com(20, nada, |_, c| c.sc = 1);
    assert_eq!(sc, [(12, boa.clone())]);
    let amarela = com(20, nada, |d, c| c.amarela = d < 1_000.0);
    assert_eq!(amarela, [(12, boa.clone())]);
    // Já a ouviu inteira; o piloto pede "repete" sozinho, ou com um carro colado atrás.
    let pede = |d: f32, c: &mut Cena| c.repete = (2_000.0..2_020.0).contains(&d);
    let outra = com(20, nada, pede);
    assert_eq!(outra.last(), Some(&(12, mas.clone())), "{outra:?}");
    assert!(outra.len() > 1, "{outra:?}");
    let outra = com(20, nada, |d, c| {
        c.outro = (d > 1_500.0).then_some((-12.0, 0.0));
        c.repete = (2_000.0..2_020.0).contains(&d);
    });
    assert_eq!(outra.last(), Some(&(12, boa)), "{outra:?}");
}

/// Está a molhar-se a pista: volta a volta, o piloto passa mais devagar e trava com menos força, sem
/// nenhum erro. Não se lhe pede velocidade nem outra mudança.
#[test]
fn a_track_that_keeps_getting_wetter_is_not_his_mistake() {
    for x in [[0.02, 0.012, 0.012], [0.015, 0.011, 0.024]] {
        let mut e = Ensaio::corrida();
        e.voltas(1..=1, &TRACK);
        e.volta(2, &TRACK, |d, c| c.tempo = if d < 500.0 { 0 } else { 3 });
        for n in 3..=16u8 {
            let mut c = TRACK;
            for (curva, x) in c.iter_mut().zip(x) {
                curva.1 *= 1.0 - x * f32::from(n.min(12) - 2);
                curva.3 *= 1.0 - 0.02 * f32::from(n - 2);
            }
            e.voltas(n..=n, &c);
        }
        assert_eq!(de_curvas(&e), [], "{x:?}");
    }
}

/// Pediu-se para travar mais tarde e ele fê-lo, mas passa lá devagar por outra razão: não se pede outra
/// vez o que já fez.
#[test]
fn what_he_already_did_is_not_asked_again() {
    let mut e = corre_ate(6, &cedo(), |_, _, _| ());
    e.troco(6, &cedo(), 1_000.0..LEN + 1.0, |_, _| ());
    // Trava no sítio das voltas boas e passa a 70 km/h.
    let mut fez = TRACK;
    (fez[0].1, fez[0].3) = (70.0, 41.6);
    e.voltas(7..=10, &fez);
    assert_eq!(e.quando(MAIS_TARDE), [7], "{:?}", e.falas);
}

/// Trava tarde demais e, por isso, passa devagar: o que se diz é a travagem, nunca "leva mais
/// velocidade" nem outra mudança.
#[test]
fn braking_too_late_is_never_called_slow() {
    for (v, trava) in [(76.0, 46.0), (76.0, 50.0), (70.0, 50.0), (66.0, 70.0)] {
        let mut erro = TRACK;
        (erro[0].1, erro[0].3) = (v, trava);
        let e = corre_ate(12, &erro, |_, _, _| ());
        let outra = |f: &(u8, &str)| f.1.contains("velocidade") || f.1.contains(" em ");
        assert!(!de_curvas(&e).iter().any(outra), "{:?}", e.falas);
    }
}

/// Passava devagar e ouviu "leva mais velocidade". A partir daí trava tarde demais, e é por isso que passa
/// devagar: não se lhe pede outra vez mais velocidade, nem à saída da curva em que isso aconteceu.
#[test]
fn braking_too_late_after_the_tip_does_not_repeat_it() {
    let com = |quando: CallTiming, voltas: &[Corners]| {
        let mut e = Ensaio::corrida();
        e.p.prefs_mut().race_timing = quando;
        e.voltas(1..=3, &TRACK);
        e.voltas(4..=6, &devagar());
        for (n, c) in (7..).zip(voltas) {
            e.voltas(n..=n, c);
        }
        let ditas = e
            .falas
            .iter()
            .filter(|f| f.2.contains("leva mais velocidade"));
        ditas.map(|f| f.0).collect::<Vec<_>>()
    };
    use CallTiming::{AfterCorner, BeforeCorner};
    assert_eq!(com(BeforeCorner, &[devagar(); 3]), [7, 8]);
    assert_eq!(com(BeforeCorner, &[TARDE_DEMAIS; 6]), [7]);
    assert_eq!(com(AfterCorner, &[devagar(); 3]), [7, 8]);
    let depois = [devagar(), TARDE_DEMAIS, TARDE_DEMAIS, TARDE_DEMAIS];
    assert_eq!(com(AfterCorner, &depois), [7]);
    // Ainda não ouviu nada e travou tarde agora mesmo: à saída, "mais velocidade" era falso.
    assert_eq!(com(AfterCorner, &[TARDE_DEMAIS; 4]), NUNCA);
}

/// Com amarela conta o sítio da curva do conselho, também quando aparece uma que ainda não tinha número.
#[test]
fn a_yellow_flag_counts_by_place_and_not_by_number() {
    // A primeira volta não trava na primeira curva: a dos 1 800 m é a 1 toda a sessão, e a que aparece
    // depois fica sem número.
    let mut primeira = TRACK;
    (primeira[0].1, primeira[1].1, primeira[2].1) = (299.0, 80.0, 70.0);
    let mut erro = TRACK;
    erro[1].1 = 120.0;
    let fica = |zona: f32| {
        let mut e = Ensaio::corrida();
        e.voltas(1..=1, &primeira);
        e.voltas(2..=4, &TRACK);
        e.voltas(5..=8, &erro);
        let um = e.p.coach.corners().iter().find(|c| c.number == 1);
        assert!(um.is_some_and(|c| (c.apex_m - 1_800.0).abs() < 50.0));
        // O conselho da dos 1 800 m espera pela vez.
        e.troco(9, &erro, 0.0..1_000.0, |_, _| ());
        let agora = e.now;
        e.p.set_conversation_duration(agora, Duration::from_secs(20));
        e.troco(9, &erro, 1_000.0..1_200.0, |_, _| ());
        assert!(e.p.arbiter.waiting("corner.1"), "{:?}", e.falas);
        (e.cena.zona, e.cena.amarela) = (zona, true);
        e.troco(9, &erro, 1_200.0..1_280.0, |_, _| ());
        e.p.arbiter.waiting("corner.1")
    };
    assert!(fica(0.05), "a amarela é na outra");
    assert!(!fica(0.4));
}

/// Uma corrida com uma paragem a sério: depois de "Poupa os pneus" o mesmo erro repete-se e ninguém o
/// diz; com pneus novos o conselho volta a sair.
#[test]
fn saving_the_tyres_ends_with_the_stop() {
    for ordem in [SAVE_TYRES, REAR_TYRES] {
        let mut e = Ensaio::corrida();
        e.voltas(1..=3, &TRACK);
        let m = Message::new(
            "pneus.stint",
            Topic::Tyres,
            Priority::Low,
            ordem,
            e.now,
            60_000,
        );
        e.p.arbiter.push(m, &DriverPrefs::default());
        e.voltas(4..=9, &cedo());
        assert_eq!(e.quando(ordem), [4], "{:?}", e.falas);
        assert_eq!(de_curvas(&e), [], "{ordem}");
        e.volta(10, &cedo(), |d, c| c.boxes = d > 3_800.0);
        e.volta(11, &cedo(), |d, c| {
            (c.boxes, c.paragens, c.desgaste) = (d < 200.0, 1, 5.0);
        });
        // Quatro voltas limpas deste stint: da 12 à 15.
        e.voltas(12..=15, &cedo());
        e.troco(16, &cedo(), 0.0..1_000.0, |_, _| ());
        assert_eq!(de_curvas(&e), [(16, MAIS_TARDE)], "{ordem}");
    }
}

/// "Repete" em treino e em qualificação é o mesmo texto outra vez, também com um carro à frente: foi o
/// piloto que pediu. Em corrida, "mais tarde" não se diz com um carro colado.
#[test]
fn out_of_a_race_repeat_says_the_same_words() {
    const FORA: &str = "Curva 1: trava 15 metros mais tarde.";
    let com = |tipo: u8, carro: bool| {
        let mut e = Ensaio::novo(tipo);
        if tipo == 15 {
            e = corre_ate(6, &cedo(), |_, _, _| ());
            e.troco(6, &cedo(), 1_000.0..LEN + 1.0, |_, _| ());
        } else {
            e.voltas(1..=1, &TRACK);
        }
        let n = if tipo == 15 { 7 } else { 2 };
        let mut pediu = false;
        // Já passou a curva 1; o carro aparece, e ele pede.
        e.troco(n, &cedo(), 0.0..2_600.0, |d, c| {
            c.outro = (carro && d > 1_300.0).then_some((12.0, 0.0));
            c.repete = d >= 2_000.0 && !std::mem::replace(&mut pediu, d >= 2_000.0);
        });
        let depois = e.falas.iter().filter(|f| f.1 >= 2_000.0 && f.0 == n);
        (
            e.quando(FORA).len() + e.quando(MAIS_TARDE).len(),
            depois.map(|f| f.2.clone()).collect::<Vec<_>>(),
        )
    };
    for tipo in [1, 5] {
        for carro in [false, true] {
            assert_eq!(com(tipo, carro), (2, vec![FORA.into()]), "{tipo} {carro}");
        }
    }
    // (Em corrida a curva já passou: sem "A seguir".)
    assert_eq!(com(15, false), (2, vec![FORA.into()]));
    assert_eq!(com(15, true), (1, vec![]));
}

/// Uma linha por volta diz porque é que as passagens não contaram. Não se ouve nada de novo.
#[test]
fn every_lap_says_why_its_passes_did_not_count() {
    let linhas = |e: &mut Ensaio| {
        let mut l = e.p.take_shadow();
        l.retain(|l| l.rule == PASSES_RULE);
        assert!(l.iter().all(|l| l.would_say.is_empty()));
        assert_eq!(de_curvas(e), []);
        let so = l.into_iter().map(|mut l| {
            l.values.retain(|v| v.1 != 0.0);
            (l.lap, l.values)
        });
        so.collect::<Vec<_>>()
    };
    let mut e = Ensaio::corrida();
    e.voltas(1..=2, &TRACK);
    // Um carro à frente só na curva 2.
    e.volta(3, &TRACK, |d, c| {
        c.outro = (1_500.0..2_000.0).contains(&d).then_some((12.0, 0.0));
    });
    e.volta(4, &TRACK, |d, c| c.anulada = d >= 500.0);
    e.troco(5, &TRACK, 0.0..100.0, |_, c| c.anulada = false);
    let (tres, todas) = (("curvas", 3.0), ("contaram", 3.0));
    let esperadas = [
        (1, vec![tres, ("volta_a_parte", 3.0)]),
        (2, vec![tres, todas]),
        (3, vec![tres, ("contaram", 2.0), ("carro_frente", 1.0)]),
        (4, vec![tres, ("anulada", 3.0)]),
    ];
    assert_eq!(linhas(&mut e), esperadas);
    // Duas anuladas seguidas, a primeira só a partir de uma curva: a segunda é anulada, e não uma volta à
    // parte.
    let mut e = Ensaio::corrida();
    e.voltas(1..=2, &TRACK);
    e.volta(3, &TRACK, |d, c| c.anulada = d >= 2_500.0);
    e.voltas(4..=4, &TRACK);
    e.troco(5, &TRACK, 0.0..100.0, |_, c| c.anulada = false);
    let anulada = |n: u8| (n, vec![tres, ("anulada", 3.0)]);
    assert_eq!(linhas(&mut e)[2..], [anulada(3), anulada(4)]);
    // Um jogo que não diz como está o carro.
    let mut e = Ensaio::corrida();
    e.cena.estado = false;
    e.voltas(1..=2, &TRACK);
    e.troco(3, &TRACK, 0.0..100.0, |_, _| ());
    let sem = ("sem_estado_do_carro", 1.0);
    assert_eq!(linhas(&mut e)[1], (2, vec![tres, todas, sem]));
}
