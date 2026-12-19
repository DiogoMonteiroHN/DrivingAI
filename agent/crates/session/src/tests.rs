//! Sessões simuladas: geram pacotes Session, Car Telemetry e Lap Data como o jogo.

use super::*;
use drivingai_telemetry_f1::{Header, LapData, PacketCarTelemetry, PacketLapData, PacketSession};

const UID: u64 = 42;

fn header(id: u8, uid: u64) -> Header {
    Header {
        packet_format: 2026,
        game_year: 25,
        game_major_version: 1,
        game_minor_version: 20,
        packet_version: 1,
        packet_id: id,
        session_uid: uid,
        session_time: 0.0,
        frame_identifier: 0,
        overall_frame_identifier: 0,
        player_car_index: 0,
        secondary_player_car_index: 255,
    }
}

fn session(len: u16, uid: u64) -> Packet {
    Packet::Session(Box::new(PacketSession {
        header: header(1, uid),
        weather: 0,
        track_temperature: 30,
        air_temperature: 24,
        total_laps: 5,
        track_length_m: len,
        session_type: 5,
        track_id: 0,
        formula: 13,
        session_time_left_s: 0,
        session_duration_s: 0,
        pit_speed_limit_kmh: 80,
        game_paused: false,
        is_spectating: false,
        marshal_zones: vec![],
        safety_car_status: 0,
        network_game: false,
        weather_forecast: vec![],
        ai_difficulty: 0,
        steering_assist: 0,
        braking_assist: 0,
        gearbox_assist: 1,
        dynamic_racing_line: 0,
        game_mode: 0,
        rule_set: 0,
        corner_cutting_stringency: 0,
        parc_ferme_rules: false,
        sector2_start_m: 0.0,
        sector3_start_m: 0.0,
        active_aero_track_status: 0,
        active_aero_zones_full: vec![],
        active_aero_zones_partial: vec![],
        drs_zones: vec![],
        anti_lock_brakes_assist: false,
        traction_control_assist: 0,
    }))
}

fn telemetry(speed: u16, gear: i8) -> Packet {
    let mut cars = [CarTelemetry::default(); 24];
    cars[0].speed_kmh = speed;
    cars[0].gear = gear;
    cars[0].throttle = 1.0;
    Packet::CarTelemetry(Box::new(PacketCarTelemetry {
        header: header(6, UID),
        cars,
        mfd_panel_index: 255,
        mfd_panel_index_secondary: 255,
        suggested_gear: 0,
    }))
}

fn lap_data(lap: u8, dist: f32, t: u32, invalid: bool, last: u32) -> Packet {
    let mut cars = [LapData::default(); 24];
    cars[0].current_lap_num = lap;
    cars[0].lap_distance_m = dist;
    cars[0].current_lap_time_ms = t;
    cars[0].current_lap_invalid = invalid;
    cars[0].last_lap_time_ms = last;
    Packet::LapData(Box::new(PacketLapData {
        header: header(2, UID),
        cars,
        time_trial_pb_car_idx: 255,
        time_trial_rival_car_idx: 255,
    }))
}

/// Simula `laps` voltas a 60 Hz numa pista de `len` m. `speed(lap, d)` em m/s.
/// `invalid_lap` marca essa volta como inválida a meio.
fn simulate(
    len: f32,
    laps: u8,
    speed: impl Fn(u8, f32) -> f32,
    invalid_lap: Option<u8>,
) -> Vec<Packet> {
    let mut out = vec![session(len as u16, UID)];
    let mut last_time = 0u32;
    for lap in 1..=laps {
        let mut d = 0.0f32;
        let mut t = 0.0f32;
        while d < len {
            let v = speed(lap, d);
            out.push(telemetry((v * 3.6) as u16, 6));
            let inv = invalid_lap == Some(lap) && d > len / 2.0;
            out.push(lap_data(lap, d, t as u32, inv, last_time));
            d += v / 60.0;
            t += 1000.0 / 60.0;
        }
        last_time = (t - (d - len) / speed(lap, len - 1.0) * 1000.0) as u32;
    }
    out.push(lap_data(laps + 1, 0.0, 0, false, last_time));
    out
}

fn run(packets: &[Packet]) -> F1SessionTracker {
    let mut tr = F1SessionTracker::new();
    for p in packets {
        tr.push(p);
    }
    tr
}

#[test]
fn closes_laps_with_official_time() {
    let tr = run(&simulate(4800.0, 3, |_, _| 60.0, None));
    let laps = tr.laps().laps();
    assert_eq!(laps.len(), 3);
    for l in laps {
        assert!(l.is_complete(), "volta {} incompleta", l.number);
        assert!(
            (l.time_ms as i64 - 80_000).abs() < 50,
            "tempo {}",
            l.time_ms
        );
        assert!(
            l.samples()
                .iter()
                .all(|s| s.gear == 6 && s.speed_kmh > 200.0)
        );
    }
}

#[test]
fn ideal_lap_beats_best_when_losses_differ() {
    // Volta 2 lenta no início, volta 3 lenta no fim.
    let speed = |lap: u8, d: f32| match lap {
        2 if d < 800.0 => 45.0,
        3 if d > 4000.0 => 45.0,
        _ => 60.0,
    };
    let tr = run(&simulate(4800.0, 3, speed, None));
    let best = tr.laps().best_lap().unwrap();
    assert_eq!(best.number, 1);
    let ideal = tr.laps().ideal_lap_ms().unwrap();
    assert!(ideal <= best.time_ms as f32 + 1.0);
}

