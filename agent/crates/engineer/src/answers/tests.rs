use std::collections::BTreeSet;
use std::path::Path;

use super::*;
use crate::speech::pieces;

pub(super) const LINGUAS: [Lingua; 4] = [Lingua::PtPt, Lingua::PtBr, Lingua::EsEs, Lingua::EnGb];
/// As frases que este passo trouxe: uma biblioteca de voz antiga não as tem.
const NOVAS: [&str; 3] = ["pit.ask_in_game", "tyres.ok", "energy.battery_half"];
/// As que ainda não têm áudio: sem elas, essas respostas ficam no painel.
const POR_GRAVAR: [&str; 6] = [
    "fuel.just_enough",
    "tyres.not_to_end",
    "pit.already",
    "gap.leading",
    "energy.above_half",
    "energy.below_half",
];
const PARAGENS: [Stop; 4] = [
    Stop::Now,
    Stop::OnLap(10),
    Stop::WaitsFor(12),
    Stop::NoReminder,
];

/// O que está gravado nesta língua, sem os pedaços `sem`.
pub(super) fn gravadas(l: Lingua, sem: &[&str]) -> Recorded {
    gravadas_com(l, sem, &[])
}

/// O mesmo, com os pedaços `mais`, como se já tivessem áudio.
fn gravadas_com(l: Lingua, sem: &[&str], mais: &[&str]) -> Recorded {
    let f = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../voice")
        .join(l.code())
        .join("manifest.json");
    let m: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    let mut ids: BTreeSet<String> = m["frases"].as_object().unwrap().keys().cloned().collect();
    ids.extend(mais.iter().map(|s| s.to_string()));
    let sem: Vec<String> = sem.iter().map(|s| s.to_string()).collect();
    Recorded::new(move |t| {
        pieces(t).is_some_and(|p| p.iter().all(|id| ids.contains(id) && !sem.contains(id)))
    })
}

/// Uma corrida inventada, a meio.
fn factos() -> Facts {
    Facts {
        lap: 9,
        measures_fuel: true,
        fuel_laps: Some(12.7),
        position: 5,
        ahead_ms: Some(1_230),
        behind_ms: Some(2_480),
        last: Some(83_456),
        best: Some((3, 82_123)),
        no_valid_lap: false,
        pit_window: Some((12, 16)),
        wear: Some([22.0, 24.0, 18.0, 19.0]),
        battery_pct: Some(50.0),
        compares_corners: true,
        laps_to_go: Some(12),
        fuel_to_go: Some(11.6),
        losses: Some(Losses {
            worst: [Some((7, 412.0)), Some((3, 180.0)), Some((9, 12.0))],
            unnamed: None,
        }),
        ..Facts::default()
    }
}

/// O que se ouve com a voz de hoje.
fn diz(q: Question, f: &Facts) -> String {
    let g = gravadas(Lingua::PtPt, &POR_GRAVAR);
    answer(q, f, &g, Lingua::PtPt).say
}

/// O que se ouve quando as que faltam estiverem gravadas.
fn diz_com_tudo(q: Question, f: &Facts) -> String {
    let g = gravadas_com(Lingua::PtPt, &[], &POR_GRAVAR);
    answer(q, f, &g, Lingua::PtPt).say
}

#[test]
fn each_question_has_its_phrase() {
    use Question::*;
    let f = factos();
    for (q, quer) in [
        (Fuel, "Tens combustível para mais doze voltas."),
        (
            GapAhead,
            "Estás a um segundo e duas décimas do carro da frente.",
        ),
        (
            GapBehind,
            "Estás a dois segundos e cinco décimas do carro de trás.",
        ),
        (LastLap, "A tua última volta foi de 1:23,456."),
        (BestLap, "A tua melhor volta foi a volta 3: 1:22,123."),
        (PitWindow, "Paramos na volta 12."),
        (Tyres, "Os pneus estão bem."),
        (Battery, "Bateria a meio."),
        (WhereLosing, "Onde perdeste mais tempo foi na curva 7."),
        (Race, VER_PAINEL),
    ] {
        assert_eq!(diz(q, &f), quer);
    }
}

