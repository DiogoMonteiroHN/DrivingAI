//! O que uma curva acabou de custar ([`Priorities::slip`]). **Tudo inventado**, na pista dos outros testes.

use super::*;

/// Os erros de uma volta: a curva, o que fez mal, e quanto lhe custou (ms) antes e depois do ponto mais
/// lento.
type Custo = (u8, Erro, f32, f32);

const TARDE: Custo = (8, Tarde(30.0), 150.0, 180.0);
const CEDO: Custo = (8, Cedo(40.0), 250.0, 80.0);
const DEVAGAR: Custo = (8, Devagar(10.0), 150.0, 180.0);
const ACELERA: Custo = (8, Acelera(40.0), 60.0, 270.0);

/// Acrescenta tempo aos poucos entre estes metros.
fn atrasa(l: &Lap, de: f32, ate: f32, ms: f32) -> Lap {
    let mut s = l.samples().to_vec();
    for x in &mut s {
        let parte = ((x.distance_m - de) / (ate - de)).clamp(0.0, 1.0);
        x.time_ms = x.time_ms.saturating_add_signed((parte * ms) as i32);
    }
    Lap::new(
        l.number,
        l.time_ms.saturating_add_signed(ms as i32),
        true,
        LEN,
        s,
    )
}

fn volta_que_custa(n: u8, erros: &[Custo]) -> Lap {
    let sem_custo: Vec<_> = erros.iter().map(|e| (e.0, e.1, 0.0)).collect();
    erros.iter().fold(volta(n, &sem_custo), |l, e| {
        let a = onde(e.0);
        atrasa(&atrasa(&l, a - 70.0, a, e.2), a, a + 60.0, e.3)
    })
}

impl Corrida {
    /// Tantas voltas sem erros, já a dizer o que cada curva custa.
    fn que_passa(limpas: usize) -> Self {
        let mut c = Self::nova();
        c.passa = true;
        c.mais(&[], limpas);
        c
    }

    fn custa(&mut self, erros: &[Custo]) {
        let l = volta_que_custa(self.n, erros);
        self.faz(&l);
    }

    fn faz(&mut self, l: &Lap) {
        self.troco(l, 0.0..LEN);
        self.fecha(l);
    }

    /// O que se disse das passagens: a volta e a frase.
    fn custos(&self) -> Vec<(u8, String)> {
        let frase = |p: &(u8, f32, Slip)| (p.0, slip_text(&p.2));
        self.passagens.iter().map(frase).collect()
    }

    /// As causas que se disseram.
    fn causas(&self) -> Vec<Slipped> {
        self.passagens.iter().filter_map(|p| p.2.why).collect()
    }

    /// As voltas em que se falou de uma passagem.
    fn voltas(&self) -> Vec<u8> {
        self.passagens.iter().map(|p| p.0).collect()
    }

    fn troco_da_8(&self) -> (f32, f32) {
        let s = self.p.sites.iter().find(|s| near(s.place.apex_m, onde(8)));
        s.expect("a curva 8").place.window_m
    }
}

fn chove(c: &mut Corrida) {
    c.coach.set_condition(Condition::LightRain);
}

/// Três voltas limpas e uma com estes erros.
fn depois_de_tres(erros: &[Custo]) -> Vec<(u8, String)> {
    let mut c = Corrida::que_passa(3);
    c.custa(erros);
    c.custos()
}

/// Um erro solto, que nunca chegava a prioridade: diz-se uma vez, logo à saída da curva, com o que custou
/// e porquê.
#[test]
fn a_pass_that_cost_a_lot_is_said_once_with_its_reason() {
    for (erro, causa, tema) in [
        (TARDE, "Travaste tarde.", Topic::Braking),
        (CEDO, "Travaste cedo.", Topic::Braking),
        (DEVAGAR, "Passaste devagar.", Topic::CornerSpeed),
        (ACELERA, "Aceleraste tarde.", Topic::Throttle),
    ] {
        let mut c = Corrida::que_passa(3);
        c.custa(&[erro]);
        c.mais(&[], 3);
        assert_eq!(
            c.custos(),
            [(4, format!("Curva 8: mais três décimas. {causa}"))]
        );
        let (_, d, s) = c.passagens[0];
        assert_eq!((s.lap, s.topic()), (4, tema));
        assert_eq!((s.from_m, s.end_m), c.troco_da_8());
        assert!((s.end_m..s.end_m + 60.0).contains(&d), "{d} {s:?}");
        c.confere(&[]);
    }
}

/// Pouco tempo não se diz, e tempo de mais já não foi um erro de condução normal.
#[test]
fn a_small_loss_is_quiet() {
    let com = |custa: f32| depois_de_tres(&[(8, Tarde(30.0), custa / 2.0, custa / 2.0)]);
    assert_eq!(com(197.0), []);
    assert_eq!(com(1_004.0), []);
    let frase = |t: &str| [(4, format!("Curva 8: mais {t} décimas. Travaste tarde."))];
    assert_eq!(com(210.0), frase("duas"));
    assert_eq!(com(390.0), frase("três"));
    assert_eq!(com(990.0), frase("nove"));
}

