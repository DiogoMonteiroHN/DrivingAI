//! Sessões simuladas em bytes, como o jogo as envia, a passar pelo agente inteiro.

use super::*;

const LEN: f32 = 4000.0;
const VMAX: f32 = 300.0 / 3.6;

fn header(id: u8) -> Vec<u8> {
    let mut b = Vec::with_capacity(1500);
    b.extend(2026u16.to_le_bytes());
    b.extend([25, 1, 20, 1, id]);
    b.extend(42u64.to_le_bytes());
    b.extend(0f32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend([0u8, 255]);
    b
}

fn session(weather: u8, track_temp: i8) -> Vec<u8> {
    let mut b = header(1);
    b.resize(926, 0);
    b[29] = weather;
    b[30] = track_temp as u8;
    b[33..35].copy_from_slice(&(LEN as u16).to_le_bytes());
    b
}

fn motion(x: f32, z: f32) -> Vec<u8> {
    let mut b = header(0);
    b.extend(x.to_le_bytes());
    b.extend(0f32.to_le_bytes());
    b.extend(z.to_le_bytes());
    b.resize(1325, 0);
    b
}

/// Posição numa pista circular (só para o mapa nos testes).
fn circle(d: f32) -> (f32, f32) {
    let a = d / LEN * std::f32::consts::TAU;
    let r = LEN / std::f32::consts::TAU;
    (r * a.cos(), r * a.sin())
}

fn telemetry(v_kmh: f32, thr: f32, brk: f32, gear: i8, steer: f32) -> Vec<u8> {
    let mut b = header(6);
    b.extend((v_kmh as u16).to_le_bytes());
    b.extend(thr.to_le_bytes());
    b.extend(steer.to_le_bytes());
    b.extend(brk.to_le_bytes());
    b.push(0);
    b.push(gear as u8);
    b.resize(1448, 0);
    b
}

fn lap_data(lap: u8, d: f32, t: u32, last: u32) -> Vec<u8> {
    let mut b = header(2);
    b.extend(last.to_le_bytes());
    b.extend(t.to_le_bytes());
    b.extend([0u8; 12]);
    b.extend(d.to_le_bytes());
    b.extend([0u8; 8]);
    b.push(1);
    b.push(lap);
    b.extend([0u8; 3]);
    b.push(0);
    b.extend([0u8; 6]);
    b.push(4); // em pista
    b.resize(1399, 0);
    b
}

/// Curvas: (ápice m, velocidade mínima km/h, mudança, travagem m/s²).
type Corners = [(f32, f32, i8, f32); 3];
const TRACK: Corners = [
    (700.0, 90.0, 2, 40.0),
    (1800.0, 160.0, 4, 40.0),
    (3000.0, 120.0, 3, 40.0),
];

fn speed(c: &Corners, d: f32) -> (f32, bool) {
    let mut v = VMAX;
    let mut braking = false;
    for &(apex, vmin, _, decel) in c {
        let vmin = vmin / 3.6;
        let lim = if d <= apex {
            (vmin * vmin + 2.0 * decel * (apex - d)).sqrt()
        } else {
            (vmin * vmin + 2.0 * 9.0 * (d - apex)).sqrt()
        };
        if lim < v {
            v = lim;
            braking = d <= apex;
        }
    }
    (v, braking)
}

/// Gera os datagramas de uma volta a 60 Hz; devolve-os com o tempo (ms) de cada um e o
/// tempo da volta.
fn lap(number: u8, c: &Corners, last_ms: u32, t0_ms: u64) -> (Vec<(u64, Vec<u8>)>, u32) {
    let mut out = Vec::new();
    let (mut d, mut t) = (0.0f32, 0.0f32);
    while d < LEN {
        let (v, braking) = speed(c, d);
        let near = c.iter().find(|x| (d - x.0).abs() < 40.0);
        let gear = near.map_or(8, |x| x.2);
        let now = t0_ms + (t * 1000.0) as u64;
        let thr = if braking {
            0.0
        } else if near.is_some() {
            0.5
        } else {
            1.0
        };
        let steer = if near.is_some() { 0.4 } else { 0.0 };
        out.push((
            now,
            telemetry(v * 3.6, thr, if braking { 1.0 } else { 0.0 }, gear, steer),
        ));
        let (x, z) = circle(d);
        out.push((now, motion(x, z)));
        out.push((now, lap_data(number, d, (t * 1000.0) as u32, last_ms)));
        d += v / 60.0;
        t += 1.0 / 60.0;
    }
    (out, (t * 1000.0) as u32)
}

fn run(laps: &[Corners]) -> (Pipeline, Vec<(u64, String)>) {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    let mut said = Vec::new();
    let mut now = 0u64;
    let mut last = 0u32;
    p.on_datagram(&session(0, 30), now);
    for (i, c) in laps.iter().enumerate() {
        let (packets, t) = lap(i as u8 + 1, c, last, now);
        for (ts, b) in packets {
            for dec in p.on_datagram(&b, ts) {
                let (Decision::Say(m) | Decision::Interrupt(m)) = dec;
                said.push((ts, m.text));
            }
            now = ts;
        }
        last = t + i as u32; // tempos diferentes ao ms
    }
    p.on_datagram(&lap_data(laps.len() as u8 + 1, 0.0, 0, last), now + 20);
    (p, said)
}

#[test]
fn the_engineer_speaks_about_the_slow_corner_on_the_next_straight() {
    let mut slow = TRACK;
    slow[0].3 = 22.0; // trava cedo na curva 1 na volta 2
    let (_, said) = run(&[TRACK, slow]);
    let c1 = said
        .iter()
        .filter(|(_, t)| t.starts_with("Curva 1: estás a travar"))
        .count();
    assert_eq!(
        c1, 1,
        "dito uma vez, sem repetir no resumo da volta: {said:?}"
    );
}

#[test]
fn nothing_to_say_when_the_driver_repeats_the_reference() {
    let (p, said) = run(&[TRACK, TRACK]);
    assert!(said.is_empty(), "{said:?}");
    assert!(p.transcript().is_empty());
}

#[test]
fn live_screen_snapshot_is_filled() {
    let mut slow = TRACK;
    slow[2].1 = 100.0;
    let (p, _) = run(&[TRACK, slow, TRACK]);
    let s = p.snapshot();
    assert!(s.target_ms.is_some() && s.ideal_ms.is_some());
    assert_eq!(s.track_length_m, LEN);
    assert_eq!(s.microsectors.len(), drivingai_core::DEFAULT_MICROSECTORS);
    let json = s.to_json();
    assert!(json.contains("\"len\":4000"), "{json}");
}

#[test]
fn rain_switches_the_reference() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.on_datagram(&session(0, 40), 0);
    assert_eq!(p.condition(), Condition::DryHot);
    p.on_datagram(&session(4, 22), 10);
    assert_eq!(p.condition(), Condition::HeavyRain);
}

#[test]
fn garbage_does_not_break_anything() {
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    for n in [0usize, 1, 29, 500, 4096] {
        assert!(p.on_datagram(&vec![0xAB; n], 0).is_empty());
    }
    let _ = p.snapshot().to_json();
}

#[test]
fn track_map_is_drawn_from_the_reference_lap() {
    let (p, _) = run(&[TRACK, TRACK]);
    let s = p.snapshot();
    assert!(s.map_version >= 1, "mapa publicado");
    assert!(s.pos.is_some());
}