/// Com dado e sem dado, com e sem as frases novas, nas 4 línguas: há sempre voz, e o ecrã nunca fica vazio.
#[test]
fn an_answer_always_has_audio() {
    let casos = [
        factos(),
        Facts::default(),
        Facts {
            fuel_laps: Some(0.4),
            ahead_ms: Some(30),
            behind_ms: Some(48_000),
            last: Some(900_000),
            best: Some((200, 83_000)),
            pit_window: Some((70, 74)),
            wear: Some([f32::NAN, 1.0, 1.0, 1.0]),
            battery_pct: Some(20.0),
            ..factos()
        },
        Facts {
            fuel_laps: Some(f32::INFINITY),
            ahead_ms: Some(u32::MAX),
            behind_ms: Some(0),
            pit_window: Some((255, 0)),
            wear: Some([900.0; 4]),
            battery_pct: Some(f32::NAN),
            tyres_end: Some((Some(f32::NAN), f32::NAN)),
            fuel_to_go: Some(f32::NAN),
            laps_to_go: Some(0),
            losses: Some(Losses {
                worst: [Some((200, f32::INFINITY)), None, None],
                unnamed: Some(f32::INFINITY),
            }),
            lap: 255,
            ..factos()
        },
        Facts {
            fuel_laps: Some(300.0),
            wear: Some([100.0; 4]),
            tyres_end: Some((Some(200.0), 400.0)),
            battery_pct: Some(0.0),
            fuel_short: true,
            losses: Some(Losses::default()),
            position: 0,
            asked_stop: Some(9),
            pit_stops: 1,
            ..factos()
        },
    ];
    for l in LINGUAS {
        for sem in [&NOVAS[..], &[]] {
            let g = gravadas(l, sem);
            for f in &casos {
                for q in Question::ALL {
                    let a = answer(q, f, &g, l);
                    assert!(g.can_say(&a.say), "{l:?} {q:?}: {}", a.say);
                    assert!(a.screen.len() > 5, "{q:?}");
                }
                for quando in PARAGENS {
                    let a = stop(quando, f, &g, l);
                    assert!(g.can_say(&a.say) && !a.screen.is_empty());
                }
            }
        }
    }
}

/// "Afinal não" e "repete" sem nada para repetir também se ouvem, em qualquer língua.
#[test]
fn the_short_answers_also_have_audio() {
    for l in LINGUAS {
        let g = gravadas(l, &[]);
        let (fica, nada) = (stay_out(&g, l), nothing_to_repeat(&g, l));
        for next in [None, Some(12)] {
            let a = not_this_lap(next, &g, l);
            assert_eq!(a.say, FICA_FORA);
            assert_eq!(a.screen.contains("12"), next.is_some(), "{a:?}");
        }
        let outro = other_car(&g, l);
        assert_eq!(outro.say, VER_PAINEL);
        assert!(!outro.screen.contains(|c: char| c.is_ascii_digit()));
        assert_eq!(
            (fica.say.as_str(), nada.say.as_str()),
            (FICA_FORA, VER_PAINEL)
        );
        assert!(fica.screen.len() > 5 && nada.screen.len() > 5);
        // Sem essa gravação, o painel.
        assert_eq!(stay_out(&gravadas(l, &["pit.stay_out"]), l).say, VER_PAINEL);
    }
}

/// O que não se mediu não se diz: vê-se no painel que não se sabe, e nunca lá aparece um número.
#[test]
fn what_is_not_known_is_never_said() {
    let nada = Facts::default();
    for l in LINGUAS {
        let g = gravadas(l, &[]);
        for q in Question::ALL {
            let a = answer(q, &nada, &g, l);
            assert_eq!(a.say, VER_PAINEL, "{q:?}");
            assert!(!a.screen.contains(|c: char| c.is_ascii_digit()), "{a:?}");
        }
    }
    // Zero segundos é o jogo a não dizer.
    let zero = Facts {
        ahead_ms: Some(0),
        behind_ms: Some(0),
        ..factos()
    };
    assert_eq!(diz(Question::GapAhead, &zero), VER_PAINEL);
    assert_eq!(diz(Question::GapBehind, &zero), VER_PAINEL);
}

#[test]
fn the_fuel_is_never_rounded_up() {
    let com = |laps| {
        let f = Facts {
            fuel_laps: Some(laps),
            fuel_to_go: None,
            ..factos()
        };
        diz(Question::Fuel, &f)
    };
    assert_eq!(com(1.99), "Tens combustível para mais uma volta.");
    assert_eq!(com(60.9), "Tens combustível para mais sessenta voltas.");
    // Menos de uma volta, ou mais do que as gravadas: só no painel.
    assert_eq!(com(0.99), VER_PAINEL);
    assert_eq!(com(61.0), VER_PAINEL);
}

/// O número quer sempre dizer que chega. Se falta mesmo, ouve-se a ordem, e o ecrã diz quanto; se pode ser só
/// o erro da medida, só o ecrã.
#[test]
fn a_number_of_laps_always_means_enough() {
    let com = |tem: f32, short: bool, l: Lingua| {
        let f = Facts {
            fuel_laps: Some(tem),
            fuel_to_go: Some(13.7),
            fuel_short: short,
            ..factos()
        };
        let a = answer(Question::Fuel, &f, &gravadas(l, &POR_GRAVAR), l);
        (a.say, a.screen)
    };
    let falta = [
        "Combustível para mais 12,3 voltas. Falta para 1,4 voltas.",
        "Combustível para mais 12,3 voltas. Falta para 1,4 voltas.",
        "Combustible para 12,3 vueltas más. Falta para 1,4 vueltas.",
        "Fuel for 12.3 more laps. Short by 1.4 laps.",
    ];
    for (l, ecra) in LINGUAS.into_iter().zip(falta) {
        assert_eq!(com(12.3, true, l), (SAVE_FUEL.into(), ecra.into()));
    }
    let justo = com(13.5, false, Lingua::PtPt);
    assert_eq!(justo.0, VER_PAINEL);
    assert!(
        justo.1.ends_with("À justa para chegar ao fim."),
        "{justo:?}"
    );
    let chega = com(13.8, false, Lingua::PtPt);
    assert_eq!(chega.0, "Tens combustível para mais treze voltas.");
    assert_eq!(chega.1, "Combustível para mais 13,8 voltas.");
}

