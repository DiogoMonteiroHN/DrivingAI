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
        turn_in_m: apex_m - 40.0,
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
