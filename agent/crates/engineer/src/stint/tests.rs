//! Corridas inventadas (nenhum número é de um piloto): volta a volta, o que se diz e quando.

use super::*;

/// Uma corrida simples: cada volta gasta o mesmo.
#[derive(Clone, Copy)]
struct Corrida {
    voltas: u8,
    janela: (u8, u8),
    /// Desgaste por volta: traseiros e dianteiros (%).
    tras: f32,
    frente: f32,
}

const CORRIDA: Corrida = Corrida {
    voltas: 20,
    janela: (0, 0),
    tras: 2.0,
    frente: 2.0,
};

impl Corrida {
    /// O início da volta `n` com pneus montados na volta `desde`.
    fn volta(&self, n: u8, desde: u8) -> LapStart {
        let v = f32::from(n - desde);
        let (t, f) = (v * self.tras, v * self.frente);
        LapStart {
            race_rules: true,
            lap: n,
            total_laps: self.voltas,
            pit_window: self.janela,
            wear: Some([t, t, f, f]),
            ..LapStart::default()
        }
    }

    /// O que se diz em cada volta, sem paragens. `muda` altera o que o jogo diz.
    fn ditas(&self, muda: impl Fn(&mut LapStart)) -> Vec<(u8, StintCall)> {
        let mut s = Stint::new();
        (1..=self.voltas)
            .filter_map(|n| {
                let mut v = self.volta(n, 1);
                muda(&mut v);
                s.on_lap(&v).map(|c| (n, c))
            })
            .collect()
    }
}

fn gap(car: usize, ms: u32) -> Option<Gap> {
    Some(Gap { car, ms })
}

#[test]
fn worn_tyres_are_said_two_laps_before_the_limit() {
    // 5 % por volta, 11 voltas até à paragem: 60 % no início da volta 13.
    let c = Corrida {
        janela: (14, 18),
        tras: 5.0,
        frente: 5.0,
        ..CORRIDA
    };
    let d = c.ditas(|_| {});
    // Com três voltas medidas já se sabe que não aguentam até à 14.
    assert_eq!(
        d,
        [(4, StintCall::SaveTyres), (11, StintCall::TyresWorn)],
        "a 11 começa com 50 %, a duas voltas dos 60 %; e só uma vez"
    );
    // Sem o ritmo medido (o jogo não diz o desgaste) não se diz nada.
    assert_eq!(c.ditas(|v| v.wear = None), []);
}

/// Quem pergunta por estes pneus ouve que os tem de poupar?
fn poupar(s: &Stint, v: &LapStart) -> bool {
    matches!(s.asks(v), Some(StintCall::SaveTyres | StintCall::EaseTyres))
}

/// O que se responde a quem pergunta pelos pneus sai das mesmas contas: pede-se para os poupar desde a volta
/// em que a ordem se diz, até faltarem poucas voltas ou se dizer que estão gastos.
#[test]
fn whoever_asks_gets_the_same_answer_as_the_rule() {
    let pergunta = |c: Corrida| {
        let mut s = Stint::new();
        let mut pede = |n: &u8| {
            let v = c.volta(*n, 1);
            s.on_lap(&v);
            poupar(&s, &v)
        };
        (1..=c.voltas).filter(|n| pede(n)).collect::<Vec<_>>()
    };
    let com = |por_volta: f32, janela: (u8, u8)| Corrida {
        janela,
        tras: por_volta,
        frente: por_volta,
        ..CORRIDA
    };
    // A ordem sai na 4 e "Pneus gastos" na 11.
    assert_eq!(pergunta(com(5.0, (14, 18))), [4, 5, 6, 7, 8, 9, 10]);
    // A meio do stint, até faltarem três voltas.
    let meio = pergunta(com(2.6, (0, 0)));
    assert_eq!((meio[0], meio.last()), (11, Some(&18)));
    assert!(pergunta(CORRIDA).is_empty());

    // Com que desgaste chegam à paragem e ao fim.
    let fim = |c: Corrida, n: u8, paragens: u8| {
        let mut s = Stint::new();
        let mut v = LapStart::default();
        for k in 1..=n {
            v = c.volta(k, 1);
            v.pit_stops = paragens;
            s.on_lap(&v);
        }
        s.wear_at_the_end(&v)
    };
    assert_eq!(fim(com(2.0, (10, 12)), 5, 0), Some((Some(20.0), 40.0)));
    assert_eq!(fim(CORRIDA, 5, 0), Some((None, 40.0)));
    // Depois de parar não se sabe se há outra; o fim da corrida sabe-se sempre.
    assert_eq!(fim(com(2.0, (3, 4)), 5, 1), Some((None, 40.0)));
    // Ainda sem três voltas medidas, ou fora de uma corrida.
    assert_eq!(fim(CORRIDA, 3, 0), None);
    let (s, fora) = (Stint::new(), LapStart::default());
    assert_eq!(s.wear_at_the_end(&fora), None);
    assert_eq!(s.asks(&fora), None);
    let passou = LapStart {
        lap: 21,
        total_laps: 20,
        ..fora
    };
    assert_eq!(Stint::laps_left(&passou), None);
}

/// Na volta em que a regra fala dos pneus, quem pergunta ouve o mesmo; e "estão bem" só sai quando não há nada a
/// pedir.
#[test]
fn the_answer_and_the_rule_agree_on_every_lap() {
    let (mut pedidos, mut bem) = (0, 0);
    for janela in [(0, 0), (9, 9), (12, 15), (17, 19)] {
        for k in 2..=14 {
            for frente in [0.6, 1.0] {
                let tras = 0.5 * k as f32;
                let c = Corrida {
                    janela,
                    tras,
                    frente: tras * frente,
                    ..CORRIDA
                };
                let mut s = Stint::new();
                for n in 1..=c.voltas {
                    let v = c.volta(n, 1);
                    let disse = s.on_lap(&v);
                    match disse {
                        Some(StintCall::TyresOk) => {
                            bem += 1;
                            assert_eq!(s.asks(&v), None, "{janela:?} {tras} {frente}: {n}");
                        }
                        Some(d) => {
                            pedidos += 1;
                            assert_eq!(s.asks(&v), Some(d), "{janela:?} {tras} {frente}: {n}");
                        }
                        None => {}
                    }
                }
            }
        }
    }
    assert!(pedidos > 50 && bem > 5, "{pedidos} {bem}");
}

