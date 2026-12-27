//! Poupar combustível: as curvas onde levantar o pé, e a única conta das voltas que o depósito dá.
//!
//! - **Onde levantar** ([`LiftPlan`]): até [`LIFT_CORNERS`] travagens, as de maior velocidade à chegada
//!   com uma reta a sério antes ([`LIFT_STRAIGHT_M`]). É um reforço da frase geral ("levanta o pé antes
//!   das travagens"): uma por volta, nas voltas em que ela não se diz, e cada curva uma vez.
//! - **Quanto dá o depósito** ([`fuel_laps`]): é a conta de tudo o que se mostra ou se diz.
//! - **Combustível a mais** ([`fuel_too_much`]): só no resumo, nunca em pista.
//!
//! ⚠️ POR CONFIRMAR no jogo: quanto se poupa e quanto se perde ao levantar (a sombra mede-o).

use drivingai_core::{Lap, Sample};

use crate::corners::Corner;
use crate::priorities::previous;

/// Em quantas curvas se pede para levantar o pé.
pub const LIFT_CORNERS: usize = 3;
/// Reta (m) antes da travagem a partir da qual levantar poupa alguma coisa.
pub const LIFT_STRAIGHT_M: f32 = 450.0;
/// Do combustível que sobra desconta-se isto (voltas) antes de sugerir levar menos.
pub const SAFETY_LAPS: f32 = 1.0;

/// As curvas onde levantar o pé, e as que já se disseram enquanto falta combustível.
#[derive(Debug, Clone, Default)]
pub struct LiftPlan {
    corners: Vec<Corner>,
    said: Vec<u8>,
}

impl LiftPlan {
    /// As curvas mudaram (outra volta de referência). `zones`: todas as travagens dela, com e sem número
    /// (medem a reta); `corners`: as que têm número, e por isso se podem dizer.
    pub fn set(&mut self, reference: &Lap, zones: &[Corner], corners: &[Corner]) {
        self.corners = lift_corners(reference, zones, corners);
    }

    /// Da travagem mais rápida para a menos.
    pub fn corners(&self) -> &[Corner] {
        &self.corners
    }

    /// As que ainda não se disseram. Nunca mais de [`LIFT_CORNERS`] ao todo, mesmo que as curvas mudem.
    pub fn next(&self) -> impl Iterator<Item = &Corner> {
        let full = self.said.len() >= LIFT_CORNERS;
        self.corners
            .iter()
            .filter(move |c| !full && !self.said.contains(&c.number))
    }

    /// Ouviu-se a desta curva: não se repete enquanto faltar combustível. A frase geral, que é para todas
    /// as travagens, continua.
    pub fn heard(&mut self, corner: u8) {
        if !self.said.contains(&corner) {
            self.said.push(corner);
        }
    }

    /// Já não falta combustível: se voltar a faltar, começa-se do princípio.
    pub fn over(&mut self) {
        self.said.clear();
    }
}

/// Até [`LIFT_CORNERS`] travagens com pelo menos [`LIFT_STRAIGHT_M`] de reta antes, da velocidade mais
/// alta à chegada para a mais baixa.
fn lift_corners(reference: &Lap, zones: &[Corner], corners: &[Corner]) -> Vec<Corner> {
    let len = reference.track_length_m;
    let mut fast: Vec<(f32, Corner)> = corners
        .iter()
        .filter(|c| c.braked && straight_before(c, zones, len) >= LIFT_STRAIGHT_M)
        .filter_map(|c| Some((reference.sample_near(c.brake_m)?.speed_kmh, *c)))
        .filter(|(kmh, _)| kmh.is_finite())
        .collect();
    fast.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then(a.1.brake_m.total_cmp(&b.1.brake_m))
    });
    fast.truncate(LIFT_CORNERS);
    fast.into_iter().map(|(_, c)| c).collect()
}

/// Metros a fundo antes desta travagem: desde que se volta ao acelerador na curva anterior. Zero se nunca
/// se chegou a acelerar a fundo entre as duas.
fn straight_before(corner: &Corner, zones: &[Corner], len: f32) -> f32 {
    previous(zones, corner, len).map_or(len, |z| {
        let since = |d: f32| (d - z.brake_m).rem_euclid(len);
        (since(corner.brake_m) - since(z.throttle_m)).max(0.0)
    })
}

