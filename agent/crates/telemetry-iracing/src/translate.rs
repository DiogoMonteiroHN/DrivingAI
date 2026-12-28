//! Tradução de cada amostra do iRacing para os pacotes do `telemetry-f1` que o pipeline já
//! lê (voltas por distância, microssetores, regras, voz): `LapData`, `CarTelemetry`,
//! `Session` e alguns `Event`. O carro do piloto vai sempre no índice 0.
//!
//! O que o iRacing não publica ao vivo não se inventa: não há posição no mundo (sem mapa da
//! pista), nem pacotes de setup, nem botões "UDP Action" (o botão para falar lê-se do volante
//! no crate `drivingai-wheel`). Para a licença do piloto, os incidentes e as bandeiras do
//! piloto passam a eventos `COLL`/`PENA` do F1 (ver [`Translator::licence`]).
//!
//! ⚠️ Escrito a partir da documentação do iRacing SDK, sem o simulador: o que está marcado
//! "a confirmar" só se confirma com o jogo real (voltas de reconhecimento).

use drivingai_telemetry_f1::{
    CarTelemetry, Event, Header, LapData, MAX_CARS, PACKET_FORMAT_2026, Packet, PacketCarTelemetry,
    PacketEvent, PacketId, PacketLapData, PacketSession,
};

use crate::irsdk::Frame;
use crate::session_info::SessionInfo;

/// `irsdk_TrkLoc`
const TRK_OFF_TRACK: i32 = 0;
const TRK_IN_PIT_STALL: i32 = 1;
/// `irsdk_SessionState`
const STATE_RACING: i32 = 4;
const STATE_CHECKERED: i32 = 5;
const STATE_COOL_DOWN: i32 = 6;
/// `irsdk_Flags`: amarela de pista inteira (o "Safety Car" do iRacing).
const FLAG_CAUTION: u32 = 0x0000_4000;
const FLAG_CAUTION_WAVING: u32 = 0x0000_8000;
/// `irsdk_Flags` do piloto: bandeira preta (penalização) e desclassificação.
const FLAG_BLACK: u32 = 0x0001_0000;
const FLAG_DISQUALIFY: u32 = 0x0002_0000;

// Licença do piloto: o que o iRacing publica passa a eventos do F1 que a contagem da
// licença já lê (`drivingai_pipeline::licenca`, códigos da especificação da EA).
// ⚠️ A confirmar no jogo: os pontos de incidente do iRacing (Sporting Code) são 1x fora de
// pista, 2x perda de controlo (ou toque ligeiro), 4x toque forte com outro carro; vários
// incidentes seguidos juntam-se no maior. Aqui: subir 4 ou mais de uma vez = um contacto;
// subir 1 a 3 = uma saída de pista (o mais leve dos dois). O iRacing não diz quem causou o
// toque (sem "acidentes causados") nem apaga voltas (sem "voltas apagadas").
/// `COLL` com o outro carro desconhecido.
const OUTRO_DESCONHECIDO: u8 = 255;
const INCIDENTE_CONTACTO: i32 = 4;
/// Tipos de penalização do F1 (`PENA`): drive-through, aviso, desclassificação.
const F1_DRIVE_THROUGH: u8 = 0;
const F1_WARNING: u8 = 5;
const F1_DISQUALIFIED: u8 = 6;
/// Infrações do F1: "sair larga" (saída de pista) e nenhuma em especial.
const F1_INFR_RAN_WIDE: u8 = 26;
const F1_INFR_NONE: u8 = 255;

/// Tipos de sessão no formato do F1 (ver `SessionKind::from_f1`).
const F1_PRACTICE: u8 = 1;
const F1_QUALIFYING: u8 = 5;
const F1_RACE: u8 = 15;

/// O F1 manda o pacote de sessão 2 vezes por segundo; aqui igual (a 60 Hz, de 30 em 30).
const SESSION_EVERY_TICKS: u32 = 30;

/// Tipo de sessão do iRacing → número de sessão do F1. Desconhecido: 0.
pub fn session_type(kind: &str) -> u8 {
    let k = kind.to_ascii_lowercase();
    if k.contains("race") {
        F1_RACE
    } else if k.contains("qualify") {
        F1_QUALIFYING
    } else if k.contains("practice") || k.contains("testing") || k.contains("warmup") {
        F1_PRACTICE
    } else {
        0
    }
}

