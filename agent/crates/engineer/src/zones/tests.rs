use super::*;
use crate::testlaps::{Spec, make_lap, track};

/// A pista dos testes com a curva 1 travada com esta força (m/s²): menos força, mais cedo.
fn volta(n: u8, travagem: f32) -> Lap {
    let mut t = track();
    t[0].decel = travagem;
    make_lap(n, &t)
}

/// Trava à volta de 73 m mais cedo do que [`TARDE`], com o mesmo ponto lento.
const CEDO: f32 = 25.0;
const TARDE: f32 = 60.0;

fn trava(l: &Lap) -> f32 {
    detect_corners(l)[0].brake_m
}

/// As zonas depois da primeira referência e de mais `n` voltas iguais.
fn costume(n: u8) -> Zones {
    let mut z = Zones::default().with_reference(&volta(1, CEDO));
    for i in 0..n {
        assert!(!z.on_lap(&volta(2 + i, CEDO)));
    }
    z
}

#[test]
fn a_much_later_braking_waits_for_another_lap() {
    let (cedo, tarde) = (volta(8, CEDO), volta(9, TARDE));
    assert!(trava(&tarde) - trava(&cedo) > SAME_BRAKING_GAP_M);
    let mut z = costume(2).with_reference(&tarde);
    assert_eq!(z.corners().len(), 3);
    assert_eq!(z.corners()[0].brake_m, trava(&cedo), "a zona do costume");
    // Uma volta como as de sempre não confirma nada.
    assert!(!z.on_lap(&cedo));
    assert_eq!(z.corners()[0].brake_m, trava(&cedo));
    // Outra a travar tarde confirma: passa a ser essa a zona, com o mesmo número.
    assert!(z.on_lap(&volta(10, TARDE)));
    assert_eq!(z.corners()[0].brake_m, trava(&tarde));
    assert_eq!(z.corners()[0].number, 1);
}

#[test]
fn with_no_habit_yet_the_new_reference_decides() {
    // Uma volta só (a primeira, a medo) não faz costume.
    let tarde = volta(9, TARDE);
    let z = costume(1).with_reference(&tarde);
    assert_eq!(z.corners()[0].brake_m, trava(&tarde));
}

#[test]
fn a_corner_the_best_lap_does_not_have_stays_until_confirmed() {
    let sem: Vec<Spec> = track()[1..].to_vec();
    let mut z = costume(2).with_reference(&make_lap(9, &sem));
    assert_eq!(z.corners().len(), 3, "a melhor volta passou lá a fundo");
    let numeros = |z: &Zones| z.corners().iter().map(|c| c.number).collect::<Vec<_>>();
    assert_eq!(numeros(&z), [1, 2, 3]);
    assert!(z.on_lap(&make_lap(10, &sem)));
    assert_eq!(z.corners().len(), 2, "duas voltas a fundo: já não é curva");
}

#[test]
fn small_changes_follow_the_new_reference() {
    let nova = volta(9, 30.0);
    let mudou = trava(&nova) - trava(&volta(8, CEDO));
    assert!(mudou > 10.0 && mudou < SAME_BRAKING_GAP_M, "{mudou}");
    let z = costume(2).with_reference(&nova);
    assert_eq!(z.corners()[0], detect_corners(&nova)[0]);
}

#[test]
fn the_habit_goes_with_the_zone_to_the_next_reference() {
    // O costume conta-se ao longo de várias referências, não recomeça em cada uma.
    let z = costume(2)
        .with_reference(&volta(8, 26.0))
        .with_reference(&volta(9, TARDE));
    assert_eq!(z.corners()[0].brake_m, trava(&volta(8, 26.0)));
}
