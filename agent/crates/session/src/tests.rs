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
        pit_stop_window_ideal_lap: 0,
        pit_stop_window_latest_lap: 0,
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
    cars[0].driver_status = 4; // em pista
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
            // Pequena diferença por volta: no jogo, dois tempos iguais ao ms são raros.
            let v = speed(lap, d) + f32::from(lap) * 0.01;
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
            b.extend([0u8; 6]);
            b.push(c.driver_status);
            b.resize(1399, 0);
        }
        _ => return None,
    }
    Some(b)
}

/// Volta completa de 1 m em 1 m a 16 ms/m (`ms_per_m` muda o ritmo).
fn full_lap(
    tr: &mut F1SessionTracker,
    lap: u8,
    len: f32,
    ms_per_m: f32,
    last: u32,
    invalid_after: Option<f32>,
) {
    let mut d = 0.0f32;
    while d < len {
        let inv = invalid_after.is_some_and(|x| d > x);
        tr.push(&lap_data(lap, d, (d * ms_per_m) as u32, inv, last));
        d += 1.0;
    }
}

#[test]
fn flashback_into_previous_lap_removes_the_discarded_lap() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    tr.push(&lap_data(2, 0.0, 0, false, 16_000));
    full_lap(&mut tr, 2, 500.0, 16.0, 16_000, None);
    // Flashback para o fim da volta 1, que volta a ser feita e fecha com 17,1 s.
    tr.push(&lap_data(1, 990.0, 15_840, false, 0));
    tr.push(&lap_data(1, 999.0, 17_000, false, 0));
    tr.push(&lap_data(2, 0.0, 0, false, 17_100));
    assert_ne!(tr.laps().best_lap().map(|l| l.time_ms), Some(16_000));
    assert!(tr.laps().laps().iter().all(|l| l.time_ms != 16_000));
}

#[test]
fn flashback_clears_the_invalid_flag() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 600.0, 16.0, 0, Some(500.0));
    // Flashback para os 300 m: o jogo volta a dar a volta como válida.
    let mut d = 300.0f32;
    while d < 1000.0 {
        tr.push(&lap_data(1, d, (d * 16.0) as u32 - 1, false, 0));
        d += 1.0;
    }
    let lap = tr.push(&lap_data(2, 0.0, 0, false, 16_000)).unwrap();
    assert!(lap.valid);
}

#[test]
fn distance_reset_before_lap_number_does_not_wipe_the_lap() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    tr.push(&lap_data(1, 0.5, 16_000, false, 0));
    let lap = tr.push(&lap_data(2, 1.0, 16, false, 16_000)).unwrap();
    assert!(lap.is_complete(), "{} amostras", lap.samples().len());
}

#[test]
fn stale_last_lap_time_waits_for_the_real_one() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    // Volta 1 fecha com o tempo certo logo no primeiro pacote da volta 2.
    tr.push(&lap_data(2, 0.0, 0, false, 16_000));
    assert_eq!(tr.laps().laps().len(), 1);
    // Volta 2 mais lenta (20 ms/m); o jogo muda o número da volta um pacote antes do tempo.
    full_lap(&mut tr, 2, 1000.0, 20.0, 16_000, None);
    assert!(tr.push(&lap_data(3, 0.0, 0, false, 16_000)).is_none());
    let lap = tr.push(&lap_data(3, 1.0, 16, false, 20_010)).unwrap();
    assert_eq!(lap.number, 2);
    assert_eq!(lap.time_ms, 20_010);
    assert!(!lap.time_estimated, "tempo oficial do jogo");
    assert!(lap.time_ms >= lap.samples().last().unwrap().time_ms);
}

/// Duas voltas a 16 ms/m (a segunda com `ms_por_m2`), o jogo sempre com 16 000 ms na "última
/// volta". Devolve a segunda.
fn volta_com_o_tempo_da_anterior(prompt: bool, ms_por_m2: f32) -> Lap {
    let mut tr = F1SessionTracker::new();
    tr.set_prompt_lap_times(prompt);
    // A sessão que começa não esquece o que se sabe do jogo.
    tr.push(&session(1000, UID + 1));
    tr.push(&session(1000, UID));
    tr.push(&telemetry(225, 6));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    tr.push(&lap_data(2, 0.0, 0, false, 16_000));
    full_lap(&mut tr, 2, 1000.0, ms_por_m2, 16_000, None);
    for i in 0..LAP_TIME_WAIT_PACKETS {
        assert_eq!(tr.laps().laps().len(), 1, "ainda à espera do tempo oficial");
        if let Some(l) = tr.push(&lap_data(3, i as f32, i * 16, false, 16_000)) {
            return l.clone();
        }
    }
    panic!("a volta 2 não fechou");
}