/// "Para mais cinco voltas" a quem tem cinco por fazer quer dizer que chega: só com mais folga do que o erro da
/// medida. Senão está à justa, e diz-se isso mesmo quando houver áudio.
#[test]
fn the_same_number_as_the_laps_to_go_needs_some_room() {
    let com = |tem: f32, falta: f32| {
        let f = Facts {
            fuel_laps: Some(tem),
            fuel_to_go: Some(falta),
            ..factos()
        };
        let a = answer(
            Question::Fuel,
            &f,
            &gravadas(Lingua::PtPt, &POR_GRAVAR),
            Lingua::PtPt,
        );
        (a.say, a.screen, diz_com_tudo(Question::Fuel, &f))
    };
    let justo = "À justa para chegar ao fim.";
    // (Com 16 por fazer, o erro da medida é maior.)
    for (tem, falta) in [(4.9, 5.0), (5.0, 5.0), (5.15, 5.0), (16.25, 16.0)] {
        let (diz, ecra, com_tudo) = com(tem, falta);
        assert_eq!(
            (diz.as_str(), com_tudo.as_str()),
            (VER_PAINEL, COMBUSTIVEL_A_JUSTA)
        );
        assert!(ecra.ends_with(justo), "{tem} {falta}: {ecra}");
    }
    let cinco = "Tens combustível para mais cinco voltas.";
    let quatro = "Tens combustível para mais quatro voltas.";
    // (A meio da volta, "quatro" a quem faltam 4,6 não promete o fim.)
    for (tem, falta, certo) in [(5.25, 5.0, cinco), (5.1, 4.6, cinco), (4.7, 4.6, quatro)] {
        let (diz, ecra, com_tudo) = com(tem, falta);
        assert_eq!((diz.as_str(), com_tudo.as_str()), (certo, certo));
        assert!(!ecra.contains(justo), "{tem} {falta}: {ecra}");
    }
}

/// As respostas que só o painel dava, e o engenheiro sabia: ouvem-se assim que houver áudio. Até lá, o painel.
#[test]
fn what_he_knows_is_said_as_soon_as_it_is_recorded() {
    let f = factos();
    let bateria = |pct| Facts {
        battery_pct: Some(pct),
        ..f
    };
    let pneus = |fim| Facts {
        wear: Some([12.0, 12.0, 9.0, 9.0]),
        tyres_end: Some((None, fim)),
        ..f
    };
    let parou = Facts { pit_stops: 1, ..f };
    let primeiro = Facts {
        position: 1,
        ahead_ms: None,
        ..f
    };
    use Question::*;
    for (q, f, certo) in [
        (Battery, bateria(16.0), MENOS_DE_METADE),
        (Battery, bateria(29.0), MENOS_DE_METADE),
        (Battery, bateria(71.0), MAIS_DE_METADE),
        (Battery, bateria(89.0), MAIS_DE_METADE),
        (PitWindow, parou, JA_PARASTE),
        (GapAhead, primeiro, EM_PRIMEIRO),
        (TyresLast, pneus(80.0), PNEUS_NAO_AGUENTAM),
        (TyresLast, pneus(130.0), PNEUS_NAO_AGUENTAM),
    ] {
        assert_eq!(diz_com_tudo(q, &f), certo, "{q:?}");
        assert_eq!(diz(q, &f), VER_PAINEL, "{q:?}");
    }
    // Parou, mas a paragem obrigatória ainda está por fazer: o ecrã di-lo em cada língua.
    let por_fazer = Facts {
        compound_due: true,
        ..parou
    };
    assert_eq!(diz_com_tudo(PitWindow, &por_fazer), VER_PAINEL);
    for (l, falta) in [
        (Lingua::PtPt, "Falta usar outro composto."),
        (Lingua::PtBr, "Falta usar outro composto."),
        (Lingua::EsEs, "Falta usar otro compuesto."),
        (Lingua::EnGb, "You still have to use another compound."),
    ] {
        let a = answer(PitWindow, &por_fazer, &Recorded::default(), l);
        assert!(a.screen.ends_with(falta), "{a:?}");
    }
    // Entre os dois limites não se diz nem que sim nem que não. A quem pergunta como estão, não se fala do fim.
    assert_eq!(diz_com_tudo(TyresLast, &pneus(79.0)), VER_PAINEL);
    assert_ne!(diz_com_tudo(Tyres, &pneus(90.0)), PNEUS_NAO_AGUENTAM);
    // Uma ordem que já vale, e o que há a fazer à bateria, servem-lhe mais.
    let poupa = Facts {
        save_tyres: true,
        ..pneus(90.0)
    };
    assert_eq!(diz_com_tudo(TyresLast, &poupa), SAVE_TYRES);
    let esquecido = Facts {
        mode_left_on: true,
        ..bateria(80.0)
    };
    assert_eq!(diz_com_tudo(Battery, &esquecido), MODO_MEDIO);
    // Sem se saber o lugar, a distância não se inventa.
    let sem_lugar = Facts {
        position: 0,
        ..primeiro
    };
    assert_eq!(diz_com_tudo(GapAhead, &sem_lugar), VER_PAINEL);
}

