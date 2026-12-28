//! Tradução de cada amostra do ACC para os pacotes do `telemetry-f1` que o pipeline já lê
//! (`Motion`, `LapData`, `CarTelemetry`, `Session` e alguns `Event`), com o carro do piloto
//! no índice 0. O que o ACC não publica na memória partilhada não se inventa: sem Safety Car,
//! sem semáforos da partida, sem setups, sem botões "UDP Action" (o botão para falar lê-se do
//! volante no crate `drivingai-wheel`). Para a licença do piloto, o dano novo, as
//! penalizações e as voltas apagadas pelo jogo passam a eventos `COLL`/`PENA` do F1.
//!
//! ⚠️ Escrito a partir da documentação oficial, sem o jogo: o que está marcado "a confirmar"
//! só se confirma com o jogo real (voltas de reconhecimento).

use drivingai_telemetry_f1::{
    CarMotion, CarTelemetry, Event, Header, LapData, MAX_CARS, PACKET_FORMAT_2026, Packet,
    PacketCarTelemetry, PacketEvent, PacketId, PacketLapData, PacketMotion, PacketSession,
};

use crate::layout::{
    FLAG_CHECKERED, Graphics, PenaltyKind, Physics, STATUS_LIVE, STATUS_OFF, Static, game_id,
    penalty_kind,
};

/// Tipos de sessão no formato do F1 (ver `SessionKind::from_f1`).
const F1_PRACTICE: u8 = 1;
const F1_QUALIFYING: u8 = 5;
const F1_RACE: u8 = 15;
const F1_TIME_TRIAL: u8 = 18;

/// O F1 manda o pacote de sessão 2 vezes por segundo; aqui igual (a ~60 Hz, de 30 em 30).
const SESSION_EVERY: u32 = 30;
/// Uma volta que demora mais do que isto não é um tempo (o ACC usa `INT_MAX` sem volta).
const MAX_LAP_MS: i32 = 3_600_000;

// Licença do piloto: o que o ACC publica passa a eventos do F1 que a contagem da licença já
// lê (`drivingai_pipeline::licenca`, códigos da especificação da EA). ⚠️ A confirmar no jogo.
/// `COLL` com o outro carro desconhecido (a memória do ACC não diz contra quem foi).
const OUTRO_DESCONHECIDO: u8 = 255;
/// Tipos de penalização do F1 (`PENA`): drive-through, stop-go, tempo, desclassificação e
/// "volta invalidada".
const F1_DRIVE_THROUGH: u8 = 0;
const F1_STOP_GO: u8 = 1;
const F1_TIME: u8 = 4;
const F1_DISQUALIFIED: u8 = 6;
const F1_LAP_INVALIDATED: u8 = 10;
/// Infração do F1: "volta invalidada por cortar caminho" (conta como saída de pista).
const F1_INFR_CORNER_CUTTING: u8 = 25;
/// Infração sem equivalente no F1 (não é nenhuma das que a licença trata à parte).
const F1_INFR_NONE: u8 = 255;
/// O dano a subir com menos amostras do que isto entre duas subidas é o mesmo toque
/// (~2 s a 60 Hz; a frequência da página `graphics` está por confirmar).
const MESMO_TOQUE_AMOSTRAS: u32 = 120;
/// Relógio dos eventos da licença (s por amostra): a memória do ACC não tem a hora da
/// sessão; a contagem só precisa de saber o que está perto no tempo.
const SEGUNDOS_POR_AMOSTRA: f32 = 1.0 / 60.0;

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