/// Pneus gastos ou depósito cheio: o que se perde em todas não se culpa numa.
#[test]
fn what_every_corner_loses_is_not_a_slip() {
    let todas = |a_mais: f32| {
        let mut e = NUMEROS.map(|n| (n, Nada, 75.0, 75.0));
        e[3] = (8, Tarde(30.0), 75.0 + a_mais / 2.0, 75.0 + a_mais / 2.0);
        e
    };
    // A 8 perdeu 330 ms, mas 150 são de todas.
    assert_eq!(depois_de_tres(&todas(180.0)), []);
    let frase = "Curva 8: mais três décimas. Travaste tarde.";
    assert_eq!(depois_de_tres(&todas(330.0)), [(4, frase.into())]);
    // Nas primeiras curvas da volta ainda só se sabe o que se perdeu na anterior.
    let mut c = Corrida::que_passa(3);
    c.custa(&NUMEROS.map(|n| (n, Nada, 75.0, 75.0)));
    let mut e = NUMEROS.map(|n| (n, Nada, 75.0, 75.0));
    e[0] = (2, Tarde(30.0), 165.0, 165.0);
    c.custa(&e);
    assert_eq!(c.custos(), []);
    // Na volta anterior perdeu-se em todas, e nesta não: conta a maior das duas.
    let mut c = Corrida::que_passa(3);
    c.custa(&NUMEROS.map(|n| (n, Nada, 75.0, 75.0)));
    c.custa(&[TARDE]);
    assert_eq!(c.custos(), []);
    // Com duas curvas feitas nesta volta ainda não se sabe o que se perde em todas; com três já.
    let na = |curva: u8| {
        let antes = NUMEROS.into_iter().take_while(|n| *n != curva);
        let mut e: Vec<Custo> = antes.map(|n| (n, Nada, 75.0, 75.0)).collect();
        e.push((curva, Tarde(30.0), 165.0, 165.0));
        depois_de_tres(&e).len()
    };
    assert_eq!([na(5), na(8)], [1, 0]);
}

/// Uma passagem com sorte não aumenta o que se diz: conta-se contra o meio das duas melhores.
#[test]
fn the_time_said_is_against_the_middle_of_the_two_best() {
    let mut c = Corrida::que_passa(1);
    c.custa(&[(8, Nada, -100.0, -100.0)]);
    c.mais(&[], 2);
    // 480 ms contra a melhor, 280 contra as outras: ao meio são 380.
    c.custa(&[(8, Tarde(30.0), 140.0, 140.0)]);
    let frase = "Curva 8: mais três décimas. Travaste tarde.";
    assert_eq!(c.custos(), [(5, frase.into())]);
    assert!(
        (c.passagens[0].2.said_ms - 380.0).abs() < 2.0,
        "{:?}",
        c.passagens
    );
    // Pior do que a passagem com sorte, mas igual às outras: não custou nada.
    let mut c = Corrida::que_passa(1);
    c.custa(&[(8, Nada, -150.0, -150.0)]);
    c.mais(&[], 2);
    c.custa(&[(8, Tarde(30.0), 5.0, 5.0)]);
    let ditas = c.custos();
    assert_eq!(
        ditas,
        [(5, "Curva 8: mais uma décima. Travaste tarde.".into())]
    );
    // Só foi pior do que a da sorte: é o que ele costuma fazer, ou melhor. Não se diz nada.
    let mut c = Corrida::que_passa(1);
    c.custa(&[(8, Nada, -150.0, -150.0)]);
    c.mais(&[], 2);
    c.custa(&[(8, Tarde(30.0), -5.0, -5.0)]);
    assert_eq!(c.custos(), []);
}

/// Contra a que teve sorte perdeu duas décimas, sem o que se perde em todas; ao meio das duas melhores não
/// chega a uma. Menos do que uma décima não se diz.
#[test]
fn less_than_a_tenth_is_not_said() {
    let com = |perdeu: f32| {
        let mut c = Corrida::que_passa(1);
        c.custa(&[(8, Nada, -175.0, -175.0)]);
        c.mais(&[], 2);
        let mut e = NUMEROS.map(|n| (n, Nada, 75.0, 75.0));
        e[3] = (8, Tarde(30.0), perdeu / 2.0, perdeu / 2.0);
        c.custa(&e);
        c.custos().into_iter().map(|f| f.1).collect::<Vec<_>>()
    };
    // Ao meio são 35 e 105 ms.
    assert_eq!(com(10.0), [""; 0]);
    let frase = "Curva 8: mais uma décima. Travaste tarde.";
    assert_eq!(com(80.0), [frase]);
}

/// Com menos de três passagens limpas ainda não se sabe o que ele costuma fazer. As que não contam não
/// servem.
#[test]
fn three_clean_passes_before_it_speaks() {
    for (limpas, dita) in [(1, 0), (2, 0), (3, 1)] {
        let mut c = Corrida::que_passa(limpas);
        c.custa(&[TARDE]);
        assert_eq!(c.passagens.len(), dita, "{limpas}");
    }
    let mut c = Corrida::que_passa(2);
    c.sujo = onde(8) - 100.0..onde(8);
    c.da(&[]);
    c.sujo = 0.0..0.0;
    c.custa(&[TARDE]);
    assert_eq!(c.custos(), []);
    c.da(&[]);
    c.custa(&[TARDE]);
    assert_eq!(c.voltas(), [6]);
}

/// Com outros pneus não se compara: espera-se por três passagens com esses.
#[test]
fn only_passes_with_a_car_like_this_one() {
    let mut c = Corrida::que_passa(3);
    c.carro = Some(CarForm {
        compound: 18,
        ..MACIOS
    });
    c.custa(&[TARDE]);
    assert_eq!(c.custos(), []);
    c.mais(&[], 3);
    c.custa(&[TARDE]);
    assert_eq!(c.voltas(), [8]);
}

