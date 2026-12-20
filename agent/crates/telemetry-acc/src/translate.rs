//! Tradução de cada amostra do ACC para os pacotes do `telemetry-f1` que o pipeline já lê
//! (`Motion`, `LapData`, `CarTelemetry`, `Session` e alguns `Event`), com o carro do piloto
//! no índice 0. O que o ACC não publica na memória partilhada não se inventa: sem Safety Car,
//! sem semáforos da partida, sem setups, sem botões "UDP Action".
//!
//! ⚠️ Escrito a partir da documentação oficial, sem o jogo: o que está marcado "a confirmar"
//! só se confirma com o jogo real (voltas de reconhecimento).

use drivingai_telemetry_f1::{
    CarMotion, CarTelemetry, Event, Header, LapData, MAX_CARS, PACKET_FORMAT_2026, Packet,
    PacketCarTelemetry, PacketEvent, PacketId, PacketLapData, PacketMotion, PacketSession,
};

use crate::layout::{FLAG_CHECKERED, Graphics, Physics, STATUS_LIVE, STATUS_OFF, Static, game_id};

/// Tipos de sessão no formato do F1 (ver `SessionKind::from_f1`).
const F1_PRACTICE: u8 = 1;
const F1_QUALIFYING: u8 = 5;
const F1_RACE: u8 = 15;
const F1_TIME_TRIAL: u8 = 18;

/// O F1 manda o pacote de sessão 2 vezes por segundo; aqui igual (a ~60 Hz, de 30 em 30).
const SESSION_EVERY: u32 = 30;
/// Uma volta que demora mais do que isto não é um tempo (o ACC usa `INT_MAX` sem volta).
const MAX_LAP_MS: i32 = 3_600_000;

/// `ACC_SESSION_TYPE` → número de sessão do F1. Desconhecido, drift, drag: 0.
pub fn session_type(acc: i32) -> u8 {
    match acc {
        0 | 7 => F1_PRACTICE,
        1 | 8 => F1_QUALIFYING,
        2 => F1_RACE,
        3 | 4 => F1_TIME_TRIAL,
        _ => 0,
    }
}

/// `ACC_RAIN_INTENSITY` → tempo do F1 (0 limpo, 3 chuva fraca, 4 forte, 5 tempestade).
pub fn weather(rain: i32) -> u8 {
    match rain {
        1 | 2 => 3,
        3 | 4 => 4,
        5 => 5,
        _ => 0,
    }
}

/// Ids da pista e do carro para a cloud (ids do jogo, nunca nomes).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Identity {
    /// `pista:<id da pista no ACC>`
    pub track: Option<String>,
    /// `carro:<id do carro no ACC>`
    pub car: Option<String>,
}

impl Identity {
    pub fn of(st: &Static) -> Self {
        Self {
            track: game_id(&st.track).map(|t| format!("pista:{t}")),
            car: game_id(&st.car_model).map(|c| format!("carro:{c}")),
        }
    }
}