#[test]
fn a_lap_with_exactly_the_previous_time_keeps_its_official_time() {
    let l = volta_com_o_tempo_da_anterior(true, 16.0);
    assert_eq!((l.number, l.time_ms, l.time_estimated), (2, 16_000, false));
    // O jogo não mandou outro tempo, mas a volta foi claramente mais lenta ou mais rápida: não é
    // o dela.
    for ms_por_m in [15.0, 16.3] {
        let l = volta_com_o_tempo_da_anterior(true, ms_por_m);
        assert!(l.time_estimated, "{ms_por_m}: {}", l.time_ms);
        assert_ne!(l.time_ms, 16_000);
    }
    // Num jogo que pode demorar a dar o tempo, não se sabe: fica a estimativa, marcada.
    assert!(volta_com_o_tempo_da_anterior(false, 16.0).time_estimated);
}

#[test]
fn first_lap_with_zero_last_time_is_estimated_not_lost() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    let mut closed = None;
    for i in 0..LAP_TIME_WAIT_PACKETS {
        if let Some(l) = tr.push(&lap_data(2, i as f32, i * 16, false, 0)) {
            closed = Some((l.number, l.time_ms, l.is_complete(), l.time_estimated));
            break;
        }
    }
    let (n, t, complete, estimated) = closed.expect("a volta 1 fecha com estimativa");
    assert_eq!(n, 1);
    assert!(complete);
    assert!(
        estimated,
        "o tempo estimado fica marcado (não vai para a cloud)"
    );
    assert!((15_984..17_000).contains(&t), "{t}");
}

#[test]
fn standing_still_does_not_fill_the_lap() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    for i in 0..25_000u32 {
        tr.push(&lap_data(1, 0.0, i * 16, false, 0));
    }
    let mut d = 1.0f32;
    while d < 1000.0 {
        tr.push(&lap_data(1, d, 400_000 + (d * 16.0) as u32, false, 0));
        d += 1.0;
    }
    let lap = tr.push(&lap_data(2, 0.0, 0, false, 416_000)).unwrap();
    assert!(lap.is_complete());
    assert!(lap.samples().len() < 1100);
}

#[test]
fn pit_laps_are_kept_but_do_not_count() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    tr.push(&lap_data(2, 0.0, 0, false, 16_000));
    // Volta 2 mais rápida mas passa pelas boxes.
    let mut d = 0.0f32;
    while d < 1000.0 {
        let mut p = lap_data(2, d, (d * 12.0) as u32, false, 16_000);
        if let Packet::LapData(l) = &mut p
            && (400.0..600.0).contains(&d)
        {
            l.cars[0].pit_status = 1;
        }
        tr.push(&p);
        d += 1.0;
    }
    let lap = tr.push(&lap_data(3, 0.0, 0, false, 12_000)).unwrap();
    assert!(lap.pit);
    assert_eq!(tr.laps().best_lap().unwrap().number, 1);
}

#[test]
fn new_session_forgets_track_and_telemetry() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    tr.push(&telemetry(250, 7));
    let mut other = lap_data(1, 10.0, 100, false, 0);
    if let Packet::LapData(l) = &mut other {
        l.header.session_uid = UID + 1;
    }
    tr.push(&other);
    assert_eq!(tr.track_length_m(), None);
}

#[test]
fn flashback_is_reported_once_and_kept_hidden_on_the_lap() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 600.0, 16.0, 0, None);
    assert!(tr.take_flashback().is_none());
    // Flashback para os 300 m da mesma volta.
    tr.push(&lap_data(1, 300.0, 4_700, false, 0));
    let fb = tr.take_flashback().expect("flashback");
    assert_eq!((fb.lap, fb.distance_m, fb.lap_time_ms), (1, 300.0, 4_700));
    assert!(tr.take_flashback().is_none(), "só uma vez");
    assert!(tr.current_samples().iter().all(|s| s.distance_m <= 300.0));
    let mut d = 301.0f32;
    while d < 1000.0 {
        tr.push(&lap_data(1, d, (d * 16.0) as u32, false, 0));
        d += 1.0;
    }
    let lap = tr.push(&lap_data(2, 0.0, 0, false, 16_000)).unwrap();
    assert!(
        lap.is_complete(),
        "a volta fica limpa, como se não houvesse flashback"
    );
    assert_eq!(lap.flashbacks, 1);
}