/// `TrackWetness` (`irsdk_TrackWetness`, 0 desconhecido, 1 seca … 7 extremamente molhada)
/// → tempo do F1 (0 limpo, 3 chuva fraca, 4 chuva forte). Molhado ≠ a chover, mas é o que
/// muda a aderência (a confirmar com o jogo real).
pub fn weather_from_wetness(wetness: Option<i32>, declared_wet: bool) -> u8 {
    match wetness {
        Some(3..=4) => 3,
        Some(5..=7) => 4,
        Some(_) => 0,
        None if declared_wet => 3,
        None => 0,
    }
}

/// O que o pipeline precisa de saber da fonte para guardar as voltas na cloud: ids do jogo,
/// nunca nomes (os nomes atribuem-se na cloud).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Identity {
    /// `pista:<TrackID>`
    pub track: Option<String>,
    /// `carro:<CarID>`
    pub car: Option<String>,
}

#[derive(Debug, Default)]
pub struct Translator {
    frames: u32,
    session_uid: u64,
    /// Últimos ids conhecidos da `SessionInfo` (uma leitura incompleta não muda a sessão).
    ids: (Option<i64>, Option<i64>, Option<i64>),
    state: Option<i32>,
    /// Volta do jogo (`Lap`) e o número que se entrega (só sobe; ver [`Self::lap_number`]).
    lap: Option<i32>,
    lap_out: i32,
    /// Amostra em que a volta mudou (para o fim da corrida).
    lap_changed_frame: u32,
    /// Depois de mudar de volta, a distância ainda pode vir do fim da volta anterior durante
    /// uma amostra: não se usa até descer de metade da pista.
    lap_invalid: bool,
    incidents_at_lap_start: Option<i32>,
    lap_wrap_pending: bool,
    pit_stops: u8,
    in_stall: bool,
    /// Corrida: a bandeira de xadrez já saiu e o piloto cruzou a meta depois dela.
    checkered_seen: bool,
    finished: bool,
    /// Licença: incidentes do piloto vistos nesta sessão e as bandeiras dele já contadas.
    incidents_seen: Option<i32>,
    flags_seen: bool,
    black: bool,
    disqualified: bool,
}

/// Hash FNV-1a (estável entre versões, ao contrário do `DefaultHasher`).
fn fnv(parts: &[i64]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in p.to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h.max(1)
}

fn ms(seconds: Option<f32>) -> u32 {
    seconds.filter(|s| *s > 0.0).map_or(0, |s| {
        (f64::from(s) * 1000.0).round().min(f64::from(u32::MAX)) as u32
    })
}

fn clamp_i8(v: Option<f32>) -> i8 {
    v.map_or(0, |t| t.round().clamp(-128.0, 127.0) as i8)
}

