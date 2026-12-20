//! Gerador de voltas sintéticas para os testes.

use drivingai_core::{Lap, Sample};

/// Uma curva para o gerador: ápice (m), velocidade mínima (km/h), mudança e travagem (m/s²).
#[derive(Clone, Copy)]
pub(crate) struct Spec {
    pub apex: f32,
    pub vmin_kmh: f32,
    pub gear: i8,
    pub decel: f32,
    pub accel: f32,
}

pub(crate) const LEN: f32 = 4000.0;
pub(crate) const VMAX: f32 = 300.0 / 3.6;

pub(crate) fn spec(apex: f32, vmin_kmh: f32, gear: i8) -> Spec {
    Spec {
        apex,
        vmin_kmh,
        gear,
        decel: 40.0,
        accel: 9.0,
    }
}

pub(crate) fn track() -> Vec<Spec> {
    vec![
        spec(700.0, 90.0, 2),
        spec(1800.0, 160.0, 4),
        spec(3000.0, 120.0, 3),
    ]
}

/// Velocidade (m/s) e se está a travar, na distância `d`.
pub(crate) fn speed(corners: &[Spec], d: f32) -> (f32, bool) {
    let mut v = VMAX;
    let mut braking = false;
    for c in corners {
        let vmin = c.vmin_kmh / 3.6;
        let lim = if d <= c.apex {
            (vmin * vmin + 2.0 * c.decel * (c.apex - d)).sqrt()
        } else {
            (vmin * vmin + 2.0 * c.accel * (d - c.apex)).sqrt()
        };
        if lim < v {
            v = lim;
            braking = d <= c.apex;
        }
    }
    (v, braking)
}

pub(crate) fn make_lap(number: u8, corners: &[Spec]) -> Lap {
    make_lap_pedal(number, corners, 0.0)
}

/// Como [`make_lap`], com o pedal do travão a subir de 0 a 1 em `ramp_s` segundos (um
/// pedal analógico passa por todos os valores; com 0 salta logo para 1).
pub(crate) fn make_lap_pedal(number: u8, corners: &[Spec], ramp_s: f32) -> Lap {
    let mut samples = Vec::new();
    let (mut d, mut t) = (0.0f32, 0.0f32);
    let dt = 1.0 / 60.0;
    let mut since = 0.0f32;
    while d < LEN {
        let (v, braking) = speed(corners, d);
        since = if braking { since + dt } else { 0.0 };
        let pedal = if ramp_s > 0.0 {
            (since / ramp_s).min(1.0)
        } else {
            1.0
        };
        let near = corners.iter().find(|c| (d - c.apex).abs() < 40.0);
        let gear = near.map_or(if v > 70.0 { 8 } else { 6 }, |c| c.gear);
        samples.push(Sample {
            distance_m: d,
            time_ms: (t * 1000.0) as u32,
            speed_kmh: v * 3.6,
            throttle: if braking {
                0.0
            } else if v < VMAX - 0.5 && near.is_some() {
                0.5
            } else {
                1.0
            },
            brake: if braking { pedal } else { 0.0 },
            steer: if near.is_some() { 0.4 } else { 0.0 },
            gear,
        });
        d += v * dt;
        t += dt;
    }
    let total = t - (d - LEN) / VMAX;
    Lap::new(number, (total * 1000.0) as u32, true, LEN, samples)
}