/// Trocou de pneus já depois da meta: o que lá se leu era dos de antes, e as contas deles não servem para
/// estes. Na meta seguinte volta-se a medir, e o aviso do segundo jogo sai.
#[test]
fn tyres_changed_after_the_line_are_not_judged_by_the_old_ones() {
    let c = Corrida {
        voltas: 30,
        tras: 6.0,
        frente: 6.0,
        ..CORRIDA
    };
    let mut s = Stint::new();
    for n in 1..=10 {
        s.on_lap(&c.volta(n, 1));
    }
    let velhos = c.volta(10, 1);
    assert_eq!(s.asks(&velhos), Some(StintCall::TyresWorn));
    assert!(s.wear_at_the_end(&velhos).is_some());
    // Montou outros a meio da volta 10: o jogo conta a paragem, ou só se vê que estão novos.
    let novos = LapStart {
        wear: Some([1.0; 4]),
        ..velhos
    };
    let contou = LapStart {
        pit_stops: 1,
        ..velhos
    };
    for v in [
        novos,
        contou,
        LapStart {
            pit_stops: 1,
            ..novos
        },
    ] {
        assert_eq!(s.asks(&v), None, "{v:?}");
        assert_eq!(s.wear_at_the_end(&v), None, "{v:?}");
    }
    // Um pneu a menos não é outro jogo.
    let um = LapStart {
        wear: Some([1.0, 54.0, 54.0, 54.0]),
        ..velhos
    };
    assert_eq!(s.asks(&um), Some(StintCall::TyresWorn));
    // Os segundos também se gastam: 6 % por volta desde a 11.
    let gastos = (11..=30).find(|&n| {
        let mut v = c.volta(n, 10);
        v.pit_stops = 1;
        s.on_lap(&v) == Some(StintCall::TyresWorn)
    });
    assert_eq!(gastos, Some(18));
}

/// Quem já ouviu que estão bem não ouve o contrário por a conta ter mexido um ponto. Se piorarem mesmo, ouve.
#[test]
fn a_point_more_does_not_change_fine_into_save() {
    // 46 ou 52 % na paragem da 13.
    let ditas = |por_volta: f32, ouviu: bool| {
        let c = Corrida {
            janela: (13, 15),
            tras: por_volta,
            frente: por_volta,
            ..CORRIDA
        };
        let mut s = Stint::new();
        let mut d = Vec::new();
        for n in 1..=12 {
            let v = c.volta(n, 1);
            d.extend(s.on_lap(&v).map(|x| (n, x)));
            if n == 5 && ouviu {
                s.answered(PNEUS_BEM);
                assert!(s.said_fine());
            }
            if n == 8 {
                // Quem pergunta ouve o mesmo que a leitura.
                assert_eq!(poupar(&s, &v), !d.is_empty(), "{por_volta} {ouviu}");
            }
        }
        d
    };
    let poupa = [(8, StintCall::EaseTyres)];
    assert_eq!(ditas(3.55, false), poupa);
    assert_eq!(ditas(3.55, true), []);
    assert_eq!(ditas(4.0, true), poupa);
}

/// O que o piloto ouviu por perguntar conta como dito, até trocar de pneus: também que estão bem, se
/// continuarem assim. (Mudou de propósito: ao fim de três voltas dizia-se outra vez.)
#[test]
fn what_was_answered_is_not_said_again() {
    let com = |c: Corrida, n: u8, ouviu: &str| {
        let mut s = Stint::new();
        let mut ditas = Vec::new();
        for v in 1..=c.voltas {
            if let Some(d) = s.on_lap(&c.volta(v, 1)) {
                ditas.push((v, d));
            }
            if v == n {
                s.answered(ouviu);
                // O que esperava pela vez já se ouviu: se sair da fila, não volta.
                if let Some(d) = ditas.last().filter(|d| d.0 == v) {
                    s.unheard(d.1);
                }
            }
        }
        ditas
    };
    let gasta = |por_volta: f32| Corrida {
        tras: por_volta,
        frente: por_volta,
        ..CORRIDA
    };
    let bem = (11, StintCall::TyresOk);
    for n in [4, 8, 9] {
        assert_eq!(com(gasta(2.0), n, PNEUS_BEM), [], "{n}");
    }
    assert_eq!(com(gasta(2.0), 11, PNEUS_BEM), [bem]);
    assert_eq!(
        com(gasta(2.6), 11, SAVE_TYRES),
        [(11, StintCall::EaseTyres)]
    );
    assert_eq!(com(gasta(2.6), 10, SAVE_TYRES), []);
    // Estarem bem agora não cala uma ordem.
    assert_eq!(com(gasta(2.6), 10, PNEUS_BEM), [(11, StintCall::EaseTyres)]);
    let poupa = (4, StintCall::SaveTyres);
    assert_eq!(com(gasta(3.5), 14, WORN), [poupa]);
    // A ordem que saiu da fila sem se ouvir continua por dizer.
    let outra_vez = (5, StintCall::SaveTyres);
    assert_eq!(com(gasta(3.5), 4, PNEUS_BEM)[..2], [poupa, outra_vez]);
    // Outra coisa qualquer não conta.
    assert_eq!(com(gasta(3.5), 14, "Entendido.").len(), 2);
}

/// Mudou de propósito no P4: com pouco desgaste a leitura calava-se, porque "Os pneus estão bem." não
/// estava gravada. E a traseira avisa a partir de 1,5 pontos (eram 3).
#[test]
fn the_reading_at_half_stint_depends_on_the_tyres() {
    // Bem até ao fim (40 %): a meio, uma vez.
    assert_eq!(CORRIDA.ditas(|_| {}), [(11, StintCall::TyresOk)]);
    // Os de trás gastam-se bem mais: a meio do stint, uma vez.
    let c = Corrida {
        frente: 1.2,
        ..CORRIDA
    };
    assert_eq!(c.ditas(|_| {}), [(11, StintCall::RearTyres)]);
    // Diferença pequena: não é a traseira.
    let c = Corrida {
        frente: 1.8,
        ..CORRIDA
    };
    assert_eq!(c.ditas(|_| {}), [(11, StintCall::TyresOk)]);
    // Vão acabar com 52 %, sem chegar ao limite: poupar, a meio.
    let c = Corrida {
        tras: 2.6,
        frente: 2.6,
        ..CORRIDA
    };
    assert_eq!(c.ditas(|_| {}), [(11, StintCall::EaseTyres)]);
}

