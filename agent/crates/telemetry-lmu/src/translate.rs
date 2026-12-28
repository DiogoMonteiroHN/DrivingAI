//! Tradução de cada amostra do LMU para os pacotes do `telemetry-f1` que o pipeline já lê
//! (`Motion`, `LapData`, `CarTelemetry`, `Session` e alguns `Event`), com o carro do piloto
//! no índice 0. O que não está na memória do LMU não se inventa: sem setups, sem botões
//! "UDP Action", sem semáforos da partida.
//!
//! ⚠️ Escrito a partir do formato publicado, sem o jogo: o que está marcado "a confirmar" só
//! se confirma com o jogo real (voltas de reconhecimento).

use drivingai_telemetry_f1::{
    CarMotion, CarTelemetry, Event, Header, LapData, MAX_CARS, PACKET_FORMAT_2026, Packet,
    PacketCarTelemetry, PacketEvent, PacketId, PacketLapData, PacketMotion, PacketSession,
};

use crate::layout::{
    COUNT_LAP_AND_TIME, FINISH_FINISHED, PHASE_FORMATION, PHASE_FULL_COURSE_YELLOW,
    PHASE_SESSION_OVER, PIT_STOPPED, Sample, game_id,
};

/// Tipos de sessão no formato do F1 (ver `SessionKind::from_f1`).
const F1_PRACTICE: u8 = 1;
const F1_QUALIFYING: u8 = 5;
const F1_RACE: u8 = 15;

/// O F1 manda o pacote de sessão 2 vezes por segundo; aqui a cada 25 amostras (a fonte
/// entrega no máximo 50 por segundo).
const SESSION_EVERY: u32 = 25;
/// Uma volta que demora mais do que isto não é um tempo.
const MAX_LAP_S: f64 = 3_600.0;
/// Entre duas atualizações da pontuação (~5 por segundo) a distância na volta avança com a
/// velocidade; mais do que isto sem pontuação nova, não se estima.
const MAX_EXTRAPOLATE_S: f64 = 0.5;
/// Amostras (~1 s a 50 Hz) depois de mudar de volta em que o "volta não conta" ainda pode
/// ser da anterior.
const LAP_FLAG_GRACE: u32 = 50;

/// `mSession` (rF2: 0 dia de testes, 1–4 treinos, 5–8 qualificação, 9 warm-up, 10–13
/// corrida; ⚠️ a confirmar no LMU) → número de sessão do F1.
pub fn session_type(lmu: i32) -> u8 {
    match lmu {
        0..=4 | 9 => F1_PRACTICE,
        5..=8 => F1_QUALIFYING,
        10..=13 => F1_RACE,
        _ => 0,
    }
}

/// Chuva e água na pista (0–1) → tempo do F1 (0 limpo, 3 chuva fraca, 4 forte). Os limiares
/// são nossos (⚠️ a afinar no jogo): o LMU dá números, não categorias.
pub fn weather(raining: f64, wetness: f64) -> u8 {
    let chuva = if raining >= 0.5 {
        4
    } else if raining >= 0.1 {
        3
    } else {
        0
    };
    let pista = if wetness >= 0.5 {
        4
    } else if wetness >= 0.15 {
        3
    } else {
        0
    };
    chuva.max(pista)
}

/// Ids da pista e do carro para a cloud (ids do jogo, nunca nomes de pilotos).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Identity {
    /// `pista:<nome da pista no LMU, normalizado>`
    pub track: Option<String>,
    /// `carro:<modelo do carro no LMU, normalizado>` (só desde o LMU 1.3)
    pub car: Option<String>,
}