/// Só à saída da curva. Se faltou um bocado da telemetria e já vai longe, não se diz.
#[test]
fn only_at_the_exit_of_the_corner() {
    let com = |depois: f32| {
        let mut c = Corrida::que_passa(3);
        let (_, fim) = c.troco_da_8();
        let l = volta_que_custa(4, &[TARDE]);
        c.troco(&l, 0.0..fim - 5.0);
        c.troco(&l, fim + depois..LEN);
        c.passagens.len()
    };
    assert_eq!([com(50.0), com(65.0)], [1, 0]);
}

/// Uma chicane que se lia como uma curva só, e agora são duas: as passagens dela não servem para nenhuma. O
/// número antigo não se diz, e a curva nova espera por três passagens suas.
#[test]
fn a_corner_that_became_two_starts_again() {
    let curvas = [(2, 350.0), (3, 950.0), (8, 2_150.0), (9, 2_280.0)];
    let curvas = [&curvas[..], &[(11, 2_850.0), (12, 3_450.0)]].concat();
    let pista: Vec<Spec> = curvas.iter().map(|c| spec(c.1, 90.0, 2)).collect();
    let com = |separadas: u8| {
        let mut c = Corrida::nova();
        c.passa = true;
        let oficial = |&(number, at_m): &(u8, f32)| OfficialCorner { number, at_m };
        c.coach.set_official(curvas.iter().map(oficial).collect());
        for n in 1..=3 + separadas {
            let erros = match n {
                // Mais lentas: a referência passa a ser a terceira.
                1 | 2 => vec![(3_450.0, Nada, 500.0)],
                n if n == 3 + separadas => vec![(2_280.0, Acelera(40.0), 0.0)],
                _ => vec![],
            };
            let mut l = volta_com(n, &pista, &erros);
            if n <= 2 {
                // Leva o travão da 8 até à 9.
                let mut s = l.samples().to_vec();
                for x in &mut s {
                    if (2_151.0..2_279.0).contains(&x.distance_m) {
                        (x.brake, x.throttle) = (0.2, 0.0);
                        x.speed_kmh = x.speed_kmh.min(95.0);
                    }
                }
                l = Lap::new(n, l.time_ms, true, LEN, s);
            }
            if n == 3 + separadas {
                l = atrasa(&l, 2_280.0, 2_340.0, 330.0);
            }
            c.faz(&l);
            assert_eq!(c.coach.corners().len(), if n < 3 { 5 } else { 6 }, "{n}");
        }
        c.custos()
    };
    assert_eq!(com(2), []);
    let frase = "Curva 9: mais três décimas. Aceleraste tarde.";
    assert_eq!(com(3), [(6, frase.into())]);
}

/// Chegou lá 10 km/h mais devagar: o erro foi à saída da curva anterior.
#[test]
fn arriving_slow_is_the_corner_before() {
    let com = |ms: f32| {
        let mut c = Corrida::que_passa(3);
        let (de, _) = c.troco_da_8();
        let l = volta_que_custa(4, &[DEVAGAR]);
        // (A 300 km/h, 10 m são 120 ms.)
        c.faz(&atrasa(&l, de - 60.0, de + 40.0, ms));
        c.passagens.len()
    };
    assert_eq!([com(0.0), com(25.0), com(80.0)], [1, 1, 0]);
}

/// Chegou um pouco mais devagar, mas lá perdeu muito mais do que isso: a curva custou-lhe. Diz-se só o tempo, porque
/// uma parte vem de trás.
#[test]
fn arriving_slow_does_not_explain_a_much_slower_corner() {
    let com = |kmh: f32| {
        let mut c = Corrida::que_passa(3);
        let (de, _) = c.troco_da_8();
        let l = volta_que_custa(4, &[(8, Devagar(kmh), 200.0, 300.0)]);
        // Chega uns 12 km/h mais devagar.
        c.faz(&atrasa(&l, de - 60.0, de + 40.0, 50.0));
        c.custos()
    };
    assert_eq!(com(40.0), [(4, "Curva 8: mais cinco décimas.".into())]);
    assert_eq!(com(15.0), []);
}

/// Acelerar tarde é muitas vezes o fim de outro erro: com a travagem 10 m mais tarde, ou com a perda antes
/// do ponto mais lento, não se diz.
#[test]
fn late_throttle_alone_or_nothing() {
    let com = |trava: f32, devagar: f32, antes: f32| {
        let l = volta_que_custa(4, &[(8, Acelera(40.0), antes, 330.0 - antes)]);
        let mut s = l.samples().to_vec();
        let a = onde(8);
        let b = s
            .iter()
            .find(|x| x.brake > 0.0 && x.distance_m > a - 200.0)
            .expect("travagem")
            .distance_m;
        for x in &mut s {
            if (b..b + trava).contains(&x.distance_m) {
                (x.brake, x.throttle) = (0.0, 1.0);
            }
            if (x.distance_m - a).abs() < 30.0 {
                x.speed_kmh -= devagar;
            }
        }
        let mut c = Corrida::que_passa(3);
        c.faz(&Lap::new(4, l.time_ms, true, LEN, s));
        c.causas()
    };
    assert_eq!(com(0.0, 0.0, 60.0), [Slipped::Throttle]);
    assert_eq!(com(5.0, 2.0, 60.0), [Slipped::Throttle]);
    assert_eq!(com(11.0, 0.0, 60.0), []);
    assert_eq!(com(0.0, 4.0, 60.0), []);
    assert_eq!(com(0.0, 0.0, 200.0), []);
}