/// Um stint de 12 voltas a 2 %: nenhum aviso, e a janela diz como vão acabar. A 6 %, um só pedido.
#[test]
fn a_short_stint_with_little_wear_has_no_warnings() {
    let c = |por_volta: f32| Corrida {
        voltas: 12,
        tras: por_volta,
        frente: por_volta,
        ..CORRIDA
    };
    assert_eq!(c(2.0).ditas(|_| {}), [(7, StintCall::TyresOk)]);
    let mut s = Stint::new();
    assert_eq!(s.view(), None);
    for n in 1..=12u8 {
        s.on_lap(&c(2.0).volta(n, 1));
        let v = s.view().unwrap();
        assert_eq!(v.worst_now, 2.0 * f32::from(n - 1));
        assert_eq!(v.worst_at_end, (n >= 4).then_some(24.0), "volta {n}");
        assert_eq!(v.left_right_diff, 0.0);
    }
    let d = c(6.0).ditas(|_| {});
    let poupa: Vec<_> = d
        .iter()
        .filter(|(_, c)| c.text() == SAVE_TYRES)
        .copied()
        .collect();
    assert_eq!(poupa, [(4, StintCall::SaveTyres)]);
}

/// A meio do stint a traseira tem mais 25 % do que a frente. Com 2 pontos avisa-se; com 1 pode ser da
/// pista. Depois da paragem, outra vez.
#[test]
fn the_rear_tyres_are_said_once_per_set() {
    let c = |tras: f32| Corrida {
        tras,
        frente: tras / 1.25,
        janela: (11, 12),
        ..CORRIDA
    };
    // Na volta 7, com seis feitas: 12 e 9,6 %, ou 6 e 4,8 %.
    assert_eq!(c(2.0).ditas(|_| {}), [(7, StintCall::RearTyres)]);
    assert_eq!(c(1.0).ditas(|_| {}), [(7, StintCall::TyresOk)]);
    let mut s = Stint::new();
    let mut d = Vec::new();
    for n in 1..=20u8 {
        let mut v = c(2.0).volta(n, if n < 12 { 1 } else { 12 });
        v.pit_stops = u8::from(n >= 12);
        d.extend(s.on_lap(&v).map(|c| (n, c)));
    }
    assert_eq!(
        d,
        [(7, StintCall::RearTyres), (17, StintCall::RearTyres)],
        "uma vez por jogo"
    );
}

#[test]
fn tyres_with_another_problem_are_not_fine() {
    // Um furo até à volta 12: só depois se diz que estão bem.
    let d = CORRIDA.ditas(|v| v.tyre_trouble = v.lap <= 12);
    assert_eq!(d, [(13, StintCall::TyresOk)]);
    // Se durar, cala-se.
    assert_eq!(CORRIDA.ditas(|v| v.tyre_trouble = true), []);
}

#[test]
fn the_window_shows_the_side_that_wears_more() {
    let mut s = Stint::new();
    let mut v = CORRIDA.volta(5, 1);
    v.wear = Some([12.0, 8.0, 10.0, 7.0]);
    s.on_lap(&v);
    let visto = s.view().unwrap();
    assert_eq!((visto.worst_now, visto.left_right_diff), (12.0, 3.5));
    // Trocou de pneus a meio da volta: já não são estes, e os novos só se medem na meta.
    v.wear = Some([0.0; 4]);
    s.on_lap(&v);
    assert_eq!(s.view(), None);
    let mut v = CORRIDA.volta(6, 6);
    v.wear = Some([2.0; 4]);
    s.on_lap(&v);
    assert_eq!(s.view().map(|v| v.worst_now), Some(2.0));
    // O jogo contou uma paragem, ainda sem dizer o desgaste. Ou voltou-se para antes desta volta.
    let mut parou = v;
    (parou.pit_stops, parou.wear) = (1, None);
    s.on_lap(&parou);
    assert_eq!(s.view(), None);
    let mut s = Stint::new();
    s.on_lap(&v);
    s.on_flashback(6);
    assert!(s.view().is_some());
    s.on_flashback(5);
    assert_eq!(s.view(), None);
}

#[test]
fn the_stint_ends_at_the_planned_stop() {
    // Com paragem na volta 10, a meio do stint é na volta 6, e 10 voltas a 4 % chegam.
    let c = Corrida {
        janela: (10, 12),
        tras: 4.0,
        frente: 2.0,
        ..CORRIDA
    };
    let d = c.ditas(|_| {});
    assert_eq!(d[0], (6, StintCall::RearTyres));
}

/// Uma corrida de 30 voltas com paragens nas voltas 10 e 20, a 4 % por volta: cada jogo de
/// pneus acaba com 40 % e chega bem à paragem dele. (Desde o P4 diz-se que estão bem.)
#[test]
fn a_two_stop_race_is_not_told_to_save_tyres() {
    let corrida = |janela: &dyn Fn(u8) -> (u8, u8), por_volta: f32| {
        let mut s = Stint::new();
        let mut d = Vec::new();
        for n in 1..=30u8 {
            let paragens = (n - 1) / 10;
            let gasto = f32::from((n - 1) % 10) * por_volta;
            let v = LapStart {
                race_rules: true,
                lap: n,
                total_laps: 30,
                pit_window: janela(paragens),
                pit_stops: paragens,
                wear: Some([gasto; 4]),
                ..LapStart::default()
            };
            d.extend(s.on_lap(&v).map(|c| (n, c)));
        }
        d
    };
    // O jogo passa a dizer a paragem seguinte.
    let segue = |p| [(10, 12), (20, 22), (0, 0)][usize::from(p)];
    let bem = [6, 16, 26].map(|n| (n, StintCall::TyresOk));
    assert_eq!(corrida(&segue, 4.0), bem);
    // Ou não: já não se sabe onde acaba o stint, e só se diz que estão bem quando já chegam ao fim da
    // corrida sem parar.
    let fica = |_| (10, 12);
    assert_eq!(corrida(&fica, 4.0), [bem[0], bem[2]]);
    // Mas uns pneus que não chegam à paragem seguinte poupam-se, se se sabe qual ela é…
    let d = corrida(&segue, 6.5);
    assert_eq!(d[0], (4, StintCall::SaveTyres));
    assert!(d.contains(&(14, StintCall::SaveTyres)), "{d:?}");
    // … e "Pneus gastos" diz-se sempre: é o que se mede.
    let d = corrida(&fica, 6.5);
    let depois: Vec<_> = d.into_iter().filter(|x| x.0 > 10).collect();
    assert_eq!(
        depois,
        [(19, StintCall::TyresWorn), (29, StintCall::TyresWorn)]
    );
}