/// Hash FNV-1a (estável entre versões).
fn fnv(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for &b in *p {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h ^= 0xff;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h.max(1)
}

#[derive(Debug, Default)]
pub struct Translator {
    frames: u32,
    session_uid: u64,
    status: Option<i32>,
    flag: Option<i32>,
    /// Volta do jogo (`completedLaps + 1`) e o número entregue (só sobe).
    lap: Option<i32>,
    lap_out: i32,
    lap_changed_frame: u32,
    /// Depois de mudar de volta, a posição pode ainda vir do fim da anterior.
    lap_wrap_pending: bool,
    /// Última distância entregue (para não fazer recuar a volta antes de o contador mudar).
    last_dist: f32,
    lap_invalid: bool,
    pit_stops: u8,
    in_box: bool,
    checkered_seen: bool,
    finished: bool,
}

impl Translator {
    pub fn new() -> Self {
        Self::default()
    }

    fn header(&self, id: PacketId) -> Header {
        Header {
            packet_format: PACKET_FORMAT_2026,
            game_year: 0,
            game_major_version: 0,
            game_minor_version: 0,
            packet_version: 1,
            packet_id: id as u8,
            session_uid: self.session_uid,
            session_time: 0.0,
            frame_identifier: self.frames,
            overall_frame_identifier: self.frames,
            player_car_index: 0,
            secondary_player_car_index: 255,
        }
    }

    fn event(&self, out: &mut Vec<Packet>, event: Event) {
        out.push(Packet::Event(PacketEvent {
            header: self.header(PacketId::Event),
            event,
        }));
    }

    /// Ver o `Translator` do iRacing: o número só sobe; se o jogo recuar (volta ao box,
    /// reinício da sessão sem mudar de sessão), salta 2 e a volta seguinte não conta.
    fn lap_number(&self, lap: i32) -> i32 {
        match self.lap {
            Some(prev) if lap < prev => self.lap_out + 2,
            Some(prev) => self.lap_out + (lap - prev),
            None => lap,
        }
    }

    /// Traduz uma amostra nova (as três páginas lidas agora).
    pub fn frame(&mut self, p: &Physics, g: &Graphics, st: &Static) -> Vec<Packet> {
        let mut out = Vec::with_capacity(5);
        let uid = fnv(&[
            st.track.as_bytes(),
            st.car_model.as_bytes(),
            &g.session.to_le_bytes(),
            &g.session_index.to_le_bytes(),
        ]);
        if uid != self.session_uid {
            *self = Self {
                session_uid: uid,
                ..Self::default()
            };
        }
        self.frames = self.frames.wrapping_add(1);
        let kind = session_type(g.session);
        let race = kind == F1_RACE;

        // Eventos (só em mudanças vistas).
        if let Some(before) = self.status
            && before == STATUS_LIVE
            && g.status == STATUS_OFF
        {
            // Saiu da sessão para o menu: o resumo do fim da sessão.
            self.event(&mut out, Event::SessionEnded);
        }
        self.status = Some(g.status);
        if self.flag.is_some_and(|f| f != FLAG_CHECKERED) && g.flag == FLAG_CHECKERED && race {
            self.event(&mut out, Event::ChequeredFlag);
        }
        if g.flag == FLAG_CHECKERED && race && !self.checkered_seen {
            self.checkered_seen = true;
            if self.lap.is_some() && self.frames.wrapping_sub(self.lap_changed_frame) <= 30 {
                self.finished = true;
            }
        }
        self.flag = Some(g.flag);
        // Fora de pista ao vivo (menu, repetição, pausa): nenhuma amostra.
        if g.status != STATUS_LIVE {
            return out;
        }

        let len = st.track_length_m;
        if self.frames % SESSION_EVERY == 1 {
            out.push(Packet::Session(Box::new(PacketSession {
                header: self.header(PacketId::Session),
                weather: weather(g.rain_intensity),
                track_temperature: p.road_temp.round().clamp(-128.0, 127.0) as i8,
                air_temperature: p.air_temp.round().clamp(-128.0, 127.0) as i8,
                total_laps: u8::try_from(g.number_of_laps).unwrap_or(0),
                track_length_m: len.round().clamp(0.0, f32::from(u16::MAX)) as u16,
                session_type: kind,
                // O id da pista do ACC é texto: vai na identidade da fonte.
                track_id: -1,
                formula: 0,
                // ⚠️ A documentação não diz a unidade; assume-se milissegundos (a confirmar).
                session_time_left_s: (g.session_time_left / 1000.0).clamp(0.0, f32::from(u16::MAX))
                    as u16,
                session_duration_s: 0,
                pit_speed_limit_kmh: 0,
                game_paused: false,
                is_spectating: false,
                marshal_zones: Vec::new(),
                safety_car_status: 0,
                network_game: st.online,
                weather_forecast: Vec::new(),
                ai_difficulty: 0,
                pit_stop_window_ideal_lap: 0,
                pit_stop_window_latest_lap: 0,
                steering_assist: 0,
                braking_assist: 0,
                gearbox_assist: 0,
                dynamic_racing_line: 0,
                game_mode: 0,
                rule_set: 0,
                corner_cutting_stringency: 0,
                parc_ferme_rules: false,
                sector2_start_m: 0.0,
                sector3_start_m: 0.0,
                active_aero_track_status: 0,
                active_aero_zones_full: Vec::new(),
                active_aero_zones_partial: Vec::new(),
                drs_zones: Vec::new(),
                anti_lock_brakes_assist: false,
                traction_control_assist: 0,
            })));
        }

        // Posição no mundo (o mapa da pista).
        if let Some(pos) = g.player_coordinates {
            let mut cars = [CarMotion::default(); MAX_CARS];
            cars[0].world_position = pos;
            out.push(Packet::Motion(Box::new(PacketMotion {
                header: self.header(PacketId::Motion),
                cars,
            })));
        }

        let car = CarTelemetry {
            speed_kmh: p.speed_kmh.round().clamp(0.0, f32::from(u16::MAX)) as u16,
            throttle: p.gas.clamp(0.0, 1.0),
            brake: p.brake.clamp(0.0, 1.0),
            // ⚠️ Sinal a confirmar no jogo (assume-se -1 = esquerda, como no F1).
            steer: p.steer.clamp(-1.0, 1.0),
            // ACC: 0 = marcha atrás, 1 = ponto morto, 2 = 1.ª. F1: -1, 0, 1.
            gear: (p.gear - 1).clamp(-1, i32::from(i8::MAX)) as i8,
            engine_rpm: p.rpm.clamp(0, i32::from(u16::MAX)) as u16,
            ..CarTelemetry::default()
        };
        let mut cars = [CarTelemetry::default(); MAX_CARS];
        cars[0] = car;
        out.push(Packet::CarTelemetry(Box::new(PacketCarTelemetry {
            header: self.header(PacketId::CarTelemetry),
            cars,
            mfd_panel_index: 255,
            mfd_panel_index_secondary: 255,
            suggested_gear: 0,
        })));

        // Volta e distância.
        let lap = g.completed_laps.max(0).saturating_add(1);
        if self.lap != Some(lap) {
            let back = self.lap.is_some_and(|l| lap < l);
            if self.checkered_seen && self.lap.is_some_and(|l| lap > l) {
                self.finished = true;
            }
            self.lap_out = self.lap_number(lap);
            self.lap = Some(lap);
            self.lap_changed_frame = self.frames;
            self.lap_wrap_pending = true;
            self.lap_invalid = back;
        }
        let mut dist = if len > 0.0 && (0.0..=1.0).contains(&g.normalized_pos) {
            g.normalized_pos * len
        } else {
            -1.0
        };
        if self.lap_wrap_pending {
            if dist > len * 0.5 {
                dist = -1.0;
            } else if dist >= 0.0 {
                self.lap_wrap_pending = false;
            }
        } else if self.last_dist > len * 0.9 && dist >= 0.0 && dist < len * 0.1 {
            // Passou a meta mas o contador de voltas ainda não mudou: espera por ele.
            dist = -1.0;
        }
        if dist >= 0.0 {
            self.last_dist = dist;
        }
        if !g.valid_lap {
            self.lap_invalid = true;
        }
        if g.in_pit && !self.in_box && race {
            self.pit_stops = self.pit_stops.saturating_add(1);
        }
        self.in_box = g.in_pit;
        let ms = |t: i32| {
            u32::try_from(t)
                .ok()
                .filter(|&t| t > 0 && t < MAX_LAP_MS as u32)
        };
        let me = LapData {
            last_lap_time_ms: ms(g.last_time_ms).unwrap_or(0),
            current_lap_time_ms: ms(g.current_time_ms).unwrap_or(0),
            lap_distance_m: dist,
            total_distance_m: if dist >= 0.0 {
                (lap - 1) as f32 * len + dist
            } else {
                0.0
            },
            car_position: g.position.clamp(0, 255) as u8,
            current_lap_num: (self.lap_out & 0xFF) as u8,
            pit_status: if g.in_pit { 2 } else { u8::from(g.in_pit_lane) },
            num_pit_stops: self.pit_stops,
            current_lap_invalid: self.lap_invalid,
            driver_status: 4,
            result_status: if self.finished { 3 } else { 2 },
            pit_lane_timer_active: g.in_pit_lane,
            ..LapData::default()
        };
        let mut laps = [LapData::default(); MAX_CARS];
        laps[0] = me;
        out.push(Packet::LapData(Box::new(PacketLapData {
            header: self.header(PacketId::LapData),
            cars: laps,
            time_trial_pb_car_idx: 255,
            time_trial_rival_car_idx: 255,
        })));
        out
    }
}