#[test]
fn flashback_into_previous_lap_keeps_what_was_done_before() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 1000.0, 16.0, 0, None);
    tr.push(&lap_data(2, 0.0, 0, false, 16_000));
    full_lap(&mut tr, 2, 1000.0, 15.0, 16_000, None);
    // Já na volta 3, flashback para os 950 m da volta 2.
    tr.push(&lap_data(3, 0.0, 0, false, 15_000));
    tr.push(&lap_data(3, 100.0, 1_500, false, 15_000));
    tr.push(&lap_data(2, 950.0, 14_250, false, 16_000));
    let fb = tr.take_flashback().expect("flashback");
    assert_eq!((fb.lap, fb.distance_m), (2, 950.0));
    assert_eq!(tr.current_lap(), Some(2));
    // O que se fez da volta 2 até aos 950 m continua lá.
    assert!(
        tr.current_samples()
            .first()
            .is_some_and(|s| s.distance_m < 1.0)
    );
    assert!(
        tr.current_samples()
            .last()
            .is_some_and(|s| s.distance_m <= 950.0)
    );
    let mut d = 951.0f32;
    while d < 1000.0 {
        tr.push(&lap_data(2, d, (d * 15.0) as u32 + 50, false, 16_000));
        d += 1.0;
    }
    let lap = tr
        .push(&lap_data(3, 0.0, 0, false, 15_100))
        .cloned()
        .expect("volta 2 fecha");
    assert_eq!(lap.number, 2);
    assert!(lap.is_complete(), "a volta refeita conta inteira");
    assert!(lap.usable());
    assert_eq!(lap.time_ms, 15_100);
    assert_eq!(lap.flashbacks, 1);
    assert_eq!(tr.laps().laps().len(), 2);
}

#[test]
fn flashback_count_adds_to_the_lap_it_goes_back_to() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 900.0, 16.0, 0, None);
    // Dois flashbacks dentro da volta 1…
    tr.push(&lap_data(1, 500.0, 7_000, false, 0));
    tr.push(&lap_data(1, 400.0, 6_000, false, 0));
    let mut d = 401.0f32;
    while d < 1000.0 {
        tr.push(&lap_data(1, d, (d * 16.0) as u32, false, 0));
        d += 1.0;
    }
    // …a volta fecha à espera do tempo oficial; flashback a partir da volta 2.
    tr.push(&lap_data(2, 0.0, 0, false, 0));
    tr.push(&lap_data(2, 50.0, 800, false, 0));
    tr.push(&lap_data(1, 980.0, 15_600, false, 0));
    let mut d = 981.0f32;
    while d < 1000.0 {
        tr.push(&lap_data(1, d, (d * 16.0) as u32 + 10, false, 0));
        d += 1.0;
    }
    let lap = tr
        .push(&lap_data(2, 0.0, 0, false, 16_050))
        .cloned()
        .unwrap();
    assert_eq!(lap.flashbacks, 3);
}

#[test]
fn a_new_session_changes_the_generation() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    let g = tr.session_generation();
    full_lap(&mut tr, 1, 300.0, 16.0, 0, None);
    assert_eq!(tr.session_generation(), g);
    tr.push(&session(5000, UID + 1));
    assert_ne!(tr.session_generation(), g);
    assert_eq!(tr.current_lap(), None);
}

#[test]
fn packets_with_session_uid_zero_do_not_reset_the_session() {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    full_lap(&mut tr, 1, 300.0, 16.0, 0, None);
    let g = tr.session_generation();
    tr.push(&session(1000, 0));
    assert_eq!(tr.session_generation(), g);
    assert_eq!(tr.current_lap(), Some(1));
}

/// Fecha a volta 1 (1000 m) com o que `packets` mandar e devolve-a.
fn close_first(packets: &[Packet]) -> Lap {
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    for p in packets {
        tr.push(p);
    }
    tr.push(&lap_data(2, 0.0, 0, false, 16_001))
        .expect("a volta 1 fecha")
        .clone()
}

