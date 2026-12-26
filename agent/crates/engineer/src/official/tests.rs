use super::*;

/// Travagens de uma volta real de F1 25 em Sakhir (metros desde a meta onde o piloto trava).
const SAKHIR_BRAKES_M: [f32; 8] = [
    584.0, 1403.0, 1826.0, 2161.0, 2678.0, 3346.0, 4001.0, 4793.0,
];
/// Comprimento de Sakhir no traçado (o jogo diz praticamente o mesmo).
const SAKHIR_M: f32 = 5412.0;

fn zone(number: u8, apex_m: f32) -> Corner {
    Corner {
        number,
        apex_m,
        min_speed_kmh: 100.0,
        apex_gear: 3,
        brake_m: apex_m - 100.0,
        braked: true,
        throttle_m: apex_m + 50.0,
        window_m: (apex_m - 150.0, apex_m + 150.0),
    }
}

fn zones(apexes: &[f32]) -> Vec<Corner> {
    apexes.iter().zip(1u8..).map(|(&a, n)| zone(n, a)).collect()
}

fn numbers(cs: &[Corner]) -> Vec<u8> {
    cs.iter().map(|c| c.number).collect()
}

#[test]
fn every_table_is_ordered_and_inside_the_lap() {
    assert_eq!(table::TRACKS.len(), 24);
    for t in table::TRACKS {
        assert!(t.corners_m.len() >= 10 && t.corners_m.len() <= 30);
        assert!(t.corners_m.windows(2).all(|w| w[0] < w[1]), "{t:?}");
        assert!(t.corners_m[0] > 0 && f32::from(*t.corners_m.last().unwrap()) < t.length_m);
    }
    let mut ids: Vec<i8> = table::TRACKS.iter().map(|t| t.track_id).collect();
    ids.dedup();
    assert_eq!(ids.len(), 24, "pistas repetidas");
}

#[test]
fn the_app_table_is_the_published_one() {
    let json: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../web/public/dados/curvas-oficiais.json"
    ))
    .unwrap();
    let pistas = json["pistas"].as_array().unwrap();
    assert_eq!(pistas.len(), table::TRACKS.len());
    for (p, t) in pistas.iter().zip(table::TRACKS) {
        assert_eq!(p["pista"].as_i64(), Some(i64::from(t.track_id)));
        let m: Vec<u16> = serde_json::from_value(p["curvas_m"].clone()).unwrap();
        assert_eq!(m, t.corners_m);
    }
}

#[test]
fn sakhir_braking_zones_get_the_official_numbers() {
    let official = official_corners(3, SAKHIR_M);
    assert_eq!(official.len(), 15);
    // O ponto mais lento fica 90 a 160 m depois da travagem: em todo esse intervalo os
    // números têm de ser os oficiais (5 a 7 é uma só travagem).
    for after in [90.0, 110.0, 130.0, 150.0] {
        let apexes: Vec<f32> = SAKHIR_BRAKES_M.iter().map(|b| b + after).collect();
        let n = numbers(&number_corners(&official, &[], &zones(&apexes)));
        assert_eq!(n.len(), 8, "{after}: {n:?}");
        assert!((5..=7).contains(&n[2]), "{after}: {n:?}");
        assert_eq!(
            [n[0], n[1], n[3], n[5], n[6], n[7]],
            [1, 4, 8, 11, 13, 14],
            "{after}"
        );
    }
    // A 9 e a 10 são uma travagem comprida que acaba na 10, a mais lenta.
    let n = numbers(&number_corners(&official, &[], &zones(&[2678.0 + 60.0])));
    assert_eq!(n, [10]);
}

/// Ponto mais lento (m) de cada travagem em quatro voltas reais de Sakhir no F1 25 (24/12/2026,
/// F2 e F1), medido no contorno que o jogo enviou, com um ponto a cada 10 m.
const SAKHIR_APEXES_M: [&[f32]; 4] = [
    &[736., 1526., 1925., 2264., 2747., 3442., 4092., 4902.],
    // Nesta volta não foi medida a travagem da curva 4.
    &[739., 1905., 2261., 2735., 3447., 4114., 4925.],
    &[740., 1513., 1884., 2263., 2741., 3503., 4131., 4907.],
    &[743., 1542., 1905., 2256., 2718., 3437., 4101., 4892.],
];