/// Sem se saber se há outra paragem, o que se diria fica na sombra, uma vez por jogo.
#[test]
fn what_is_not_sure_goes_to_the_shadow() {
    let mut s = Stint::new();
    let mut linhas = Vec::new();
    for n in 1..=30u8 {
        let paragens = (n - 1) / 10;
        let v = LapStart {
            race_rules: true,
            lap: n,
            total_laps: 30,
            pit_window: (10, 12),
            pit_stops: paragens,
            wear: Some([f32::from((n - 1) % 10) * 4.0; 4]),
            ..LapStart::default()
        };
        s.on_lap(&v);
        linhas.extend(s.take_shadow());
    }
    assert_eq!(linhas.len(), 1, "{linhas:?}");
    let l = &linhas[0];
    // Na 14 já se mediu o ritmo: 12 % mais 17 voltas a 4.
    assert_eq!((l.lap, l.rule), (14, UNSURE));
    assert_eq!(l.would_say, SAVE_TYRES);
    assert_eq!(l.values, [("no_fim_pct", 80.0)]);
}

/// O jogo não diz onde se para, e ninguém parou ainda. Se nem a poupar um jogo chegava ao fim abaixo do
/// limite, há uma paragem que não se conhece: não se pede para poupar por causa dela. "Pneus gastos" sai.
#[test]
fn without_a_window_one_set_must_be_able_to_reach_the_end() {
    let com = |voltas: u8, por_volta: f32, janela: (u8, u8)| Corrida {
        voltas,
        janela,
        tras: por_volta,
        frente: por_volta,
    };
    let (poupa, gastos) = (StintCall::SaveTyres, StintCall::TyresWorn);
    // 72 % no fim: a poupar ainda chega.
    assert_eq!(com(12, 6.0, (0, 0)).ditas(|_| {})[0], (4, poupa));
    // 90 ou 156 %: só o que se mede.
    assert_eq!(com(30, 3.0, (0, 0)).ditas(|_| {}), [(19, gastos)]);
    assert_eq!(com(52, 3.0, (0, 0)).ditas(|_| {}), [(19, gastos)]);
    // Já passou a janela sem parar: o mesmo.
    let d = com(52, 3.0, (8, 9)).ditas(|_| {});
    assert_eq!(d, [(5, StintCall::TyresOk), (19, gastos)]);
    // Fica na sombra, uma vez.
    let c = com(30, 3.0, (0, 0));
    let mut s = Stint::new();
    let mut linhas = Vec::new();
    for n in 1..=30 {
        s.on_lap(&c.volta(n, 1));
        linhas.extend(s.take_shadow());
    }
    assert_eq!(linhas.len(), 1, "{linhas:?}");
    assert_eq!((linhas[0].lap, linhas[0].rule), (4, UNSURE));
    // Se o jogo diz onde se para, sabe-se.
    assert_eq!(com(52, 3.0, (26, 28)).ditas(|_| {})[0], (4, poupa));
}

/// Uma corrida em modo de qualificação fica como antes das regras de corrida.
#[test]
fn outside_the_race_rules_the_reading_is_the_old_one() {
    let antes = |c: Corrida, folga: Option<f32>| {
        c.ditas(|v| {
            v.race_rules = false;
            v.fuel_laps = folga.map(|f| f32::from(v.total_laps - v.lap + 1) + f);
        })
    };
    let com = |tras: f32, frente: f32| Corrida {
        tras,
        frente,
        ..CORRIDA
    };
    // Bem até ao fim, ou a traseira só com 2 pontos a mais: calado.
    assert_eq!(antes(CORRIDA, None), []);
    assert_eq!(antes(com(1.0, 0.8), None), []);
    assert_eq!(antes(com(2.0, 1.6), None), [(11, StintCall::RearTyres)]);
    assert_eq!(antes(com(2.6, 2.6), None), [(11, StintCall::SaveTyres)]);
    // Sem janela, contava-se com o fim da corrida.
    assert_eq!(antes(com(5.0, 5.0), None)[0], (4, StintCall::SaveTyres));
    // O combustível nunca para mais voltas do que as que faltam.
    let d = antes(CORRIDA, Some(3.4));
    assert_eq!(d, [(11, StintCall::FuelLaps(10))]);
}

/// Mudou de propósito no P4: a leitura entre 45 e 60 % tem nome próprio (a frase é a mesma), por ter
/// menos pressa do que a de quem não chega ao fim do stint.
#[test]
fn worn_tyres_are_not_said_on_the_lap_of_the_stop() {
    // Paragem na 11, que começa com 50 %: a duas voltas do limite, mas já vai parar.
    let c = Corrida {
        janela: (11, 13),
        tras: 5.0,
        frente: 5.0,
        ..CORRIDA
    };
    let d = c.ditas(|_| {});
    assert_eq!(d[0], (7, StintCall::EaseTyres), "a leitura a meio");
    // Só se não parar na volta ideal é que se diz.
    assert_eq!(d[1], (12, StintCall::TyresWorn));
    // Nem se pede para poupar na volta em que se pára.
    let c = Corrida {
        janela: (4, 6),
        tras: 15.0,
        frente: 15.0,
        ..CORRIDA
    };
    assert_eq!(c.ditas(|v| v.lap = v.lap.min(4)), []);
}

#[test]
fn a_new_set_starts_over() {
    // Pára uma volta antes da última da janela (13).
    let c = Corrida {
        voltas: 40,
        janela: (13, 13),
        tras: 5.0,
        frente: 5.0,
    };
    let mut s = Stint::new();
    let mut d = Vec::new();
    for n in 1..=30u8 {
        // Pára no fim da volta 12: pneus novos na 13.
        let mut v = c.volta(n, if n < 13 { 1 } else { 13 });
        v.pit_stops = u8::from(n >= 13);
        d.extend(s.on_lap(&v).map(|c| (n, c)));
    }
    assert_eq!(
        d,
        [
            (4, StintCall::SaveTyres),
            (11, StintCall::TyresWorn),
            (23, StintCall::TyresWorn),
        ],
        "depois de parar não se sabe se há outra paragem: só o que se mede"
    );
}

#[test]
fn a_used_set_with_more_wear_is_a_new_set_too() {
    // Pára com 4 % por volta e monta um jogo já com 20 %: o salto não é desgaste, e o que se
    // disse do jogo anterior não cala o que este precisa.
    let mut s = Stint::new();
    for n in 1..=5u8 {
        let mut v = CORRIDA.volta(n, 1);
        v.wear = Some([4.0 * f32::from(n - 1); 4]);
        s.on_lap(&v);
    }
    let mut d = Vec::new();
    for n in 6..=10u8 {
        let mut v = CORRIDA.volta(n, 1);
        (v.pit_stops, v.pit_window) = (1, (18, 19));
        v.wear = Some([20.0 + 4.0 * f32::from(n - 6); 4]);
        d.extend(s.on_lap(&v).map(|c| (n, c)));
    }
    assert_eq!(
        d,
        [(9, StintCall::SaveTyres)],
        "medido com três voltas deste"
    );
}