#[test]
fn invalid_lap_is_kept_but_not_best() {
    let speed = |lap: u8, _d: f32| if lap == 2 { 70.0 } else { 60.0 };
    let tr = run(&simulate(4800.0, 3, speed, Some(2)));
    let laps = tr.laps().laps();
    assert!(!laps[1].valid);
    assert_ne!(tr.laps().best_lap().unwrap().number, 2);
}

#[test]
fn flashback_inside_lap_drops_future_samples() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    tr.push(&lap_data(1, 0.0, 0, false, 0));
    tr.push(&lap_data(1, 500.0, 10_000, false, 0));
    tr.push(&lap_data(1, 600.0, 12_000, false, 0));
    tr.push(&lap_data(1, 300.0, 6_000, false, 0)); // flashback
    tr.push(&lap_data(1, 990.0, 20_000, false, 0));
    let lap = tr.push(&lap_data(2, 1.0, 10, false, 20_200)).unwrap();
    let d: Vec<f32> = lap.samples().iter().map(|s| s.distance_m).collect();
    assert_eq!(d, vec![0.0, 300.0, 990.0]);
    assert_eq!(lap.time_ms, 20_200);
}

#[test]
fn new_session_resets_laps() {
    let mut packets = simulate(4800.0, 2, |_, _| 60.0, None);
    packets.push(session(5000, UID + 1));
    let tr = run(&packets);
    assert!(tr.laps().laps().is_empty());
    assert_eq!(tr.track_length_m(), Some(5000.0));
}

#[test]
fn bad_values_do_not_break_the_lap() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    tr.push(&lap_data(1, f32::NAN, 0, false, 0));
    tr.push(&lap_data(1, -20.0, 0, false, 0));
    tr.push(&lap_data(1, 10.0, 100, false, 0));
    assert!(tr.push_datagram(&[1, 2, 3]).is_none());
    assert_eq!(tr.ignored(), 1);
    tr.push(&lap_data(1, 995.0, 20_000, false, 0));
    let lap = tr.push(&lap_data(2, 0.0, 0, false, 20_100)).unwrap();
    assert_eq!(lap.samples().len(), 2);
}

#[test]
fn works_from_a_recording_file() {
    // Grava os pacotes simulados num .dai e reproduz: mesmo resultado.
    use drivingai_recording::{Reader, Writer};
    let mut w = Writer::new(Vec::new(), 0).unwrap();
    let mut n = 0u64;
    for p in simulate(4800.0, 2, |_, _| 60.0, None) {
        if let Some(bytes) = encode(&p) {
            w.write(n * 16_667, &bytes).unwrap();
            n += 1;
        }
    }
    let file = w.into_inner();
    let mut tr = F1SessionTracker::new();
    for rec in Reader::new(file.as_slice()).unwrap() {
        tr.push_datagram(&rec.unwrap().data);
    }
    assert_eq!(tr.laps().laps().len(), 2);
    assert_eq!(tr.ignored(), 0);
}

/// Codifica os pacotes usados nos testes no formato binário 2026 (inverso do parser).
fn encode(p: &Packet) -> Option<Vec<u8>> {
    fn hdr(b: &mut Vec<u8>, h: &Header) {
        b.extend(h.packet_format.to_le_bytes());
        b.extend([
            h.game_year,
            h.game_major_version,
            h.game_minor_version,
            h.packet_version,
            h.packet_id,
        ]);
        b.extend(h.session_uid.to_le_bytes());
        b.extend(h.session_time.to_le_bytes());
        b.extend(h.frame_identifier.to_le_bytes());
        b.extend(h.overall_frame_identifier.to_le_bytes());
        b.extend([h.player_car_index, h.secondary_player_car_index]);
    }
    let mut b = Vec::new();
    match p {
        Packet::Session(s) => {
            hdr(&mut b, &s.header);
            b.resize(926, 0);
            b[29 + 4..29 + 6].copy_from_slice(&s.track_length_m.to_le_bytes());
        }
        Packet::CarTelemetry(t) => {
            hdr(&mut b, &t.header);
            let c = t.cars[0];
            b.extend(c.speed_kmh.to_le_bytes());
            b.extend(c.throttle.to_le_bytes());
            b.extend(c.steer.to_le_bytes());
            b.extend(c.brake.to_le_bytes());
            b.push(c.clutch);
            b.push(c.gear as u8);
            b.resize(1448, 0);
        }
        Packet::LapData(l) => {
            hdr(&mut b, &l.header);
            let c = l.cars[0];
            b.extend(c.last_lap_time_ms.to_le_bytes());
            b.extend(c.current_lap_time_ms.to_le_bytes());
            b.extend([0u8; 12]);
            b.extend(c.lap_distance_m.to_le_bytes());
            b.extend([0u8; 8]);
            b.push(c.car_position);
            b.push(c.current_lap_num);
            b.extend([0u8; 3]);
            b.push(u8::from(c.current_lap_invalid));
            b.resize(1399, 0);
        }
        _ => return None,
    }
    Some(b)
}