impl Translator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ids da pista e do carro para a cloud.
    pub fn identity(info: &SessionInfo) -> Identity {
        Identity {
            track: info.track_id.map(|t| format!("pista:{t}")),
            car: info.player_car_id.map(|c| format!("carro:{c}")),
        }
    }

    fn header(&self, id: PacketId, time_s: f32) -> Header {
        Header {
            packet_format: PACKET_FORMAT_2026,
            game_year: 0,
            game_major_version: 0,
            game_minor_version: 0,
            packet_version: 1,
            packet_id: id as u8,
            session_uid: self.session_uid,
            session_time: time_s,
            frame_identifier: self.frames,
            overall_frame_identifier: self.frames,
            player_car_index: 0,
            secondary_player_car_index: 255,
        }
    }

    fn licence_event(&self, out: &mut Vec<Packet>, time_s: f32, event: Event) {
        out.push(Packet::Event(PacketEvent {
            header: self.header(PacketId::Event, time_s),
            event,
        }));
    }

    fn penalty(&self, out: &mut Vec<Packet>, time_s: f32, penalty_type: u8, infringement: u8) {
        self.licence_event(
            out,
            time_s,
            Event::Penalty {
                penalty_type,
                infringement_type: infringement,
                vehicle_idx: 0,
                other_vehicle_idx: 255,
                time: 0,
                lap_num: (self.lap_out & 0xFF) as u8,
                places_gained: 0,
            },
        );
    }

    /// Licença: incidentes novos do piloto e as bandeiras preta e de desclassificação dele.
    /// Os incidentes e as bandeiras de antes da app abrir (primeira leitura da sessão) não
    /// contam.
    fn licence(&mut self, out: &mut Vec<Packet>, time_s: f32, incidents: Option<i32>, flags: u32) {
        if let Some(n) = incidents {
            if let Some(before) = self.incidents_seen
                && n > before
            {
                if n - before >= INCIDENTE_CONTACTO {
                    self.licence_event(
                        out,
                        time_s,
                        Event::Collision {
                            vehicle1_idx: 0,
                            vehicle2_idx: OUTRO_DESCONHECIDO,
                            severity: 0,
                        },
                    );
                } else {
                    self.penalty(out, time_s, F1_WARNING, F1_INFR_RAN_WIDE);
                }
            }
            self.incidents_seen = Some(n);
        }
        // As bandeiras que já estavam na primeira leitura da sessão também não contam.
        let black = flags & FLAG_BLACK != 0;
        let dq = flags & FLAG_DISQUALIFY != 0;
        if self.flags_seen {
            if black && !self.black {
                self.penalty(out, time_s, F1_DRIVE_THROUGH, F1_INFR_NONE);
            }
            if dq && !self.disqualified {
                self.penalty(out, time_s, F1_DISQUALIFIED, F1_INFR_NONE);
            }
        }
        self.flags_seen = true;
        self.black = black;
        self.disqualified = dq;
    }

    /// Número de volta a entregar quando a volta do jogo passa a `lap`. Sobe com o jogo; se o
    /// jogo voltar atrás (reboque para as boxes, carro novo), salta 2 à frente: o tracker
    /// deita fora a volta a meio sem a fechar, em vez de a tratar como um flashback que
    /// apagaria voltas já feitas. A volta a seguir conta como inválida até cruzar a meta.
    fn lap_number(&mut self, lap: i32) -> i32 {
        match self.lap {
            Some(prev) if lap < prev => self.lap_out.saturating_add(2),
            Some(prev) => self.lap_out.saturating_add(lap.saturating_sub(prev)),
            None => lap,
        }
    }

    /// Traduz uma amostra nova. Devolve os pacotes por ordem (sessão e eventos primeiro).
    pub fn frame(&mut self, f: &Frame<'_>, info: &SessionInfo) -> Vec<Packet> {
        let mut out = Vec::with_capacity(4);
        let session_num = f.i32("SessionNum").unwrap_or(0);
        // Ids em falta numa leitura da SessionInfo ficam com o último valor conhecido.
        let ids = (
            info.session_id.or(self.ids.0),
            info.subsession_id.or(self.ids.1),
            info.track_id.or(self.ids.2),
        );
        let uid = fnv(&[
            ids.0.unwrap_or(0),
            ids.1.unwrap_or(0),
            i64::from(session_num),
            i64::from(f.i32("SessionUniqueID").unwrap_or(0)),
            ids.2.unwrap_or(0),
        ]);
        if uid != self.session_uid {
            // Sessão nova: o tracker do pipeline vê o UID mudar e começa do zero.
            *self = Self {
                session_uid: uid,
                ..Self::default()
            };
        }
        self.ids = ids;
        self.frames = self.frames.wrapping_add(1);
        let time_s = f.f32("SessionTime").unwrap_or(0.0);
        let entry = info.session(session_num);
        let kind = entry.map_or(0, |e| session_type(&e.kind));
        let race = kind == F1_RACE;

        // Eventos: mudanças do estado da sessão.
        let state = f.i32("SessionState");
        if let Some(st) = state
            && self.state != Some(st)
        {
            // Só há evento numa mudança vista (a app ligada a meio de uma corrida não ouve
            // "partida").
            let ev = match (self.state, st) {
                (Some(before), STATE_RACING) if race && before < STATE_RACING => {
                    Some(Event::LightsOut)
                }
                (Some(_), STATE_CHECKERED) if race => Some(Event::ChequeredFlag),
                (Some(_), STATE_COOL_DOWN) => Some(Event::SessionEnded),
                _ => None,
            };
            if st >= STATE_CHECKERED && race && !self.checkered_seen {
                self.checkered_seen = true;
                // O vencedor cruza a meta quando a bandeira sai: a volta pode ter mudado uma
                // ou duas amostras antes do estado.
                if self.lap.is_some() && self.frames.wrapping_sub(self.lap_changed_frame) <= 30 {
                    self.finished = true;
                }
            }
            self.state = Some(st);
            if let Some(event) = ev {
                out.push(Packet::Event(PacketEvent {
                    header: self.header(PacketId::Event, time_s),
                    event,
                }));
            }
        }

        let flags = f.u32_bits("SessionFlags").unwrap_or(0);
        let track_len = info.track_length_m.unwrap_or(0.0);
        if self.frames % SESSION_EVERY_TICKS == 1 {
            let wet = weather_from_wetness(
                f.i32("TrackWetness"),
                f.bool("WeatherDeclaredWet").unwrap_or(false),
            );
            out.push(Packet::Session(Box::new(PacketSession {
                header: self.header(PacketId::Session, time_s),
                weather: wet,
                track_temperature: clamp_i8(f.f32("TrackTempCrew").or_else(|| f.f32("TrackTemp"))),
                air_temperature: clamp_i8(f.f32("AirTemp")),
                total_laps: entry
                    .and_then(|e| e.laps)
                    .and_then(|l| u8::try_from(l).ok())
                    .unwrap_or(0),
                track_length_m: track_len.round().clamp(0.0, f32::from(u16::MAX)) as u16,
                session_type: kind,
                // O id da pista do iRacing não cabe aqui: vai na identidade da fonte.
                track_id: -1,
                formula: 0,
                session_time_left_s: f
                    .f32("SessionTimeRemain")
                    .map_or(0, |t| t.clamp(0.0, f32::from(u16::MAX)) as u16),
                session_duration_s: 0,
                pit_speed_limit_kmh: 0,
                game_paused: false,
                is_spectating: false,
                marshal_zones: Vec::new(),
                safety_car_status: u8::from(flags & (FLAG_CAUTION | FLAG_CAUTION_WAVING) != 0),
                network_game: info.subsession_id.is_some_and(|s| s > 0),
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
                f,
            )));
        }

        // Telemetria do carro.
        let mut car = CarTelemetry {
            speed_kmh: f.f32("Speed").map_or(0, |v| {
                (v * 3.6).round().clamp(0.0, f32::from(u16::MAX)) as u16
            }),
            throttle: f.f32("Throttle").unwrap_or(0.0).clamp(0.0, 1.0),
            brake: f.f32("Brake").unwrap_or(0.0).clamp(0.0, 1.0),
            steer: 0.0,
            gear: f
                .i32("Gear")
                .map_or(0, |g| g.clamp(-1, i32::from(i8::MAX)) as i8),
            engine_rpm: f
                .f32("RPM")
                .map_or(0, |r| r.round().clamp(0.0, f32::from(u16::MAX)) as u16),
            ..CarTelemetry::default()
        };
        // Ângulo do volante (rad, positivo = esquerda, a confirmar) → -1 (esquerda) … 1.
        if let (Some(a), Some(max)) = (f.f32("SteeringWheelAngle"), f.f32("SteeringWheelAngleMax"))
            && max > 0.0
        {
            car.steer = (-a / max).clamp(-1.0, 1.0);
        }
        let mut cars = [CarTelemetry::default(); MAX_CARS];
        cars[0] = car;
        out.push(Packet::CarTelemetry(Box::new(PacketCarTelemetry {
            header: self.header(PacketId::CarTelemetry, time_s),
            cars,
            mfd_panel_index: 255,
            mfd_panel_index_secondary: 255,
            suggested_gear: 0,
        })));

        // Volta e posição na volta.
        let on_track = f.bool("IsOnTrack").unwrap_or(false);
        let in_garage = f.bool("IsInGarage").unwrap_or(false);
        let on_pit_road = f.bool("OnPitRoad").unwrap_or(false);
        let surface = f.i32("PlayerTrackSurface");
        let incidents = f.i32("PlayerCarMyIncidentCount");
        let lap = f.i32("Lap").unwrap_or(0).max(0);
        if self.lap != Some(lap) {
            if self.checkered_seen && self.lap.is_some_and(|l| lap > l) {
                self.finished = true;
            }
            let back = self.lap.is_some_and(|l| lap < l);
            self.lap_out = self.lap_number(lap);
            self.lap = Some(lap);
            self.lap_changed_frame = self.frames;
            self.lap_wrap_pending = true;
            self.lap_invalid = back;
            self.incidents_at_lap_start = incidents;
        }
        // Volta que não conta (a confirmar com o jogo real): fora de pista ou um incidente
        // do piloto durante a volta.
        if on_track
            && (surface == Some(TRK_OFF_TRACK)
                || incidents
                    .zip(self.incidents_at_lap_start)
                    .is_some_and(|(n, a)| n > a))
        {
            self.lap_invalid = true;
        }
        self.licence(&mut out, time_s, incidents, flags);
        let stall = on_track && surface == Some(TRK_IN_PIT_STALL);
        if stall && !self.in_stall && race {
            self.pit_stops = self.pit_stops.saturating_add(1);
        }
        self.in_stall = stall;
        let mut lap_dist = f.f32("LapDist").filter(|_| on_track).unwrap_or(-1.0);
        if self.lap_wrap_pending {
            if track_len > 0.0 && lap_dist > track_len * 0.5 {
                // Ainda é a distância do fim da volta anterior: esta amostra não entra.
                lap_dist = -1.0;
            } else if lap_dist >= 0.0 {
                self.lap_wrap_pending = false;
            }
        }
        let completed = f.i32("LapCompleted").unwrap_or(lap - 1).max(0);
        let mut me = LapData {
            last_lap_time_ms: ms(f.f32("LapLastLapTime")),
            current_lap_time_ms: ms(f.f32("LapCurrentLapTime")),
            lap_distance_m: lap_dist,
            total_distance_m: if on_track && lap_dist >= 0.0 {
                completed as f32 * track_len + lap_dist
            } else {
                f32::NAN
            },
            car_position: f
                .i32("PlayerCarPosition")
                .map_or(0, |p| p.clamp(0, 255) as u8),
            current_lap_num: (self.lap_out & 0xFF) as u8,
            pit_status: if stall { 2 } else { u8::from(on_pit_road) },
            num_pit_stops: self.pit_stops,
            current_lap_invalid: self.lap_invalid,
            // 0 = garagem, 4 = em pista (o F1 tem também volta de saída/entrada).
            driver_status: if on_track && !in_garage { 4 } else { 0 },
            // 2 = ativo, 3 = terminou (o piloto cruzou a meta depois da bandeira de xadrez).
            result_status: if self.finished { 3 } else { 2 },
            pit_lane_timer_active: on_pit_road,
            ..LapData::default()
        };
        if !me.total_distance_m.is_finite() {
            me.total_distance_m = 0.0;
        }
        let mut laps = [LapData::default(); MAX_CARS];
        laps[0] = me;
        // Outros carros em pista (só o estado, para a licença contar adversários).
        // Sem saber qual é o carro do piloto, não se conta ninguém (contaria o próprio).
        let player = info.player_car_idx.and_then(|p| usize::try_from(p).ok());
        let others = if player.is_some() {
            f.count("CarIdxTrackSurface")
        } else {
            0
        };
        let mut slot = 1;
        for j in 0..others {
            if slot >= MAX_CARS {
                break;
            }
            if Some(j) == player
                || info
                    .pace_car_idx
                    .iter()
                    .any(|&p| usize::try_from(p).ok() == Some(j))
            {
                continue;
            }
            if f.i32_at("CarIdxTrackSurface", j).is_some_and(|s| s >= 0) {
                laps[slot].result_status = 2;
                slot += 1;
            }
        }
        out.push(Packet::LapData(Box::new(PacketLapData {
            header: self.header(PacketId::LapData, time_s),
            cars: laps,
            time_trial_pb_car_idx: 255,
            time_trial_rival_car_idx: 255,
        })));
        out
    }
}