/// Onde perde tempo, com o que se mediu; ou porque não se sabe. Quantas voltas faltam e em que lugar vai,
/// no ecrã.
#[test]
fn where_he_loses_time_and_how_the_race_goes() {
    let com = |q, f: Facts, l| answer(q, &f, &gravadas(l, &[]), l);
    let onde = |losses, compares_corners, l| {
        let f = Facts {
            losses,
            compares_corners,
            ..factos()
        };
        com(Question::WhereLosing, f, l)
    };
    let perde = factos().losses;
    let ecra = [
        "Onde perdes mais tempo por volta: curva 7 (0,4 s), curva 3 (0,2 s).",
        "Onde você perde mais tempo por volta: curva 7 (0,4 s), curva 3 (0,2 s).",
        "Donde pierdes más tiempo por vuelta: curva 7 (0,4 s), curva 3 (0,2 s).",
        "Where you lose most time per lap: corner 7 (0.4 s), corner 3 (0.2 s).",
    ];
    for (l, ecra) in LINGUAS.into_iter().zip(ecra) {
        let a = onde(perde, true, l);
        assert_eq!(a.say, "Onde perdeste mais tempo foi na curva 7.");
        assert_eq!(a.screen, ecra);
        // Perde pouco em todas, ou ainda não se sabe: só o ecrã, que diz porquê.
        let pouco = Losses {
            worst: [Some((7, 59.0)), None, None],
            unnamed: None,
        };
        let porque = [
            onde(Some(pouco), true, l),
            onde(None, true, l),
            onde(None, false, l),
        ];
        assert!(porque.iter().all(|a| a.say == VER_PAINEL), "{porque:?}");
        assert_ne!(porque[0].screen, porque[1].screen);
        assert_ne!(porque[1].screen, porque[2].screen);
    }
    // Acabou de ouvir "Curva 7: mais duas décimas.": diz-se-lhe a pior, mesmo que por volta custe pouco, e o ecrã
    // mostra também o que ouviu. Sem voltas que cheguem, só o ecrã.
    let logo_a_seguir = |worst: Option<f32>, l| {
        let f = Facts {
            losses: worst.map(|ms| Losses {
                worst: [Some((7, ms)), None, None],
                unnamed: None,
            }),
            just_lost: Some((7, 299.0)),
            ..factos()
        };
        let a = com(Question::WhereLosing, f, l);
        (a.say, a.screen)
    };
    let pior = "Onde perdeste mais tempo foi na curva 7.".to_string();
    let (diz, ecra) = logo_a_seguir(Some(412.0), Lingua::PtPt);
    assert_eq!(diz, pior);
    assert_eq!(
        ecra,
        "Há pouco perdeste 0,2 s na curva 7. Onde perdes mais tempo por volta: curva 7 (0,4 s)."
    );
    let (diz, ecra) = logo_a_seguir(None, Lingua::PtPt);
    assert_eq!(diz, VER_PAINEL);
    assert!(ecra.starts_with("Há pouco perdeste 0,2 s na curva 7. Ainda não há voltas"));
    for (l, ecra) in LINGUAS.into_iter().zip([
        "Há pouco perdeste 0,2 s na curva 7.",
        "Há pouco você perdeu 0,2 s na curva 7.",
        "Hace poco has perdido 0,2 s en la curva 7.",
        "A moment ago you lost 0.2 s in corner 7.",
    ]) {
        assert_eq!(logo_a_seguir(Some(20.0), l), (pior.clone(), ecra.into()));
    }
    // E uma curva que se lia "(0,0 s)" não aparece.
    assert_eq!(
        logo_a_seguir(Some(42.0), Lingua::PtPt).1,
        "Há pouco perdeste 0,2 s na curva 7."
    );
    // Perde mais numa zona que afinal são duas curvas: a seguinte não é "onde perdeste mais tempo", e voltas
    // não faltam. O ecrã diz as duas coisas.
    let sem_numero = |ms, l| {
        let losses = perde.map(|p| Losses {
            unnamed: Some(ms),
            ..p
        });
        onde(losses, true, l)
    };
    let ecra = [
        "Onde perdes mais tempo por volta: uma zona sem número de curva certo (0,9 s). Depois: curva 7 (0,4 s), \
         curva 3 (0,2 s).",
        "Onde você perde mais tempo por volta: um trecho sem número de curva certo (0,9 s). Depois: curva 7 \
         (0,4 s), curva 3 (0,2 s).",
        "Donde pierdes más tiempo por vuelta: una zona sin número de curva claro (0,9 s). Después: curva 7 \
         (0,4 s), curva 3 (0,2 s).",
        "Where you lose most time per lap: a section without a clear corner number (0.9 s). Then: corner 7 \
         (0.4 s), corner 3 (0.2 s).",
    ];
    for (l, ecra) in LINGUAS.into_iter().zip(ecra) {
        let a = sem_numero(900.0, l);
        assert_eq!((a.say.as_str(), a.screen.as_str()), (VER_PAINEL, ecra));
    }
    let so_ela = Losses {
        unnamed: Some(900.0),
        ..Losses::default()
    };
    let a = onde(Some(so_ela), true, Lingua::PtPt).screen;
    assert!(a.ends_with("curva certo (0,9 s)."), "{a}");
    let corrida = |position, laps_to_go, l| {
        let f = Facts {
            position,
            laps_to_go,
            ..factos()
        };
        com(Question::Race, f, l).screen
    };
    let pt = |p, n| corrida(p, n, Lingua::PtPt);
    let tudo = "Vais em 5.º lugar. Faltam 12 voltas, a contar com esta.";
    assert_eq!(pt(5, Some(12)), tudo);
    assert_eq!(pt(0, Some(1)), "É a última volta.");
    assert_eq!(pt(5, None), "Vais em 5.º lugar.");
    assert_eq!(
        corrida(5, Some(2), Lingua::EnGb),
        "You are P5. 2 laps to go, counting this one."
    );
}