/// A volta `lap` de `from` a `to` metros, de 5 em 5 m, anulada onde `invalid` o disser.
fn stretch(lap: u8, from: u32, to: u32, last: u32, invalid: impl Fn(f32) -> bool) -> Vec<Packet> {
    (from / 5..to / 5)
        .map(|k| {
            let d = k as f32 * 5.0;
            lap_data(lap, d, (d * 16.0) as u32, invalid(d), last)
        })
        .collect()
}

#[test]
fn the_place_where_the_game_invalidated_the_lap_is_kept() {
    let lap = close_first(&stretch(1, 0, 1000, 0, |d| d >= 600.0));
    assert!(!lap.valid);
    assert_eq!(lap.invalidated_m, Some(600.0));
    let ok = close_first(&stretch(1, 0, 1000, 0, |_| false));
    assert!(ok.valid);
    assert_eq!(ok.invalidated_m, None);
    // No fim da volta, com a distância já a zeros antes de mudar o número da volta.
    let mut fim = stretch(1, 0, 1000, 0, |_| false);
    fim.push(lap_data(1, 0.5, 16_000, true, 0));
    assert_eq!(close_first(&fim).invalidated_m, Some(995.0));
}

#[test]
fn a_lap_that_starts_invalid_is_told_apart_from_a_fault_in_the_first_corner() {
    // A falta foi no fim da volta 1: a 2 já começa anulada.
    let mut tr = F1SessionTracker::new();
    tr.push(&session(1000, UID));
    for p in stretch(1, 0, 1000, 0, |d| d >= 900.0) {
        tr.push(&p);
    }
    for p in stretch(2, 0, 1000, 16_001, |_| true) {
        tr.push(&p);
    }
    tr.push(&lap_data(3, 0.0, 0, false, 16_002));
    let laps = tr.laps().laps();
    assert_eq!(laps[0].invalidated_m, Some(900.0));
    assert_eq!(laps[1].invalidated_m, Some(0.0));
    assert!(!laps[1].valid);
    // Alguns jogos só o dizem até 1 s depois da meta.
    let tarde = close_first(&stretch(1, 0, 1000, 0, |d| d >= 110.0));
    assert_eq!(tarde.invalidated_m, Some(0.0));
}

#[test]
fn an_out_lap_that_starts_invalid_is_not_a_fault() {
    let mut out = stretch(1, 0, 1000, 0, |_| true);
    if let Packet::LapData(l) = &mut out[0] {
        l.cars[0].pit_status = 1;
    }
    let lap = close_first(&out);
    assert!(!lap.valid && lap.pit);
    assert_eq!(lap.invalidated_m, None);
}

#[test]
fn the_place_is_unknown_when_the_app_did_not_see_it() {
    // Ligada a meio de uma volta já anulada.
    let meio = close_first(&stretch(1, 400, 1000, 0, |_| true));
    assert!(!meio.valid);
    assert_eq!(meio.invalidated_m, None);
    // Ligada a meio de uma volta ainda válida: vê-se.
    let viu = close_first(&stretch(1, 400, 1000, 0, |d| d >= 700.0));
    assert_eq!(viu.invalidated_m, Some(700.0));
    // Pacotes perdidos entre os 495 e os 600 m.
    let mut perdidos = stretch(1, 0, 500, 0, |_| false);
    perdidos.extend(stretch(1, 600, 1000, 0, |_| true));
    let lap = close_first(&perdidos);
    assert!(!lap.valid);
    assert_eq!(lap.invalidated_m, None);
}

#[test]
fn a_lap_that_was_not_seen_starting_has_no_place() {
    // O contador do jogo voltou atrás (iRacing, ACC e LMU: o número salta e a volta não conta);
    // a posição só chega a meio da volta. Não é uma falta no fim da volta anterior.
    let volta = |invalid: bool| {
        let mut tr = F1SessionTracker::new();
        tr.push(&session(1000, UID));
        for p in stretch(1, 0, 500, 0, |_| false) {
            tr.push(&p);
        }
        tr.push(&lap_data(3, -1.0, 0, invalid, 0));
        for p in stretch(3, 400, 1000, 0, |_| invalid) {
            tr.push(&p);
        }
        let lap = tr.push(&lap_data(4, 0.0, 0, false, 16_001)).unwrap();
        (lap.number, lap.valid, lap.invalidated_m)
    };
    assert_eq!(volta(true), (3, false, None));
    assert_eq!(volta(false), (3, true, None));
}