#[test]
fn a_jump_in_the_wear_is_not_the_pace() {
    // Um pneu bloqueado leva 25 pontos numa volta: o ritmo continua a ser o das outras.
    let mut s = Stint::new();
    for n in 1..=5u8 {
        let mut v = CORRIDA.volta(n, 1);
        let salto = if n >= 3 { 25.0 } else { 0.0 };
        v.wear = Some([1.0 * f32::from(n - 1) + salto; 4]);
        s.on_lap(&v);
    }
    let rate = s.wear_rate().expect("três voltas limpas");
    assert!((rate - 1.0).abs() < 1e-3, "{rate}");
}

#[test]
fn laps_behind_the_safety_car_do_not_count_for_the_wear() {
    // Safety Car nas voltas 3 a 5: o desgaste dessas não é o normal, e não se diz nada nelas.
    let c = Corrida {
        voltas: 14,
        tras: 5.0,
        frente: 5.0,
        ..CORRIDA
    };
    let d = c.ditas(|v| v.neutral = (3..=5).contains(&v.lap));
    // As limpas: 1→2, 6→7 e 7→8.
    assert_eq!(d[0], (8, StintCall::SaveTyres));
    // Nas boxes também não.
    assert_eq!(c.ditas(|v| v.in_pits = true), []);
}

/// Um Safety Car que entra e sai a meio de uma volta também a estraga, e só a ela.
#[test]
fn a_safety_car_in_the_middle_of_the_lap_spoils_that_lap() {
    let mut s = Stint::new();
    let mut gasto = 0.0;
    for n in 1..=6u8 {
        let mut v = CORRIDA.volta(n, 1);
        v.wear = Some([gasto; 4]);
        s.on_lap(&v);
        // Três voltas inteiras: a 1, a 2 e a 4; depois a 2, a 4 e a 5.
        assert_eq!(s.wear_rate(), (n >= 5).then_some(5.0), "volta {n}");
        v.neutral = n == 3;
        s.on_lap(&v);
        // Atrás do Safety Car os pneus quase não se gastam.
        gasto += if n == 3 { 0.5 } else { 5.0 };
    }
}

#[test]
fn fuel_laps_once_past_half_and_when_it_is_tight() {
    // Folga grande: só a meio da corrida, com o número verdadeiro (treze a dez do fim).
    let folga = |v: &mut LapStart| {
        v.wear = None;
        v.fuel_laps = Some(f32::from(v.total_laps - v.lap + 1) + 3.4);
    };
    assert_eq!(CORRIDA.ditas(folga), [(11, StintCall::FuelLaps(13))]);
    // À justa: de 4 em 4 voltas, no máximo três vezes, e nunca promete mais do que tem.
    let justa = |v: &mut LapStart| {
        v.wear = None;
        v.fuel_laps = (v.lap >= 4).then(|| f32::from(v.total_laps - v.lap + 1) + 0.6);
    };
    assert_eq!(
        CORRIDA.ditas(justa),
        [
            (4, StintCall::FuelLaps(17)),
            (8, StintCall::FuelLaps(13)),
            (12, StintCall::FuelLaps(9)),
        ]
    );
    // Tão perto que pode ser o erro da medida: cala-se.
    let empate = |v: &mut LapStart| {
        v.wear = None;
        v.fuel_laps = Some(f32::from(v.total_laps - v.lap + 1) * 0.99);
    };
    assert_eq!(CORRIDA.ditas(empate), []);
    // Uma folga mais pequena do que esse erro também não promete o fim. Se ela crescer, ouve-se.
    let por_um_fio = |ate: u8| {
        move |v: &mut LapStart| {
            v.wear = None;
            let folga = if v.lap <= ate { 0.15 } else { 0.35 };
            v.fuel_laps = (v.lap >= 4).then(|| f32::from(v.total_laps - v.lap + 1) + folga);
        }
    };
    assert_eq!(CORRIDA.ditas(por_um_fio(20)), []);
    assert_eq!(
        CORRIDA.ditas(por_um_fio(15)),
        [(16, StintCall::FuelLaps(5))]
    );
    // Fora das regras de corrida, como sempre.
    let fora = |v: &mut LapStart| {
        por_um_fio(20)(v);
        v.race_rules = false;
    };
    assert_eq!(CORRIDA.ditas(fora)[0], (4, StintCall::FuelLaps(17)));
    // Não chega: um número destes parecia dizer que chega, e quem fala é o `car_health` ("Poupa combustível").
    // Sem as regras de corrida diz quanto há, como sempre.
    let falta = |race_rules: bool| {
        move |v: &mut LapStart| {
            v.wear = None;
            v.fuel_laps = (v.lap == 6).then_some(12.7);
            v.race_rules = race_rules;
        }
    };
    assert_eq!(CORRIDA.ditas(falta(true)), []);
    assert_eq!(CORRIDA.ditas(falta(false)), [(6, StintCall::FuelLaps(12))]);
    // Com a ordem de poupar em vigor é outra frase que fala: só fica a leitura a meio.
    let a_poupar = |v: &mut LapStart| {
        justa(v);
        v.saving_fuel = true;
    };
    assert_eq!(CORRIDA.ditas(a_poupar), [(11, StintCall::FuelLaps(10))]);
    // Já se disse fora daqui, antes do meio da corrida: a leitura não se repete.
    let mut s = Stint::new();
    for n in 1..=20 {
        let mut v = CORRIDA.volta(n, 1);
        folga(&mut v);
        if n == 6 {
            s.fuel_told(n);
        }
        assert_eq!(s.on_lap(&v), None, "volta {n}");
    }
}

