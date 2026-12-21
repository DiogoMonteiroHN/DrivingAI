//! A memória partilhada oficial do Le Mans Ultimate (`LMU_Data`), com `#pragma pack(4)`.
//!
//! O formato está no `SharedMemoryInterface.hpp` (e no `InternalsPlugin.hpp` que ele inclui)
//! que a Studio 397 distribui com o jogo, em `Support\SharedMemoryInterface`. A licença
//! desse ficheiro não deixa redistribuí-lo: **não está no repositório**. Aqui só há os
//! deslocamentos dos campos que o agente usa, calculados por nós a partir da ordem e dos
//! tipos dos campos (o teste `offsets_follow_the_published_field_order` refaz as contas com
//! a lista completa) e conferidos com duas transcrições independentes do mesmo ficheiro:
//! `pyLMUSharedMemory` (TinyPedal, Python, MIT) e os deslocamentos da `TelemInfoV01` citados
//! pelo `lmu-rpm-leds`. Nenhuma das duas é código nosso nem foi copiada.
//!
//! Estrutura (`SharedMemoryObjectOut`, 324 820 bytes pela nossa conta):
//! ```text
//!       0  generic    (eventos, versão do jogo, estado da janela)            332
//!     332  paths      (5 caminhos de 260 bytes)                             1300
//!    1632  scoring    scoringInfo (548) + tamanho do stream (12)
//!                     + vehScoringInfo[104] (584 cada) + scoringStream (65 536)
//!  128464  telemetry  activeVehicles, playerVehicleIdx, playerHasVehicle (+1 de enchimento)
//!                     + telemInfo[104] (1888 cada)
//! ```
//! ⚠️ Há quem conte 324 824 bytes a partir do ficheiro instalado (4 a mais, sítio
//! desconhecido). Por isso nada se lê "às cegas": cada amostra é validada (o mesmo carro e a
//! mesma pista na pontuação e na telemetria, textos terminados, números finitos e nos
//! limites). Se não bater, o jogo é "versão que o LapsMate ainda não conhece" — nunca se
//! lê lixo como se fosse telemetria.
//!
//! Cada leitura verifica o tamanho (nunca entra em pânico). ⚠️ Confirmar no jogo real.

/// Nome da memória (o LMU cria-a no espaço de nomes da sessão: o mesmo que `Local\LMU_Data`).
pub const MAP_NAME: &str = "LMU_Data";

/// Número de carros nos arrays (`MAX_MAPPED_VEHICLES`).
pub const MAX_VEHICLES: usize = 104;

/// Tamanhos das estruturas (pack 4).
pub const SCORING_INFO_SIZE: usize = 548;
pub const VEHICLE_SCORING_SIZE: usize = 584;
pub const TELEM_INFO_SIZE: usize = 1888;
const SCORING_STREAM_SIZE: usize = 65_536;

/// Deslocamentos dos blocos dentro de `SharedMemoryObjectOut`.
pub const GENERIC: usize = 0;
pub const SCORING_INFO: usize = 1632;
/// ⚠️ Os 12 bytes entre `scoringInfo` e `vehScoringInfo` (`scoringStreamSize`) são da
/// transcrição; um `size_t` daria 8 com pack 4. É um dos sítios possíveis dos 4 bytes em
/// dúvida: por isso a validação da amostra.
pub const VEHICLE_SCORING: usize = SCORING_INFO + SCORING_INFO_SIZE + 12;
pub const TELEMETRY: usize =
    VEHICLE_SCORING + MAX_VEHICLES * VEHICLE_SCORING_SIZE + SCORING_STREAM_SIZE;
pub const TELEM_INFO: usize = TELEMETRY + 4;
/// Tamanho que se mapeia (o fim do último `telemInfo`).
pub const LAYOUT_SIZE: usize = TELEM_INFO + MAX_VEHICLES * TELEM_INFO_SIZE;

/// Fim da parte da pontuação que o agente lê (`scoringInfo` + `vehScoringInfo`).
pub const SCORING_END: usize = VEHICLE_SCORING + MAX_VEHICLES * VEHICLE_SCORING_SIZE;