#[test]
fn real_laps_of_sakhir_get_the_official_numbers() {
    let official = official_corners(3, SAKHIR_M);
    for apexes in SAKHIR_APEXES_M {
        let n = numbers(&number_corners(&official, &[], &zones(apexes)));
        let mut esperado = vec![1, 4, 6, 8, 10, 11, 13, 14];
        if apexes.len() == 7 {
            esperado.remove(1);
        }
        assert_eq!(n, esperado, "{apexes:?}");
    }
}

#[test]
fn numbers_scale_with_the_length_the_game_reports() {
    let a = official_corners(3, 5414.0);
    let b = official_corners(3, 5414.0 * 1.01);
    assert!((b[14].at_m / a[14].at_m - 1.01).abs() < 1e-3);
    // Outra variante do circuito (ex.: Sakhir curto): a tabela não serve.
    assert!(official_corners(3, 3543.0).is_empty());
    assert!(official_corners(3, f32::NAN).is_empty());
    assert!(official_corners(3, 0.0).is_empty());
}

#[test]
fn tracks_without_a_confirmed_table_keep_the_app_numbers() {
    // Invertidas (39–41), Madrid (42), pista desconhecida.
    for t in [39, 40, 41, 42, -1, 99] {
        assert!(official_corners(t, 5000.0).is_empty(), "{t}");
    }
    let z = zones(&[700.0, 1500.0, 1900.0]);
    assert_eq!(number_corners(&[], &[], &z), z);
    let fixed = [zone(1, 690.0), zone(3, 1890.0)];
    assert_eq!(numbers(&number_corners(&[], &fixed, &z)), [1, 3]);
}

#[test]
fn two_zones_never_share_a_number_and_stay_in_order() {
    let official = official_corners(3, SAKHIR_M);
    // Duas zonas quase no mesmo sítio, entre a 1 (726) e a 2 (829): a mais próxima da 1 fica
    // com a 1; a outra só leva a 2 porque está a menos de 60 m dela.
    let n = number_corners(&official, &[], &zones(&[730.0, 772.0]));
    assert_eq!(numbers(&n), [1, 2]);
    // Longe da 2: fica sem número, em vez de levar um errado.
    let n = number_corners(&official, &[], &zones(&[690.0, 730.0]));
    assert_eq!((numbers(&n), n[0].apex_m), (vec![1], 730.0));
    // Numa reta (a mais de 120 m de qualquer curva) não se inventa.
    assert!(number_corners(&official, &[], &zones(&[1230.0])).is_empty());
}

#[test]
fn a_zone_keeps_its_number_for_the_whole_session() {
    let official = official_corners(3, SAKHIR_M);
    // A travagem 5-6-7: a primeira referência tem o ponto mais lento perto da 6 (1892) e a
    // segunda mais perto da 7 (2014), a menos de 50 m da anterior.
    let first = number_corners(&official, &[], &zones(&[1945.0]));
    assert_eq!(numbers(&first), [6]);
    let second = zones(&[720.0, 1985.0]);
    assert_eq!(numbers(&number_corners(&official, &first, &second)), [1, 6]);
    assert_eq!(numbers(&number_corners(&official, &[], &second)), [1, 7]);
}

#[test]
fn a_zone_whose_slowest_point_jumped_is_still_the_same() {
    // Inventado: a 6 (1892) e a 7 (2014) numa travagem só, com o ponto mais lento a passar de uma
    // para a outra.
    let official = official_corners(3, SAKHIR_M);
    for (a, b, n) in [(1890.0, 2010.0, 6), (2010.0, 1890.0, 7)] {
        let first = number_corners(&official, &[], &zones(&[a]));
        assert_eq!(numbers(&first), [n]);
        assert_eq!(
            numbers(&number_corners(&official, &first, &zones(&[b]))),
            [n]
        );
        // Sem tabela é igual.
        assert_eq!(numbers(&number_corners(&[], &first, &zones(&[b]))), [n]);
        // Separadas em duas, cada uma leva o seu.
        let both = number_corners(&official, &first, &zones(&[1890.0, 2010.0]));
        assert_eq!(numbers(&both), [6, 7]);
    }
}

