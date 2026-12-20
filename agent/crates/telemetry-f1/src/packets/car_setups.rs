//! Pacote 5 — Car Setups (o setup de cada carro; nos jogos online só o do próprio).
//!
//! Campos e ordem da especificação oficial da EA (*Data Output from F1 25: 2026 Season Pack*
//! v1.2, "Car Setups Packet"): 1233 bytes.

use crate::{Header, MAX_CARS, ParseError, reader::Reader};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CarSetup {
    pub front_wing: u8,
    pub rear_wing: u8,
    /// Diferencial em aceleração (%).
    pub on_throttle: u8,
    /// Diferencial sem acelerar (%).
    pub off_throttle: u8,
    pub front_camber: f32,
    pub rear_camber: f32,
    pub front_toe: f32,
    pub rear_toe: f32,
    pub front_suspension: u8,
    pub rear_suspension: u8,
    pub front_anti_roll_bar: u8,
    pub rear_anti_roll_bar: u8,
    pub front_suspension_height: u8,
    pub rear_suspension_height: u8,
    /// Pressão dos travões (%).
    pub brake_pressure: u8,
    /// Repartição da travagem (% à frente).
    pub brake_bias: u8,
    /// Travão-motor (%).
    pub engine_braking: u8,
    /// Pressões dos pneus (PSI): traseira esquerda, traseira direita, dianteira esquerda,
    /// dianteira direita (a ordem do jogo).
    pub tyre_pressure_psi: [f32; 4],
    pub ballast: u8,
    pub fuel_load: f32,
}

impl CarSetup {
    /// Um setup a sério: os carros sem dados (lugares vazios, ou os outros carros online)
    /// chegam a zeros.
    pub fn is_set(&self) -> bool {
        self.front_wing != 0 || self.rear_wing != 0 || self.brake_bias != 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketCarSetups {
    pub header: Header,
    pub cars: [CarSetup; MAX_CARS],
    /// Asa da frente depois da próxima paragem (só o jogador).
    pub next_front_wing: f32,
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketCarSetups, ParseError> {
    let mut cars = [CarSetup::default(); MAX_CARS];
    for c in cars.iter_mut() {
        c.front_wing = r.u8()?;
        c.rear_wing = r.u8()?;
        c.on_throttle = r.u8()?;
        c.off_throttle = r.u8()?;
        c.front_camber = r.f32()?;
        c.rear_camber = r.f32()?;
        c.front_toe = r.f32()?;
        c.rear_toe = r.f32()?;
        c.front_suspension = r.u8()?;
        c.rear_suspension = r.u8()?;
        c.front_anti_roll_bar = r.u8()?;
        c.rear_anti_roll_bar = r.u8()?;
        c.front_suspension_height = r.u8()?;
        c.rear_suspension_height = r.u8()?;
        c.brake_pressure = r.u8()?;
        c.brake_bias = r.u8()?;
        c.engine_braking = r.u8()?;
        for p in c.tyre_pressure_psi.iter_mut() {
            *p = r.f32()?;
        }
        c.ballast = r.u8()?;
        c.fuel_load = r.f32()?;
    }
    let next_front_wing = r.f32()?;
    Ok(PacketCarSetups {
        header,
        cars,
        next_front_wing,
    })
}

#[cfg(test)]
mod tests {
    use crate::{Packet, PacketId, parse, testutil::Writer};

    #[test]
    fn parses_the_player_setup() {
        let mut w = Writer::default();
        w.header(PacketId::CarSetups as u8, 0);
        for i in 0..24u8 {
            w.u8(30 + i).u8(25).u8(60).u8(55);
            w.f32(-3.5).f32(-2.0).f32(0.05).f32(0.2);
            w.u8(21)
                .u8(10)
                .u8(15)
                .u8(8)
                .u8(30)
                .u8(60)
                .u8(95)
                .u8(56)
                .u8(80);
            w.f32(22.5).f32(22.5).f32(25.0).f32(25.0);
            w.u8(0).f32(10.0);
        }
        w.f32(31.0);
        assert_eq!(w.len(), 1233);
        let Packet::CarSetups(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        let s = p.cars[0];
        assert_eq!(
            (s.front_wing, s.rear_wing, s.on_throttle, s.off_throttle),
            (30, 25, 60, 55)
        );
        assert_eq!((s.front_camber, s.rear_toe), (-3.5, 0.2));
        assert_eq!(
            (s.brake_pressure, s.brake_bias, s.engine_braking),
            (95, 56, 80)
        );
        assert_eq!(s.tyre_pressure_psi, [22.5, 22.5, 25.0, 25.0]);
        assert_eq!(s.fuel_load, 10.0);
        assert!(s.is_set());
        assert_eq!(p.cars[23].front_wing, 53);
        assert_eq!(p.next_front_wing, 31.0);
    }
}
