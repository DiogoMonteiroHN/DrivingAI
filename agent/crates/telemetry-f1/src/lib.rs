//! Leitura da telemetria UDP dos jogos EA SPORTS F1.
//!
//! Formato suportado: **F1 25 — 2026 Season Pack** (`m_packetFormat = 2026`), segundo a
//! especificação oficial da EA "Data Output from F1 25 2026 Season Pack" (v1.2).
//!
//! Regras de segurança: cada pacote é validado (formato, ID e **tamanho exato**) antes de ser
//! lido; dados malformados devolvem um erro e nunca fazem a aplicação falhar.
//!
//! **Atenção a quem usa estes tipos:** os valores vêm da rede e não são validados aqui.
//! Floats podem ser NaN ou infinitos e índices de carro podem ser 255 ou ≥ 24 — valida-os
//! antes de usar (ver [`Header::player_index`]).

pub mod packets;
mod reader;

pub use packets::{
    ambiente::{Ambiente, Piso},
    car_damage::{CarDamage, PacketCarDamage},
    car_setups::{CarSetup, PacketCarSetups},
    car_status::{CarStatus, PacketCarStatus},
    car_telemetry::{CarTelemetry, PacketCarTelemetry},
    car_telemetry_2::{CarTelemetry2, PacketCarTelemetry2},
    event::{Event, PacketEvent, buttons},
    final_classification::{FinalClassification, PacketFinalClassification},
    lap_data::{LapData, PacketLapData},
    lap_positions::{POSITIONS_LAPS, PacketLapPositions},
    motion::{CarMotion, PacketMotion},
    participants::{AiDriver, PacketParticipants, Participant},
    session::{AeroZone, Formula, MarshalZone, PacketSession, SessionKind, WeatherForecast},
    session_history::{
        LapHistory, MAX_HISTORY_LAPS, MAX_HISTORY_STINTS, PacketSessionHistory, TyreStint,
    },
};

/// Porta UDP por defeito onde o jogo envia a telemetria.
pub const DEFAULT_UDP_PORT: u16 = 20777;

/// Valor de `m_packetFormat` do 2026 Season Pack.
pub const PACKET_FORMAT_2026: u16 = 2026;

/// Número de carros nos arrays do formato 2026.
pub const MAX_CARS: usize = 24;

/// Tamanho do cabeçalho comum (bytes).
pub const HEADER_SIZE: usize = 29;

/// Erros de leitura. Todos são recuperáveis: o pacote é ignorado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    /// O buffer acabou antes do fim de um campo.
    Truncated,
    /// Formato UDP que não suportamos (ex.: 2025). O jogo deve estar em "2026".
    UnsupportedFormat(u16),
    /// ID de pacote desconhecido.
    UnknownPacketId(u8),
    /// O tamanho do datagrama não corresponde ao da especificação.
    WrongSize {
        packet_id: u8,
        expected: usize,
        got: usize,
    },
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => write!(f, "pacote truncado"),
            Self::UnsupportedFormat(v) => {
                write!(
                    f,
                    "formato UDP {v} não suportado (escolhe 2026 nas definições do jogo)"
                )
            }
            Self::UnknownPacketId(id) => write!(f, "ID de pacote desconhecido: {id}"),
            Self::WrongSize {
                packet_id,
                expected,
                got,
            } => {
                write!(f, "pacote {packet_id}: tamanho {got}, esperado {expected}")
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// IDs dos pacotes (secção "Packet IDs" da especificação).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PacketId {
    Motion = 0,
    Session = 1,
    LapData = 2,
    Event = 3,
    Participants = 4,
    CarSetups = 5,
    CarTelemetry = 6,
    CarStatus = 7,
    FinalClassification = 8,
    LobbyInfo = 9,
    CarDamage = 10,
    SessionHistory = 11,
    TyreSets = 12,
    MotionEx = 13,
    TimeTrial = 14,
    LapPositions = 15,
    CarTelemetry2 = 16,
}

impl PacketId {
    pub fn from_u8(v: u8) -> Option<Self> {
        use PacketId::*;
        Some(match v {
            0 => Motion,
            1 => Session,
            2 => LapData,
            3 => Event,
            4 => Participants,
            5 => CarSetups,
            6 => CarTelemetry,
            7 => CarStatus,
            8 => FinalClassification,
            9 => LobbyInfo,
            10 => CarDamage,
            11 => SessionHistory,
            12 => TyreSets,
            13 => MotionEx,
            14 => TimeTrial,
            15 => LapPositions,
            16 => CarTelemetry2,
            _ => return None,
        })
    }