impl Identity {
    pub fn of(s: &Sample) -> Self {
        Self {
            track: game_id(&s.scoring.track_name).map(|t| format!("pista:{t}")),
            car: game_id(&s.telem.vehicle_model).map(|c| format!("carro:{c}")),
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
    /// Sobe cada vez que o piloto sai para a pista vindo do monitor/garagem ou a corrida
    /// recomeça: duas saídas ao mesmo treino são duas sessões.
    outing: u32,
    in_realtime: Option<bool>,
    /// Volta do jogo (`mTotalLaps + 1`) e o número entregue (só sobe).
    lap: Option<i32>,
    lap_out: i32,
    lap_changed_frame: u32,
    lap_invalid: bool,
    /// Última distância entregue nesta volta (a estimativa nunca recua).
    last_dist: f32,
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

    /// O último `mInRealtime` visto (em pista ou não).
    pub fn in_realtime(&self) -> Option<bool> {
        self.in_realtime
    }

    /// O jogo deixou de ter o carro do piloto (monitor, garagem, menu) sem antes mostrar
    /// `mInRealtime` a falso: se estava em pista, é o fim da sessão (com o UID dela) e a
    /// próxima saída para a pista é outra sessão.
    pub fn left_track(&mut self) -> Vec<Packet> {
        let mut out = Vec::new();
        if self.in_realtime == Some(true) {
            self.event(&mut out, Event::SessionEnded);
            self.in_realtime = Some(false);
        }
        out
    }

    /// Ver o `Translator` do iRacing: o número só sobe; se o jogo recuar (volta à garagem,
    /// reinício sem mudar de sessão), salta 2 e a volta seguinte não conta.
    fn lap_number(&self, lap: i32) -> i32 {
        match self.lap {
            // `saturating`: os valores vêm de memória que outro processo pode escrever.
            Some(prev) if lap < prev => self.lap_out.saturating_add(2),
            Some(prev) => self.lap_out.saturating_add(lap - prev),
            None => lap,
        }
    }

    /// Traduz uma amostra nova.
    pub fn frame(&mut self, s: &Sample) -> Vec<Packet> {
        let sc = &s.scoring;
        let me = &s.player;
        let t = &s.telem;
        let mut out = Vec::with_capacity(5);
        // Saiu da pista para o monitor/garagem: o resumo do fim da sessão, ainda com o UID da
        // sessão que acabou.
        let before = self.in_realtime;
        if before == Some(true) && !sc.in_realtime {
            self.event(&mut out, Event::SessionEnded);
        }
        // Volta à pista vinda do monitor, ou a corrida recomeça do zero: saída nova.
        let restarted = self.lap.is_some_and(|l| l > 1) && me.total_laps == 0;
        if (before == Some(false) && sc.in_realtime) || restarted {
            self.outing = self.outing.wrapping_add(1);
        }
        let uid = fnv(&[
            sc.track_name.as_bytes(),
            t.vehicle_model.as_bytes(),
            &sc.session.to_le_bytes(),
            &self.outing.to_le_bytes(),
        ]);
        if uid != self.session_uid {
            let outing = self.outing;
            *self = Self {
                session_uid: uid,
                outing,
                ..Self::default()
            };
        }
        self.frames = self.frames.wrapping_add(1);
        self.in_realtime = Some(sc.in_realtime);
        let kind = session_type(sc.session);
        let race = kind == F1_RACE;
        // Fim da corrida: a sessão acabou (bandeira de xadrez a cair para todos) ou o piloto
        // cruzou a meta com a corrida terminada (⚠️ a confirmar no jogo).
        let player_finished = me.finish_status == FINISH_FINISHED;
        if race && !self.checkered_seen && (sc.game_phase == PHASE_SESSION_OVER || player_finished)
        {
            self.event(&mut out, Event::ChequeredFlag);
            self.checkered_seen = true;
        }
        if race && player_finished {
            self.finished = true;
        }
        // Fora de pista (monitor, garagem, repetição): nenhuma amostra.
        if !sc.in_realtime {
            return out;
        }

        let len = sc.track_length_m as f32;
        if self.frames % SESSION_EVERY == 1 {
            out.push(Packet::Session(Box::new(PacketSession {
                header: self.header(PacketId::Session),
                weather: weather(sc.raining, sc.avg_path_wetness),
                track_temperature: sc.track_temp.round().clamp(-128.0, 127.0) as i8,
                air_temperature: sc.ambient_temp.round().clamp(-128.0, 127.0) as i8,
                // Corridas por tempo têm um número enorme de voltas: aí 0 (desconhecido).
                total_laps: u8::try_from(sc.max_laps).ok().filter(|_| race).unwrap_or(0),
                track_length_m: len.round().clamp(0.0, f32::from(u16::MAX)) as u16,
                session_type: kind,
                // O LMU identifica a pista pelo nome: vai na identidade da fonte.
                track_id: -1,
                formula: 0,
                // `mEndET` não está confirmado no LMU (corridas por tempo e por voltas): não
                // se usa.
                session_time_left_s: 0,
                session_duration_s: 0,
                pit_speed_limit_kmh: 0,
                game_paused: false,
                is_spectating: false,
                marshal_zones: Vec::new(),
                // F1: 1 Safety Car, 3 volta de formação. LMU: "full course yellow / safety
                // car" e "formation lap" (⚠️ a confirmar: a FCY não é um Safety Car).
                safety_car_status: match sc.game_phase {
                    PHASE_FULL_COURSE_YELLOW => 1,
                    PHASE_FORMATION => 3,
                    _ => 0,
                },
                network_game: sc.game_mode != 0,
                weather_forecast: Vec::new(),
                ai_difficulty: 0,
                pit_stop_window_ideal_lap: 0,
                pit_stop_window_latest_lap: 0,
                pit_stop_rejoin_position: 0,
                steering_assist: 0,
                braking_assist: 0,
                gearbox_assist: 0,
                ers_assist: false,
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
            out.push(Packet::Ambiente(crate::ambiente::ambiente(
                self.session_uid,
                sc,
            )));
        }

        // Posição no mundo (o mapa da pista).
        let mut cars = [CarMotion::default(); MAX_CARS];
        cars[0].world_position = t.pos.map(|v| v as f32);
        out.push(Packet::Motion(Box::new(PacketMotion {
            header: self.header(PacketId::Motion),
            cars,
        })));

        let speed = t.speed_kmh();
        let car = CarTelemetry {
            speed_kmh: speed.round().clamp(0.0, f64::from(u16::MAX)) as u16,
            throttle: t.throttle.clamp(0.0, 1.0) as f32,
            brake: t.brake.clamp(0.0, 1.0) as f32,
            // rF2: -1 esquerda, 1 direita, como no F1 (⚠️ a confirmar no LMU).
            steer: t.steering.clamp(-1.0, 1.0) as f32,
            gear: t.gear.clamp(-1, i32::from(i8::MAX)) as i8,
            engine_rpm: t.engine_rpm.round().clamp(0.0, f64::from(u16::MAX)) as u16,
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

        // Volta e distância. A pontuação (voltas, distância) e a telemetria vêm na mesma
        // amostra; a distância da pontuação só muda ~5 vezes por segundo, por isso avança-se
        // com a velocidade desde o instante da pontuação.
        let lap = i32::from(me.total_laps.max(0)).saturating_add(1);
        if self.lap != Some(lap) {
            let back = self.lap.is_some_and(|l| lap < l);
            self.lap_out = self.lap_number(lap);
            self.lap = Some(lap);
            self.lap_changed_frame = self.frames;
            self.lap_invalid = back;
            self.last_dist = -1.0;
        }
        let dt = t.elapsed_time - sc.current_et;
        let mut dist = if len > 0.0 && me.lap_dist >= 0.0 && me.lap_dist <= f64::from(len) {
            let ahead = if (0.0..=MAX_EXTRAPOLATE_S).contains(&dt) {
                speed / 3.6 * dt
            } else {
                0.0
            };
            ((me.lap_dist + ahead) as f32).min(len * 0.9999)
        } else {
            -1.0
        };
        if dist >= 0.0 && dist < self.last_dist && self.last_dist - dist < 50.0 {
            // A estimativa passou um pouco à frente da pontuação seguinte: não recua.
            dist = self.last_dist;
        }
        if dist >= 0.0 {
            self.last_dist = dist;
        }
        // Volta que não conta: o jogo diz que não conta o tempo (`mCountLapFlag`) ou que a
        // volta foi invalidada (LMU 1.3+). Logo depois da meta o valor ainda pode ser o da
        // volta anterior (⚠️ a confirmar).
        let flagged = me.count_lap_flag != COUNT_LAP_AND_TIME || t.lap_invalidated;
        if flagged && self.frames.wrapping_sub(self.lap_changed_frame) > LAP_FLAG_GRACE {
            self.lap_invalid = true;
        }
        let ms = |secs: f64| {
            if secs > 0.0 && secs < MAX_LAP_S {
                (secs * 1000.0).round() as u32
            } else {
                0
            }
        };
        let lap_data = LapData {
            last_lap_time_ms: ms(me.last_lap_time),
            current_lap_time_ms: ms(t.elapsed_time - t.lap_start_et),
            lap_distance_m: dist,
            total_distance_m: if dist >= 0.0 {
                (lap - 1) as f32 * len + dist
            } else {
                0.0
            },
            car_position: me.place,
            current_lap_num: (self.lap_out & 0xFF) as u8,
            pit_status: if me.pit_state == PIT_STOPPED {
                2
            } else {
                u8::from(me.in_pits)
            },
            num_pit_stops: u8::try_from(me.num_pitstops.max(0)).unwrap_or(u8::MAX),
            current_lap_invalid: self.lap_invalid,
            driver_status: 4,
            result_status: if self.finished { 3 } else { 2 },
            pit_lane_timer_active: me.in_pits,
            ..LapData::default()
        };
        let mut laps = [LapData::default(); MAX_CARS];
        laps[0] = lap_data;
        out.push(Packet::LapData(Box::new(PacketLapData {
            header: self.header(PacketId::LapData),
            cars: laps,
            time_trial_pb_car_idx: 255,
            time_trial_rival_car_idx: 255,
        })));
        out
    }
}