/// Até que distância (m) da travagem se procura onde o piloto levantou o pé, e o acelerador que já conta
/// como levantado.
const LIFT_LOOK_M: f32 = 300.0;
const LIFTED: f32 = 0.9;
/// Pedal do travão a partir do qual já trava.
const BRAKING: f32 = 0.05;

/// Antes de travar perto de `brake_m`, onde é que o piloto levantou o pé sem tocar no travão: de onde até
/// onde (m). `None` se foi do acelerador para o travão, ou se não travou.
pub fn lifted_before(samples: &[Sample], brake_m: f32) -> Option<(f32, f32)> {
    let near = brake_m - LIFT_LOOK_M..=brake_m + LIFT_LOOK_M / 2.0;
    let brakes = samples
        .iter()
        .position(|s| near.contains(&s.distance_m) && s.brake > BRAKING)?;
    let lifted = |s: &&Sample| s.throttle < LIFTED && s.brake <= BRAKING;
    let first = samples[..brakes].iter().rev().take_while(lifted).last()?;
    Some((
        first.distance_m.max(*near.start()),
        samples[brakes].distance_m,
    ))
}

/// Voltas que este combustível dá ao consumo medido em `per_lap` (kg por volta). `None` sem medidas.
pub fn fuel_laps(tank_kg: f32, per_lap: &[f32]) -> Option<f32> {
    let ok = || per_lap.iter().filter(|u| u.is_finite() && **u > 0.0);
    let n = ok().count();
    let mean = ok().sum::<f32>() / n as f32;
    (n > 0 && tank_kg.is_finite() && tank_kg >= 0.0).then(|| tank_kg / mean)
}

/// O que se passou numa corrida acabada e muda o que se gastou nela.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FuelRace {
    pub rain: bool,
    pub safety_car: bool,
    pub red_flag: bool,
    /// Voltas passadas quase todas atrás de outro carro (gasta-se menos), e as da corrida.
    pub laps_behind: u8,
    pub laps: u8,
}

