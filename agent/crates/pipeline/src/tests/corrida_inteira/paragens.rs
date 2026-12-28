//! Quando é que o engenheiro chama o piloto às boxes, na corrida inteira: janelas de uma volta, estreitas e até
//! ao fim, quem não para, quem para duas vezes, e quem diz que fica em pista. **Tudo inventado.**

use super::*;
use drivingai_engineer::race_follow::{WINDOW_LAST, WINDOW_OPEN};
use drivingai_engineer::speech::corrida::FICA_FORA;

const FICO: Fala = [
    "fico em pista",
    "fico na pista",
    "me quedo en pista",
    "stay out",
];

/// Uma corrida em que os pneus se gastam 4 % por volta: passam os 60 % na 15, e acabam-na com 88 %.
fn gasta_pneus() -> Opcoes {
    Opcoes {
        paragens: vec![(1, 12), (2, 14), (3, 13)],
        desgaste: [4.0, 4.0, 3.9, 3.9],
        ..corrida()
    }
}

/// Sem a previsão de chuva, que nestas corridas calhava em cima de "Última volta da janela": um aviso espera
/// que outra frase importante acabe, e aqui quer-se comparar cada um com a corrida sem conselheiros.
fn sem_previsao(pk: &mut Packet) -> bool {
    if let Packet::Session(s) = pk {
        s.weather_forecast.clear();
    }
    true
}

/// Dá esta corrida a estes ouvintes, e confere as regras de todas e as da volta em que se manda parar.
fn todos(
    o: Opcoes,
    janelas: &[(u8, (u8, u8))],
    diz: &[(u8, f64, Fala)],
    mut ouvintes: Vec<Ouvinte>,
) -> Vec<Ouvinte> {
    let cena = Cena {
        o,
        diz: diz.to_vec(),
        chove: 0,
        janelas: janelas.to_vec(),
    };
    ouvintes.push(Ouvinte::so_avisos(0));
    for o in &mut ouvintes {
        o.jogo = sem_previsao;
    }
    let pista = cena.corre(&mut ouvintes);
    let sem = ouvintes.pop().unwrap();
    for o in &mut ouvintes {
        regras(o, &sem, &pista);
        nada_contra_a_ordem(o);
    }
    ouvintes
}

fn com(o: Opcoes, janelas: &[(u8, (u8, u8))], diz: &[(u8, f64, Fala)]) -> Ouvinte {
    let normal = Ouvinte::novo("normal", 0, Detail::Normal);
    todos(o, janelas, diz, vec![normal]).remove(0)
}

/// Uma frase e a volta em que se ouviu.
type NaVolta<'a> = (u8, &'a str);

/// O que se ouviu sobre parar.
fn paragem(o: &Ouvinte) -> Vec<NaVolta<'_>> {
    let frases = [BOX_NESTA_VOLTA, WINDOW_OPEN, WINDOW_LAST, FICA_FORA];
    let ditas = o.ditas.iter().map(|d| (d.volta, d.m.text.as_str()));
    ditas
        .filter(|(_, t)| frases.contains(t) || t.starts_with("Paramos na volta "))
        .collect()
}

/// Numa volta em que o engenheiro manda parar, e o piloto ainda não parou, não se ouve mais nada sobre ritmo nem
/// pneus; e a ordem ouve-se uma vez.
fn nada_contra_a_ordem(o: &Ouvinte) {
    let guiao = o.guiao();
    let manda = |t: &str| [BOX_NESTA_VOLTA, WINDOW_LAST].contains(&t);
    for ordem in o.ditas.iter().filter(|d| manda(&d.m.text)) {
        let nesta = |d: &&Dita| (d.volta, d.paragens) == (ordem.volta, ordem.paragens);
        let ordens = o.ditas.iter().filter(nesta).filter(|d| manda(&d.m.text));
        assert_eq!(ordens.count(), 1, "volta {}\n{guiao}", ordem.volta);
        let calados = [
            ANNOUNCE_KEY,
            SLIP_KEY,
            STINT,
            DESGASTE,
            TEMPERATURA,
            LEVANTAR,
        ];
        // (Dentro da volta em que ele disse que fica, a ordem já não vale.)
        let ficou = o.ditas.iter().any(|d| nesta(&d) && d.m.text == FICA_FORA);
        let mau = o
            .ditas
            .iter()
            .filter(nesta)
            .find(|d| d.m.key.starts_with(CORNER_KEY) || calados.contains(&d.m.key.as_str()));
        assert!(ficou || mau.is_none(), "{}\n{guiao}", mau.unwrap().m.text);
    }
}

