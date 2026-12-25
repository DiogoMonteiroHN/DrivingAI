//! As três páginas da memória partilhada do ACC (`SharedFileOut.h` da documentação oficial
//! da Kunos, "ACC Shared Memory Documentation" v1.8.12), com `#pragma pack(4)`:
//!
//! - `Local\acpmf_physics` — `SPageFilePhysics` (800 bytes): pedais, mudança, velocidade…
//! - `Local\acpmf_graphics` — `SPageFileGraphic` (1588 bytes): voltas, tempos, posição na
//!   pista, boxes, bandeiras, chuva, coordenadas dos carros.
//! - `Local\acpmf_static` — `SPageFileStatic` (820 bytes): pista, carro, comprimento.
//!
//! Os deslocamentos foram calculados a partir da ordem e dos tipos dos campos da
//! documentação (com o alinhamento a 4 bytes e os textos `wchar_t` de 2 bytes) e conferidos
//! com duas transcrições independentes da mesma documentação. Só se leem os campos que o
//! agente usa; cada leitura verifica o tamanho (nunca entra em pânico).
//! ⚠️ Confirmar no jogo real (voltas de reconhecimento).

pub const PHYSICS_NAME: &str = "Local\\acpmf_physics";
pub const GRAPHICS_NAME: &str = "Local\\acpmf_graphics";
pub const STATIC_NAME: &str = "Local\\acpmf_static";

pub const PHYSICS_SIZE: usize = 800;
pub const GRAPHICS_SIZE: usize = 1588;
pub const STATIC_SIZE: usize = 820;

/// Número de carros nos arrays de `SPageFileGraphic`.
pub const MAX_CARS: usize = 60;

mod off {
    // SPageFilePhysics
    pub const P_PACKET_ID: usize = 0;
    pub const P_GAS: usize = 4;
    pub const P_BRAKE: usize = 8;
    pub const P_GEAR: usize = 16;
    pub const P_RPMS: usize = 20;
    pub const P_STEER: usize = 24;
    pub const P_SPEED_KMH: usize = 28;
    pub const P_CAR_DAMAGE: usize = 224;
    pub const P_AIR_TEMP: usize = 288;
    pub const P_ROAD_TEMP: usize = 292;
    // SPageFileGraphic
    pub const G_PACKET_ID: usize = 0;
    pub const G_STATUS: usize = 4;
    pub const G_SESSION: usize = 8;
    pub const G_COMPLETED_LAPS: usize = 132;
    pub const G_POSITION: usize = 136;
    pub const G_I_CURRENT_TIME: usize = 140;
    pub const G_I_LAST_TIME: usize = 144;
    pub const G_SESSION_TIME_LEFT: usize = 152;
    pub const G_IS_IN_PIT: usize = 160;
    pub const G_NUMBER_OF_LAPS: usize = 172;
    pub const G_NORMALIZED_POS: usize = 248;
    pub const G_ACTIVE_CARS: usize = 252;
    pub const G_CAR_COORDINATES: usize = 256;
    pub const G_CAR_ID: usize = 976;
    pub const G_PLAYER_CAR_ID: usize = 1216;
    pub const G_FLAG: usize = 1224;
    pub const G_PENALTY: usize = 1228;
    pub const G_IS_IN_PIT_LANE: usize = 1236;
    pub const G_WIND_SPEED: usize = 1248;
    pub const G_SESSION_INDEX: usize = 1320;
    pub const G_IS_VALID_LAP: usize = 1408;
    pub const G_TRACK_GRIP_STATUS: usize = 1556;
    pub const G_RAIN_INTENSITY: usize = 1560;
    // SPageFileStatic
    pub const S_SM_VERSION: usize = 0;
    pub const S_NUMBER_OF_SESSIONS: usize = 60;
    pub const S_CAR_MODEL: usize = 68;
    pub const S_TRACK: usize = 134;
    pub const S_TRACK_SPLINE_LENGTH: usize = 520;
    pub const S_IS_ONLINE: usize = 684;
}

/// `ACC_STATUS`
pub const STATUS_OFF: i32 = 0;
pub const STATUS_REPLAY: i32 = 1;
pub const STATUS_LIVE: i32 = 2;
pub const STATUS_PAUSE: i32 = 3;

/// `ACC_FLAG_TYPE`: bandeira de xadrez.
pub const FLAG_CHECKERED: i32 = 5;

/// O que uma penalização do ACC é, para a licença.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PenaltyKind {
    DriveThrough,
    StopAndGo,
    /// Tirar a melhor volta ou tempo depois da corrida.
    Time,
    Disqualified,
}

