//! Testes com páginas de exemplo construídas a partir da documentação oficial da memória
//! partilhada do ACC. ⚠️ Confirmam que o código segue a documentação; o jogo real (tempos,
//! sinais, unidades) só se confirma com o ACC.

use drivingai_session::F1SessionTracker;
use drivingai_telemetry_f1::{Event, Packet, SessionKind};

use crate::layout::test_offsets::*;
use crate::layout::*;
use crate::translate::{Identity, session_type, weather};
use crate::{AccSource, SourceState};

// --- Deslocamentos recalculados a partir da lista de campos (pack 4) ---

/// (nome, bytes do elemento, quantidade), pela ordem de `SharedFileOut.h`.
type Field = (&'static str, usize, usize);

const W: usize = 2; // wchar_t

const PHYSICS_FIELDS: &[Field] = &[
    ("packetId", 4, 1),
    ("gas", 4, 1),
    ("brake", 4, 1),
    ("fuel", 4, 1),
    ("gear", 4, 1),
    ("rpms", 4, 1),
    ("steerAngle", 4, 1),
    ("speedKmh", 4, 1),
    ("velocity", 4, 3),
    ("accG", 4, 3),
    ("wheelSlip", 4, 4),
    ("wheelLoad", 4, 4),
    ("wheelsPressure", 4, 4),
    ("wheelAngularSpeed", 4, 4),
    ("tyreWear", 4, 4),
    ("tyreDirtyLevel", 4, 4),
    ("tyreCoreTemperature", 4, 4),
    ("camberRAD", 4, 4),
    ("suspensionTravel", 4, 4),
    ("drs", 4, 1),
    ("tc", 4, 1),
    ("heading", 4, 1),
    ("pitch", 4, 1),
    ("roll", 4, 1),
    ("cgHeight", 4, 1),
    ("carDamage", 4, 5),
    ("numberOfTyresOut", 4, 1),
    ("pitLimiterOn", 4, 1),
    ("abs", 4, 1),
    ("kersCharge", 4, 1),
    ("kersInput", 4, 1),
    ("autoShifterOn", 4, 1),
    ("rideHeight", 4, 2),
    ("turboBoost", 4, 1),
    ("ballast", 4, 1),
    ("airDensity", 4, 1),
    ("airTemp", 4, 1),
    ("roadTemp", 4, 1),
    ("localAngularVel", 4, 3),
    ("finalFF", 4, 1),
    ("performanceMeter", 4, 1),
    ("engineBrake", 4, 1),
    ("ersRecoveryLevel", 4, 1),
    ("ersPowerLevel", 4, 1),
    ("ersHeatCharging", 4, 1),
    ("ersIsCharging", 4, 1),
    ("kersCurrentKJ", 4, 1),
    ("drsAvailable", 4, 1),
    ("drsEnabled", 4, 1),
    ("brakeTemp", 4, 4),
    ("clutch", 4, 1),
    ("tyreTempI", 4, 4),
    ("tyreTempM", 4, 4),
    ("tyreTempO", 4, 4),
    ("isAIControlled", 4, 1),
    ("tyreContactPoint", 4, 12),
    ("tyreContactNormal", 4, 12),
    ("tyreContactHeading", 4, 12),
    ("brakeBias", 4, 1),
    ("localVelocity", 4, 3),
    ("P2PActivations", 4, 1),
    ("P2PStatus", 4, 1),
    ("currentMaxRpm", 4, 1),
    ("mz", 4, 4),
    ("fx", 4, 4),
    ("fy", 4, 4),
    ("slipRatio", 4, 4),
    ("slipAngle", 4, 4),
    ("tcinAction", 4, 1),
    ("absInAction", 4, 1),
    ("suspensionDamage", 4, 4),
    ("tyreTemp", 4, 4),
    ("waterTemp", 4, 1),
    ("brakePressure", 4, 4),
    ("frontBrakeCompound", 4, 1),
    ("rearBrakeCompound", 4, 1),
    ("padLife", 4, 4),
    ("discLife", 4, 4),
    ("ignitionOn", 4, 1),
    ("starterEngineOn", 4, 1),
    ("isEngineRunning", 4, 1),
    ("kerbVibration", 4, 1),
    ("slipVibrations", 4, 1),
    ("gVibrations", 4, 1),
    ("absVibrations", 4, 1),
];

const GRAPHICS_FIELDS: &[Field] = &[
    ("packetId", 4, 1),
    ("status", 4, 1),
    ("session", 4, 1),
    ("currentTime", W, 15),
    ("lastTime", W, 15),
    ("bestTime", W, 15),
    ("split", W, 15),
    ("completedLaps", 4, 1),
    ("position", 4, 1),
    ("iCurrentTime", 4, 1),
    ("iLastTime", 4, 1),
    ("iBestTime", 4, 1),
    ("sessionTimeLeft", 4, 1),
    ("distanceTraveled", 4, 1),
    ("isInPit", 4, 1),
    ("currentSectorIndex", 4, 1),
    ("lastSectorTime", 4, 1),
    ("numberOfLaps", 4, 1),
    ("tyreCompound", W, 33),
    ("replayTimeMultiplier", 4, 1),
    ("normalizedCarPosition", 4, 1),
    ("activeCars", 4, 1),
    ("carCoordinates", 4, 180),
    ("carID", 4, 60),
    ("playerCarID", 4, 1),
    ("penaltyTime", 4, 1),
    ("flag", 4, 1),
    ("penalty", 4, 1),
    ("idealLineOn", 4, 1),
    ("isInPitLane", 4, 1),
    ("surfaceGrip", 4, 1),
    ("mandatoryPitDone", 4, 1),
    ("windSpeed", 4, 1),
    ("windDirection", 4, 1),
    ("isSetupMenuVisible", 4, 1),
    ("mainDisplayIndex", 4, 1),
    ("secondaryDisplayIndex", 4, 1),
    ("TC", 4, 1),
    ("TCCut", 4, 1),
    ("EngineMap", 4, 1),
    ("ABS", 4, 1),
    ("fuelXLap", 4, 1),
    ("rainLights", 4, 1),
    ("flashingLights", 4, 1),
    ("lightsStage", 4, 1),
    ("exhaustTemperature", 4, 1),
    ("wiperLV", 4, 1),
    ("DriverStintTotalTimeLeft", 4, 1),
    ("DriverStintTimeLeft", 4, 1),
    ("rainTyres", 4, 1),
    ("sessionIndex", 4, 1),
    ("usedFuel", 4, 1),
    ("deltaLapTime", W, 15),
    ("iDeltaLapTime", 4, 1),
    ("estimatedLapTime", W, 15),
    ("iEstimatedLapTime", 4, 1),
    ("isDeltaPositive", 4, 1),
    ("iSplit", 4, 1),
    ("isValidLap", 4, 1),
    ("fuelEstimatedLaps", 4, 1),
    ("trackStatus", W, 33),
    ("missingMandatoryPits", 4, 1),
    ("Clock", 4, 1),
    ("directionLightsLeft", 4, 1),
    ("directionLightsRight", 4, 1),
    ("GlobalYellow", 4, 1),
    ("GlobalYellow1", 4, 1),
    ("GlobalYellow2", 4, 1),
    ("GlobalYellow3", 4, 1),
    ("GlobalWhite", 4, 1),
    ("GlobalGreen", 4, 1),
    ("GlobalChequered", 4, 1),
    ("GlobalRed", 4, 1),
    ("mfdTyreSet", 4, 1),
    ("mfdFuelToAdd", 4, 1),
    ("mfdTyrePressureLF", 4, 1),
    ("mfdTyrePressureRF", 4, 1),
    ("mfdTyrePressureLR", 4, 1),
    ("mfdTyrePressureRR", 4, 1),
    ("trackGripStatus", 4, 1),
    ("rainIntensity", 4, 1),
    ("rainIntensityIn10min", 4, 1),
    ("rainIntensityIn30min", 4, 1),
    ("currentTyreSet", 4, 1),
    ("strategyTyreSet", 4, 1),
    ("gapAhead", 4, 1),
    ("gapBehind", 4, 1),
];

const STATIC_FIELDS: &[Field] = &[
    ("smVersion", W, 15),
    ("acVersion", W, 15),
    ("numberOfSessions", 4, 1),
    ("numCars", 4, 1),
    ("carModel", W, 33),
    ("track", W, 33),
    ("playerName", W, 33),
    ("playerSurname", W, 33),
    ("playerNick", W, 33),
    ("sectorCount", 4, 1),
    ("maxTorque", 4, 1),
    ("maxPower", 4, 1),
    ("maxRpm", 4, 1),
    ("maxFuel", 4, 1),
    ("suspensionMaxTravel", 4, 4),
    ("tyreRadius", 4, 4),
    ("maxTurboBoost", 4, 1),
    ("deprecated_1", 4, 1),
    ("deprecated_2", 4, 1),
    ("penaltiesEnabled", 4, 1),
    ("aidFuelRate", 4, 1),
    ("aidTireRate", 4, 1),
    ("aidMechanicalDamage", 4, 1),
    ("aidAllowTyreBlankets", 4, 1),
    ("aidStability", 4, 1),
    ("aidAutoClutch", 4, 1),
    ("aidAutoBlip", 4, 1),
    ("hasDRS", 4, 1),
    ("hasERS", 4, 1),
    ("hasKERS", 4, 1),
    ("kersMaxJ", 4, 1),
    ("engineBrakeSettingsCount", 4, 1),
    ("ersPowerControllerCount", 4, 1),
    ("trackSPlineLength", 4, 1),
    ("trackConfiguration", W, 33),
    ("ersMaxJ", 4, 1),
    ("isTimedRace", 4, 1),
    ("hasExtraLap", 4, 1),
    ("carSkin", W, 33),
    ("reversedGridPositions", 4, 1),
    ("PitWindowStart", 4, 1),
    ("PitWindowEnd", 4, 1),
    ("isOnline", 4, 1),
    ("dryTyresName", W, 33),
    ("wetTyresName", W, 33),
];

/// Deslocamentos com `#pragma pack(4)`: cada campo alinha a min(tamanho, 4).
fn layout(fields: &[Field]) -> (std::collections::HashMap<&'static str, usize>, usize) {
    let mut off: usize = 0;
    let mut out = std::collections::HashMap::new();
    for &(name, size, count) in fields {
        let align = size.min(4);
        off = off.div_ceil(align) * align;
        out.insert(name, off);
        off += size * count;
    }
    (out, off.div_ceil(4) * 4)
}

#[test]
fn offsets_follow_the_documented_struct_order() {
    let (p, size) = layout(PHYSICS_FIELDS);
    assert_eq!(size, PHYSICS_SIZE);
    for (name, c) in [
        ("packetId", P_PACKET_ID),
        ("gas", P_GAS),
        ("brake", P_BRAKE),
        ("gear", P_GEAR),
        ("rpms", P_RPMS),
        ("steerAngle", P_STEER),
        ("speedKmh", P_SPEED_KMH),
        ("carDamage", P_CAR_DAMAGE),
        ("airTemp", P_AIR_TEMP),
        ("roadTemp", P_ROAD_TEMP),
    ] {
        assert_eq!(p[name], c, "physics.{name}");
    }
    let (g, size) = layout(GRAPHICS_FIELDS);
    assert_eq!(size, GRAPHICS_SIZE);
    for (name, c) in [
        ("packetId", G_PACKET_ID),
        ("status", G_STATUS),
        ("session", G_SESSION),
        ("completedLaps", G_COMPLETED_LAPS),
        ("position", G_POSITION),
        ("iCurrentTime", G_I_CURRENT_TIME),
        ("iLastTime", G_I_LAST_TIME),
        ("sessionTimeLeft", G_SESSION_TIME_LEFT),
        ("isInPit", G_IS_IN_PIT),
        ("numberOfLaps", G_NUMBER_OF_LAPS),
        ("normalizedCarPosition", G_NORMALIZED_POS),
        ("activeCars", G_ACTIVE_CARS),
        ("carCoordinates", G_CAR_COORDINATES),
        ("carID", G_CAR_ID),
        ("playerCarID", G_PLAYER_CAR_ID),
        ("flag", G_FLAG),
        ("penalty", G_PENALTY),
        ("isInPitLane", G_IS_IN_PIT_LANE),
        ("windSpeed", G_WIND_SPEED),
        ("sessionIndex", G_SESSION_INDEX),
        ("isValidLap", G_IS_VALID_LAP),
        ("rainIntensity", G_RAIN_INTENSITY),
        ("trackGripStatus", G_TRACK_GRIP_STATUS),
    ] {
        assert_eq!(g[name], c, "graphics.{name}");
    }
    let (s, size) = layout(STATIC_FIELDS);
    assert_eq!(size, STATIC_SIZE);
    for (name, c) in [
        ("smVersion", S_SM_VERSION),
        ("numberOfSessions", S_NUMBER_OF_SESSIONS),
        ("carModel", S_CAR_MODEL),
        ("track", S_TRACK),
        ("trackSPlineLength", S_TRACK_SPLINE_LENGTH),
        ("isOnline", S_IS_ONLINE),
    ] {
        assert_eq!(s[name], c, "static.{name}");
    }
}

// --- Páginas de exemplo ---

struct Pages {
    p: Vec<u8>,
    g: Vec<u8>,
    s: Vec<u8>,
}

fn put_i32(b: &mut [u8], at: usize, v: i32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_f32(b: &mut [u8], at: usize, v: f32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_wstr(b: &mut [u8], at: usize, s: &str) {
    for (i, u) in s.encode_utf16().enumerate() {
        b[at + i * 2..at + i * 2 + 2].copy_from_slice(&u.to_le_bytes());
    }
}

const LEN: f32 = 5793.0;

impl Pages {
    fn new() -> Self {
        let mut s = vec![0u8; STATIC_SIZE];
        put_wstr(&mut s, S_SM_VERSION, "1.9");
        put_wstr(&mut s, S_CAR_MODEL, "porsche_991ii_gt3_r");
        put_wstr(&mut s, S_TRACK, "monza");
        put_f32(&mut s, S_TRACK_SPLINE_LENGTH, LEN);
        put_i32(&mut s, S_NUMBER_OF_SESSIONS, 2);
        let mut g = vec![0u8; GRAPHICS_SIZE];
        put_i32(&mut g, G_STATUS, STATUS_LIVE);
        put_i32(&mut g, G_SESSION, 0);
        put_i32(&mut g, G_IS_VALID_LAP, 1);
        put_i32(&mut g, G_ACTIVE_CARS, 3);
        put_i32(&mut g, G_PLAYER_CAR_ID, 1007);
        for (i, id) in [1003, 1007, 1011].into_iter().enumerate() {
            put_i32(&mut g, G_CAR_ID + i * 4, id);
            put_f32(&mut g, G_CAR_COORDINATES + i * 12, 10.0 * i as f32);
            put_f32(&mut g, G_CAR_COORDINATES + i * 12 + 8, -5.0 * i as f32);
        }
        put_i32(&mut g, G_I_LAST_TIME, i32::MAX);
        let mut p = vec![0u8; PHYSICS_SIZE];
        put_i32(&mut p, P_GEAR, 1);
        Self { p, g, s }
    }

    fn g_i32(&mut self, at: usize, v: i32) {
        put_i32(&mut self.g, at, v);
    }
    fn g_f32(&mut self, at: usize, v: f32) {
        put_f32(&mut self.g, at, v);
    }
    fn p_i32(&mut self, at: usize, v: i32) {
        put_i32(&mut self.p, at, v);
    }
    fn p_f32(&mut self, at: usize, v: f32) {
        put_f32(&mut self.p, at, v);
    }

    /// Uma amostra nova (o jogo aumenta o número do pacote).
    fn poll(&mut self, src: &mut AccSource) -> Vec<Packet> {
        let id = packet_id(&self.g).unwrap() + 1;
        self.g_i32(G_PACKET_ID, id);
        self.p_i32(P_PACKET_ID, id);
        src.poll_pages(&self.p, &self.g, &self.s).packets
    }
}

fn lap_data(p: &[Packet]) -> drivingai_telemetry_f1::LapData {
    p.iter()
        .find_map(|p| match p {
            Packet::LapData(l) => Some(l.cars[0]),
            _ => None,
        })
        .expect("há LapData")
}

fn events(p: &[Packet]) -> Vec<Event> {
    p.iter()
        .filter_map(|p| match p {
            Packet::Event(e) => Some(e.event),
            _ => None,
        })
        .collect()
}

#[test]
fn reads_the_static_page() {
    let pg = Pages::new();
    let s = Static::parse(&pg.s).unwrap();
    assert_eq!(s.sm_version, "1.9");
    assert_eq!(s.track, "monza");
    assert_eq!(s.car_model, "porsche_991ii_gt3_r");
    assert_eq!(s.track_length_m, LEN);
    let id = Identity::of(&s);
    assert_eq!(id.track.as_deref(), Some("pista:monza"));
    assert_eq!(id.car.as_deref(), Some("carro:porsche_991ii_gt3_r"));
    assert_eq!(game_id("Spa <x>!"), Some("spax".into()));
    assert_eq!(game_id("  "), None);
}

#[test]
fn short_or_garbage_pages_never_panic() {
    let pg = Pages::new();
    let mut src = AccSource::new();
    assert!(src.poll_pages(&pg.p[..10], &pg.g, &pg.s).packets.is_empty());
    assert_eq!(src.state(), SourceState::Unsupported);
    let mut x: u32 = 99;
    for _ in 0..300 {
        let mut g = pg.g.clone();
        let mut s = pg.s.clone();
        for _ in 0..30 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let i = (x as usize) % g.len();
            g[i] = (x >> 16) as u8;
            let j = (x as usize >> 3) % s.len();
            s[j] = (x >> 8) as u8;
        }
        let mut src = AccSource::new();
        for _ in 0..3 {
            let _ = src.poll_pages(&pg.p, &g, &s);
            put_i32(&mut g, G_PACKET_ID, (x % 1000) as i32);
        }
    }
}

#[test]
fn waits_while_the_game_is_starting_and_ignores_repeated_samples() {
    let mut pg = Pages::new();
    let mut src = AccSource::new();
    let s_ok = pg.s.clone();
    pg.s = vec![0u8; STATIC_SIZE];
    assert!(pg.poll(&mut src).is_empty());
    assert_eq!(src.state(), SourceState::Waiting);
    pg.s = s_ok;
    assert!(!pg.poll(&mut src).is_empty());
    assert_eq!(src.state(), SourceState::Live);
    // O mesmo número de pacote: nada de novo.
    assert!(src.poll_pages(&pg.p, &pg.g, &pg.s).packets.is_empty());
}

#[test]
fn types_and_weather() {
    assert_eq!(SessionKind::from_f1(session_type(0)), SessionKind::Practice);
    assert_eq!(
        SessionKind::from_f1(session_type(1)),
        SessionKind::Qualifying
    );
    assert_eq!(SessionKind::from_f1(session_type(2)), SessionKind::Race);
    assert_eq!(
        SessionKind::from_f1(session_type(3)),
        SessionKind::TimeTrial
    );
    assert_eq!(SessionKind::from_f1(session_type(7)), SessionKind::Practice);
    assert_eq!(SessionKind::from_f1(session_type(-1)), SessionKind::Unknown);
    assert_eq!(SessionKind::from_f1(session_type(5)), SessionKind::Unknown);
    assert_eq!([0, 1, 2, 3, 4, 5, 9].map(weather), [0, 3, 3, 4, 4, 5, 0]);
}

#[test]
fn translates_car_position_and_session() {
    let mut pg = Pages::new();
    pg.p_f32(P_SPEED_KMH, 212.4);
    pg.p_f32(P_GAS, 0.8);
    pg.p_f32(P_BRAKE, 0.0);
    pg.p_f32(P_STEER, -0.25);
    pg.p_i32(P_GEAR, 5); // 4.ª
    pg.p_i32(P_RPMS, 8100);
    pg.p_f32(P_ROAD_TEMP, 34.4);
    pg.g_i32(G_SESSION, 2);
    pg.g_i32(G_RAIN_INTENSITY, 3);
    pg.g_i32(G_NUMBER_OF_LAPS, 20);
    pg.g_i32(G_COMPLETED_LAPS, 4);
    pg.g_f32(G_NORMALIZED_POS, 0.5);
    pg.g_i32(G_I_CURRENT_TIME, 45_000);
    let mut src = AccSource::new();
    let p = pg.poll(&mut src);
    let s = p
        .iter()
        .find_map(|p| match p {
            Packet::Session(s) => Some(s),
            _ => None,
        })
        .unwrap();
    assert_eq!(SessionKind::from_f1(s.session_type), SessionKind::Race);
    assert_eq!((s.track_length_m, s.total_laps, s.weather), (5793, 20, 4));
    assert_eq!(s.track_temperature, 34);
    let t = p
        .iter()
        .find_map(|p| match p {
            Packet::CarTelemetry(t) => Some(t.cars[0]),
            _ => None,
        })
        .unwrap();
    assert_eq!((t.speed_kmh, t.gear, t.engine_rpm), (212, 4, 8100));
    assert_eq!((t.throttle, t.steer), (0.8, -0.25));
    // O carro do piloto é o 2.º da lista (id 1007): x = 10, z = -5.
    let m = p
        .iter()
        .find_map(|p| match p {
            Packet::Motion(m) => Some(m.cars[0].world_position),
            _ => None,
        })
        .expect("o ACC dá a posição: há mapa");
    assert_eq!(m, [10.0, 0.0, -5.0]);
    let l = lap_data(&p);
    assert_eq!(l.current_lap_num, 5);
    assert!((l.lap_distance_m - LEN / 2.0).abs() < 0.01);
    assert_eq!(l.current_lap_time_ms, 45_000);
    assert_eq!(l.last_lap_time_ms, 0, "INT_MAX não é um tempo");
    // Marcha atrás e ponto morto.
    pg.p_i32(P_GEAR, 0);
    let t = pg.poll(&mut src);
    assert!(
        t.iter()
            .any(|p| matches!(p, Packet::CarTelemetry(c) if c.cars[0].gear == -1))
    );
}

#[test]
fn pits() {
    let mut pg = Pages::new();
    pg.g_i32(G_SESSION, 2);
    let mut src = AccSource::new();
    pg.g_i32(G_IS_IN_PIT_LANE, 1);
    let l = lap_data(&pg.poll(&mut src));
    assert_eq!((l.pit_status, l.num_pit_stops), (1, 0));
    pg.g_i32(G_IS_IN_PIT, 1);
    let l = lap_data(&pg.poll(&mut src));
    assert_eq!((l.pit_status, l.num_pit_stops), (2, 1));
    let l = lap_data(&pg.poll(&mut src));
    assert_eq!(l.num_pit_stops, 1);
}

#[test]
fn not_live_sends_no_samples_and_leaving_ends_the_session() {
    let mut pg = Pages::new();
    let mut src = AccSource::new();
    assert!(!pg.poll(&mut src).is_empty());
    pg.g_i32(G_STATUS, STATUS_PAUSE);
    assert!(pg.poll(&mut src).is_empty(), "em pausa não há amostras");
    pg.g_i32(G_STATUS, STATUS_LIVE);
    pg.poll(&mut src);
    pg.g_i32(G_STATUS, STATUS_OFF);
    assert_eq!(events(&pg.poll(&mut src)), vec![Event::SessionEnded]);
    assert_eq!(src.state(), SourceState::Waiting);
    pg.g_i32(G_STATUS, STATUS_REPLAY);
    assert!(pg.poll(&mut src).is_empty());
}

#[test]
fn checkered_flag_and_finish() {
    let mut pg = Pages::new();
    pg.g_i32(G_SESSION, 2);
    pg.g_i32(G_COMPLETED_LAPS, 10);
    let mut src = AccSource::new();
    for _ in 0..60 {
        pg.poll(&mut src);
    }
    pg.g_i32(G_FLAG, FLAG_CHECKERED);
    let p = pg.poll(&mut src);
    assert_eq!(events(&p), vec![Event::ChequeredFlag]);
    assert_eq!(lap_data(&p).result_status, 2);
    pg.g_i32(G_COMPLETED_LAPS, 11);
    assert_eq!(lap_data(&pg.poll(&mut src)).result_status, 3);
}

/// Voltas simuladas a ~60 Hz. O ACC muda `iLastTime` ao cruzar a meta (aqui 10 amostras
/// depois; a confirmar no jogo).
fn drive(laps: &[(f32, bool)]) -> F1SessionTracker {
    let mut pg = Pages::new();
    let mut src = AccSource::new();
    let mut tracker = F1SessionTracker::new();
    let mut last = i32::MAX;
    let mut pending: Option<(u32, i32)> = None;
    let mut n = 0u32;
    for (k, &(secs, invalid)) in laps.iter().enumerate() {
        let frames = (secs * 60.0) as i32;
        for i in 0..frames {
            n += 1;
            let t = i as f32 / 60.0;
            pg.g_i32(G_COMPLETED_LAPS, k as i32);
            pg.g_f32(G_NORMALIZED_POS, t / secs);
            pg.g_i32(G_I_CURRENT_TIME, (t * 1000.0) as i32);
            pg.g_i32(G_IS_VALID_LAP, i32::from(!(invalid && i > frames / 2)));
            pg.p_f32(P_SPEED_KMH, LEN / secs * 3.6);
            if let Some((at, v)) = pending
                && n >= at
            {
                last = v;
                pending = None;
            }
            pg.g_i32(G_I_LAST_TIME, last);
            for p in pg.poll(&mut src) {
                tracker.push(&p);
            }
        }
        pending = Some((n + 10, (secs * 1000.0) as i32));
    }
    tracker
}

#[test]
fn laps_close_with_the_official_time() {
    let t = drive(&[(110.0, false), (108.5, false), (109.0, false)]);
    let laps = t.laps().laps();
    assert_eq!(laps.len(), 2);
    assert_eq!((laps[0].number, laps[0].time_ms), (1, 110_000));
    assert_eq!((laps[1].number, laps[1].time_ms), (2, 108_500));
    assert!(laps.iter().all(|l| l.valid && !l.time_estimated));
    assert_eq!(laps[0].track_length_m, LEN);
}

#[test]
fn an_invalid_lap_does_not_count() {
    let t = drive(&[(110.0, false), (100.0, true), (109.0, false)]);
    let laps = t.laps().laps();
    assert!(laps[0].valid && !laps[1].valid);
    // Onde o jogo a anulou: a meio da volta, com a folga de uma ou duas amostras.
    assert_eq!(laps[0].invalidated_m, None);
    assert!(
        laps[1]
            .invalidated_m
            .is_some_and(|m| (m - LEN / 2.0).abs() < 5.0)
    );
    assert_eq!(t.laps().best_lap().unwrap().number, 1);
}

#[test]
fn crossing_the_line_before_the_lap_counter_is_not_a_flashback() {
    let mut pg = Pages::new();
    let mut src = AccSource::new();
    let mut tracker = F1SessionTracker::new();
    let mut feed = |pg: &mut Pages, tracker: &mut F1SessionTracker| {
        for p in pg.poll(&mut src) {
            tracker.push(&p);
        }
    };
    for i in 0..100 {
        pg.g_f32(G_NORMALIZED_POS, 0.01 * i as f32);
        pg.g_i32(G_I_CURRENT_TIME, 1000 * i);
        feed(&mut pg, &mut tracker);
    }
    // A posição e o relógio voltam a 0 uma amostra antes de o contador de voltas mudar.
    pg.g_f32(G_NORMALIZED_POS, 0.001);
    pg.g_i32(G_I_CURRENT_TIME, 10);
    feed(&mut pg, &mut tracker);
    assert!(tracker.take_flashback().is_none());
    pg.g_i32(G_COMPLETED_LAPS, 1);
    for i in 0..10 {
        pg.g_f32(G_NORMALIZED_POS, 0.002 + 0.01 * i as f32);
        pg.g_i32(G_I_CURRENT_TIME, 50 + 1000 * i);
        feed(&mut pg, &mut tracker);
    }
    assert!(tracker.take_flashback().is_none());
    assert_eq!(tracker.current_lap(), Some(2));
    assert!(tracker.current_samples().len() >= 9);
}

#[test]
fn the_time_shown_before_the_lap_counter_never_goes_to_the_lap_before() {
    // Em cada meta, a posição, o relógio e o `iLastTime` mudam uma amostra antes do contador (a
    // confirmar no jogo). As voltas podem ficar estimadas, nunca com o tempo oficial de outra.
    let secs = [110.0f32, 108.5, 109.25, 107.9, 111.0];
    let mut pg = Pages::new();
    let mut src = AccSource::new();
    let mut tracker = F1SessionTracker::new();
    for (k, &s) in secs.iter().enumerate() {
        for i in 0..(s * 60.0) as i32 {
            let t = i as f32 / 60.0;
            pg.g_i32(G_COMPLETED_LAPS, k as i32 - i32::from(k > 0 && i == 0));
            pg.g_f32(G_NORMALIZED_POS, t / s);
            pg.g_i32(G_I_CURRENT_TIME, (t * 1000.0) as i32 + 5);
            let last = k.checked_sub(1).map(|k| (secs[k] * 1000.0) as i32);
            pg.g_i32(G_I_LAST_TIME, last.unwrap_or(i32::MAX));
            pg.p_f32(P_SPEED_KMH, LEN / s * 3.6);
            for p in pg.poll(&mut src) {
                tracker.push(&p);
            }
        }
    }
    let laps = tracker.laps().laps();
    assert_eq!(laps.len(), 4);
    for l in laps {
        let certo = (secs[usize::from(l.number) - 1] * 1000.0) as u32;
        assert!(
            l.time_estimated || l.time_ms == certo,
            "volta {}: {} em vez de {certo}",
            l.number,
            l.time_ms
        );
    }
}

#[test]
fn a_new_session_starts_from_zero() {
    let mut pg = Pages::new();
    let mut src = AccSource::new();
    let mut tracker = F1SessionTracker::new();
    for p in pg.poll(&mut src) {
        tracker.push(&p);
    }
    let g = tracker.session_generation();
    pg.g_i32(G_SESSION_INDEX, 1);
    for p in pg.poll(&mut src) {
        tracker.push(&p);
    }
    assert_ne!(tracker.session_generation(), g);
}

#[test]
fn poll_without_acc_is_closed() {
    let mut src = AccSource::new();
    assert!(src.poll().packets.is_empty());
    if !cfg!(windows) {
        assert_eq!(src.state(), SourceState::Closed);
    }
}

#[test]
fn going_back_on_track_from_the_menu_is_a_new_session() {
    let mut pg = Pages::new();
    let mut src = AccSource::new();
    let mut tracker = F1SessionTracker::new();
    let mut feed = |pg: &mut Pages, tracker: &mut F1SessionTracker| {
        for p in pg.poll(&mut src) {
            tracker.push(&p);
        }
    };
    feed(&mut pg, &mut tracker);
    let g = tracker.session_generation();
    pg.g_i32(G_STATUS, STATUS_PAUSE);
    feed(&mut pg, &mut tracker);
    pg.g_i32(G_STATUS, STATUS_OFF);
    feed(&mut pg, &mut tracker);
    assert_eq!(tracker.session_generation(), g, "no menu ainda é a mesma");
    pg.g_i32(G_STATUS, STATUS_LIVE);
    feed(&mut pg, &mut tracker);
    assert_ne!(tracker.session_generation(), g, "mesmo treino, saída nova");
}

#[test]
fn leaving_from_the_pause_menu_ends_the_session() {
    let mut pg = Pages::new();
    let mut src = AccSource::new();
    pg.poll(&mut src);
    pg.g_i32(G_STATUS, STATUS_PAUSE);
    assert!(events(&pg.poll(&mut src)).is_empty());
    pg.g_i32(G_STATUS, STATUS_OFF);
    assert_eq!(events(&pg.poll(&mut src)), vec![Event::SessionEnded]);
}

#[test]
fn checkered_flag_only_once_even_with_blue_flags() {
    let mut pg = Pages::new();
    pg.g_i32(G_SESSION, 2);
    let mut src = AccSource::new();
    pg.poll(&mut src);
    let mut n = 0;
    for f in [FLAG_CHECKERED, 1, FLAG_CHECKERED, 1, FLAG_CHECKERED] {
        pg.g_i32(G_FLAG, f);
        n += events(&pg.poll(&mut src)).len();
    }
    assert_eq!(n, 1);
}

#[test]
fn values_outside_the_documentation_are_another_game() {
    let mut pg = Pages::new();
    pg.g_i32(G_STATUS, 77);
    let mut src = AccSource::new();
    assert!(pg.poll(&mut src).is_empty());
    assert_eq!(src.state(), SourceState::Unsupported);
}

#[test]
fn a_wet_track_without_rain_counts_as_wet() {
    use crate::translate::weather_with_grip;
    assert_eq!(weather_with_grip(0, 2), 0);
    assert_eq!(weather_with_grip(0, 4), 3);
    assert_eq!(weather_with_grip(0, 6), 4);
    assert_eq!(weather_with_grip(4, 4), 4);
}

// --- Licença do piloto ---

/// Uma corrida com toques (o dano sobe), uma penalização e uma volta apagada pelo jogo, lida
/// pela contagem da licença do pipeline (a mesma do F1 25).
#[test]
fn licence_counts_touches_penalties_and_deleted_laps() {
    use crate::layout::{PenaltyKind, penalty_kind};
    use drivingai_pipeline::ContagemLicenca;

    let mut pg = Pages::new();
    pg.g_i32(G_SESSION, 2); // corrida
    pg.g_i32(G_ACTIVE_CARS, 20);
    let mut src = AccSource::new();
    let mut c = ContagemLicenca::new();
    let mut evs = Vec::new();
    let secs = 100.0;
    let frames = (secs * 60.0) as i32;
    for lap in 0..3 {
        for i in 0..frames {
            let t = i as f32 / 60.0;
            pg.g_i32(G_COMPLETED_LAPS, lap);
            pg.g_f32(G_NORMALIZED_POS, t / secs);
            pg.g_i32(G_I_CURRENT_TIME, (t * 1000.0) as i32);
            // Volta 2: o jogo apaga-a a meio (limites da pista).
            pg.g_i32(G_IS_VALID_LAP, i32::from(!(lap == 1 && i > frames / 2)));
            // Volta 1: um toque que sobe o dano durante 1 s (um só toque) e, 10 s depois,
            // outro. Volta 3: a reparação nas boxes baixa o dano (não é um toque).
            let dano = match (lap, i) {
                (0, ..600) => 0.0,
                (0, 600..660) => (i - 600) as f32 * 0.5,
                (0, 660..1260) => 30.0,
                (0, _) | (1, _) => 42.0,
                _ => 0.0,
            };
            pg.p_f32(P_CAR_DAMAGE + 4, dano);
            // Volta 2: drive-through por cortar caminho, que fica pendente uns segundos.
            let pen = if lap == 1 && (1000..1300).contains(&i) {
                1
            } else {
                0
            };
            pg.g_i32(G_PENALTY, pen);
            for p in pg.poll(&mut src) {
                if let Packet::Event(e) = &p {
                    evs.push(e.event);
                }
                c.on_packet(&p);
            }
        }
    }
    let r = c.resumo();
    assert_eq!(r.contactos, 2, "{evs:?}");
    assert_eq!(r.penalizacoes, 1, "{evs:?}");
    assert_eq!(r.voltas_apagadas, 1, "{evs:?}");
    assert_eq!(
        r.saidas_pista, 1,
        "a volta apagada é uma saída de pista, como no F1"
    );
    assert_eq!(r.adversarios, 19);
    assert!(r.km > 2.0 * LEN / 1000.0, "{} km", r.km);
    assert_eq!(penalty_kind(0), None);
    assert_eq!(penalty_kind(13), Some(PenaltyKind::Disqualified));
    assert_eq!(penalty_kind(22), None, "fora da documentação");
}

/// A volta de saída das boxes não é uma volta apagada, nem o dano que já vinha de antes.
#[test]
fn an_out_lap_and_old_damage_do_not_count() {
    use drivingai_pipeline::ContagemLicenca;

    let mut pg = Pages::new();
    pg.p_f32(P_CAR_DAMAGE, 15.0);
    pg.g_i32(G_IS_IN_PIT_LANE, 1);
    pg.g_i32(G_IS_VALID_LAP, 0);
    let mut src = AccSource::new();
    let mut c = ContagemLicenca::new();
    for i in 0..3000 {
        if i == 300 {
            pg.g_i32(G_IS_IN_PIT_LANE, 0);
        }
        pg.g_f32(G_NORMALIZED_POS, i as f32 / 6000.0);
        for p in pg.poll(&mut src) {
            c.on_packet(&p);
        }
    }
    let r = c.resumo();
    assert_eq!((r.contactos, r.voltas_apagadas, r.saidas_pista), (0, 0, 0));
}

/// A volta de entrada nas boxes que o jogo apaga antes de o carro entrar no pit lane não é
/// uma volta apagada; nem uma penalização que já existia quando a app abriu.
#[test]
fn an_in_lap_and_an_old_penalty_do_not_count() {
    use drivingai_pipeline::ContagemLicenca;

    let mut pg = Pages::new();
    pg.g_i32(G_PENALTY, 1);
    let mut src = AccSource::new();
    let mut c = ContagemLicenca::new();
    for lap in 0..2 {
        for i in 0..3000 {
            pg.g_i32(G_COMPLETED_LAPS, lap);
            pg.g_f32(G_NORMALIZED_POS, i as f32 / 3000.0);
            pg.g_i32(G_IS_VALID_LAP, i32::from(!(lap == 0 && i > 2500)));
            pg.g_i32(G_IS_IN_PIT_LANE, i32::from(lap == 0 && i > 2700));
            for p in pg.poll(&mut src) {
                c.on_packet(&p);
            }
        }
    }
    let r = c.resumo();
    assert_eq!(
        (r.voltas_apagadas, r.saidas_pista, r.penalizacoes),
        (0, 0, 0)
    );
}

#[test]
fn track_conditions_and_wind() {
    use drivingai_telemetry_f1::{Ambiente, Piso};
    let ler = |pg: &mut Pages| -> Ambiente {
        let p = pg.poll(&mut AccSource::new());
        p.iter()
            .find_map(|p| match p {
                Packet::Ambiente(a) => Some(*a),
                _ => None,
            })
            .expect("vai com a sessão")
    };
    let mut pg = Pages::new();
    // Páginas ainda a zeros: temperaturas e vento desconhecidos, não "0".
    let a = ler(&mut pg);
    assert_ne!(a.session_uid, 0);
    assert_eq!((a.pista_c, a.ar_c, a.vento_ms), (None, None, None));
    assert_eq!((a.chuva, a.piso), (Some(false), Some(Piso::Seco)));
    pg.p_f32(P_ROAD_TEMP, 34.4);
    pg.p_f32(P_AIR_TEMP, 25.0);
    pg.g_f32(G_WIND_SPEED, 3.5);
    pg.g_i32(G_RAIN_INTENSITY, 1);
    pg.g_i32(G_TRACK_GRIP_STATUS, 5);
    let a = ler(&mut pg);
    assert_eq!(
        (a.pista_c, a.ar_c, a.vento_ms),
        (Some(34.4), Some(25.0), Some(3.5))
    );
    assert_eq!((a.chuva, a.piso), (Some(true), Some(Piso::Molhado)));
    // "Greasy" não é seco nem molhado; um vento estragado não passa.
    pg.g_i32(G_TRACK_GRIP_STATUS, 3);
    pg.g_f32(G_WIND_SPEED, f32::NAN);
    let a = ler(&mut pg);
    assert_eq!((a.piso, a.vento_ms), (None, None));
}