/// "Travaste tarde." só se foi mais tarde do que ele costuma, e se passou mais devagar do que costuma. Se
/// travou onde trava sempre, e na melhor passagem é que travou muito antes, não é isso.
#[test]
fn late_is_later_than_he_usually_brakes() {
    let com = |melhor: Erro, erro: f32| {
        let mut c = Corrida::que_passa(1);
        c.custa(&[(8, melhor, -5.0, -5.0)]);
        c.mais(&[], 2);
        // (Passa também mais devagar.)
        c.custa(&[(8, Tarde(erro), 150.0, 180.0)]);
        c.causas()
    };
    assert_eq!(com(Nada, 20.0), [Slipped::Late]);
    // A melhor travou 20 m antes: 5 m depois do costume são 25 depois dela.
    assert_eq!(com(Cedo(20.0), 5.0), []);
    assert_eq!(com(Cedo(20.0), 11.0), [Slipped::Late]);
    // Passou 8 km/h mais devagar do que nas outras; 6 já é o que varia sem se travar tarde.
    let com = |a_menos: f32| {
        let mut c = Corrida::que_passa(3);
        for s in c.p.sites[3].passes[1..].iter_mut().map(|p| &mut p.seen) {
            s.min_speed_kmh -= 8.0 - a_menos;
        }
        c.custa(&[TARDE]);
        c.causas()
    };
    assert_eq!((com(8.0), com(6.0)), (vec![Slipped::Late], vec![]));
}

/// As duas melhores passagens não foram iguais: conta-se do meio delas, que uma só pode ter sido sorte. Na
/// travagem, do sítio da melhor, se for antes.
#[test]
fn the_reason_is_against_the_two_best() {
    let com = |erro: Custo, melhores: fn(&mut Corner, &mut Corner)| {
        let mut c = Corrida::que_passa(3);
        let p = &mut c.p.sites[3].passes;
        p[0].ms -= 1.0;
        let (a, b) = p.split_at_mut(1);
        melhores(&mut a[0].seen, &mut b[0].seen);
        c.custa(&[erro]);
        c.causas()
    };
    let iguais = |_: &mut Corner, _: &mut Corner| ();
    assert_eq!(com(CEDO, iguais), [Slipped::Early]);
    // 10 m antes da melhor, e 17 antes do meio das duas.
    let cedo = (8, Cedo(10.0), 250.0, 80.0);
    assert_eq!(com(cedo, |_, b| b.brake_m += 14.0), []);
    // Só a melhor passou 8 km/h mais depressa, ou acelerou 30 m antes.
    let nada = (8, Nada, 60.0, 270.0);
    assert_eq!(com(nada, |a, _| a.min_speed_kmh += 8.0), []);
    assert_eq!(com(nada, |a, _| a.throttle_m -= 30.0), []);
    let ambas = |a: &mut Corner, b: &mut Corner| {
        a.throttle_m -= 30.0;
        b.throttle_m -= 30.0;
    };
    assert_eq!(com(nada, ambas), [Slipped::Throttle]);
}

/// Sem uma causa clara diz-se só o que é certo, o tempo, e só a partir de três décimas. É assim quando se travou
/// cedo e o tempo se perdeu depois, ou metade antes e metade depois, e quando se passou devagar por travar um
/// pouco mais tarde.
#[test]
fn without_a_clear_reason_only_the_time() {
    for (erro, antes, depois) in [
        (Nada, 200.0, 200.0),
        (Mudanca(4), 200.0, 200.0),
        (Cedo(40.0), 80.0, 250.0),
        (Cedo(40.0), 165.0, 165.0),
        (Acelera(40.0), 165.0, 165.0),
        (Tarde(10.0), 150.0, 180.0),
    ] {
        let quanto = ["três", "quatro"][usize::from(antes + depois >= 400.0)];
        let frase = format!("Curva 8: mais {quanto} décimas.");
        let ditas = depois_de_tres(&[(8, erro, antes, depois)]);
        assert_eq!(ditas, [(4, frase)], "{erro:?}");
        // Menos do que isso, sem dizer porquê, não ajuda.
        let parte = 290.0 / (antes + depois);
        let pouco = (8, erro, antes * parte, depois * parte);
        assert_eq!(depois_de_tres(&[pouco]), [], "{erro:?}");
    }
}

/// Sem se saber a causa, pode ser a que uma ordem de poupar explica, a do pneu que escorrega, ou a que ele não quer
/// ouvir: cala-se nas mesmas alturas que as outras todas juntas.
#[test]
fn only_the_time_is_quiet_whenever_a_reason_would_be() {
    type Muda<'a> = (&'a str, &'a dyn Fn(&mut Corrida));
    let com = |muda: &dyn Fn(&mut Corrida)| {
        let mut c = Corrida::que_passa(3);
        muda(&mut c);
        c.custa(&[(8, Nada, 200.0, 200.0)]);
        c.passagens.len()
    };
    assert_eq!(com(&|_| ()), 1);
    let calam: [Muda; 9] = [
        ("carro", &|c| c.sujo = onde(8) - 100.0..onde(8)),
        ("chuva", &chove),
        ("pneus", &|c| c.orders.tyres = true),
        ("combustível", &|c| c.orders.fuel = true),
        ("modo", &|c| {
            c.prefs.mode = crate::DrivingMode::SaveTyres;
        }),
        ("escorrega", &|c| c.p.set_slipping(8, true)),
        ("tema", &|c| _ = c.prefs.mute(Topic::CornerSpeed)),
        ("últimas", &|c| c.faltam = Some(2)),
        ("essencial", &|c| c.prefs.detail = Detail::Minimal),
    ];
    for (nome, muda) in calam {
        assert_eq!(com(muda), 0, "{nome}");
    }
}