#[test]
fn a_far_car_is_more_than_ten_seconds_away() {
    let com = |ms| {
        let f = Facts {
            ahead_ms: Some(ms),
            behind_ms: Some(ms),
            ..factos()
        };
        (diz(Question::GapAhead, &f), diz(Question::GapBehind, &f))
    };
    assert_eq!(com(10_000).0, "Estás a dez segundos do carro da frente.");
    assert_eq!(com(10_051).0, LONGE_DO_DA_FRENTE);
    assert_eq!(com(95_000).1, LONGE_DO_DE_TRAS);
    assert_eq!(com(49).0, VER_PAINEL);
}

/// "Ainda não tens nenhuma volta válida" só quando se viram todas as voltas e nenhuma conta.
#[test]
fn no_valid_lap_only_when_it_is_true() {
    let mut f = Facts {
        last: None,
        best: None,
        no_valid_lap: true,
        ..factos()
    };
    for q in [Question::LastLap, Question::BestLap] {
        assert_eq!(diz(q, &f), SEM_VOLTA_VALIDA);
    }
    // A app abriu a meio da corrida: pode haver uma que ela não viu.
    f.no_valid_lap = false;
    assert_eq!(diz(Question::BestLap, &f), VER_PAINEL);
    // Há melhor volta: não se diz que não há nenhuma.
    f = Facts {
        last: None,
        no_valid_lap: true,
        ..factos()
    };
    assert_eq!(diz(Question::LastLap, &f), VER_PAINEL);
}

#[test]
fn the_stop_lap_is_only_the_one_the_game_gave() {
    let com = |lap, pit_stops, pit_window| {
        let f = Facts {
            lap,
            pit_stops,
            pit_window,
            ..factos()
        };
        diz(Question::PitWindow, &f)
    };
    let janela = Some((12, 16));
    assert_eq!(com(11, 0, janela), "Paramos na volta 12.");
    for lap in 12..=16 {
        assert_eq!(com(lap, 0, janela), WINDOW_OPEN);
    }
    assert_eq!(com(17, 0, janela), VER_PAINEL);
    assert_eq!(com(5, 0, None), VER_PAINEL);
    // Depois de parar, a volta ideal pode ser a da paragem que já se fez.
    for lap in 1..=22 {
        assert_eq!(com(lap, 1, janela), VER_PAINEL);
    }
    // Janela de uma volta só.
    assert_eq!(com(12, 0, Some((12, 12))), WINDOW_OPEN);
    assert_eq!(com(13, 0, Some((12, 12))), VER_PAINEL);
}

/// Na volta em que o engenheiro manda parar, "Janela de paragem aberta." dizia-lhe que ainda podia esperar.
/// Depois de uma paragem, só conta a janela que já é a da seguinte.
#[test]
fn the_answer_agrees_with_the_order_and_with_the_next_stop() {
    let ordem = Facts {
        lap: 12,
        box_now: true,
        ..factos()
    };
    assert_eq!(diz(Question::PitWindow, &ordem), BOX_NESTA_VOLTA);
    let tarde = Facts {
        late_in_lap: true,
        ..ordem
    };
    assert_eq!(diz(Question::PitWindow, &tarde), WINDOW_OPEN);
    // Já com a janela passada: quem manda são os pneus gastos.
    let passou = Facts { lap: 18, ..ordem };
    assert_eq!(diz(Question::PitWindow, &passou), BOX_NESTA_VOLTA);
    for compound_due in [false, true] {
        let seguinte = Facts {
            pit_stops: 1,
            next_window: true,
            compound_due,
            ..factos()
        };
        assert_eq!(diz(Question::PitWindow, &seguinte), "Paramos na volta 12.");
        let l = Lingua::PtPt;
        let vou = stop(Stop::WaitsFor(12), &seguinte, &gravadas(l, &[]), l);
        assert!(vou.screen.contains("12 a 16"), "{}", vou.screen);
        let antiga = Facts {
            next_window: false,
            ..seguinte
        };
        assert_eq!(diz(Question::PitWindow, &antiga), VER_PAINEL);
    }
}

