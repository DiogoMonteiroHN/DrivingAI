//! Pacote 0 — Motion (posição e forças G de todos os carros).

use crate::{Header, MAX_CARS, ParseError, reader::Reader};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CarMotion {
    pub world_position: [f32; 3],
    pub world_velocity: [f32; 3],
    /// Direção para a frente, normalizada (-1..1).
    pub forward_dir: [f32; 3],
    /// Direção para a direita, normalizada (-1..1).
    pub right_dir: [f32; 3],
    /// Força G lateral (já dividida por 1000).
    pub g_lateral: f32,
    pub g_longitudinal: f32,
    pub g_vertical: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketMotion {
    pub header: Header,
    pub cars: [CarMotion; MAX_CARS],
}

fn norm(v: i16) -> f32 {
    f32::from(v) / 32767.0
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketMotion, ParseError> {
    let mut cars = [CarMotion::default(); MAX_CARS];
    for c in cars.iter_mut() {
        c.world_position = [r.f32()?, r.f32()?, r.f32()?];
        c.world_velocity = [r.f32()?, r.f32()?, r.f32()?];
        c.forward_dir = [norm(r.i16()?), norm(r.i16()?), norm(r.i16()?)];
        c.right_dir = [norm(r.i16()?), norm(r.i16()?), norm(r.i16()?)];
        c.g_lateral = f32::from(r.i16()?) / 1000.0;
        c.g_longitudinal = f32::from(r.i16()?) / 1000.0;
        c.g_vertical = f32::from(r.i16()?) / 1000.0;
        c.yaw = r.f32()?;
        c.pitch = r.f32()?;
        c.roll = r.f32()?;
    }
    Ok(PacketMotion { header, cars })
}

#[cfg(test)]
mod tests {
    use crate::{Packet, PacketId, parse, testutil::Writer};

    #[test]
    fn parses_full_packet() {
        let mut w = Writer::default();
        w.header(PacketId::Motion as u8, 3);
        for i in 0..24 {
            w.f32(i as f32).f32(2.0).f32(3.0).f32(4.0).f32(5.0).f32(6.0);
            w.i16(32767).i16(0).i16(-32767).i16(0).i16(16384).i16(0);
            w.i16(1500).i16(-2500).i16(1000);
            w.f32(0.1).f32(0.2).f32(0.3);
        }
        assert_eq!(w.len(), 1325);
        let Packet::Motion(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        let c = p.cars[3];
        assert_eq!(c.world_position, [3.0, 2.0, 3.0]);
        assert_eq!(c.forward_dir[0], 1.0);
        assert_eq!(c.forward_dir[2], -1.0);
        assert!((c.g_lateral - 1.5).abs() < 1e-6);
        assert!((c.g_longitudinal + 2.5).abs() < 1e-6);
    }
}