/// `ACC_PENALTY_TYPE` (documentação v1.8.12; conferido com a transcrição do crate `simetry`):
/// 1–6 cortar caminho, 7–12 velocidade nas boxes, 13 paragem obrigatória ignorada, 14 tempo
/// depois da corrida, 15–18 desclassificações (trolling, entrada e saída das boxes,
/// contramão), 19–21 turnos de condução. 0 ou desconhecido: `None`.
pub fn penalty_kind(p: i32) -> Option<PenaltyKind> {
    use PenaltyKind::*;
    match p {
        1 | 7 | 19 => Some(DriveThrough),
        2..=4 | 8..=10 => Some(StopAndGo),
        6 | 12 | 14 => Some(Time),
        5 | 11 | 13 | 15..=18 | 20 | 21 => Some(Disqualified),
        _ => None,
    }
}

fn i32_at(b: &[u8], at: usize) -> Option<i32> {
    let s = b.get(at..at.checked_add(4)?)?;
    Some(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn f32_at(b: &[u8], at: usize) -> Option<f32> {
    let s = b.get(at..at.checked_add(4)?)?;
    let v = f32::from_le_bytes([s[0], s[1], s[2], s[3]]);
    v.is_finite().then_some(v)
}

/// Texto `wchar_t[n]` (UTF-16LE terminado em zero).
fn wstr_at(b: &[u8], at: usize, chars: usize) -> Option<String> {
    let s = b.get(at..at.checked_add(chars * 2)?)?;
    let units: Vec<u16> = s
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// O número do pacote de uma página (o jogo aumenta-o a cada escrita).
pub fn packet_id(page: &[u8]) -> Option<i32> {
    i32_at(page, 0)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Physics {
    pub packet_id: i32,
    pub gas: f32,
    pub brake: f32,
    /// 0 = marcha atrás, 1 = ponto morto, 2 = 1.ª…
    pub gear: i32,
    pub rpm: i32,
    /// Volante de -1 a 1.
    pub steer: f32,
    pub speed_kmh: f32,
    pub air_temp: f32,
    pub road_temp: f32,
    /// `carDamage[5]`: dano à frente, atrás, à esquerda, à direita e ao centro (sem unidade
    /// documentada; só interessa quando sobe).
    pub car_damage: [f32; 5],
}

impl Physics {
    pub fn parse(b: &[u8]) -> Option<Self> {
        if b.len() < PHYSICS_SIZE {
            return None;
        }
        Some(Self {
            packet_id: i32_at(b, off::P_PACKET_ID)?,
            gas: f32_at(b, off::P_GAS).unwrap_or(0.0),
            brake: f32_at(b, off::P_BRAKE).unwrap_or(0.0),
            gear: i32_at(b, off::P_GEAR)?,
            rpm: i32_at(b, off::P_RPMS)?,
            steer: f32_at(b, off::P_STEER).unwrap_or(0.0),
            speed_kmh: f32_at(b, off::P_SPEED_KMH).unwrap_or(0.0),
            air_temp: f32_at(b, off::P_AIR_TEMP).unwrap_or(0.0),
            road_temp: f32_at(b, off::P_ROAD_TEMP).unwrap_or(0.0),
            car_damage: std::array::from_fn(|i| {
                f32_at(b, off::P_CAR_DAMAGE + i * 4).unwrap_or(0.0)
            }),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Graphics {
    pub packet_id: i32,
    pub status: i32,
    /// `ACC_SESSION_TYPE`: -1 desconhecida, 0 treinos, 1 qualificação, 2 corrida,
    /// 3 hotlap, 4 time attack, 5 drift, 6 drag, 7 hotstint, 8 hotlap superpole.
    pub session: i32,
    pub completed_laps: i32,
    pub position: i32,
    pub current_time_ms: i32,
    pub last_time_ms: i32,
    pub session_time_left: f32,
    pub in_pit: bool,
    pub number_of_laps: i32,
    /// Fração da volta (0..1).
    pub normalized_pos: f32,
    /// Posição do carro do piloto no mundo (x, y, z, metros), se se encontrou.
    pub player_coordinates: Option<[f32; 3]>,
    pub flag: i32,
    /// `ACC_PENALTY_TYPE` do piloto: 0 nenhuma; ver [`penalty_kind`].
    pub penalty: i32,
    /// Carros na sessão (`activeCars`, com o do piloto).
    pub active_cars: i32,
    pub in_pit_lane: bool,
    pub session_index: i32,
    pub valid_lap: bool,
    /// `ACC_RAIN_INTENSITY`: 0 sem chuva, 1 chuvisco, 2 fraca, 3 média, 4 forte, 5 tempestade.
    pub rain_intensity: i32,
    /// `ACC_TRACK_GRIP_STATUS`: 0 verde, 1 rápida, 2 ótima, 3 gordurosa, 4 húmida, 5 molhada,
    /// 6 inundada.
    pub track_grip: i32,
    /// `windSpeed`: velocidade do vento (m/s).
    pub wind_speed: f32,
}

impl Graphics {
    /// Valores dentro do que a documentação define (outro jogo com os mesmos nomes de memória,
    /// como o Assetto Corsa original, dá valores fora disto).
    pub fn plausible(&self) -> bool {
        (0..=3).contains(&self.status)
            && (-1..=8).contains(&self.session)
            && (0..=5).contains(&self.rain_intensity)
            && (0..=6).contains(&self.track_grip)
            && self.completed_laps >= 0
    }
}

impl Graphics {
    pub fn parse(b: &[u8]) -> Option<Self> {
        if b.len() < GRAPHICS_SIZE {
            return None;
        }
        let active_cars = i32_at(b, off::G_ACTIVE_CARS)?;
        let active = usize::try_from(active_cars).unwrap_or(0).min(MAX_CARS);
        let player = i32_at(b, off::G_PLAYER_CAR_ID)?;
        let player_coordinates = (0..active)
            .find(|&i| i32_at(b, off::G_CAR_ID + i * 4) == Some(player))
            .and_then(|i| {
                let at = off::G_CAR_COORDINATES + i * 12;
                Some([f32_at(b, at)?, f32_at(b, at + 4)?, f32_at(b, at + 8)?])
            });
        Some(Self {
            packet_id: i32_at(b, off::G_PACKET_ID)?,
            status: i32_at(b, off::G_STATUS)?,
            session: i32_at(b, off::G_SESSION)?,
            completed_laps: i32_at(b, off::G_COMPLETED_LAPS)?,
            position: i32_at(b, off::G_POSITION)?,
            current_time_ms: i32_at(b, off::G_I_CURRENT_TIME)?,
            last_time_ms: i32_at(b, off::G_I_LAST_TIME)?,
            session_time_left: f32_at(b, off::G_SESSION_TIME_LEFT).unwrap_or(0.0),
            in_pit: i32_at(b, off::G_IS_IN_PIT)? != 0,
            number_of_laps: i32_at(b, off::G_NUMBER_OF_LAPS)?,
            normalized_pos: f32_at(b, off::G_NORMALIZED_POS).unwrap_or(-1.0),
            player_coordinates,
            flag: i32_at(b, off::G_FLAG)?,
            penalty: i32_at(b, off::G_PENALTY)?,
            active_cars,
            in_pit_lane: i32_at(b, off::G_IS_IN_PIT_LANE)? != 0,
            session_index: i32_at(b, off::G_SESSION_INDEX)?,
            valid_lap: i32_at(b, off::G_IS_VALID_LAP)? != 0,
            rain_intensity: i32_at(b, off::G_RAIN_INTENSITY)?,
            track_grip: i32_at(b, off::G_TRACK_GRIP_STATUS)?,
            wind_speed: f32_at(b, off::G_WIND_SPEED).unwrap_or(0.0),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Static {
    /// Versão da memória partilhada (vazia: o jogo ainda não a escreveu).
    pub sm_version: String,
    pub number_of_sessions: i32,
    /// Id do carro no jogo (ex.: `porsche_991ii_gt3_r`).
    pub car_model: String,
    /// Id da pista no jogo (ex.: `monza`).
    pub track: String,
    pub track_length_m: f32,
    pub online: bool,
}

impl Static {
    pub fn parse(b: &[u8]) -> Option<Self> {
        if b.len() < STATIC_SIZE {
            return None;
        }
        Some(Self {
            sm_version: wstr_at(b, off::S_SM_VERSION, 15)?,
            number_of_sessions: i32_at(b, off::S_NUMBER_OF_SESSIONS)?,
            car_model: wstr_at(b, off::S_CAR_MODEL, 33)?,
            track: wstr_at(b, off::S_TRACK, 33)?,
            track_length_m: f32_at(b, off::S_TRACK_SPLINE_LENGTH)
                .filter(|l| (300.0..=30_000.0).contains(l))
                .unwrap_or(0.0),
            online: i32_at(b, off::S_IS_ONLINE)? != 0,
        })
    }
}

/// Um id do jogo para a cloud: só `[a-z0-9_-]`, até 40 caracteres (o resto sai).
pub fn game_id(s: &str) -> Option<String> {
    let id: String = s
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(40)
        .collect();
    (!id.is_empty()).then_some(id)
}

#[cfg(test)]
pub(crate) mod test_offsets {
    pub use super::off::*;
}