pub(crate) mod off {
    // SharedMemoryGeneric
    pub const GEN_GAME_VERSION: usize = 64;
    // SharedMemoryTelemtryData (sic)
    pub const T_ACTIVE_VEHICLES: usize = 0;
    pub const T_PLAYER_VEHICLE_IDX: usize = 1;
    pub const T_PLAYER_HAS_VEHICLE: usize = 2;
    // ScoringInfoV01
    pub const SI_TRACK_NAME: usize = 0;
    pub const SI_SESSION: usize = 64;
    pub const SI_CURRENT_ET: usize = 68;
    pub const SI_MAX_LAPS: usize = 84;
    pub const SI_LAP_DIST: usize = 88;
    pub const SI_NUM_VEHICLES: usize = 104;
    pub const SI_GAME_PHASE: usize = 108;
    pub const SI_IN_REALTIME: usize = 115;
    pub const SI_RAINING: usize = 220;
    pub const SI_AMBIENT_TEMP: usize = 228;
    pub const SI_TRACK_TEMP: usize = 236;
    pub const SI_GAME_MODE: usize = 284;
    pub const SI_AVG_PATH_WETNESS: usize = 332;
    // VehicleScoringInfoV01
    pub const VS_ID: usize = 0;
    pub const VS_TOTAL_LAPS: usize = 100;
    pub const VS_FINISH_STATUS: usize = 103;
    pub const VS_LAP_DIST: usize = 104;
    pub const VS_LAST_LAP_TIME: usize = 168;
    pub const VS_NUM_PITSTOPS: usize = 192;
    pub const VS_IS_PLAYER: usize = 196;
    pub const VS_IN_PITS: usize = 198;
    pub const VS_PLACE: usize = 199;
    pub const VS_PIT_STATE: usize = 457;
    pub const VS_COUNT_LAP_FLAG: usize = 506;
    // TelemInfoV01
    pub const TI_ID: usize = 0;
    pub const TI_ELAPSED_TIME: usize = 12;
    pub const TI_LAP_START_ET: usize = 24;
    pub const TI_TRACK_NAME: usize = 96;
    pub const TI_POS: usize = 160;
    pub const TI_LOCAL_VEL: usize = 184;
    pub const TI_GEAR: usize = 352;
    pub const TI_ENGINE_RPM: usize = 356;
    pub const TI_UNFILTERED_THROTTLE: usize = 388;
    pub const TI_UNFILTERED_BRAKE: usize = 396;
    pub const TI_UNFILTERED_STEERING: usize = 404;
    /// Desde o LMU 1.3 (antes eram bytes de reserva, a zero).
    pub const TI_LAP_INVALIDATED: usize = 745;
    /// Desde o LMU 1.3 (antes eram bytes de reserva, a zero).
    pub const TI_VEHICLE_MODEL: usize = 796;
}

/// `mGamePhase` (comentários do `InternalsPlugin.hpp`; ⚠️ a confirmar no LMU).
pub const PHASE_FORMATION: u8 = 3;
pub const PHASE_GREEN: u8 = 5;
pub const PHASE_FULL_COURSE_YELLOW: u8 = 6;
pub const PHASE_SESSION_OVER: u8 = 8;

/// `mFinishStatus`: 1 = acabou.
pub const FINISH_FINISHED: i8 = 1;
/// `mPitState`: 3 = parado na box.
pub const PIT_STOPPED: u8 = 3;
/// `mCountLapFlag`: 2 = a volta e o tempo contam.
pub const COUNT_LAP_AND_TIME: u8 = 2;

/// Limites para os números lidos (fora deles: formato que não conhecemos).
const MAX_TRACK_LENGTH_M: f64 = 100_000.0;
const MAX_TIME_S: f64 = 1.0e7;

fn bytes_at<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at.checked_add(N)?)?.try_into().ok()
}
pub(crate) fn u8_at(b: &[u8], at: usize) -> Option<u8> {
    b.get(at).copied()
}
fn i8_at(b: &[u8], at: usize) -> Option<i8> {
    u8_at(b, at).map(|v| v as i8)
}
fn i16_at(b: &[u8], at: usize) -> Option<i16> {
    bytes_at(b, at).map(i16::from_le_bytes)
}
pub(crate) fn i32_at(b: &[u8], at: usize) -> Option<i32> {
    bytes_at(b, at).map(i32::from_le_bytes)
}
pub(crate) fn f64_at(b: &[u8], at: usize) -> Option<f64> {
    bytes_at(b, at).map(f64::from_le_bytes)
}
/// Um `double` finito dentro de `±limit`.
fn finite_at(b: &[u8], at: usize, limit: f64) -> Option<f64> {
    f64_at(b, at).filter(|v| v.is_finite() && v.abs() <= limit)
}
fn vec3_at(b: &[u8], at: usize, limit: f64) -> Option<[f64; 3]> {
    Some([
        finite_at(b, at, limit)?,
        finite_at(b, at + 8, limit)?,
        finite_at(b, at + 16, limit)?,
    ])
}