    /// Tamanho exato do pacote no formato 2026, quando a especificação o indica e já o lemos.
    pub fn expected_size(self) -> Option<usize> {
        match self {
            PacketId::Motion => Some(1325),
            PacketId::Session => Some(926),
            PacketId::LapData => Some(1399),
            PacketId::Event => Some(45),
            PacketId::Participants => Some(1470),
            PacketId::CarTelemetry => Some(1448),
            PacketId::CarSetups => Some(1233),
            PacketId::CarStatus => Some(1445),
            PacketId::FinalClassification => Some(1134),
            PacketId::CarDamage => Some(1133),
            PacketId::SessionHistory => Some(1460),
            PacketId::LapPositions => Some(1231),
            PacketId::CarTelemetry2 => Some(269),
            PacketId::LobbyInfo | PacketId::TyreSets | PacketId::MotionEx | PacketId::TimeTrial => {
                None
            }
        }
    }
}

/// Cabeçalho comum a todos os pacotes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Header {
    pub packet_format: u16,
    pub game_year: u8,
    pub game_major_version: u8,
    pub game_minor_version: u8,
    pub packet_version: u8,
    pub packet_id: u8,
    pub session_uid: u64,
    pub session_time: f32,
    pub frame_identifier: u32,
    pub overall_frame_identifier: u32,
    pub player_car_index: u8,
    pub secondary_player_car_index: u8,
}

impl Header {
    pub(crate) fn read(r: &mut reader::Reader<'_>) -> Result<Self, ParseError> {
        Ok(Self {
            packet_format: r.u16()?,
            game_year: r.u8()?,
            game_major_version: r.u8()?,
            game_minor_version: r.u8()?,
            packet_version: r.u8()?,
            packet_id: r.u8()?,
            session_uid: r.u64()?,
            session_time: r.f32()?,
            frame_identifier: r.u32()?,
            overall_frame_identifier: r.u32()?,
            player_car_index: r.u8()?,
            secondary_player_car_index: r.u8()?,
        })
    }

    /// Índice do carro do jogador, validado contra o tamanho dos arrays.
    pub fn player_index(&self) -> Option<usize> {
        let i = self.player_car_index as usize;
        (i < MAX_CARS).then_some(i)
    }
}

/// Um pacote já lido. Os tipos que ainda não lemos chegam como `Other`.
#[derive(Debug, Clone, PartialEq)]
pub enum Packet {
    Motion(Box<PacketMotion>),
    Session(Box<PacketSession>),
    LapData(Box<PacketLapData>),
    Event(PacketEvent),
    Participants(Box<PacketParticipants>),
    CarTelemetry(Box<PacketCarTelemetry>),
    CarSetups(Box<PacketCarSetups>),
    CarStatus(Box<PacketCarStatus>),
    FinalClassification(Box<PacketFinalClassification>),
    CarDamage(Box<PacketCarDamage>),
    SessionHistory(Box<PacketSessionHistory>),
    LapPositions(Box<PacketLapPositions>),
    CarTelemetry2(Box<PacketCarTelemetry2>),
    /// Condições da pista de outro jogo (nunca vem do F1 25: ver [`Ambiente`]).
    Ambiente(Ambiente),
    Other {
        header: Header,
        id: PacketId,
    },
}

impl Packet {
    /// O cabeçalho do pacote (as condições de outro jogo não o têm).
    pub fn header(&self) -> Option<&Header> {
        Some(match self {
            Packet::Motion(p) => &p.header,
            Packet::Session(p) => &p.header,
            Packet::LapData(p) => &p.header,
            Packet::Event(p) => &p.header,
            Packet::Participants(p) => &p.header,
            Packet::CarTelemetry(p) => &p.header,
            Packet::CarSetups(p) => &p.header,
            Packet::CarStatus(p) => &p.header,
            Packet::FinalClassification(p) => &p.header,
            Packet::CarDamage(p) => &p.header,
            Packet::SessionHistory(p) => &p.header,
            Packet::LapPositions(p) => &p.header,
            Packet::CarTelemetry2(p) => &p.header,
            Packet::Other { header, .. } => header,
            Packet::Ambiente(_) => return None,
        })
    }
}

/// Lê o cabeçalho de um datagrama sem ler o resto.
pub fn parse_header(buf: &[u8]) -> Result<Header, ParseError> {
    Header::read(&mut reader::Reader::new(buf))
}