#[test]
fn a_different_corner_never_takes_the_number_of_the_one_beside_it() {
    // Inventado: duas curvas rápidas seguidas, a 2 e a 3. A primeira referência só trava para a 3
    // e a outra só para a 2, que cai no troço de medição da 3 (e ao contrário).
    let at = [350.0, 450.0, 645.0, 1415.0];
    let official: Vec<OfficialCorner> = at
        .into_iter()
        .zip(1u8..)
        .map(|(at_m, number)| OfficialCorner { number, at_m })
        .collect();
    let em = |apex_m: f32, window_m: (f32, f32)| Corner {
        window_m,
        ..zone(1, apex_m)
    };
    let (dois, tres) = (em(451.0, (346.0, 620.0)), em(610.0, (540.0, 757.0)));
    for (antes, agora, n) in [(tres, dois, [3, 2]), (dois, tres, [2, 3])] {
        let first = number_corners(&official, &[], &[antes]);
        assert_eq!(numbers(&first), [n[0]]);
        assert!(crate::corners::same_zone(&antes, &agora));
        let second = number_corners(&official, &first, &[agora]);
        assert_eq!(numbers(&second), [n[1]]);
        // O duelo e o resumo, que só dizem números já dados, também não lhe dão o da outra.
        assert_eq!(renumber_like(&official, &first, &[agora]), []);
    }
}

#[test]
fn the_number_of_a_braking_missing_from_this_lap_is_not_given_to_another() {
    let official = official_corners(3, SAKHIR_M);
    let curta = |apex_m: f32| Corner {
        window_m: (apex_m - 60.0, apex_m + 60.0),
        ..zone(1, apex_m)
    };
    // Inventado: a 2 (829) já é a travagem dos 860 m. Esta volta não a tem, mas tem outra aos 795 m, também
    // mais perto da 2 do que da 1 (726): fica sem número.
    let fixed = number_corners(&official, &[], &[curta(860.0)]);
    assert_eq!(numbers(&fixed), [2]);
    assert_eq!(number_corners(&official, &fixed, &[curta(795.0)]), []);
    assert_eq!(
        numbers(&number_corners(&official, &[], &[curta(795.0)])),
        [2]
    );
    // Depois dela, a que está junto da 3 (940) leva a 3.
    let depois = number_corners(&official, &fixed, &[curta(925.0)]);
    assert_eq!(numbers(&depois), [3]);
}

#[test]
fn a_zone_never_takes_a_number_out_of_order() {
    let em = |number: u8, apex_m: f32, window_m: (f32, f32)| Corner {
        window_m,
        ..zone(number, apex_m)
    };
    // A 1 chegava aos 950 m quando era a travagem toda. Agora há uma zona depois da 2: cai no
    // troço da 1, mas não pode ser ela.
    let fixed = [em(1, 700.0, (550.0, 950.0)), em(2, 800.0, (740.0, 860.0))];
    let current = [em(1, 800.0, (740.0, 850.0)), em(2, 900.0, (850.0, 1_000.0))];
    let n = number_corners(&[], &fixed, &current);
    assert_eq!((numbers(&n), n[0].apex_m), (vec![2], 800.0));
}

#[test]
fn a_place_a_little_further_along_is_remembered_too() {
    // Inventado: a curva 2 no seco, e à chuva 49 m antes. Depois, no seco, a chicane separa-se, com
    // a primeira parte ao lado do sítio da chuva: não pode levar um número que ele não teve.
    let mut coach = crate::LiveCoach::new();
    let official = [(1, 420.0), (2, 545.0)].map(|(number, at_m)| OfficialCorner { number, at_m });
    coach.set_official(official.to_vec());
    let em = |apex_m: f32, window_m: (f32, f32)| Corner {
        window_m,
        ..zone(1, apex_m)
    };
    let (seco, chuva) = (em(546.0, (420.0, 700.0)), em(497.0, (420.0, 690.0)));
    assert_eq!(numbers(&coach.number(&[seco])), [2]);
    assert_eq!(numbers(&coach.number(&[chuva])), [2]);
    let duas = [em(480.0, (420.0, 513.0)), em(547.0, (513.0, 700.0))];
    let n = coach.number(&duas);
    assert_eq!((numbers(&n), n[0].apex_m), (vec![2], 547.0));
    assert_eq!(numbers(&coach.number(&[chuva])), [2]);
}