/// A curva da prioridade é das prioridades: depois de se ouvir o conselho dela não se fala de cada
/// passagem, nem depois de acabar. As outras curvas continuam.
#[test]
fn not_where_the_priority_already_spoke() {
    let mut c = Corrida::que_passa(2);
    c.mais(&[TARDE_NA_8], 4);
    assert!(c.frases().contains(&(6, ACELERA_8.into())));
    assert_eq!((c.p.current(), c.custos()), (Some(8), vec![]));
    c.custa(&[TARDE]);
    assert_eq!(c.custos(), []);
    // Já acabou.
    c.p.drop_corner(Some(8), Topic::Throttle);
    c.mais(&[], 1);
    c.custa(&[TARDE]);
    assert_eq!((c.p.current(), c.custos()), (None, vec![]));
    c.custa(&[(3, Tarde(30.0), 150.0, 180.0)]);
    assert_eq!(c.voltas(), [c.n - 1]);
}

/// O conselho ainda não se ouviu: diz-se o que custou, se for o mesmo erro. O contrário do que se vai pedir
/// ("Travaste tarde." e a seguir "trava mais tarde") nunca.
#[test]
fn never_the_opposite_of_what_is_about_to_be_asked() {
    let com = |erro: Custo| {
        let mut c = Corrida::que_passa(3);
        c.ouve = false;
        c.mais(&[CEDO_NA_8], 4);
        assert_eq!(c.p.current(), Some(8));
        c.passagens.clear();
        c.custa(&[erro]);
        assert_eq!(c.passagens.len(), c.causas().len(), "nem só o tempo");
        c.causas()
    };
    assert_eq!(com(TARDE), []);
    assert_eq!(com(CEDO), [Slipped::Early]);
    // Sem uma causa clara, pode ser a contrária.
    assert_eq!(com((8, Nada, 200.0, 200.0)), []);
}

/// Uma por volta (a do erro, e a em que se ouve), a mesma curva só passadas cinco voltas, e oito por corrida,
/// mesmo com paragens pelo meio. O que não se ouviu não conta.
#[test]
fn one_a_lap_same_corner_after_five_and_eight_a_race() {
    let erro = |n: u8| (n, Tarde(30.0), 150.0, 180.0);
    let mut c = Corrida::que_passa(3);
    c.custa(&[erro(3), erro(8), erro(11)]);
    let ditas = |c: &Corrida| {
        let d = c.passagens.iter().map(|p| (p.0, p.2.corner));
        d.collect::<Vec<_>>()
    };
    assert_eq!(ditas(&c), [(4, 3)]);

    // Nunca três em quatro voltas, que era uma prioridade.
    let na_8 = |voltas: &[u8]| {
        let mut c = Corrida::que_passa(3);
        for n in 4..=9 {
            let erros = [erro(8)];
            c.custa(&erros[..usize::from(voltas.contains(&n))]);
        }
        ditas(&c)
    };
    assert_eq!(na_8(&[4, 7, 9]), [(4, 8), (9, 8)]);
    assert_eq!(na_8(&[4, 8]), [(4, 8)]);
    assert_eq!(na_8(&[4, 9]), [(4, 8), (9, 8)]);

    // A da volta 4 só se ouviu na 5: é a dessa volta. Na 6 já pode sair outra.
    let mut c = Corrida::que_passa(3);
    c.ouve = false;
    c.custa(&[erro(12)]);
    c.p.slip_heard(&c.passagens[0].2, 5, 10.0);
    c.ouve = true;
    c.custa(&[erro(3), erro(8)]);
    c.custa(&[erro(3)]);
    assert_eq!(ditas(&c), [(4, 12), (6, 3)]);

    let mut c = Corrida::que_passa(3);
    for k in 0..12 {
        if k == 5 {
            c.p.new_stint(c.n, 100.0);
        }
        c.custa(&[erro(NUMEROS[k % NUMEROS.len()])]);
    }
    assert_eq!(c.voltas(), [4, 5, 6, 7, 8, 9, 10, 11]);
    assert_eq!(c.p.slips_told(), 8);

    let mut c = Corrida::que_passa(3);
    c.ouve = false;
    c.custa(&[erro(3), erro(8)]);
    assert_eq!(ditas(&c), [(4, 3), (4, 8)]);
}