/// Lê um datagrama UDP completo.
pub fn parse(buf: &[u8]) -> Result<Packet, ParseError> {
    let header = parse_header(buf)?;
    if header.packet_format != PACKET_FORMAT_2026 {
        return Err(ParseError::UnsupportedFormat(header.packet_format));
    }
    let id =
        PacketId::from_u8(header.packet_id).ok_or(ParseError::UnknownPacketId(header.packet_id))?;
    if let Some(expected) = id.expected_size()
        && buf.len() != expected
    {
        return Err(ParseError::WrongSize {
            packet_id: header.packet_id,
            expected,
            got: buf.len(),
        });
    }
    let mut r = reader::Reader::new(buf);
    r.skip(HEADER_SIZE)?;
    Ok(match id {
        PacketId::Motion => Packet::Motion(Box::new(packets::motion::read(header, &mut r)?)),
        PacketId::Session => Packet::Session(Box::new(packets::session::read(header, &mut r)?)),
        PacketId::LapData => Packet::LapData(Box::new(packets::lap_data::read(header, &mut r)?)),
        PacketId::Event => Packet::Event(packets::event::read(header, &mut r)?),
        PacketId::Participants => {
            Packet::Participants(Box::new(packets::participants::read(header, &mut r)?))
        }
        PacketId::CarTelemetry => {
            Packet::CarTelemetry(Box::new(packets::car_telemetry::read(header, &mut r)?))
        }
        PacketId::CarSetups => {
            Packet::CarSetups(Box::new(packets::car_setups::read(header, &mut r)?))
        }
        PacketId::CarStatus => {
            Packet::CarStatus(Box::new(packets::car_status::read(header, &mut r)?))
        }
        PacketId::CarDamage => {
            Packet::CarDamage(Box::new(packets::car_damage::read(header, &mut r)?))
        }
        PacketId::FinalClassification => Packet::FinalClassification(Box::new(
            packets::final_classification::read(header, &mut r)?,
        )),
        PacketId::SessionHistory => {
            Packet::SessionHistory(Box::new(packets::session_history::read(header, &mut r)?))
        }
        PacketId::LapPositions => {
            Packet::LapPositions(Box::new(packets::lap_positions::read(header, &mut r)?))
        }
        PacketId::CarTelemetry2 => {
            Packet::CarTelemetry2(Box::new(packets::car_telemetry_2::read(header, &mut r)?))
        }
        other => Packet::Other { header, id: other },
    })
}

#[cfg(test)]
pub(crate) mod testutil;

#[cfg(test)]
mod tests {
    use super::*;
    use testutil::Writer;

    #[test]
    fn default_port_matches_game_default() {
        assert_eq!(DEFAULT_UDP_PORT, 20777);
    }

    #[test]
    fn header_is_29_bytes_and_reads_fields() {
        let mut w = Writer::default();
        w.header(PacketId::Event as u8, 7);
        assert_eq!(w.len(), HEADER_SIZE);
        let h = parse_header(w.bytes()).unwrap();
        assert_eq!(h.packet_format, 2026);
        assert_eq!(h.game_year, 25);
        assert_eq!(h.session_uid, 0xDEAD_BEEF);
        assert_eq!(h.player_car_index, 7);
        assert_eq!(h.player_index(), Some(7));
    }

    #[test]
    fn rejects_2025_format() {
        let mut w = Writer::default();
        w.header(PacketId::Event as u8, 0);
        let mut b = w.into_bytes();
        b[0..2].copy_from_slice(&2025u16.to_le_bytes());
        b.resize(45, 0);
        assert_eq!(parse(&b), Err(ParseError::UnsupportedFormat(2025)));
    }

    #[test]
    fn rejects_unknown_id_and_wrong_size() {
        let mut w = Writer::default();
        w.header(99, 0);
        assert_eq!(parse(w.bytes()), Err(ParseError::UnknownPacketId(99)));
        let mut w = Writer::default();
        w.header(PacketId::Event as u8, 0);
        assert_eq!(
            parse(w.bytes()),
            Err(ParseError::WrongSize {
                packet_id: 3,
                expected: 45,
                got: 29
            })
        );
    }

    #[test]
    fn invalid_player_index_is_none() {
        let mut w = Writer::default();
        w.header(0, 255);
        assert_eq!(parse_header(w.bytes()).unwrap().player_index(), None);
    }

    #[test]
    fn garbage_never_panics() {
        // Corpo aleatório para TODOS os IDs, com o tamanho exato e com tamanhos errados:
        // só erros ou valores, nunca pânico.
        let mut seed: u32 = 12345;
        let mut rand = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as u8
        };
        for id in 0..=17u8 {
            let exact = PacketId::from_u8(id).and_then(PacketId::expected_size);
            let lens = [
                0,
                1,
                7,
                28,
                29,
                30,
                45,
                926,
                1325,
                1399,
                1448,
                exact.unwrap_or(64),
            ];
            for len in lens {
                for _ in 0..20 {
                    let mut b: Vec<u8> = (0..len).map(|_| rand()).collect();
                    if len >= 7 {
                        b[0..2].copy_from_slice(&2026u16.to_le_bytes());
                        b[6] = id;
                    }
                    let _ = parse(&b);
                }
            }
        }
    }

    #[test]
    fn other_packets_are_passed_through() {
        let mut w = Writer::default();
        w.header(PacketId::TyreSets as u8, 0);
        match parse(w.bytes()).unwrap() {
            Packet::Other { id, .. } => assert_eq!(id, PacketId::TyreSets),
            p => panic!("esperado Other, veio {p:?}"),
        }
    }
}