/// Sobraram `left` voltas de combustível: vale a pena levar menos numa corrida igual? (sobraram, voltas a
/// menos). `None` se a corrida não foi normal, ou se não sobrou mais do que [`SAFETY_LAPS`].
pub fn fuel_too_much(left: f32, r: &FuelRace) -> Option<(f32, u8)> {
    let normal = !r.rain && !r.safety_car && !r.red_flag;
    let alone = u16::from(r.laps_behind) * 2 <= u16::from(r.laps);
    let less = (left - SAFETY_LAPS).floor();
    // Mais do que as voltas da corrida não é uma medida.
    let real = less >= 1.0 && less < f32::from(r.laps);
    (normal && alone && real).then_some((left, less as u8))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corners::detect_corners;
    use crate::testlaps::{make_lap, spec, track};

    fn numeros(p: &LiftPlan) -> Vec<u8> {
        p.corners().iter().map(|c| c.number).collect()
    }

    fn plano(curvas: &[crate::testlaps::Spec]) -> LiftPlan {
        let r = make_lap(1, curvas);
        let c = detect_corners(&r);
        let mut p = LiftPlan::default();
        p.set(&r, &c, &c);
        p
    }

    #[test]
    fn it_picks_the_fastest_brakings_after_a_real_straight() {
        // Três curvas com retas compridas: as três.
        assert_eq!(numeros(&plano(&track())).len(), 3);
        // A 2 vem logo a seguir à 1: não há reta onde levantar.
        let p = plano(&[
            spec(700.0, 90.0, 2),
            spec(1000.0, 100.0, 3),
            spec(2200.0, 120.0, 3),
            spec(3300.0, 90.0, 2),
        ]);
        assert_eq!(p.corners().len(), 3);
        assert!(!numeros(&p).contains(&2), "{:?}", numeros(&p));
        // Com mais do que três, ficam as de chegada mais rápida.
        let p = plano(&[
            spec(500.0, 60.0, 2),
            spec(1200.0, 90.0, 3),
            spec(2300.0, 90.0, 3),
            spec(3500.0, 90.0, 2),
        ]);
        assert_eq!(p.corners().len(), 3);
        let r = make_lap(1, &[]);
        let mut vazio = LiftPlan::default();
        vazio.set(&r, &[], &[]);
        assert!(vazio.corners().is_empty());
    }

    #[test]
    fn an_unnumbered_braking_breaks_the_straight_too() {
        let r = make_lap(1, &track());
        let zonas = detect_corners(&r);
        // Só a 1 e a 3 têm número. A reta da 3 mede-se desde a que não o tem.
        let com_numero: Vec<Corner> = zonas.iter().filter(|c| c.number != 2).copied().collect();
        let da_3 = |z: &[Corner]| straight_before(&com_numero[1], z, r.track_length_m);
        assert!(da_3(&zonas) < da_3(&com_numero) - 500.0);
    }

    #[test]
    fn each_corner_is_asked_once_while_the_fuel_is_short() {
        let mut p = plano(&track());
        let todas = numeros(&p);
        for n in &todas {
            assert_eq!(p.next().next().map(|c| c.number), Some(*n));
            p.heard(*n);
            p.heard(*n);
        }
        assert_eq!(p.next().count(), 0);
        // Outra volta de referência não dá mais curvas para dizer.
        let r = make_lap(2, &[spec(700.0, 90.0, 2), spec(2200.0, 90.0, 2)]);
        let mut c = detect_corners(&r);
        c.iter_mut().for_each(|c| c.number += 10);
        p.set(&r, &c, &c);
        assert_eq!((p.corners().len(), p.next().count()), (2, 0));
        // Já chega. Se voltar a faltar, começa-se do princípio.
        p.over();
        assert_eq!(p.next().count(), 2);
    }

    #[test]
    fn where_the_driver_lifted_before_the_braking() {
        let volta = |larga: f32, trava: f32| -> Vec<Sample> {
            (0..200)
                .map(|k| {
                    let d = k as f32 * 10.0;
                    Sample {
                        distance_m: d,
                        throttle: if d < larga { 1.0 } else { 0.0 },
                        brake: if d >= trava { 1.0 } else { 0.0 },
                        ..Sample::default()
                    }
                })
                .collect()
        };
        assert_eq!(
            lifted_before(&volta(950.0, 1000.0), 1010.0),
            Some((950.0, 1000.0))
        );
        // Do acelerador para o travão, ou sem travar: não levantou.
        assert_eq!(lifted_before(&volta(1000.0, 1000.0), 1010.0), None);
        assert_eq!(lifted_before(&volta(950.0, 9000.0), 1010.0), None);
        // Já vinha com o pé levantado de trás: só conta o que é desta travagem.
        assert_eq!(
            lifted_before(&volta(300.0, 1000.0), 1010.0),
            Some((710.0, 1000.0))
        );
        assert_eq!(lifted_before(&[], 1010.0), None);
    }

    #[test]
    fn the_tank_in_laps() {
        assert_eq!(fuel_laps(24.0, &[2.0, 2.0]), Some(12.0));
        assert_eq!(fuel_laps(0.0, &[2.0]), Some(0.0));
        // O que não se mediu não conta.
        assert_eq!(fuel_laps(24.0, &[2.0, f32::NAN, 0.0, -1.0]), Some(12.0));
        for (tank, per_lap) in [(24.0, &[][..]), (f32::NAN, &[2.0]), (-1.0, &[2.0])] {
            assert_eq!(fuel_laps(tank, per_lap), None);
        }
    }

    #[test]
    fn fuel_to_spare_only_after_a_normal_race() {
        let r = FuelRace {
            laps: 20,
            laps_behind: 10,
            ..FuelRace::default()
        };
        assert_eq!(fuel_too_much(2.4, &r), Some((2.4, 1)));
        assert_eq!(fuel_too_much(5.9, &r), Some((5.9, 4)));
        // Sobrou só a volta de segurança.
        assert_eq!(fuel_too_much(1.9, &r), None);
        assert_eq!(fuel_too_much(-0.4, &r), None);
        assert_eq!(fuel_too_much(f32::NAN, &r), None);
        assert_eq!(fuel_too_much(300.0, &r), None);
        for muda in [
            |r: &mut FuelRace| r.rain = true,
            |r: &mut FuelRace| r.safety_car = true,
            |r: &mut FuelRace| r.red_flag = true,
            // Mais de metade atrás de outro carro.
            |r: &mut FuelRace| r.laps_behind = 11,
        ] {
            let mut outra = r;
            muda(&mut outra);
            assert_eq!(fuel_too_much(2.4, &outra), None, "{outra:?}");
        }
    }
}