/// Texto `char[len]`: tem de acabar em NUL dentro do campo (senão não é o formato que
/// conhecemos). Bytes fora do ASCII viram `?` (os nomes do jogo são ASCII; não se adivinha
/// a página de código).
fn text_at(b: &[u8], at: usize, len: usize) -> Option<String> {
    let s = b.get(at..at.checked_add(len)?)?;
    let end = s.iter().position(|&c| c == 0)?;
    Some(
        s[..end]
            .iter()
            .map(|&c| {
                if c.is_ascii() && !c.is_ascii_control() {
                    c as char
                } else {
                    '?'
                }
            })
            .collect(),
    )
}

/// O cabeçalho da telemetria: quantos carros e qual é o do piloto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TelemetryHeader {
    pub active_vehicles: u8,
    pub player_idx: u8,
    pub player_has_vehicle: bool,
}

impl TelemetryHeader {
    /// `b` é a memória inteira (ou uma cópia com os mesmos deslocamentos).
    pub fn parse(b: &[u8]) -> Option<Self> {
        Some(Self {
            active_vehicles: u8_at(b, TELEMETRY + off::T_ACTIVE_VEHICLES)?,
            player_idx: u8_at(b, TELEMETRY + off::T_PLAYER_VEHICLE_IDX)?,
            player_has_vehicle: u8_at(b, TELEMETRY + off::T_PLAYER_HAS_VEHICLE)? != 0,
        })
    }

    /// Deslocamento do `telemInfo` do piloto, se o índice é válido.
    pub fn player_slot(&self) -> Option<usize> {
        let i = usize::from(self.player_idx);
        (self.player_has_vehicle && i < MAX_VEHICLES && i < usize::from(self.active_vehicles))
            .then(|| TELEM_INFO + i * TELEM_INFO_SIZE)
    }
}

/// `ScoringInfoV01`: a sessão.
#[derive(Debug, Clone, PartialEq)]
pub struct ScoringInfo {
    pub track_name: String,
    /// rF2: 0 dia de testes, 1–4 treinos, 5–8 qualificação, 9 warm-up, 10–13 corrida.
    pub session: i32,
    pub current_et: f64,
    pub max_laps: i32,
    /// Comprimento da pista (m).
    pub track_length_m: f64,
    pub num_vehicles: usize,
    pub game_phase: u8,
    /// Em pista (fora do monitor/garagem).
    pub in_realtime: bool,
    /// Chuva, 0–1.
    pub raining: f64,
    pub ambient_temp: f64,
    pub track_temp: f64,
    /// rF2: 0 offline; 1 servidor, 2 cliente, 3 servidor e cliente.
    pub game_mode: u8,
    /// Água média no traçado, 0–1.
    pub avg_path_wetness: f64,
}

impl ScoringInfo {
    pub fn parse(b: &[u8]) -> Option<Self> {
        let at = |o: usize| SCORING_INFO + o;
        let num = i32_at(b, at(off::SI_NUM_VEHICLES))?;
        Some(Self {
            track_name: text_at(b, at(off::SI_TRACK_NAME), 64)?,
            session: i32_at(b, at(off::SI_SESSION))?,
            current_et: finite_at(b, at(off::SI_CURRENT_ET), MAX_TIME_S)?,
            max_laps: i32_at(b, at(off::SI_MAX_LAPS))?,
            track_length_m: finite_at(b, at(off::SI_LAP_DIST), MAX_TRACK_LENGTH_M)
                .filter(|&l| l >= 0.0)?,
            num_vehicles: usize::try_from(num).ok().filter(|&n| n <= MAX_VEHICLES)?,
            game_phase: u8_at(b, at(off::SI_GAME_PHASE))?,
            in_realtime: u8_at(b, at(off::SI_IN_REALTIME))? != 0,
            raining: finite_at(b, at(off::SI_RAINING), 10.0)?,
            ambient_temp: finite_at(b, at(off::SI_AMBIENT_TEMP), 1000.0)?,
            track_temp: finite_at(b, at(off::SI_TRACK_TEMP), 1000.0)?,
            game_mode: u8_at(b, at(off::SI_GAME_MODE))?,
            avg_path_wetness: finite_at(b, at(off::SI_AVG_PATH_WETNESS), 10.0)?,
        })
    }
}