/// Um flashback para antes de se ouvir desfaz o que se disse: a vez não se gastou, e a passagem repetida
/// julga-se outra vez. Para depois disso, já se ouviu.
#[test]
fn a_flashback_undoes_the_slip() {
    let l = volta_que_custa(4, &[TARDE, (11, Tarde(30.0), 150.0, 180.0)]);
    let ate = |para: f32| {
        let mut c = Corrida::que_passa(3);
        c.troco(&l, 0.0..onde(8) + 250.0);
        assert_eq!(c.voltas(), [4]);
        c.p.on_flashback(4, para);
        c.passagens.clear();
        c.troco(&l, para..LEN);
        c.passagens.first().map(|p| p.2.corner)
    };
    assert_eq!(ate(onde(8) - 300.0), Some(8));
    assert_eq!(ate(onde(8) + 240.0), None);
    // Para uma volta antes: o que se ouviu depois também não aconteceu.
    let mut c = Corrida::que_passa(3);
    c.custa(&[TARDE]);
    c.p.on_flashback(3, onde(12) + 200.0);
    assert_eq!(c.p.slips_told(), 0);
    // A curva onde ele caiu não conta.
    let mut c = Corrida::que_passa(3);
    c.troco(&l, 0.0..onde(8) - 60.0);
    c.p.on_flashback(4, onde(8) - 100.0);
    c.troco(&l, onde(8) - 100.0..onde(8) + 300.0);
    assert_eq!(c.custos(), []);
}

/// Quando não foi culpa dele, quando uma ordem o explica, ou quando ele não quer ouvir: nada.
#[test]
fn quiet_with_cars_rain_damage_saving_or_the_last_two_laps() {
    type Muda<'a> = (&'a str, &'a dyn Fn(&mut Corrida));
    let com = |erro: Custo, muda: &dyn Fn(&mut Corrida)| {
        let mut c = Corrida::que_passa(3);
        muda(&mut c);
        c.custa(&[erro]);
        c.passagens.len()
    };
    let nada: &dyn Fn(&mut Corrida) = &|_| ();
    for erro in [TARDE, CEDO, DEVAGAR, ACELERA] {
        assert_eq!(com(erro, nada), 1, "{erro:?}");
        let calam: [Muda; 9] = [
            ("carro", &|c| c.sujo = onde(8) - 100.0..onde(8)),
            ("chuva", &chove),
            ("dano", &|c| {
                c.carro = Some(CarForm {
                    damage_pct: [30, 0, 0, 0, 0],
                    ..MACIOS
                });
            }),
            ("levantar", &|c| {
                c.orders = Orders {
                    fuel: true,
                    tyres: false,
                    lift: vec![8],
                };
            }),
            ("últimas", &|c| c.faltam = Some(2)),
            ("essencial", &|c| c.prefs.detail = Detail::Minimal),
            ("anulada", &|c| c.p.void_lap(4, 200.0)),
            ("por gravar", &|c| {
                c.p.set_recorded(Recorded::new(|t| !t.contains("décima")));
            }),
            ("ritmo", &|c| {
                // A melhor passagem foi sorte: ao meio das duas perde menos de 200 ms.
                c.p.set_rhythm(true);
                for p in c.p.sites.iter_mut().flat_map(|s| s.passes.first_mut()) {
                    (p.ms, p.into_ms) = (p.ms - 1.0, p.into_ms.map(|i| i - 1.0));
                }
                c.p.sites[3].passes[1].ms += 280.0;
                c.p.sites[3].passes[2].ms += 280.0;
            }),
        ];
        for (nome, muda) in calam {
            assert_eq!(com(erro, muda), 0, "{nome} {erro:?}");
        }
        assert_eq!(com(erro, &|c| c.faltam = Some(3)), 1);
        // O carro estava noutra curva.
        assert_eq!(com(erro, &|c| c.sujo = onde(3)..onde(3) + 20.0), 1);
        let tema = [
            (Topic::Braking, [TARDE, CEDO].contains(&erro)),
            (Topic::CornerSpeed, erro == DEVAGAR),
            (Topic::Throttle, erro == ACELERA),
        ];
        for (tema, cala) in tema {
            let calado = |c: &mut Corrida| _ = c.prefs.mute(tema);
            assert_eq!(com(erro, &calado), usize::from(!cala), "{tema:?} {erro:?}");
        }
    }
    // Quem poupa pneus trava antes e acelera depois de propósito. Travar tarde não.
    let poupa: &dyn Fn(&mut Corrida) = &|c| c.orders.tyres = true;
    let ditas = [TARDE, CEDO, DEVAGAR, ACELERA].map(|e| com(e, poupa));
    assert_eq!(ditas, [1, 0, 1, 0]);
    // Um pneu que escorrega explica tudo menos ter travado tarde.
    let escorrega: &dyn Fn(&mut Corrida) = &|c| c.p.set_slipping(8, true);
    let ditas = [TARDE, CEDO, DEVAGAR, ACELERA].map(|e| com(e, escorrega));
    assert_eq!(ditas, [1, 0, 0, 0]);
}

/// Sem se saber como está o carro (os outros jogos), passar devagar pode ser a asa partida.
#[test]
fn without_the_state_of_the_car_it_is_quiet() {
    let mut c = Corrida::nova();
    (c.passa, c.carro) = (true, None);
    c.mais(&[], 3);
    c.custa(&[TARDE]);
    c.custa(&[DEVAGAR]);
    assert_eq!(c.custos(), []);
}