#[test]
fn gaps_are_said_when_they_close() {
    let so_gaps = |f: &dyn Fn(u8) -> (Option<Gap>, Option<Gap>)| {
        CORRIDA.ditas(|v| {
            v.wear = None;
            (v.ahead, v.behind) = f(v.lap);
        })
    };
    // A apanhar o da frente, 0,3 s por volta desde a 8 (antes, longe demais).
    let d = so_gaps(&|n| {
        (
            gap(
                3,
                if n < 8 {
                    9_000
                } else {
                    5_300u32.saturating_sub(u32::from(n) * 300)
                },
            ),
            None,
        )
    });
    assert_eq!(
        d,
        [
            (8, StintCall::GapAhead(29)),
            (11, StintCall::GapAhead(20)),
            (14, StintCall::GapAhead(11)),
            (17, StintCall::GapAhead(2)),
        ]
    );
    // O de trás a chegar vem primeiro do que o da frente.
    let d = so_gaps(&|n| {
        let aproxima = 2_600 - u32::from(n.min(8)) * 200;
        (gap(3, aproxima), gap(5, aproxima))
    });
    assert_eq!(d[0], (3, StintCall::GapAhead(20)), "o de trás ainda a 2 s");
    assert_eq!(d[1], (6, StintCall::GapBehind(14)));
    // Todas as voltas outro carro à frente (eles é que mudam): não é aproximação, é calma.
    let d = so_gaps(&|n| {
        let ms = 3_900 - u32::from(n.min(8)) * 400;
        (gap(usize::from(n), ms), None)
    });
    assert!(d.len() > 2, "{d:?}");
    assert!(d.windows(2).all(|w| w[1].0 - w[0].0 >= GAP_CALM_LAPS));
}

#[test]
fn quiet_laps_get_a_gap_now_and_then_with_a_cap() {
    let longa = Corrida {
        voltas: 60,
        ..CORRIDA
    };
    let d = longa.ditas(|v| {
        v.wear = None;
        // Todas as voltas outro carro (o mesmo, à mesma distância, só se diz uma vez).
        v.ahead = gap(v.lap.into(), 4_000);
    });
    let voltas: Vec<u8> = d.iter().map(|x| x.0).collect();
    assert_eq!(voltas, [3, 8, 13, 18, 23, 28, 33, 38], "de 5 em 5, até 8");
    // Longe ou lado a lado: nada (lado a lado é com o spotter).
    for ms in [0, 100, 6_000, 90_000] {
        let d = CORRIDA.ditas(|v| {
            v.wear = None;
            v.ahead = gap(3, ms);
            v.behind = gap(4, ms);
        });
        assert_eq!(d, [], "{ms}");
    }
    // Com Safety Car, calado.
    let d = CORRIDA.ditas(|v| {
        v.wear = None;
        v.neutral = v.lap <= 9;
        v.ahead = gap(3, if v.lap <= 9 { 4_000 } else { 1_000 });
    });
    assert_eq!(d[0], (10, StintCall::GapAhead(10)));
    // E o pelotão que se junta atrás dele não é aproximação nossa: na 6 já podia falar, mas
    // só fala na 8, a leitura calma.
    let d = CORRIDA.ditas(|v| {
        v.wear = None;
        v.neutral = (4..=5).contains(&v.lap);
        v.ahead = gap(
            3,
            [4_000, 2_500, 1_500, 1_000][usize::from(v.lap.clamp(3, 6)) - 3],
        );
    });
    assert_eq!(
        d[..2],
        [(3, StintCall::GapAhead(40)), (8, StintCall::GapAhead(10))]
    );
}

/// A distância para o mesmo carro só se diz outra vez se mudou meio segundo; a que ele ouviu por perguntar
/// conta como dita.
#[test]
fn the_same_gap_is_not_said_again() {
    let corrida = |perguntou: Option<(u8, bool, Gap)>, f: &dyn Fn(u8) -> LapStart| {
        let mut s = Stint::new();
        let mut d = Vec::new();
        for n in 1..=20 {
            d.extend(s.on_lap(&f(n)).map(|c| (n, c)));
            if let Some((_, ahead, g)) = perguntou.filter(|p| p.0 == n) {
                s.gap_answered(n, ahead, g);
            }
        }
        d
    };
    let com = |n: u8, ahead: Option<Gap>, behind: Option<Gap>| LapStart {
        wear: None,
        ahead,
        behind,
        ..CORRIDA.volta(n, 1)
    };
    let a = StintCall::GapAhead;
    // Sempre a quatro segundos, mais uma ou duas décimas: uma vez.
    let parado = |n: u8| com(n, gap(3, 4_000 + u32::from(n % 3) * 100), None);
    assert_eq!(corrida(None, &parado), [(3, a(40))]);
    // Meio segundo mais longe, ou outro carro: outra vez.
    let foge = |n: u8| com(n, gap(3, if n < 10 { 4_000 } else { 4_500 }), None);
    assert_eq!(corrida(None, &foge), [(3, a(40)), (10, a(45))]);
    let outro = |n: u8| com(n, gap(if n < 10 { 3 } else { 4 }, 4_000), None);
    assert_eq!(corrida(None, &outro), [(3, a(40)), (10, a(40))]);
    // Se o da frente não tem novidade, fala-se do de trás.
    let dois = |n: u8| com(n, gap(3, 4_000), gap(5, 3_000));
    let d = [(3, a(40)), (8, StintCall::GapBehind(30))];
    assert_eq!(corrida(None, &dois), d);
    // Perguntou: a leitura dessa distância já não é precisa, e a do outro espera a vez dela.
    let g = |car, ms| Gap { car, ms };
    let pergunta = Some((2, true, g(3, 4_100)));
    assert_eq!(corrida(pergunta, &parado), []);
    let d = [(7, StintCall::GapBehind(30))];
    assert_eq!(corrida(pergunta, &dois), d);
    // A que saiu da fila sem se ouvir continua por dizer.
    let mut s = Stint::new();
    assert_eq!((1..=3).find_map(|n| s.on_lap(&parado(n))), Some(a(40)));
    s.unheard(a(40));
    assert_eq!(s.on_lap(&parado(4)), Some(a(41)));
    // Um pouco acima e um pouco abaixo de um segundo é a mesma frase: "um segundo".
    let quase = |n: u8| com(n, gap(3, if n < 5 { 1_010 } else { 985 }), None);
    assert_eq!(corrida(None, &quase), [(3, a(10))]);
    let nove = |n: u8| com(n, gap(3, if n < 5 { 1_010 } else { 940 }), None);
    assert_eq!(corrida(None, &nove), [(3, a(10)), (6, a(9))]);
    // Fora das regras de corrida fica como era.
    let antes = |n: u8| LapStart {
        race_rules: false,
        ..com(n, gap(3, 4_000), None)
    };
    assert_eq!(corrida(None, &antes).len(), 4);
}