#[test]
fn a_flashback_erases_the_place_where_the_lap_was_invalidated() {
    // Anulada aos 500; flashback para os 300, válida outra vez, e anulada de novo aos 800.
    let mut p = stretch(1, 0, 600, 0, |d| d >= 500.0);
    p.extend(stretch(1, 300, 1000, 0, |d| d >= 800.0));
    assert_eq!(close_first(&p).invalidated_m, Some(800.0));
    // Sem segunda falta: válida, sem sítio.
    let mut p = stretch(1, 0, 600, 0, |d| d >= 500.0);
    p.extend(stretch(1, 300, 1000, 0, |_| false));
    let lap = close_first(&p);
    assert!(lap.valid);
    assert_eq!(lap.invalidated_m, None);
    // Flashback para depois da falta: continua anulada no mesmo sítio.
    let mut p = stretch(1, 0, 900, 0, |d| d >= 500.0);
    p.extend(stretch(1, 700, 1000, 0, |_| true));
    assert_eq!(close_first(&p).invalidated_m, Some(500.0));
    // O jogo não a pôs válida ao voltar atrás da falta: já não se sabe o sítio.
    let mut p = stretch(1, 0, 600, 0, |d| d >= 500.0);
    p.extend(stretch(1, 300, 1000, 0, |_| true));
    let lap = close_first(&p);
    assert!(!lap.valid);
    assert_eq!(lap.invalidated_m, None);
}

#[test]
fn a_flashback_into_the_previous_lap_keeps_its_fault_only_if_it_still_happened() {
    let volta = |to: u32, invalid: bool| {
        let mut tr = F1SessionTracker::new();
        tr.push(&session(1000, UID));
        for p in stretch(1, 0, 1000, 0, |d| d >= 800.0) {
            tr.push(&p);
        }
        for p in stretch(2, 0, 100, 16_001, |_| false) {
            tr.push(&p);
        }
        for p in stretch(1, to, 1000, 0, |_| invalid) {
            tr.push(&p);
        }
        let lap = tr.push(&lap_data(2, 0.0, 0, false, 16_005)).unwrap();
        (lap.valid, lap.invalidated_m)
    };
    assert_eq!(volta(900, true), (false, Some(800.0)));
    assert_eq!(volta(700, false), (true, None));
}

/// O pacote de sessão com outra categoria de carro (`m_formula`).
fn session_formula(uid: u64, formula: u8) -> Packet {
    let Packet::Session(mut s) = session(1000, uid) else {
        unreachable!()
    };
    s.formula = formula;
    Packet::Session(s)
}

#[test]
fn another_formula_is_another_session_even_with_the_same_uid() {
    let mut tr = F1SessionTracker::new();
    assert_eq!(tr.formula(), None, "ainda não se sabe");
    tr.push(&session_formula(UID, 2));
    let g = tr.session_generation();
    full_lap(&mut tr, 1, 300.0, 16.0, 0, None);
    full_lap(&mut tr, 2, 300.0, 16.0, 16_000, None);
    assert!(!tr.laps().laps().is_empty());
    // A mesma categoria outra vez: a sessão continua.
    tr.push(&session_formula(UID, 2));
    assert_eq!((tr.formula(), tr.session_generation()), (Some(2), g));
    // Id 0 (campos do cabeçalho a 0, bug do F1 25): não muda a categoria.
    tr.push(&session_formula(0, 0));
    assert_eq!((tr.formula(), tr.session_generation()), (Some(2), g));
    // Da F2 para o F1: sessão nova, sem as voltas da F2.
    tr.push(&session_formula(UID, 13));
    assert_eq!(tr.formula(), Some(13));
    assert_ne!(tr.session_generation(), g);
    assert!(tr.laps().laps().is_empty());
    assert_eq!(tr.track_length_m(), Some(1000.0), "a pista continua lida");
    // Sessão nova pelo id: a categoria volta a ser desconhecida até o jogo a dizer.
    let mut other = lap_data(1, 10.0, 100, false, 0);
    if let Packet::LapData(l) = &mut other {
        l.header.session_uid = UID + 1;
    }
    tr.push(&other);
    assert_eq!(tr.formula(), None);
}