/// Depois de "box na próxima volta", "quando paramos?" responde com a volta que ele pediu.
#[test]
fn the_lap_he_asked_for_wins() {
    let com = |asked, late_in_lap| {
        let f = Facts {
            asked_stop: Some(asked),
            late_in_lap,
            ..factos()
        };
        answer(
            Question::PitWindow,
            &f,
            &gravadas(Lingua::PtPt, &[]),
            Lingua::PtPt,
        )
    };
    assert_eq!(com(10, true).say, "Paramos na volta 10.");
    assert_eq!(com(10, false).screen, "Pediste para parar na volta 10.");
    assert_eq!(com(9, false).say, BOX_NESTA_VOLTA);
    // Já não dá para entrar nesta: não se manda.
    assert_eq!(com(9, true).say, VER_PAINEL);
}

#[test]
fn the_tyres_are_fine_only_when_they_are() {
    let com = |worst, save_tyres, tyres_doubt| {
        let f = Facts {
            wear: Some([10.0, worst, 5.0, 5.0]),
            save_tyres,
            tyres_doubt,
            ..factos()
        };
        diz(Question::Tyres, &f)
    };
    assert_eq!(com(44.0, false, false), PNEUS_BEM);
    // Quem só pergunta não leva uma ordem: vê os números.
    assert_eq!(com(45.0, false, false), VER_PAINEL);
    assert_eq!(com(45.0, true, false), SAVE_TYRES);
    assert_eq!(com(60.0, false, false), WORN);
    assert_eq!(com(60.0, true, true), WORN);
    // Já se pediu para os poupar: dizer agora que estão bem era o contrário.
    assert_eq!(com(20.0, true, true), SAVE_TYRES);
    assert_eq!(com(20.0, false, true), VER_PAINEL);
}

/// A mesma verdade da leitura a meio do stint: a ordem que está em vigor, "Pneus gastos" umas voltas antes do
/// limite, e "estão bem" só se também chegam bem à paragem que se conhece. (Mudou de propósito: sem se saber da
/// paragem contava-se até ao fim da corrida, e pneus com 10 % nunca estavam bem.)
#[test]
fn the_answer_about_the_tyres_does_not_contradict_the_readings() {
    let com = |f: Facts| diz(Question::Tyres, &f);
    let base = || Facts {
        wear: Some([30.0, 30.0, 20.0, 20.0]),
        ..factos()
    };
    let bem_ate = |stop: Option<f32>, end: f32| Facts {
        tyres_end: Some((stop, end)),
        ..base()
    };
    assert_eq!(com(base()), PNEUS_BEM);
    assert_eq!(com(bem_ate(Some(44.0), 80.0)), PNEUS_BEM);
    assert_eq!(com(bem_ate(Some(46.0), 80.0)), VER_PAINEL);
    // Quem já ouviu que estavam bem não ouve outra coisa por um ponto.
    let ja_ouviu = |f: Facts| Facts {
        tyres_said_fine: true,
        ..f
    };
    assert_eq!(com(ja_ouviu(bem_ate(Some(49.0), 80.0))), PNEUS_BEM);
    assert_eq!(com(ja_ouviu(bem_ate(Some(51.0), 80.0))), VER_PAINEL);
    // Não se sabe quando para: estão bem agora, e o ecrã diz como chegam ao fim.
    for end in [46.0, 98.0] {
        let f = bem_ate(None, end);
        assert_eq!(com(f), PNEUS_BEM);
        let ecra = answer(
            Question::Tyres,
            &f,
            &gravadas(Lingua::PtPt, &[]),
            Lingua::PtPt,
        );
        let fim = format!("A este ritmo, {end} % no fim da corrida.");
        assert!(ecra.screen.ends_with(&fim), "{}", ecra.screen);
    }
    // … e se nas próximas voltas não chegam a gastos: não se diz que estão bem a quem ouve o contrário a
    // seguir. Se se sabe quando para, é a paragem que conta.
    let daqui_a_pouco = |stop, soon| Facts {
        tyres_soon: Some(soon),
        ..bem_ate(stop, 98.0)
    };
    assert_eq!(com(daqui_a_pouco(None, 59.0)), PNEUS_BEM);
    assert_eq!(com(daqui_a_pouco(None, 60.0)), VER_PAINEL);
    assert_eq!(com(daqui_a_pouco(None, f32::NAN)), VER_PAINEL);
    assert_eq!(com(daqui_a_pouco(Some(44.0), 60.0)), PNEUS_BEM);
    let traseira = Facts {
        rear_tyres: true,
        ..base()
    };
    assert_eq!(com(traseira), REAR_TYRES);
    // Afinal não chegam ao fim: a ordem é essa.
    let as_duas = Facts {
        save_tyres: true,
        ..traseira
    };
    assert_eq!(com(as_duas), SAVE_TYRES);
    let gastos = Facts {
        tyres_worn: true,
        ..as_duas
    };
    assert_eq!(com(gastos), WORN);
}