/// Perguntado em qualquer volta, sem se saber da paragem: "estão bem" nunca vem a menos de três voltas de
/// "Pneus gastos". Perto do fim da corrida conta-se só até ela acabar.
#[test]
fn fine_now_is_not_worn_in_two_laps() {
    for por_volta in [4.0f32, 5.0, 6.0, 7.0, 7.4] {
        let c = Corrida {
            voltas: 25,
            tras: por_volta,
            frente: por_volta,
            ..CORRIDA
        };
        let mut s = Stint::new();
        let (mut bem, mut gastos) = (0, 0);
        for n in 1..=14u8 {
            let v = LapStart {
                pit_stops: 0,
                ..c.volta(n, 1)
            };
            s.on_lap(&v);
            if gastos == 0 && s.asks(&v) == Some(StintCall::TyresWorn) {
                gastos = n;
            }
            let tem = v.wear.unwrap()[0];
            if let Some(soon) = s.wear_soon(&v) {
                assert!((soon - tem - 5.0 * por_volta).abs() < 0.01, "volta {n}");
                bem = if soon < WORN_PCT { n } else { bem };
            }
        }
        assert!(bem > 0 && gastos >= bem + 3, "{por_volta}: {bem} {gastos}");
    }
    let mut s = Stint::new();
    let v = |n: u8| CORRIDA.volta(n, 1);
    for n in 1..=18 {
        s.on_lap(&v(n));
    }
    let (perto, fim) = (s.wear_soon(&v(18)), s.wear_at_the_end(&v(18)));
    assert_eq!(perto, fim.map(|e| e.1), "faltam três voltas");
}

/// Quem se aproxima devagar também conta: o que se disse deixa de ser verdade muito antes de mudar meio
/// segundo. E o que se sabe de um dos carros não cala o outro.
#[test]
fn a_car_that_closes_in_is_news() {
    let corre = |atras: &dyn Fn(u8) -> u32, a_frente: u32, perguntou: Option<u8>| {
        let mut s = Stint::new();
        let mut d = Vec::new();
        for n in 1..=20u8 {
            let v = LapStart {
                wear: None,
                ahead: gap(3, a_frente),
                behind: gap(5, atras(n)),
                ..CORRIDA.volta(n, 1)
            };
            d.extend(s.on_lap(&v).map(|c| (n, c)));
            if perguntou == Some(n) {
                let ms = a_frente;
                s.gap_answered(n, true, Gap { car: 3, ms });
            }
        }
        d
    };
    let b = StintCall::GapBehind;
    // Chega aos poucos, e fica logo abaixo de um segundo: ouve-se cada passo, e depois mais nada.
    let aos_poucos = |n: u8| {
        let voltas = [9_000, 2_600, 1_440, 1_440, 1_450, 1_200, 980, 970];
        let ms = voltas.get(usize::from(n) - 1).copied();
        ms.unwrap_or(950 + 10 * u32::from(n % 2))
    };
    let d = [(3, b(14)), (6, b(12)), (9, b(10))];
    assert_eq!(corre(&aos_poucos, 9_000, None), d);
    // Ora mais perto, ora mais longe, sempre no mesmo sítio: uma vez.
    let ioio = |n: u8| 1_100 + 300 * u32::from(n.is_multiple_of(2));
    assert_eq!(corre(&ioio, 9_000, None), [(3, b(11))]);
    // Perguntar pelo da frente não atrasa o aviso do de trás.
    let chega = |n: u8| match n {
        ..=4 => 9_000,
        n => 2_400u32.saturating_sub(500 * u32::from(n - 5)).max(900),
    };
    for perguntou in [None, Some(5)] {
        let d = corre(&chega, 4_000, perguntou);
        assert_eq!(d[..2], [(3, StintCall::GapAhead(40)), (7, b(14))], "{d:?}");
    }
    // A que esperava pela vez e não se ouviu volta logo, mesmo que entretanto ele pergunte pelo outro.
    let mut s = Stint::new();
    let sempre = |n: u8| [9_000, 2_600, 1_440, 1_200][usize::from(n.min(4)) - 1];
    let v = |n: u8| LapStart {
        wear: None,
        ahead: gap(3, 9_000),
        behind: gap(5, sempre(n)),
        ..CORRIDA.volta(n, 1)
    };
    assert_eq!((1..=3).find_map(|n| s.on_lap(&v(n))), Some(b(14)));
    let ms = 9_000;
    s.gap_answered(3, true, Gap { car: 3, ms });
    s.unheard(b(14));
    assert_eq!(s.on_lap(&v(4)), Some(b(12)));
}

#[test]
fn one_phrase_per_lap_and_only_in_a_race() {
    let mut s = Stint::new();
    let mut v = CORRIDA.volta(11, 1);
    v.fuel_laps = Some(13.0);
    v.ahead = gap(3, 2_000);
    assert_eq!(s.on_lap(&v), Some(StintCall::FuelLaps(13)));
    assert_eq!(s.on_lap(&v), None, "a mesma volta");
    // Sem número de voltas (treino, contrarrelógio) ou depois do fim: nada.
    for (lap, total) in [(5, 0), (0, 20), (21, 20)] {
        let v = LapStart {
            lap,
            total_laps: total,
            ..v
        };
        assert_eq!(Stint::new().on_lap(&v), None);
    }
}

/// O que não se ouviu diz-se na volta seguinte, com os números dela, e gasta a vez uma só vez.
#[test]
fn what_nobody_heard_is_said_on_the_next_lap() {
    // Nunca se ouve nada até à volta `ate`.
    let com = |c: Corrida, ate: u8, muda: &dyn Fn(&mut LapStart)| -> Vec<(u8, StintCall)> {
        let mut s = Stint::new();
        let mut ditas = Vec::new();
        for n in 1..=c.voltas {
            let mut v = c.volta(n, 1);
            muda(&mut v);
            let Some(call) = s.on_lap(&v) else { continue };
            ditas.push((n, call));
            if n < ate {
                s.unheard(call);
            }
        }
        ditas
    };
    let c = Corrida {
        janela: (14, 18),
        tras: 5.0,
        frente: 5.0,
        ..CORRIDA
    };
    let (poupa, gastos) = (StintCall::SaveTyres, StintCall::TyresWorn);
    assert_eq!(
        com(c, 6, &|_| {})[..3],
        [(4, poupa), (5, poupa), (6, poupa)]
    );
    assert_eq!(com(c, 6, &|_| {})[3..], [(11, gastos)]);
    assert_eq!(
        com(c, 13, &|_| {})[7..],
        [(11, gastos), (12, gastos), (13, gastos)]
    );
    // Combustível à justa: sem se ouvir, não conta para as voltas de descanso.
    let justo = |v: &mut LapStart| v.fuel_laps = Some(f32::from(v.total_laps - v.lap) + 1.5);
    let voltas = |d: Vec<(u8, StintCall)>| d.into_iter().map(|x| x.0).collect::<Vec<_>>();
    let ouvidas = voltas(com(CORRIDA, 0, &justo));
    let ate_a_3 = voltas(com(CORRIDA, ouvidas[0] + 2, &justo));
    assert_eq!(ate_a_3[..3], [ouvidas[0], ouvidas[0] + 1, ouvidas[0] + 2]);
    assert_eq!(
        ate_a_3.len(),
        ouvidas.len() + 2,
        "o máximo conta as que se ouviram"
    );
    // Distâncias: o mesmo.
    let perto = |v: &mut LapStart| v.behind = gap(7, 1_900 - 60 * u32::from(v.lap));
    let ouvidas = voltas(com(CORRIDA, 0, &perto));
    let depois = voltas(com(CORRIDA, ouvidas[0] + 1, &perto));
    assert_eq!(depois[..2], [ouvidas[0], ouvidas[0] + 1]);
}