/// Enquanto espera pela vez pode deixar de servir: a volta foi anulada, o carro partiu-se, mandou-se poupar,
/// ou a curva já tem outro número ou já não se conhece.
#[test]
fn a_slip_that_waits_can_stop_being_worth_saying() {
    let serve = |muda: &dyn Fn(&mut Corrida)| {
        let mut c = Corrida::que_passa(3);
        c.custa(&[CEDO]);
        let s = c.passagens[0].2;
        muda(&mut c);
        let h = Here {
            d: 100.0,
            lap: 5,
            car: c.carro,
            car_near: c.perto,
            laps_left: c.faltam,
            box_now: false,
            orders: &c.orders,
        };
        let serve = c.p.slip_serves(&s, &h, &c.coach, &c.prefs);
        // Já se ouviu nessa volta: outra vez é que não.
        assert!(!c.p.slip_can_go(&s, &h, &c.coach, &c.prefs));
        serve
    };
    assert!(serve(&|_| ()));
    let deixam: [&dyn Fn(&mut Corrida); 7] = [
        &|c| c.p.void_lap(4, 3_900.0),
        &|c| c.carro = None,
        &|c| c.orders.tyres = true,
        &|c| c.faltam = Some(2),
        &chove,
        &|c| c.p.sites[3].place.number = 9,
        &|c| c.p.sites[3].known = false,
    ];
    for (i, muda) in deixam.iter().enumerate() {
        assert!(!serve(muda), "{i}");
    }
}

/// Quem pergunta onde perde tempo logo a seguir a ouvir o que uma curva custou não ouve outra por faltar esta
/// volta às contas. Fechada a volta, a mesma passagem não conta duas vezes.
#[test]
fn who_asks_right_after_counts_this_lap_too() {
    const POUCO: Custo = (3, Nada, 65.0, 65.0);
    let mut c = Corrida::que_passa(3);
    c.custa(&[POUCO]);
    c.custa(&[POUCO]);
    let pior = |c: &Corrida| c.p.losses()[0];
    assert_eq!((c.custos(), pior(&c).0), (vec![], Some(3)));
    let l = volta_que_custa(6, &[TARDE]);
    c.troco(&l, 0.0..onde(8) - 100.0);
    assert_eq!((pior(&c).0, c.p.just_lost(6, onde(8))), (Some(3), None));
    c.troco(&l, onde(8) - 100.0..onde(8) + 250.0);
    assert_eq!(c.voltas(), [6]);
    // 330 ms em seis voltas, e o que se disse.
    let (curva, ms) = pior(&c);
    assert_eq!(curva, Some(8));
    assert!((ms - 55.0).abs() < 5.0, "{ms}");
    let (d, s) = (c.passagens[0].1, c.passagens[0].2);
    let ouviu = Some((8, s.said_ms));
    assert_eq!(c.p.just_lost(6, d + 10.0), ouviu);
    // Um flashback para antes dela desfaz as duas coisas.
    let mut antes = Corrida::que_passa(3);
    antes.custa(&[POUCO]);
    antes.custa(&[POUCO]);
    antes.troco(&l, 0.0..onde(8) + 250.0);
    antes.p.on_flashback(6, onde(8) - 300.0);
    let agora = (pior(&antes).0, antes.p.just_lost(6, onde(8)));
    assert_eq!(agora, (Some(3), None));
    c.troco(&l, onde(8) + 250.0..LEN);
    c.fecha(&l);
    assert!((pior(&c).1 - ms).abs() < 5.0, "{:?}", c.p.losses());
    // Vale até voltar a passar ali.
    assert_eq!(c.p.just_lost(7, d - 10.0), ouviu);
    assert_eq!(c.p.just_lost(7, d + 10.0), None);
    assert_eq!(c.p.just_lost(8, 0.0), None);
}

/// A curva onde perde mais é a mesma em qualquer sítio da volta: a meio dela não conta a mais o que as primeiras
/// curvas já custaram.
#[test]
fn the_worst_corner_does_not_depend_on_where_he_asks() {
    let mut c = Corrida::que_passa(2);
    let perde = [(3, Nada, 50.0, 50.0), (11, Nada, 60.0, 60.0)];
    c.custa(&perde);
    c.custa(&perde);
    c.custa(&perde);
    for n in 6..=8 {
        let l = volta_que_custa(n, &perde);
        let mut antes = 0.0;
        for d in [300.0, onde(3) + 300.0, onde(11) + 300.0, LEN] {
            c.troco(&l, antes..d);
            let curvas: Vec<_> = c.p.losses().iter().take(2).map(|x| x.0).collect();
            assert_eq!(curvas, [Some(11), Some(3)], "volta {n}, aos {d} m");
            antes = d;
        }
        c.fecha(&l);
    }
    assert!(c.custos().is_empty(), "não ouviu nada: {:?}", c.custos());
}

/// Queixou-se dela logo a seguir: dessa curva não se fala mais. De outra curva, de outra coisa, ou mais de uma
/// volta depois, a queixa não era disto.
#[test]
fn a_complaint_about_the_slip_drops_that_corner() {
    let com = |corner: Option<u8>, topic: Topic, lap: u8| {
        let mut c = Corrida::que_passa(3);
        c.custa(&[CEDO]);
        let largou = c.p.drop_slip(corner, topic, lap, 10.0);
        c.mais(&[], 4);
        c.custa(&[CEDO]);
        c.custa(&[(11, Cedo(40.0), 250.0, 80.0)]);
        (largou, c.voltas())
    };
    for corner in [None, Some(8)] {
        assert_eq!(com(corner, Topic::Braking, 5), (true, vec![4, 10]));
    }
    let nao = (false, vec![4, 9, 10]);
    assert_eq!(com(Some(11), Topic::Braking, 5), nao);
    assert_eq!(com(None, Topic::Tyres, 5), nao);
    assert_eq!(com(Some(8), Topic::Braking, 6), nao);
    // Nem como prioridade, se o erro se repetir.
    let repete = |larga: bool| {
        let mut c = Corrida::que_passa(3);
        c.custa(&[CEDO]);
        assert!(!larga || c.p.drop_slip(None, Topic::Braking, 5, 10.0));
        c.mais(&[CEDO_NA_8], 4);
        c.frases().iter().any(|f| f.1.contains('8'))
    };
    assert_eq!([repete(false), repete(true)], [true, false]);
}