/// O tempo com a pista: sem chuva mas com a pista húmida ou molhada, a aderência é a de
/// chuva fraca; inundada, a de chuva forte (`ACC_TRACK_GRIP_STATUS`; a confirmar no jogo).
pub fn weather_with_grip(rain: i32, grip: i32) -> u8 {
    let pista = match grip {
        4 | 5 => 3,
        6 => 4,
        _ => 0,
    };
    weather(rain).max(pista)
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
    /// Sobe cada vez que o piloto entra em pista vindo do menu ou a corrida recomeça: duas
    /// saídas ao mesmo treino (mesma pista, carro e sessão) são duas sessões.
    outing: u32,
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
    /// Licença: dano total visto, amostra da última subida, penalização em curso e se a
    /// volta passou pelas boxes (uma volta de saída inválida não é uma volta apagada).
    damage: Option<f32>,
    damage_frame: Option<u32>,
    /// Penalização vista na última amostra (`None`: ainda nenhuma amostra nesta sessão).
    penalty: Option<i32>,
    pit_this_lap: bool,
    /// O jogo apagou a volta em curso: conta só quando a volta fecha sem ter passado pelas
    /// boxes (a volta de entrada pode ficar inválida antes de o carro entrar no pit lane).
    deleted_pending: bool,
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

    /// Evento para a licença, com um relógio que avança (a contagem junta os que estão a
    /// menos de 2 s uns dos outros).
    fn licence_event(&self, out: &mut Vec<Packet>, event: Event) {
        let mut header = self.header(PacketId::Event);
        header.session_time = self.frames as f32 * SEGUNDOS_POR_AMOSTRA;
        out.push(Packet::Event(PacketEvent { header, event }));
    }

    fn penalty(&self, out: &mut Vec<Packet>, penalty_type: u8, infringement_type: u8) {
        self.licence_event(
            out,
            Event::Penalty {
                penalty_type,
                infringement_type,
                vehicle_idx: 0,
                other_vehicle_idx: 255,
                time: 0,
                lap_num: (self.lap_out & 0xFF) as u8,
                places_gained: 0,
            },
        );
    }

    /// Licença: um toque (o dano do carro sobe; contra outro carro ou contra o muro, a
    /// memória não distingue), as penalizações do jogo.
    fn licence(&mut self, out: &mut Vec<Packet>, p: &Physics, g: &Graphics) {
        let damage: f32 = p.car_damage.iter().filter(|d| d.is_finite()).sum();
        if let Some(before) = self.damage
            && damage > before + 1e-3
        {
            let new_touch = self
                .damage_frame
                .is_none_or(|f| self.frames.wrapping_sub(f) > MESMO_TOQUE_AMOSTRAS);
            self.damage_frame = Some(self.frames);
            if new_touch {
                self.licence_event(
                    out,
                    Event::Collision {
                        vehicle1_idx: 0,
                        vehicle2_idx: OUTRO_DESCONHECIDO,
                        severity: 0,
                    },
                );
            }
        }
        // O dano também desce (reparação nas boxes): passa a ser o novo ponto de partida.
        self.damage = Some(damage);
        // A penalização que já existia na primeira amostra da sessão não conta.
        let before = self.penalty.replace(g.penalty);
        if before.is_some_and(|b| b != g.penalty) {
            let tipo = penalty_kind(g.penalty).map(|k| match k {
                PenaltyKind::DriveThrough => F1_DRIVE_THROUGH,
                PenaltyKind::StopAndGo => F1_STOP_GO,
                PenaltyKind::Time => F1_TIME,
                PenaltyKind::Disqualified => F1_DISQUALIFIED,
            });
            if let Some(tipo) = tipo {
                self.penalty(out, tipo, F1_INFR_NONE);
            }
        }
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
        // Saiu para o menu (de pista ou da pausa): o resumo do fim da sessão, ainda com o UID
        // da sessão que acabou.
        let before = self.status;
        if before.is_some_and(|b| b != STATUS_OFF) && g.status == STATUS_OFF {
            self.event(&mut out, Event::SessionEnded);
        }
        // Volta a pista vinda do menu, ou a corrida recomeça do zero: saída nova.
        let restarted = self.lap.is_some_and(|l| l > 1) && g.completed_laps == 0;
        if (before == Some(STATUS_OFF) && g.status == STATUS_LIVE) || restarted {
            self.outing = self.outing.wrapping_add(1);
        }
        let uid = fnv(&[
            st.track.as_bytes(),
            st.car_model.as_bytes(),
            &g.session.to_le_bytes(),
            &g.session_index.to_le_bytes(),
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
        let kind = session_type(g.session);
        let race = kind == F1_RACE;
        self.status = Some(g.status);
        if g.flag == FLAG_CHECKERED && race && !self.checkered_seen {
            // Uma vez por sessão (a bandeira do piloto pode alternar com a azul).
            if self.flag.is_some() {
                self.event(&mut out, Event::ChequeredFlag);
            }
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
                weather: weather_with_grip(g.rain_intensity, g.track_grip),
                track_temperature: p.road_temp.round().clamp(-128.0, 127.0) as i8,
                air_temperature: p.air_temp.round().clamp(-128.0, 127.0) as i8,
                total_laps: u8::try_from(g.number_of_laps).unwrap_or(0),
                track_length_m: len.round().clamp(0.0, f32::from(u16::MAX)) as u16,
                session_type: kind,
                // O id da pista do ACC é texto: vai na identidade da fonte.
                track_id: -1,
                formula: 0,
                // A unidade de `sessionTimeLeft` não está confirmada (ms ou s): não se usa.
                session_time_left_s: 0,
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
                p,
                g,
            )));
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
            // A volta anterior apagada pelo jogo conta agora, se não passou pelas boxes.
            if std::mem::take(&mut self.deleted_pending) && !self.pit_this_lap && !back {
                self.penalty(&mut out, F1_LAP_INVALIDATED, F1_INFR_CORNER_CUTTING);
            }
            self.lap_wrap_pending = true;
            self.lap_invalid = back;
            self.pit_this_lap = g.in_pit_lane;
        }
        self.pit_this_lap |= g.in_pit_lane;
        self.licence(&mut out, p, g);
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
        // Nas primeiras amostras da volta o `isValidLap` ainda pode ser o da volta anterior
        // (a confirmar no jogo): só conta meio segundo depois da meta.
        if !g.valid_lap && self.frames.wrapping_sub(self.lap_changed_frame) > 30 {
            // O jogo apagou a volta (limites da pista): para a licença é uma volta apagada e
            // uma saída de pista, como no F1, contada quando a volta fecha (uma volta que
            // passou pelas boxes não conta).
            if !self.lap_invalid {
                self.deleted_pending = true;
            }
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
        // Os outros carros da sessão (só o estado, para a licença contar adversários).
        let others = usize::try_from(g.active_cars.saturating_sub(1)).unwrap_or(0);
        for c in laps.iter_mut().skip(1).take(others) {
            c.result_status = 2;
        }
        out.push(Packet::LapData(Box::new(PacketLapData {
            header: self.header(PacketId::LapData),
            cars: laps,
            time_trial_pb_car_idx: 255,
            time_trial_rival_car_idx: 255,
        })));
        out
    }
}