/// O piloto não para, e nunca disse nada. Nas quatro línguas e nos três níveis de conversa, com a janela só numa
/// volta, estreita e até ao fim da corrida: ouve em que volta se para, a ordem nela, e outra vez quando os pneus
/// já estão gastos. Os pneus passam os 60 % a meio da 16.
#[test]
fn who_does_not_stop_is_called_again_with_worn_tyres() {
    let ouvintes = || {
        vec![
            Ouvinte::novo("normal", 0, Detail::Normal),
            Ouvinte::novo("normal", 1, Detail::Normal),
            Ouvinte::novo("mais detalhe", 2, Detail::Full),
            Ouvinte::novo("só o essencial", 3, Detail::Minimal),
        ]
    };
    let doze = [(10, "Paramos na volta 12."), (12, BOX_NESTA_VOLTA)];
    let depois: [((u8, u8), &[NaVolta]); 3] = [
        ((12, 12), &[(16, BOX_NESTA_VOLTA), (18, BOX_NESTA_VOLTA)]),
        ((12, 15), &[(15, WINDOW_LAST), (17, BOX_NESTA_VOLTA)]),
        ((12, 22), &[(16, BOX_NESTA_VOLTA), (18, BOX_NESTA_VOLTA)]),
    ];
    for (janela, depois) in depois {
        let o = Opcoes {
            janela,
            ..gasta_pneus()
        };
        for o in todos(o, &[], &[], ouvintes()) {
            let esperado: Vec<NaVolta> = doze.iter().chain(depois).copied().collect();
            assert_eq!(paragem(&o), esperado, "{janela:?}\n{}", o.guiao());
        }
    }
}

/// Duas paragens: na volta 8 o jogo passa a dar a janela da segunda. ⚠️ Por confirmar que ele o faz.
#[test]
fn a_race_with_two_stops() {
    let o = Opcoes {
        janela: (7, 9),
        paragens: vec![(0, 7), (0, 15), (1, 12), (2, 14), (3, 13)],
        ..gasta_pneus()
    };
    let nova = com(o.clone(), &[(8, (15, 17))], &[]);
    let primeira = [(5, "Paramos na volta 7."), (7, BOX_NESTA_VOLTA)];
    let segunda = [(13, "Paramos na volta 15."), (15, BOX_NESTA_VOLTA)];
    assert_eq!(
        paragem(&nova),
        [primeira, segunda].concat(),
        "{}",
        nova.guiao()
    );
    // Se a janela não muda, depois da paragem não se diz nada: podia ser a que ele já fez.
    let antiga = com(o, &[], &[]);
    assert_eq!(paragem(&antiga), primeira, "{}", antiga.guiao());
}

/// Cinco voltas, sem janela e com os pneus a acabar: ouve que estão gastos, e ninguém o chama.
#[test]
fn a_short_race_without_a_window() {
    let o = com(
        Opcoes {
            voltas: 5,
            janela: (0, 0),
            paragens: Vec::new(),
            desgaste: [14.0; 4],
            ..corrida()
        },
        &[],
        &[],
    );
    assert_eq!(paragem(&o), [], "{}", o.guiao());
    assert!(o.vezes(DESGASTE) > 0, "{}", o.guiao());
}

/// Cinco voltas, com a janela logo na 3: a volta diz-se na meta da primeira, e não com as luzes a apagarem-se.
#[test]
fn a_short_race_with_an_early_window() {
    let o = com(
        Opcoes {
            voltas: 5,
            janela: (3, 4),
            paragens: vec![(0, 3)],
            ..corrida()
        },
        &[],
        &[],
    );
    let esperado = [(2, "Paramos na volta 3."), (3, BOX_NESTA_VOLTA)];
    assert_eq!(paragem(&o), esperado, "{}", o.guiao());
}

/// "Vou às boxes" é a resposta a "Box nesta volta.": vale para essa volta, e não para a seguinte.
#[test]
fn who_answers_the_order_stops_on_that_lap() {
    let vou: Fala = ["vou às boxes", "vou pros boxes", "voy a boxes", "box now"];
    for d in [900.0, 3_600.0] {
        let o = Opcoes {
            janela: (12, 15),
            paragens: vec![(0, 12), (1, 12), (2, 14), (3, 13)],
            ..gasta_pneus()
        };
        let o = com(o, &[], &[(12, d, vou)]);
        let esperado = [(10, "Paramos na volta 12."), (12, BOX_NESTA_VOLTA)];
        assert_eq!(paragem(&o), esperado, "{}", o.guiao());
    }
}

/// "Fico em pista", antes de a volta chegar, na volta da ordem antes de a ouvir, e logo a seguir a ela: não ouve
/// mais nenhuma, por muito gastos que estejam os pneus, nem "para nesta volta". Só a quem o disse numa volta de
/// antes ainda se diz que a janela abriu.
#[test]
fn who_stays_out_is_left_alone() {
    let doze = (10, "Paramos na volta 12.");
    let casos: [((u8, f64), &[NaVolta]); 3] = [
        ((11, 330.0), &[doze, (11, FICA_FORA), (12, WINDOW_OPEN)]),
        ((12, 900.0), &[doze, (12, FICA_FORA)]),
        (
            (12, 3_600.0),
            &[doze, (12, BOX_NESTA_VOLTA), (12, FICA_FORA)],
        ),
    ];
    for ((volta, d), esperado) in casos {
        let o = Opcoes {
            janela: (12, 15),
            ..gasta_pneus()
        };
        let o = com(o, &[], &[(volta, d, FICO)]);
        assert_eq!(paragem(&o), esperado, "{}", o.guiao());
        assert!(o.vezes(DESGASTE) > 0, "{}", o.guiao());
    }
}