/// Só chega por se estar a poupar: a resposta é a ordem, sem um número que o faça deixar de poupar. O ecrã
/// diz porquê.
#[test]
fn fuel_that_is_only_enough_while_saving_is_answered_with_the_order() {
    let f = Facts {
        fuel_only_saving: true,
        ..factos()
    };
    for (l, ecra) in [
        (
            Lingua::PtPt,
            "Combustível: só chega se continuares a poupar.",
        ),
        (
            Lingua::PtBr,
            "Combustível: só chega se você continuar poupando.",
        ),
        (Lingua::EsEs, "Combustible: solo llega si sigues ahorrando."),
        (Lingua::EnGb, "Fuel: only enough if you keep saving."),
    ] {
        let a = answer(Question::Fuel, &f, &gravadas(l, &[]), l);
        assert_eq!((a.say.as_str(), a.screen.as_str()), (SAVE_FUEL, ecra));
        // Nunca se mediu o que gasta sem poupar: não se diz que "só" chega assim, diz-se que não se sabe.
        let sem_medida = Facts {
            fuel_unmeasured: true,
            ..f
        };
        let b = answer(Question::Fuel, &sem_medida, &gravadas(l, &[]), l);
        assert_eq!(b.say, SAVE_FUEL);
        let nao_se_sabe = [
            "não se mediu",
            "não foi medido",
            "no se ha medido",
            "not measured",
        ];
        assert!(nao_se_sabe.iter().any(|t| b.screen.contains(t)), "{b:?}");
        for so in ["só chega", "solo llega", "only enough"] {
            assert!(!b.screen.contains(so), "{b:?}");
        }
    }
}

/// "Os pneus aguentam?": estarem bem agora não é aguentarem até ao fim.
#[test]
fn lasting_is_not_the_same_as_being_fine_now() {
    let com = |worst, tyres_end, save_tyres| {
        let f = Facts {
            wear: Some([10.0, worst, 5.0, 5.0]),
            tyres_end,
            save_tyres,
            ..factos()
        };
        let g = gravadas(Lingua::PtPt, &POR_GRAVAR);
        answer(Question::TyresLast, &f, &g, Lingua::PtPt)
    };
    let bem = com(12.0, Some((None, 31.6)), false);
    assert_eq!(bem.say, PNEUS_BEM);
    assert!(
        bem.screen
            .ends_with("A este ritmo, 32 % no fim da corrida."),
        "{}",
        bem.screen
    );
    // Só até à paragem não é até ao fim.
    let paragem = com(12.0, Some((Some(30.0), 62.0)), false);
    assert_eq!(paragem.say, VER_PAINEL);
    assert!(
        paragem
            .screen
            .ends_with("30 % na paragem e 62 % no fim da corrida sem parar."),
        "{}",
        paragem.screen
    );
    // Não se sabe, chegam muito gastos, ou a conta não bate certo: só os números.
    for end in [45.0, 130.0, 5.0, f32::NAN] {
        assert_eq!(com(12.0, Some((None, end)), false).say, VER_PAINEL, "{end}");
    }
    assert_eq!(com(12.0, None, false).say, VER_PAINEL);
    assert!(
        com(12.0, None, false)
            .screen
            .ends_with("Ainda não se sabe se chegam ao fim.")
    );
    assert_eq!(com(30.0, Some((None, 70.0)), true).say, SAVE_TYRES);
    assert_eq!(com(61.0, Some((None, 70.0)), true).say, WORN);
}

#[test]
fn the_battery_in_three_steps() {
    let com = |pct| {
        let f = Facts {
            battery_pct: Some(pct),
            ..factos()
        };
        diz(Question::Battery, &f)
    };
    assert_eq!(com(15.0), BATERIA_BAIXA);
    assert_eq!(com(20.0), VER_PAINEL);
    for pct in [30.0, 50.0, 70.0] {
        assert_eq!(com(pct), BATERIA_A_MEIO);
    }
    // Três quartos não é cheia, mesmo que nunca tenha tido mais.
    for pct in [71.0, 80.0, 89.0] {
        assert_eq!(com(pct), VER_PAINEL);
    }
    for pct in [90.0, 100.0] {
        assert_eq!(com(pct), BATERIA_CHEIA);
    }
}