/// Quem só ouviu o tempo não ouviu uma causa: queixe-se da travagem, da velocidade ou do acelerador dessa curva,
/// é disto.
#[test]
fn a_complaint_about_a_slip_without_a_cause_drops_that_corner() {
    let com = |corner: Option<u8>, topic: Topic| {
        let mut c = Corrida::que_passa(3);
        let (de, _) = c.troco_da_8();
        let faz = |c: &mut Corrida, n: u8| {
            let l = volta_que_custa(n, &[(8, Devagar(40.0), 200.0, 300.0)]);
            c.faz(&atrasa(&l, de - 60.0, de + 40.0, 50.0));
        };
        faz(&mut c, 4);
        assert_eq!(c.custos(), [(4, "Curva 8: mais cinco décimas.".into())]);
        let largou = c.p.drop_slip(corner, topic, 5, 10.0);
        c.mais(&[], 4);
        faz(&mut c, 9);
        (largou, c.voltas())
    };
    for topic in [Topic::Braking, Topic::CornerSpeed, Topic::Throttle] {
        assert_eq!(com(Some(8), topic), (true, vec![4]), "{topic:?}");
        assert_eq!(com(None, topic), (true, vec![4]), "{topic:?}");
    }
    let nao = (false, vec![4, 9]);
    assert_eq!(com(Some(11), Topic::Braking), nao);
    assert_eq!(com(None, Topic::Tyres), nao);
}

/// Foi cortada a meio e já não se repete: não conta como dita, e a curva seguinte ainda pode falar.
#[test]
fn a_slip_that_was_not_heard_does_not_count() {
    let mut c = Corrida::que_passa(3);
    c.custa(&[CEDO]);
    let s = c.passagens[0].2;
    assert_eq!(c.p.slips_told(), 1);
    // De outra volta: não é essa.
    c.p.slip_unheard(&Slip { lap: 3, ..s });
    assert_eq!(c.p.slips_told(), 1);
    c.p.slip_unheard(&s);
    c.p.slip_unheard(&s);
    assert_eq!(c.p.slips_told(), 0);
    c.custa(&[TARDE]);
    assert_eq!(c.voltas(), [4, 5]);
}

/// O que se guarda tem limite, e um número que não é um número não faz nada.
#[test]
fn nothing_strange_gets_in() {
    let mut c = Corrida::que_passa(3);
    c.custa(&[TARDE]);
    let s = c.passagens[0].2;
    for n in 0..100 {
        c.p.slip_heard(&s, n, 0.0);
    }
    assert_eq!(c.p.slips_told(), 8);
    let l = volta_que_custa(5, &[TARDE]);
    for d in [f32::NAN, f32::INFINITY, -1.0] {
        let h = Here {
            d,
            lap: 5,
            car: c.carro,
            car_near: c.perto,
            laps_left: None,
            box_now: false,
            orders: &c.orders,
        };
        let slip = c.p.slip(l.samples(), &h, &c.coach, &c.prefs);
        assert_eq!(slip, None);
        assert_eq!(c.p.slip(&[], &h, &c.coach, &c.prefs), None);
    }
}

/// As mesmas voltas, com erros à sorte: as prioridades dizem exatamente o mesmo, no mesmo sítio, com e sem
/// isto.
#[test]
fn the_priorities_say_the_same_with_and_without_it() {
    let (mut ditas, mut passagens) = (0, 0);
    for semente in 1..=30_u32 {
        let corre = |passa: bool| {
            let mut x = semente.wrapping_mul(0x9E37_79B9) | 1;
            let mut sorte = |n: u32| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                x % n
            };
            let mut c = Corrida::nova();
            c.passa = passa;
            c.mais(&[], 2);
            for _ in 0..12 {
                let mut erros: Vec<Custo> = Vec::new();
                for n in NUMEROS {
                    let erro = match sorte(9) {
                        0 => Tarde(30.0),
                        1 => Cedo(40.0),
                        2 => Devagar(10.0),
                        3 if n == 8 || n == 3 => Acelera(40.0),
                        _ => continue,
                    };
                    let (a, b) = (sorte(300) as f32, sorte(300) as f32);
                    erros.push((n, erro, a, b));
                }
                // De vez em quando há um carro perto.
                let de = sorte(8_000) as f32;
                c.sujo = de..de + 150.0;
                c.custa(&erros);
            }
            c
        };
        let (com, sem) = (corre(true), corre(false));
        assert_eq!(com.ditas, sem.ditas, "{semente}");
        assert!(sem.passagens.is_empty());
        ditas += com.ditas.len();
        passagens += com.passagens.len();
    }
    assert!(ditas > 10 && passagens > 30, "{ditas} {passagens}");
}
