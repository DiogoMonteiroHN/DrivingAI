//! Testes com memória de exemplo construída a partir da documentação do iRacing SDK.
//! ⚠️ Confirmam que o formato e a tradução seguem a documentação; o comportamento do jogo
//! real (tempos de atualização, sinais, unidades) só se confirma com o iRacing.

use drivingai_session::F1SessionTracker;
use drivingai_telemetry_f1::{Event, Packet, SessionKind};

use crate::irsdk::{Error, HEADER_SIZE, Header, Snapshot, VAR_HEADER_SIZE};
use crate::session_info::SessionInfo;
use crate::testutil::*;
use crate::translate::{Translator, session_type, weather_from_wetness};
use crate::{IracingSource, SourceState};

fn lap_data(p: &[Packet]) -> &drivingai_telemetry_f1::LapData {
    p.iter()
        .find_map(|p| match p {
            Packet::LapData(l) => Some(&l.cars[0]),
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
fn header_follows_the_sdk_layout() {
    let m = Mem::standard();
    let b = m.bytes(10);
    let h = Header::parse(&b).unwrap();
    assert_eq!(h.ver, 2);
    assert!(h.connected());
    assert_eq!(h.tick_rate, 60);
    assert_eq!(h.num_vars, standard_vars().len());
    assert_eq!(h.var_header_offset, HEADER_SIZE);
    assert_eq!(h.num_buf, 3);
    assert_eq!(h.size_needed(), Some(b.len()));
    // O buffer 10 % 3 = 1 é o mais recente.
    assert_eq!(h.latest().tick_count, 10);
    assert_eq!(h.latest().offset, h.bufs[1].offset);
    assert_eq!(VAR_HEADER_SIZE, 144);
}

#[test]
fn rejects_bad_memory_without_panicking() {
    let mut m = Mem::standard();
    assert_eq!(Header::parse(&[0u8; 50]), Err(Error::Truncated));
    m.ver = 3;
    assert_eq!(Header::parse(&m.bytes(1)), Err(Error::Version(3)));
    m.ver = 2;
    let mut b = m.bytes(1);
    b[32..36].copy_from_slice(&9i32.to_le_bytes()); // numBuf = 9
    assert_eq!(Header::parse(&b), Err(Error::Invalid));
    let mut b = m.bytes(1);
    b[24..28].copy_from_slice(&(-5i32).to_le_bytes()); // numVars negativo
    assert_eq!(Header::parse(&b), Err(Error::Invalid));
    // Memória mais curta do que o cabeçalho diz.
    let b = m.bytes(1);
    let mut s = Snapshot::new();
    assert_eq!(s.update(&b[..b.len() - 1]), Err(Error::Truncated));
    // Lixo aleatório nunca faz falhar.
    let mut x: u32 = 12345;
    for _ in 0..500 {
        let mut g = b.clone();
        for _ in 0..20 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let i = (x as usize) % g.len();
            g[i] = (x >> 16) as u8;
        }
        let mut src = IracingSource::new();
        let _ = src.poll_bytes(&g);
    }
}

#[test]
fn not_connected_is_waiting() {
    let mut m = Mem::standard();
    m.status = 0;
    let mut src = IracingSource::new();
    let p = src.poll_bytes(&m.bytes(1));
    assert!(p.packets.is_empty());
    assert_eq!(src.state(), SourceState::Waiting);
}

#[test]
fn variables_outside_the_buffer_are_ignored() {
    let m = Mem::standard();
    let mut b = m.bytes(1);
    // A primeira variável (SessionTime) passa a apontar para fora do buffer.
    let at = HEADER_SIZE + 4;
    b[at..at + 4].copy_from_slice(&1_000_000i32.to_le_bytes());
    let mut s = Snapshot::new();
    assert_eq!(s.update(&b), Ok(true));
    assert!(s.vars.get("SessionTime").is_none());
    assert!(s.vars.get("Speed").is_some());
}

#[test]
fn reads_the_latest_buffer_and_only_new_samples() {
    let mut m = Mem::standard();
    m.set_f32("Speed", 50.0);
    let mut s = Snapshot::new();
    assert_eq!(s.update(&m.bytes(7)), Ok(true));
    assert_eq!(s.frame().unwrap().f32("Speed"), Some(50.0));
    assert_eq!(s.frame().unwrap().f32("Nada"), None);
    // Mesmo tick: nada de novo.
    assert_eq!(s.update(&m.bytes(7)), Ok(false));
    m.set_f32("Speed", 60.0);
    assert_eq!(s.update(&m.bytes(8)), Ok(true));
    assert_eq!(s.frame().unwrap().f32("Speed"), Some(60.0));
    // Tipos errados não se leem como outra coisa.
    assert_eq!(s.frame().unwrap().bool("Speed"), None);
    assert_eq!(s.frame().unwrap().i32("Speed"), None);
}

#[test]
fn session_info_from_the_sample() {
    let i = SessionInfo::parse(SAMPLE_YAML);
    assert_eq!(i.track_id, Some(524));
    assert_eq!(i.track_length_m, Some(4650.0));
    assert_eq!(i.session_id, Some(0));
    assert_eq!(i.sessions.len(), 2);
    assert_eq!(i.session(0).unwrap().kind, "Practice");
    assert_eq!(i.session(0).unwrap().laps, None);
    assert_eq!(i.session(1).unwrap().laps, Some(12));
    assert_eq!(i.player_car_idx, Some(2));
    assert_eq!(i.player_car_id, Some(132));
    assert_eq!(i.pace_car_idx, vec![0]);
    let id = Translator::identity(&i);
    assert_eq!(id.track.as_deref(), Some("pista:524"));
    assert_eq!(id.car.as_deref(), Some("carro:132"));
}

#[test]
fn session_info_never_invents() {
    assert_eq!(SessionInfo::parse(""), SessionInfo::default());
    assert_eq!(SessionInfo::parse("::\n - -\n:x"), SessionInfo::default());
    let i = SessionInfo::parse("WeekendInfo:\n TrackLength: 900 km\n TrackID: abc\n");
    assert_eq!(i.track_length_m, None);
    assert_eq!(i.track_id, None);
    let i = SessionInfo::parse("WeekendInfo:\n TrackLength: 2.50 mi\n");
    assert!((i.track_length_m.unwrap() - 4023.36).abs() < 0.01);
    // Uma chave com o mesmo começo não engana ("TrackIDX" não é "TrackID").
    let i = SessionInfo::parse("WeekendInfo:\n TrackIDX: 9\n");
    assert_eq!(i.track_id, None);
}

#[test]
fn session_types_and_weather() {
    assert_eq!(
        SessionKind::from_f1(session_type("Race")),
        SessionKind::Race
    );
    assert_eq!(
        SessionKind::from_f1(session_type("Lone Qualify")),
        SessionKind::Qualifying
    );
    assert_eq!(
        SessionKind::from_f1(session_type("Open Qualify")),
        SessionKind::Qualifying
    );
    assert_eq!(
        SessionKind::from_f1(session_type("Offline Testing")),
        SessionKind::Practice
    );
    assert_eq!(
        SessionKind::from_f1(session_type("Warmup")),
        SessionKind::Practice
    );
    assert_eq!(
        SessionKind::from_f1(session_type("???")),
        SessionKind::Unknown
    );
    assert_eq!(weather_from_wetness(Some(1), false), 0);
    assert_eq!(weather_from_wetness(Some(2), false), 0);
    assert_eq!(weather_from_wetness(Some(4), false), 3);
    assert_eq!(weather_from_wetness(Some(7), false), 4);
    assert_eq!(weather_from_wetness(None, true), 3);
    assert_eq!(weather_from_wetness(None, false), 0);
}

#[test]
fn translates_car_and_session() {
    let mut m = Mem::standard();
    m.set_i32("SessionNum", 1);
    m.set_f32("Speed", 50.0);
    m.set_f32("Throttle", 0.75);
    m.set_f32("Brake", 1.5); // fora do intervalo: limita-se
    m.set_f32("SteeringWheelAngle", 3.5); // metade para a esquerda
    m.set_i32("Gear", 4);
    m.set_f32("RPM", 7200.0);
    m.set_f32("TrackTempCrew", 31.6);
    m.set_i32("TrackWetness", 5);
    m.set_i32("SessionFlags", 0x4000);
    m.set_i32("Lap", 3);
    m.set_f32("LapDist", 1200.0);
    let mut src = IracingSource::new();
    let p = src.poll_bytes(&m.bytes(1)).packets;
    let s = p
        .iter()
        .find_map(|p| match p {
            Packet::Session(s) => Some(s),
            _ => None,
        })
        .expect("primeira amostra leva a sessão");
    assert_eq!(SessionKind::from_f1(s.session_type), SessionKind::Race);
    assert_eq!(s.track_length_m, 4650);
    assert_eq!(s.total_laps, 12);
    assert_eq!(s.track_temperature, 32);
    assert_eq!(s.weather, 4);
    assert_eq!(s.safety_car_status, 1);
    assert_eq!(s.track_id, -1);
    let t = p
        .iter()
        .find_map(|p| match p {
            Packet::CarTelemetry(t) => Some(t.cars[0]),
            _ => None,
        })
        .unwrap();
    assert_eq!(t.speed_kmh, 180);
    assert_eq!(t.throttle, 0.75);
    assert_eq!(t.brake, 1.0);
    assert_eq!(t.steer, -0.5);
    assert_eq!(t.gear, 4);
    assert_eq!(t.engine_rpm, 7200);
    let l = lap_data(&p);
    assert_eq!(l.current_lap_num, 3);
    assert_eq!(l.lap_distance_m, 1200.0);
    assert_eq!(l.driver_status, 4);
    // A sessão só volta a sair meio segundo depois.
    let p = src.poll_bytes(&m.bytes(2)).packets;
    assert!(!p.iter().any(|p| matches!(p, Packet::Session(_))));
    assert_eq!(src.state(), SourceState::Live);
}

#[test]
fn garage_and_pits() {
    let mut m = Mem::standard();
    m.set_i32("SessionNum", 1);
    m.set_bool("IsOnTrack", false);
    m.set_bool("IsInGarage", true);
    m.set_f32("LapDist", 300.0);
    let mut src = IracingSource::new();
    let l = *lap_data(&src.poll_bytes(&m.bytes(1)).packets);
    assert_eq!(l.driver_status, 0);
    assert!(l.lap_distance_m < 0.0, "fora de pista não há amostras");
    m.set_bool("IsOnTrack", true);
    m.set_bool("IsInGarage", false);
    m.set_bool("OnPitRoad", true);
    let l = *lap_data(&src.poll_bytes(&m.bytes(2)).packets);
    assert_eq!((l.driver_status, l.pit_status), (4, 1));
    assert!(l.pit_lane_timer_active);
    m.set_i32("PlayerTrackSurface", 1); // na box
    let l = *lap_data(&src.poll_bytes(&m.bytes(3)).packets);
    assert_eq!((l.pit_status, l.num_pit_stops), (2, 1));
    let l = *lap_data(&src.poll_bytes(&m.bytes(4)).packets);
    assert_eq!(l.num_pit_stops, 1, "a mesma paragem conta uma vez");
}

#[test]
fn opponents_skip_the_pace_car_and_the_player() {
    let mut m = Mem::standard();
    for i in 0..4 {
        m.set_i32_at("CarIdxTrackSurface", i, 3);
    }
    let mut src = IracingSource::new();
    let p = src.poll_bytes(&m.bytes(1)).packets;
    let l = p
        .iter()
        .find_map(|p| match p {
            Packet::LapData(l) => Some(l),
            _ => None,
        })
        .unwrap();
    // Carros 0 (pace car) e 2 (o piloto) não contam: ficam o 1 e o 3.
    let others = l.cars[1..].iter().filter(|c| c.result_status == 2).count();
    assert_eq!(others, 2);
}

#[test]
fn race_events_and_finish() {
    let mut m = Mem::standard();
    m.set_i32("SessionNum", 1);
    m.set_i32("Lap", 1);
    let mut src = IracingSource::new();
    let mut tick = 0;
    let mut step = |m: &Mem| {
        tick += 1;
        src.poll_bytes(&m.bytes(tick)).packets
    };
    m.set_i32("SessionState", 3); // volta de formação
    assert!(events(&step(&m)).is_empty());
    m.set_i32("SessionState", 4);
    assert_eq!(events(&step(&m)), vec![Event::LightsOut]);
    assert!(events(&step(&m)).is_empty(), "só uma vez");
    m.set_i32("Lap", 12);
    // Um segundo depois de começar a última volta, o vencedor (outro) termina.
    for _ in 0..60 {
        step(&m);
    }
    m.set_i32("SessionState", 5);
    let p = step(&m);
    assert_eq!(events(&p), vec![Event::ChequeredFlag]);
    assert_eq!(lap_data(&p).result_status, 2, "ainda não cruzou a meta");
    m.set_i32("Lap", 13);
    let p = step(&m);
    assert_eq!(lap_data(&p).result_status, 3);
    m.set_i32("SessionState", 6);
    assert_eq!(events(&step(&m)), vec![Event::SessionEnded]);
}

#[test]
fn practice_has_no_lights_out() {
    let mut m = Mem::standard();
    m.set_i32("SessionNum", 0);
    let mut src = IracingSource::new();
    m.set_i32("SessionState", 1);
    src.poll_bytes(&m.bytes(1));
    m.set_i32("SessionState", 4);
    assert!(events(&src.poll_bytes(&m.bytes(2)).packets).is_empty());
}

/// Uma volta simulada a 60 Hz: 4650 m em 90 s, a velocidade constante. O iRacing atualiza
/// `LapLastLapTime` um pouco depois de cruzar a meta (aqui 20 amostras; a confirmar no jogo).
fn drive_laps(m: &mut Mem, laps: &[(f32, bool)]) -> F1SessionTracker {
    let mut src = IracingSource::new();
    let mut tracker = F1SessionTracker::new();
    let mut tick = 0;
    let mut incidents = 0;
    let mut last = 0.0f32;
    let mut pending: Option<(i32, f32)> = None;
    for (k, &(secs, incident)) in laps.iter().enumerate() {
        let frames = (secs * 60.0) as i32;
        for i in 0..frames {
            tick += 1;
            let t = i as f32 / 60.0;
            m.set_i32("Lap", k as i32 + 1);
            m.set_i32("LapCompleted", k as i32);
            m.set_f32("LapDist", 4650.0 * t / secs);
            m.set_f32("LapCurrentLapTime", t);
            m.set_f32("Speed", 4650.0 / secs);
            m.set_f32("Throttle", 1.0);
            if incident && i == frames / 2 {
                incidents += 2;
                m.set_i32("PlayerCarMyIncidentCount", incidents);
            }
            if let Some((at, v)) = pending
                && tick >= at
            {
                last = v;
                pending = None;
            }
            m.set_f32("LapLastLapTime", last);
            for p in src.poll_bytes(&m.bytes(tick)).packets {
                tracker.push(&p);
            }
        }
        pending = Some((tick + 20, secs));
    }
    tracker
}

#[test]
fn laps_close_with_the_official_time() {
    let mut m = Mem::standard();
    let tracker = drive_laps(&mut m, &[(90.0, false), (89.5, false), (91.0, false)]);
    let laps = tracker.laps().laps();
    assert_eq!(laps.len(), 2, "a terceira ainda espera pela meta");
    assert_eq!((laps[0].number, laps[0].time_ms), (1, 90_000));
    assert_eq!((laps[1].number, laps[1].time_ms), (2, 89_500));
    assert!(laps.iter().all(|l| l.valid && !l.time_estimated && !l.pit));
    assert_eq!(laps[0].track_length_m, 4650.0);
    assert!(laps[0].samples().len() > 1000);
    assert_eq!(tracker.laps().best_lap().unwrap().number, 2);
}

#[test]
fn an_incident_makes_the_lap_not_count() {
    let mut m = Mem::standard();
    let tracker = drive_laps(&mut m, &[(90.0, false), (88.0, true), (91.0, false)]);
    let laps = tracker.laps().laps();
    assert!(laps[0].valid);
    assert!(!laps[1].valid, "incidente a meio da volta 2");
    assert_eq!(laps[0].invalidated_m, None);
    assert!(
        laps[1]
            .invalidated_m
            .is_some_and(|m| (m - 2325.0).abs() < 5.0)
    );
    assert_eq!(tracker.laps().best_lap().unwrap().number, 1);
}

#[test]
fn going_off_track_makes_the_lap_not_count() {
    let mut m = Mem::standard();
    m.set_i32("PlayerTrackSurface", 0);
    let tracker = drive_laps(&mut m, &[(90.0, false), (90.0, false)]);
    assert!(!tracker.laps().laps()[0].valid);
}

#[test]
fn a_new_session_starts_from_zero() {
    let mut m = Mem::standard();
    m.set_i32("SessionNum", 0);
    let mut src = IracingSource::new();
    let mut tracker = F1SessionTracker::new();
    for p in src.poll_bytes(&m.bytes(1)).packets {
        tracker.push(&p);
    }
    let g = tracker.session_generation();
    m.set_i32("SessionNum", 1);
    for p in src.poll_bytes(&m.bytes(2)).packets {
        tracker.push(&p);
    }
    assert_ne!(tracker.session_generation(), g);
}

#[test]
fn poll_without_iracing_is_closed() {
    let mut src = IracingSource::new();
    let p = src.poll();
    assert!(p.packets.is_empty());
    if !cfg!(windows) {
        assert_eq!(src.state(), SourceState::Closed);
    }
}

#[test]
fn the_winner_finishes_when_the_flag_comes_right_after_the_line() {
    let mut m = Mem::standard();
    m.set_i32("SessionNum", 1);
    m.set_i32("SessionState", 4);
    m.set_i32("Lap", 12);
    let mut src = IracingSource::new();
    src.poll_bytes(&m.bytes(1));
    m.set_i32("Lap", 13); // cruza a meta…
    src.poll_bytes(&m.bytes(2));
    m.set_i32("SessionState", 5); // …e a bandeira sai na amostra seguinte
    let p = src.poll_bytes(&m.bytes(3)).packets;
    assert_eq!(lap_data(&p).result_status, 3);
}

#[test]
fn joining_mid_race_says_nothing() {
    let mut m = Mem::standard();
    m.set_i32("SessionNum", 1);
    m.set_i32("SessionState", 4);
    let mut src = IracingSource::new();
    assert!(events(&src.poll_bytes(&m.bytes(1)).packets).is_empty());
    m.set_i32("SessionState", 5);
    assert_eq!(
        events(&src.poll_bytes(&m.bytes(2)).packets),
        vec![Event::ChequeredFlag]
    );
}

#[test]
fn reopening_iracing_reads_the_session_again() {
    // O iRacing reinicia e o contador da SessionInfo volta ao mesmo número, com outra pista.
    let mut m = Mem::standard();
    let mut src = IracingSource::new();
    assert_eq!(
        src.poll_bytes(&m.bytes(1)).identity.track.as_deref(),
        Some("pista:524")
    );
    m.session_info = SAMPLE_YAML.replace("TrackID: 524", "TrackID: 99");
    src.forget();
    assert_eq!(
        src.poll_bytes(&m.bytes(1)).identity.track.as_deref(),
        Some("pista:99")
    );
}

#[test]
fn lap_counter_jumping_early_does_not_lose_the_lap() {
    // O jogo muda `Lap` uma amostra antes de a distância voltar a 0.
    let mut m = Mem::standard();
    let mut src = IracingSource::new();
    let mut tracker = F1SessionTracker::new();
    let mut tick = 0;
    let mut feed = |m: &Mem, tracker: &mut F1SessionTracker| {
        tick += 1;
        for p in src.poll_bytes(&m.bytes(tick)).packets {
            tracker.push(&p);
        }
    };
    m.set_i32("Lap", 1);
    for k in 0..100 {
        m.set_f32("LapDist", 46.0 * k as f32);
        m.set_f32("LapCurrentLapTime", 0.9 * k as f32);
        feed(&m, &mut tracker);
    }
    m.set_i32("Lap", 2);
    m.set_f32("LapDist", 4649.0); // ainda a distância do fim
    feed(&m, &mut tracker);
    for k in 0..50 {
        m.set_f32("LapDist", 46.0 * k as f32);
        m.set_f32("LapCurrentLapTime", 0.9 * k as f32);
        feed(&m, &mut tracker);
    }
    assert!(
        tracker.current_samples().len() >= 49,
        "{}",
        tracker.current_samples().len()
    );
}

#[test]
fn going_back_a_lap_does_not_erase_laps() {
    // Reboque para as boxes: `Lap` desce. As voltas feitas ficam.
    let mut m = Mem::standard();
    let tracker_before = drive_laps(&mut m, &[(90.0, false), (90.0, false), (30.0, false)]);
    assert_eq!(tracker_before.laps().laps().len(), 2);
    let mut src = IracingSource::new();
    let mut tracker = F1SessionTracker::new();
    let mut tick = 0;
    for (lap, d) in [
        (1, 0.0),
        (1, 2000.0),
        (2, 0.0),
        (2, 1000.0),
        (1, 10.0),
        (1, 500.0),
    ] {
        tick += 1;
        m.set_i32("Lap", lap);
        m.set_f32("LapDist", d);
        m.set_f32("LapCurrentLapTime", d / 50.0);
        for p in src.poll_bytes(&m.bytes(tick)).packets {
            tracker.push(&p);
        }
        if tick == 5 {
            assert!(tracker.take_flashback().is_none(), "não é um flashback");
        }
    }
    let l = tracker.current_lap().unwrap();
    assert_eq!(l, 4, "a volta entregue só sobe (2 + 2)");
}

// --- Licença do piloto ---

/// Incidentes e bandeiras do piloto, lidos pela contagem da licença do pipeline (a mesma
/// do F1 25). ⚠️ Os valores dos incidentes seguem o Sporting Code do iRacing, sem o jogo.
#[test]
fn licence_counts_incidents_and_the_drivers_flags() {
    use drivingai_pipeline::ContagemLicenca;

    let mut m = Mem::standard();
    m.set_i32("SessionNum", 1);
    m.set_i32("Lap", 1);
    // Já havia 3 incidentes antes de a app abrir: não contam.
    m.set_i32("PlayerCarMyIncidentCount", 3);
    let mut src = IracingSource::new();
    let mut c = ContagemLicenca::new();
    let mut evs = Vec::new();
    // (tempo da sessão em s, incidentes, bandeiras do piloto)
    let passos: &[(f32, i32, i32)] = &[
        (10.0, 3, 0x0001_0000), // bandeira preta de antes de a app abrir: não conta
        (15.0, 3, 0),
        (20.0, 4, 0),            // 1x fora de pista: saída
        (20.5, 6, 0),            // 2x logo a seguir (o mesmo despiste): a mesma saída
        (60.0, 10, 0),           // 4x: contacto
        (90.0, 10, 0x0001_0000), // bandeira preta: penalização
        (91.0, 10, 0x0001_0000), // ainda a mesma
        (120.0, 10, 0),
        (130.0, 10, 0x0001_0000), // outra bandeira preta
        (200.0, 10, 0x0003_0000), // desclassificado
    ];
    for (k, &(t, inc, flags)) in passos.iter().enumerate() {
        m.set_f32("SessionTime", t);
        m.set_i32("PlayerCarMyIncidentCount", inc);
        m.set_i32("SessionFlags", flags);
        for p in src.poll_bytes(&m.bytes(k as i32 + 1)).packets {
            if let Packet::Event(e) = &p {
                evs.push(e.event);
            }
            c.on_packet(&p);
        }
    }
    let r = c.resumo();
    assert_eq!(r.saidas_pista, 1, "{evs:?}");
    assert_eq!(r.contactos, 1, "{evs:?}");
    assert_eq!(r.incidentes, 2);
    assert_eq!(
        r.penalizacoes, 3,
        "duas pretas e a desclassificação: {evs:?}"
    );
    assert_eq!((r.voltas_apagadas, r.acidentes_causados), (0, 0));
}

#[test]
fn track_conditions_and_wind() {
    use drivingai_telemetry_f1::{Ambiente, Piso};
    let ler = |m: &Mem| -> Ambiente {
        let p = IracingSource::new().poll_bytes(&m.bytes(1)).packets;
        p.iter()
            .find_map(|p| match p {
                Packet::Ambiente(a) => Some(*a),
                _ => None,
            })
            .expect("vai com a sessão")
    };
    // Uma versão do simulador sem o vento nem a chuva: não se inventam.
    let mut m = Mem::standard();
    m.set_i32("SessionNum", 1);
    m.set_f32("TrackTempCrew", 31.6);
    m.set_f32("AirTemp", 19.0);
    m.set_i32("TrackWetness", 0);
    let a = ler(&m);
    assert_ne!(a.session_uid, 0);
    assert_eq!((a.pista_c, a.ar_c), (Some(31.6), Some(19.0)));
    assert_eq!((a.vento_ms, a.chuva, a.piso), (None, None, None));

    let mut vars = standard_vars();
    vars.extend([("WindVel", FLOAT, 1), ("Precipitation", FLOAT, 1)]);
    let mut m = Mem::new(&vars);
    m.session_info = SAMPLE_YAML.to_string();
    m.set_bool("IsOnTrack", true);
    m.set_i32("SessionNum", 1);
    m.set_f32("WindVel", 2.5);
    m.set_f32("Precipitation", 40.0);
    m.set_i32("TrackWetness", 4);
    let a = ler(&m);
    assert_eq!(
        (a.vento_ms, a.chuva, a.piso),
        (Some(2.5), Some(true), Some(Piso::Humido))
    );
    m.set_f32("WindVel", f32::NAN);
    assert_eq!(ler(&m).vento_ms, None);
}