/// O que está certo não muda por se saber mais; só onde não havia nada a dizer se ouve o que fazer.
#[test]
fn a_mode_left_on_only_fills_the_silence() {
    let com = |pct, mode_left_on| {
        let f = Facts {
            battery_pct: Some(pct),
            mode_left_on,
            ..factos()
        };
        diz(Question::Battery, &f)
    };
    for pct in [5.0, 15.0, 30.0, 50.0, 70.0, 90.0, 100.0] {
        assert_eq!(com(pct, true), com(pct, false), "{pct}");
    }
    for pct in [20.0, 80.0] {
        assert_eq!(com(pct, true), MODO_MEDIO);
        assert_eq!(com(pct, false), VER_PAINEL);
    }
}

#[test]
fn the_screen_shows_what_the_last_lap_used() {
    let f = Facts {
        battery_pct: Some(52.4),
        battery_lap: Some((7.94, 8.06)),
        ..factos()
    };
    for (l, certo) in [
        (
            Lingua::PtPt,
            "Bateria: 52 %. Na última volta gastaste 7,9 MJ e recuperaste 8,1 MJ.",
        ),
        (
            Lingua::PtBr,
            "Bateria: 52 %. Na última volta você gastou 7,9 MJ e recuperou 8,1 MJ.",
        ),
        (
            Lingua::EsEs,
            "Batería: 52 %. En la última vuelta gastaste 7,9 MJ y recuperaste 8,1 MJ.",
        ),
        (
            Lingua::EnGb,
            "Battery: 52%. On the last lap you used 7.9 MJ and recovered 8.1 MJ.",
        ),
    ] {
        let a = answer(Question::Battery, &f, &gravadas(l, &[]), l);
        assert_eq!(a.screen, certo);
    }
}

/// Nunca um "Entendido." sozinho (parecia que a app parava o carro) nem uma ordem para entrar.
#[test]
fn asking_for_a_stop_never_sounds_like_the_app_does_it() {
    for l in LINGUAS {
        for sem in [&NOVAS[..], &[]] {
            let g = gravadas(l, sem);
            for quando in PARAGENS {
                let a = stop(quando, &factos(), &g, l);
                let ids = pieces(&a.say).unwrap();
                assert_ne!(ids, ["prefs.ok"]);
                for id in ["pit.box", "pit.box_this_lap", "pit.on_lap"] {
                    assert!(!ids.iter().any(|x| x == id), "{l:?}: {}", a.say);
                }
            }
        }
    }
    let ecra = |quando| {
        let a = stop(
            quando,
            &factos(),
            &gravadas(Lingua::PtPt, &[]),
            Lingua::PtPt,
        );
        assert_eq!(a.say, PARAGEM_NO_JOGO);
        a.screen
    };
    for (quando, texto) in [
        (Stop::Now, "A paragem pede-se no jogo. É nesta volta."),
        (Stop::OnLap(10), "A paragem pede-se no jogo. É na volta 10."),
        (
            Stop::WaitsFor(12),
            "A paragem pede-se no jogo. Janela de paragem: voltas 12 a 16. Diz box se for já nesta volta.",
        ),
        (
            Stop::WaitsFor(10),
            "A paragem pede-se no jogo. É na volta 10. Diz box se for já nesta volta.",
        ),
        (Stop::NoReminder, "A paragem pede-se no jogo."),
    ] {
        assert_eq!(ecra(quando), texto);
    }
}

/// O que não tem a frase gravada responde-se, mas não se anuncia.
#[test]
fn a_question_without_its_phrase_is_not_announced() {
    for l in LINGUAS {
        // "Quantas voltas faltam?" nunca tem frase: vê-se no ecrã.
        let todas = Question::ALL.into_iter().filter(|q| *q != Question::Race);
        assert_eq!(announced(&gravadas(l, &[])), todas.collect::<Vec<_>>());
        let sem = announced(&gravadas(l, &NOVAS));
        assert_eq!(sem.len(), 7, "{l:?}");
        assert!(!sem.contains(&Question::Tyres) && !sem.contains(&Question::Battery));
    }
}

/// O ecrã fala a língua da voz.
#[test]
fn the_screen_is_written_in_the_voice_language() {
    let texto = |q, l| answer(q, &factos(), &gravadas(l, &[]), l).screen;
    for (l, combustivel, volta) in [
        (
            Lingua::PtPt,
            "Combustível para mais 12,7 voltas.",
            "Última volta: 1:23,456.",
        ),
        (
            Lingua::EsEs,
            "Combustible para 12,7 vueltas más.",
            "Última vuelta: 1:23,456.",
        ),
        (
            Lingua::EnGb,
            "Fuel for 12.7 more laps.",
            "Last lap: 1:23.456.",
        ),
    ] {
        assert_eq!(texto(Question::Fuel, l), combustivel);
        assert_eq!(texto(Question::LastLap, l), volta);
    }
    assert_eq!(
        texto(Question::Tyres, Lingua::PtPt),
        "Desgaste (esquerda / direita): frente 18 / 19 %, trás 22 / 24 %."
    );
}