/// `VehicleScoringInfoV01`: um carro na classificação.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleScoring {
    pub id: i32,
    /// Voltas completas.
    pub total_laps: i16,
    pub finish_status: i8,
    /// Distância na volta (m); pode ser negativa antes da meta na 1.ª volta.
    pub lap_dist: f64,
    /// Última volta (s); `<= 0` sem volta.
    pub last_lap_time: f64,
    pub num_pitstops: i16,
    pub is_player: bool,
    pub in_pits: bool,
    pub place: u8,
    pub pit_state: u8,
    pub count_lap_flag: u8,
}

impl VehicleScoring {
    /// O carro `i` (0..104) da memória inteira `b`.
    pub fn parse(b: &[u8], i: usize) -> Option<Self> {
        if i >= MAX_VEHICLES {
            return None;
        }
        let base = VEHICLE_SCORING + i * VEHICLE_SCORING_SIZE;
        let at = |o: usize| base + o;
        Some(Self {
            id: i32_at(b, at(off::VS_ID))?,
            total_laps: i16_at(b, at(off::VS_TOTAL_LAPS))?,
            finish_status: i8_at(b, at(off::VS_FINISH_STATUS))?,
            lap_dist: finite_at(b, at(off::VS_LAP_DIST), MAX_TRACK_LENGTH_M)?,
            last_lap_time: finite_at(b, at(off::VS_LAST_LAP_TIME), MAX_TIME_S)?,
            num_pitstops: i16_at(b, at(off::VS_NUM_PITSTOPS))?,
            is_player: u8_at(b, at(off::VS_IS_PLAYER))? != 0,
            in_pits: u8_at(b, at(off::VS_IN_PITS))? != 0,
            place: u8_at(b, at(off::VS_PLACE))?,
            pit_state: u8_at(b, at(off::VS_PIT_STATE))?,
            count_lap_flag: u8_at(b, at(off::VS_COUNT_LAP_FLAG))?,
        })
    }
}

/// `TelemInfoV01`: a telemetria de um carro (aqui só a do piloto).
#[derive(Debug, Clone, PartialEq)]
pub struct TelemInfo {
    pub id: i32,
    /// Tempo da sessão (s). Assume-se o mesmo relógio que `ScoringInfo::current_et` (no rF2
    /// é; ⚠️ a confirmar no LMU): a distância entre pontuações depende disso.
    pub elapsed_time: f64,
    pub lap_start_et: f64,
    pub track_name: String,
    /// Posição no mundo (m).
    pub pos: [f64; 3],
    /// Velocidade no referencial do carro (m/s).
    pub local_vel: [f64; 3],
    /// -1 marcha atrás, 0 ponto morto, 1.. à frente.
    pub gear: i32,
    pub engine_rpm: f64,
    /// Pedais do piloto, 0–1 (antes das ajudas).
    pub throttle: f64,
    pub brake: f64,
    /// Volante, -1–1 (⚠️ sinal a confirmar no jogo).
    pub steering: f64,
    /// Desde o LMU 1.3.
    pub lap_invalidated: bool,
    /// Modelo do carro (desde o LMU 1.3; vazio antes).
    pub vehicle_model: String,
}

impl TelemInfo {
    /// A telemetria que começa em `slot` (ver [`TelemetryHeader::player_slot`]).
    pub fn parse(b: &[u8], slot: usize) -> Option<Self> {
        let at = |o: usize| slot + o;
        if slot.checked_add(TELEM_INFO_SIZE)? > b.len() {
            return None;
        }
        Some(Self {
            id: i32_at(b, at(off::TI_ID))?,
            elapsed_time: finite_at(b, at(off::TI_ELAPSED_TIME), MAX_TIME_S)?,
            lap_start_et: finite_at(b, at(off::TI_LAP_START_ET), MAX_TIME_S)?,
            track_name: text_at(b, at(off::TI_TRACK_NAME), 64)?,
            pos: vec3_at(b, at(off::TI_POS), 1.0e6)?,
            local_vel: vec3_at(b, at(off::TI_LOCAL_VEL), 1000.0)?,
            gear: i32_at(b, at(off::TI_GEAR)).filter(|g| (-1..=20).contains(g))?,
            engine_rpm: finite_at(b, at(off::TI_ENGINE_RPM), 100_000.0)?,
            throttle: finite_at(b, at(off::TI_UNFILTERED_THROTTLE), 10.0)?,
            brake: finite_at(b, at(off::TI_UNFILTERED_BRAKE), 10.0)?,
            steering: finite_at(b, at(off::TI_UNFILTERED_STEERING), 10.0)?,
            lap_invalidated: u8_at(b, at(off::TI_LAP_INVALIDATED))? != 0,
            // Antes do 1.3 são bytes de reserva (a zero): texto vazio.
            vehicle_model: text_at(b, at(off::TI_VEHICLE_MODEL), 30).unwrap_or_default(),
        })
    }