/// Números "ao acaso" sempre iguais (xorshift).
struct Acaso(u32);
impl Acaso {
    fn ate(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}

/// Muitas sessões inventadas: cada travagem apanha de uma a três curvas seguidas, e cada
/// referência lê-a como uma zona só (com o ponto mais lento em qualquer delas), como várias, ou
/// não a tem. Em nenhuma um sítio muda de número.
#[test]
fn no_place_ever_changes_its_number_in_a_session() {
    let mut r = Acaso(2_463_534_242);
    let mut separadas = 0;
    for sessao in 0..2_000 {
        let mut travagens: Vec<Vec<f32>> = Vec::new();
        let mut m = 300.0;
        for _ in 0..5 {
            let mut curvas = vec![m];
            for _ in 0..r.ate(3) {
                m += 75.0 + r.ate(45) as f32;
                curvas.push(m);
            }
            travagens.push(curvas);
            m += 350.0 + r.ate(300) as f32;
        }
        let mut coach = crate::LiveCoach::new();
        if sessao % 2 == 0 {
            // O traçado da tabela não é o do jogo ao metro.
            let at = travagens.iter().flatten().zip(1u8..);
            let oficiais = at.map(|(&m, number)| OfficialCorner {
                number,
                at_m: m + r.ate(40) as f32 - 20.0,
            });
            coach.set_official(oficiais.collect());
        }
        // O número de cada sítio, e o de cada travagem que nunca se separou.
        let mut dos_sitios: Vec<Option<u8>> = vec![None; travagens.iter().flatten().count()];
        let mut inteiras: Vec<Option<u8>> = vec![None; travagens.len()];
        let mut separou = vec![false; travagens.len()];
        for _ in 0..12 {
            // Zonas desta referência: sítio, travagem, e se é a travagem inteira.
            let (mut z, mut quem) = (Vec::new(), Vec::new());
            let mut sitio = 0;
            for (t, curvas) in travagens.iter().enumerate() {
                let (ini, fim) = (curvas[0] - 120.0, curvas[curvas.len() - 1] + 130.0);
                let como = r.ate(10);
                let mut partes = Vec::new();
                if como < 7 {
                    let k = r.ate(curvas.len() as u32) as usize;
                    partes.push((k, ini, fim));
                } else if como < 9 {
                    let mut de = ini;
                    for k in 0..curvas.len() {
                        let ate = curvas.get(k + 1).map_or(fim, |n| (curvas[k] + n) / 2.0);
                        partes.push((k, de, ate));
                        de = ate;
                    }
                }
                let so = partes.len() == 1;
                separou[t] |= partes.len() > 1;
                for (k, de, ate) in partes {
                    let apex_m = curvas[k] + r.ate(20) as f32 - 10.0;
                    z.push(Corner {
                        window_m: (de, ate),
                        ..zone(z.len() as u8 + 1, apex_m)
                    });
                    quem.push((sitio + k, t, so));
                }
                sitio += curvas.len();
            }
            let n = coach.number(&z);
            assert!(
                n.windows(2)
                    .all(|w| w[0].number < w[1].number && w[0].apex_m < w[1].apex_m)
            );
            for (c, &(s, t, so)) in z.iter().zip(&quem) {
                let agora = n.iter().find(|x| x.apex_m == c.apex_m).map(|x| x.number);
                let antes = dos_sitios[s];
                match agora {
                    Some(_) => assert!(antes.is_none() || antes == agora, "{antes:?} {agora:?}"),
                    // Só o perde para outra parte da mesma travagem.
                    None => assert!(antes.is_none() || n.iter().any(|x| Some(x.number) == antes)),
                }
                dos_sitios[s] = antes.or(agora);
                if so && !separou[t] {
                    assert!(inteiras[t].is_none() || inteiras[t] == agora);
                    inteiras[t] = inteiras[t].or(agora);
                }
                separadas += u32::from(!so && agora.is_some());
            }
        }
        // Duas travagens nunca ficam com o mesmo número.
        let mut vistos: Vec<(u8, usize)> = Vec::new();
        let mut sitios = dos_sitios.iter();
        for (t, curvas) in travagens.iter().enumerate() {
            vistos.extend(
                sitios
                    .by_ref()
                    .take(curvas.len())
                    .flatten()
                    .map(|&n| (n, t)),
            );
        }
        for (n, t) in &vistos {
            assert!(vistos.iter().all(|(m, u)| m != n || u == t), "{vistos:?}");
        }
    }
    assert!(
        separadas > 1_000,
        "o teste passa mesmo por chicanes separadas"
    );
}
