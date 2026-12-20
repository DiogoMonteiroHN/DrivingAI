//! Pacote 3 — Event (eventos da sessão: botões, penalizações, colisões, Safety Car…).

use crate::{Header, ParseError, reader::Reader};

/// Bits do campo `buttonStatus` do evento `BUTN` (apêndice "Button flags").
pub mod buttons {
    /// Máscara da "UDP Action" `n` (1 a 12). Devolve `None` fora desse intervalo.
    pub const fn udp_action(n: u8) -> Option<u32> {
        if n >= 1 && n <= 12 {
            Some(0x0010_0000u32 << (n - 1))
        } else {
            None
        }
    }

    /// `true` se a UDP Action `n` está carregada.
    pub const fn is_udp_action_pressed(status: u32, n: u8) -> bool {
        match udp_action(n) {
            Some(mask) => status & mask != 0,
            None => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    SessionStarted,
    SessionEnded,
    FastestLap {
        vehicle_idx: u8,
        lap_time_s: f32,
    },
    Retirement {
        vehicle_idx: u8,
        reason: u8,
    },
    DrsEnabled,
    DrsDisabled {
        reason: u8,
    },
    TeamMateInPits {
        vehicle_idx: u8,
    },
    ChequeredFlag,
    RaceWinner {
        vehicle_idx: u8,
    },
    Penalty {
        penalty_type: u8,
        infringement_type: u8,
        vehicle_idx: u8,
        other_vehicle_idx: u8,
        time: u8,
        lap_num: u8,
        places_gained: u8,
    },
    SpeedTrap {
        vehicle_idx: u8,
        speed_kmh: f32,
    },
    StartLights {
        num_lights: u8,
    },
    LightsOut,
    DriveThroughServed {
        vehicle_idx: u8,
    },
    StopGoServed {
        vehicle_idx: u8,
        stop_time_s: f32,
    },
    Flashback {
        frame_identifier: u32,
        session_time: f32,
    },
    /// Botões carregados (ver [`buttons`]).
    Buttons {
        status: u32,
    },
    RedFlag,
    Overtake {
        overtaking_idx: u8,
        overtaken_idx: u8,
    },
    SafetyCar {
        safety_car_type: u8,
        event_type: u8,
    },
    Collision {
        vehicle1_idx: u8,
        vehicle2_idx: u8,
        severity: u8,
    },
    PartialModeEnabled {
        reason: u8,
    },
    PartialModeDisabled,
    OvertakeEnabled,
    OvertakeDisabled,
    /// Código que não conhecemos (guardado para registo).
    Unknown([u8; 4]),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PacketEvent {
    pub header: Header,
    pub event: Event,
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketEvent, ParseError> {
    let code = r.bytes4()?;
    let event = match &code {
        b"SSTA" => Event::SessionStarted,
        b"SEND" => Event::SessionEnded,
        b"FTLP" => Event::FastestLap {
            vehicle_idx: r.u8()?,
            lap_time_s: r.f32()?,
        },
        b"RTMT" => Event::Retirement {
            vehicle_idx: r.u8()?,
            reason: r.u8()?,
        },
        b"DRSE" => Event::DrsEnabled,
        b"DRSD" => Event::DrsDisabled { reason: r.u8()? },
        b"TMPT" => Event::TeamMateInPits {
            vehicle_idx: r.u8()?,
        },
        b"CHQF" => Event::ChequeredFlag,
        b"RCWN" => Event::RaceWinner {
            vehicle_idx: r.u8()?,
        },
        b"PENA" => Event::Penalty {
            penalty_type: r.u8()?,
            infringement_type: r.u8()?,
            vehicle_idx: r.u8()?,
            other_vehicle_idx: r.u8()?,
            time: r.u8()?,
            lap_num: r.u8()?,
            places_gained: r.u8()?,
        },
        b"SPTP" => Event::SpeedTrap {
            vehicle_idx: r.u8()?,
            speed_kmh: r.f32()?,
        },
        b"STLG" => Event::StartLights {
            num_lights: r.u8()?,
        },
        b"LGOT" => Event::LightsOut,
        b"DTSV" => Event::DriveThroughServed {
            vehicle_idx: r.u8()?,
        },
        b"SGSV" => Event::StopGoServed {
            vehicle_idx: r.u8()?,
            stop_time_s: r.f32()?,
        },
        b"FLBK" => Event::Flashback {
            frame_identifier: r.u32()?,
            session_time: r.f32()?,
        },
        b"BUTN" => Event::Buttons { status: r.u32()? },
        b"RDFL" => Event::RedFlag,
        b"OVTK" => Event::Overtake {
            overtaking_idx: r.u8()?,
            overtaken_idx: r.u8()?,
        },
        b"SCAR" => Event::SafetyCar {
            safety_car_type: r.u8()?,
            event_type: r.u8()?,
        },
        b"COLL" => Event::Collision {
            vehicle1_idx: r.u8()?,
            vehicle2_idx: r.u8()?,
            severity: r.u8()?,
        },
        b"PMEN" => Event::PartialModeEnabled { reason: r.u8()? },
        b"PMDI" => Event::PartialModeDisabled,
        b"OVEN" => Event::OvertakeEnabled,
        b"OVDI" => Event::OvertakeDisabled,
        _ => Event::Unknown(code),
    };
    Ok(PacketEvent { header, event })
}

#[cfg(test)]
mod tests {
    use super::buttons;
    use crate::{Event, Packet, PacketId, parse, testutil::Writer};

    fn event(code: &[u8; 4], body: impl FnOnce(&mut Writer)) -> Event {
        let mut w = Writer::default();
        w.header(PacketId::Event as u8, 0);
        for b in code {
            w.u8(*b);
        }
        body(&mut w);
        let pad = 45 - w.len();
        w.zeros(pad);
        let Packet::Event(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        p.event
    }

    #[test]
    fn udp_action_masks_match_spec() {
        assert_eq!(buttons::udp_action(1), Some(0x0010_0000));
        assert_eq!(buttons::udp_action(12), Some(0x8000_0000));
        assert_eq!(buttons::udp_action(0), None);
        assert_eq!(buttons::udp_action(13), None);
        assert!(buttons::is_udp_action_pressed(0x0020_0000, 2));
        assert!(!buttons::is_udp_action_pressed(0x0020_0000, 1));
    }

    #[test]
    fn button_event() {
        let e = event(b"BUTN", |w| {
            w.u32(0x0010_0001);
        });
        let Event::Buttons { status } = e else {
            panic!("{e:?}")
        };
        assert!(buttons::is_udp_action_pressed(status, 1));
    }

    #[test]
    fn penalty_event() {
        let e = event(b"PENA", |w| {
            w.u8(1).u8(7).u8(3).u8(255).u8(5).u8(12).u8(0);
        });
        assert_eq!(
            e,
            Event::Penalty {
                penalty_type: 1,
                infringement_type: 7,
                vehicle_idx: 3,
                other_vehicle_idx: 255,
                time: 5,
                lap_num: 12,
                places_gained: 0
            }
        );
    }

    #[test]
    fn collision_and_unknown() {
        let e = event(b"COLL", |w| {
            w.u8(1).u8(2).u8(2);
        });
        assert_eq!(
            e,
            Event::Collision {
                vehicle1_idx: 1,
                vehicle2_idx: 2,
                severity: 2
            }
        );
        assert_eq!(event(b"ZZZZ", |_| {}), Event::Unknown(*b"ZZZZ"));
    }

    #[test]
    fn speed_trap_is_largest_variant_and_fits() {
        let e = event(b"SPTP", |w| {
            w.u8(4).f32(331.2).u8(1).u8(1).u8(4).f32(331.2);
        });
        assert_eq!(
            e,
            Event::SpeedTrap {
                vehicle_idx: 4,
                speed_kmh: 331.2
            }
        );
    }
}