    /// Velocidade (km/h).
    pub fn speed_kmh(&self) -> f64 {
        let [x, y, z] = self.local_vel;
        (x * x + y * y + z * z).sqrt() * 3.6
    }
}

/// Uma amostra completa: a sessão, o carro do piloto na classificação e a telemetria dele.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub game_version: i32,
    pub scoring: ScoringInfo,
    pub player: VehicleScoring,
    pub telem: TelemInfo,
}

/// Porque não há amostra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSample {
    /// O jogo está aberto mas sem carro do piloto em pista (menu, a carregar).
    Waiting,
    /// Os bytes não seguem o formato que conhecemos (outra versão do jogo).
    Unsupported,
    /// A pontuação e a telemetria não falam do mesmo carro ou da mesma pista. Pode ser um
    /// instante de transição (o jogo escreve-as em momentos diferentes) ou outra versão: quem
    /// chama só desiste se durar.
    Mismatch,
}

impl Sample {
    /// Lê e valida uma amostra de `b` (a memória inteira, ou uma cópia com os mesmos
    /// deslocamentos). Nunca entra em pânico.
    pub fn parse(b: &[u8]) -> Result<Self, NoSample> {
        if b.len() < LAYOUT_SIZE {
            return Err(NoSample::Unsupported);
        }
        let game_version =
            i32_at(b, GENERIC + off::GEN_GAME_VERSION).ok_or(NoSample::Unsupported)?;
        let header = TelemetryHeader::parse(b).ok_or(NoSample::Unsupported)?;
        if usize::from(header.active_vehicles) > MAX_VEHICLES {
            return Err(NoSample::Unsupported);
        }
        let scoring = ScoringInfo::parse(b).ok_or(NoSample::Unsupported)?;
        let Some(slot) = header.player_slot() else {
            return Err(NoSample::Waiting);
        };
        if scoring.num_vehicles == 0 {
            return Err(NoSample::Waiting);
        }
        let telem = TelemInfo::parse(b, slot).ok_or(NoSample::Unsupported)?;
        // O piloto na classificação: o carro marcado como do piloto, com o mesmo id.
        let mut player = None;
        for i in 0..scoring.num_vehicles {
            let v = VehicleScoring::parse(b, i).ok_or(NoSample::Unsupported)?;
            if v.is_player {
                if player.is_some() {
                    // Dois carros do piloto: não é o formato que conhecemos (ou transição).
                    return Err(NoSample::Mismatch);
                }
                player = Some(v);
            }
        }
        let Some(player) = player else {
            // A telemetria diz que o piloto tem carro, mas nenhum carro da classificação é
            // dele: transição, ou um formato que não conhecemos (ex.: `vehScoringInfo` noutro
            // sítio). Conta como desacordo, para não ficar "à espera" para sempre.
            return Err(NoSample::Mismatch);
        };
        if player.id != telem.id
            || telem.track_name.is_empty()
            || telem.track_name != scoring.track_name
        {
            return Err(NoSample::Mismatch);
        }
        Ok(Self {
            game_version,
            scoring,
            player,
            telem,
        })
    }
}

/// Id do jogo para a cloud (pista ou carro): só letras e algarismos ASCII, `_` e `-`.
pub fn game_id(s: &str) -> Option<String> {
    let id: String = s
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .map(|c| if c == ' ' { '_' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(40)
        .collect();
    let id = id.trim_matches('_').to_string();
    (!id.is_empty()).then_some(id)
}

#[cfg(test)]
pub(crate) mod test_offsets {
    pub use super::off::*;
}