/// A frase dos pneus saiu da fila depois de se ouvir quantas voltas o combustível dá: essa continua dita.
#[test]
fn a_phrase_that_comes_back_does_not_undo_the_others() {
    let c = Corrida {
        janela: (14, 18),
        tras: 5.0,
        frente: 5.0,
        ..CORRIDA
    };
    let mut s = Stint::new();
    let mut d = Vec::new();
    for n in 1..=12u8 {
        let mut v = c.volta(n, 1);
        v.fuel_laps = (n > 4).then(|| f32::from(20 - n + 1) + 0.6);
        let call = s.on_lap(&v);
        d.extend(call.map(|c| (n, c)));
        if n == 4 {
            s.fuel_told(4);
            s.unheard(call.unwrap());
        }
    }
    let combustivel = |c: &StintCall| matches!(c, StintCall::FuelLaps(_));
    let voltas: Vec<u8> = d
        .iter()
        .filter(|x| combustivel(&x.1))
        .map(|x| x.0)
        .collect();
    assert_eq!(voltas, [8, 12], "de quatro em quatro voltas: {d:?}");
    assert_eq!(
        d[..2],
        [(4, StintCall::SaveTyres), (5, StintCall::SaveTyres)]
    );
    // E uma leitura que já não é a última não apaga o que se ouviu depois dela.
    let mut s = Stint::new();
    let mut v = CORRIDA.volta(11, 1);
    v.fuel_laps = Some(13.0);
    let leitura = s.on_lap(&v).unwrap();
    s.fuel_told(11);
    s.unheard(leitura);
    let mut v = CORRIDA.volta(12, 1);
    v.fuel_laps = Some(12.0);
    assert_eq!(s.on_lap(&v), None);
}

#[test]
fn only_the_last_phrase_can_come_back() {
    let c = Corrida {
        janela: (14, 18),
        tras: 5.0,
        frente: 5.0,
        ..CORRIDA
    };
    let mut s = Stint::new();
    let primeira = (1..=4).find_map(|n| s.on_lap(&c.volta(n, 1)));
    assert_eq!(primeira, Some(StintCall::SaveTyres));
    // Outra frase, ou a mesma duas vezes: não muda nada.
    s.unheard(StintCall::TyresWorn);
    assert_eq!(s.on_lap(&c.volta(5, 1)), None);
    // Pneus novos: o que se disse dos outros já não interessa.
    let mut nova = c.volta(6, 6);
    nova.pit_stops = 1;
    assert_eq!(s.on_lap(&nova), None);
    let antes = format!("{s:?}");
    s.unheard(StintCall::SaveTyres);
    assert_eq!(format!("{s:?}"), antes);
}

#[test]
fn a_flashback_does_not_repeat_nor_invent() {
    let c = Corrida {
        voltas: 14,
        tras: 5.0,
        frente: 5.0,
        ..CORRIDA
    };
    let mut s = Stint::new();
    let mut d = Vec::new();
    for n in 1..=5 {
        d.extend(s.on_lap(&c.volta(n, 1)));
    }
    assert_eq!(d, [StintCall::SaveTyres]);
    // Volta à volta 4 (já começada) e faz a 5 outra vez: o ritmo continua o mesmo.
    s.on_flashback(4);
    assert_eq!(s.on_lap(&c.volta(4, 1)), None);
    assert_eq!(s.on_lap(&c.volta(5, 1)), None, "não repete");
    let rate = s.wear_rate().expect("três voltas medidas");
    assert!((rate - 5.0).abs() < 1e-3, "{rate}");
}

#[test]
fn broken_numbers_are_ignored() {
    for w in [f32::NAN, -3.0, 140.0] {
        let d = CORRIDA.ditas(|v| {
            v.wear = Some([w; 4]);
            v.fuel_laps = Some(if w < 0.0 { w } else { f32::NAN });
        });
        assert_eq!(d, [], "{w}");
    }
}

/// Cada frase que se pode dizer dá pedaços do catálogo, e o texto deles é o que se escreveu.
#[test]
fn every_phrase_is_in_the_catalog_word_for_word() {
    let yaml = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../voice/catalog/pt-PT.yaml"),
    )
    .unwrap();
    let texto = |id: &str| {
        let l = yaml
            .lines()
            .find(|l| l.contains(&format!("{{id: {id},")))
            .unwrap_or_else(|| panic!("{id}"));
        l.split('"').nth(1).unwrap().to_string()
    };
    let mut todas = vec![
        StintCall::SaveTyres,
        StintCall::EaseTyres,
        StintCall::RearTyres,
        StintCall::TyresOk,
    ];
    todas.push(StintCall::TyresWorn);
    todas.extend((1..=60).map(StintCall::FuelLaps));
    todas.extend((1..=50).map(StintCall::GapAhead));
    todas.extend((1..=50).map(StintCall::GapBehind));
    for c in todas {
        let ids = crate::speech::pieces(&c.text()).unwrap_or_else(|| panic!("{c:?}"));
        assert!(ids.iter().all(|i| crate::speech::in_catalog(i)), "{ids:?}");
        let junto: Vec<String> = ids.iter().map(|i| texto(i)).collect();
        assert_eq!(junto.join(" "), c.text(), "{c:?}");
    }
    assert_eq!(
        pieces("Tens combustível para mais sessenta e uma voltas."),
        None
    );
    assert_eq!(pieces("Estás a dormir do carro da frente."), None);
    assert_eq!(gap_said_ahead(&StintCall::GapAhead(9).text()), Some(true));
    assert_eq!(gap_said_ahead(&StintCall::GapBehind(9).text()), Some(false));
    assert_eq!(gap_said_ahead(WORN), None);
}
