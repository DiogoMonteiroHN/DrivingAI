//! Pacote 6 — Car Telemetry (velocidade, pedais, volante, mudança, pneus, travões).

use crate::{Header, MAX_CARS, ParseError, reader::Reader};

/// Ordem das rodas nos arrays de 4: traseira esquerda, traseira direita, dianteira esquerda,
/// dianteira direita (convenção dos jogos F1 da EA).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CarTelemetry {
    pub speed_kmh: u16,
    /// 0.0 a 1.0
    pub throttle: f32,
    /// -1.0 (esquerda) a 1.0 (direita)
    pub steer: f32,
    /// 0.0 a 1.0 (posição do pedal; o jogo não dá a pressão)
    pub brake: f32,
    pub clutch: u8,
    /// 1-8, 0 = ponto morto, -1 = marcha-atrás
    pub gear: i8,
    pub engine_rpm: u16,
    pub drs: bool,
    pub rev_lights_percent: u8,
    pub rev_lights_bits: u16,
    pub brakes_temperature: [u16; 4],
    pub tyres_surface_temperature: [u8; 4],
    pub tyres_inner_temperature: [u8; 4],
    pub engine_temperature: u8,
    pub tyres_pressure_psi: [f32; 4],
    pub surface_type: [u8; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketCarTelemetry {
    pub header: Header,
    pub cars: [CarTelemetry; MAX_CARS],
    /// 255 = MFD fechado
    pub mfd_panel_index: u8,
    pub mfd_panel_index_secondary: u8,
    /// Mudança sugerida (1-8), 0 = nenhuma
    pub suggested_gear: i8,
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketCarTelemetry, ParseError> {
    let mut cars = [CarTelemetry::default(); MAX_CARS];
    for c in cars.iter_mut() {
        c.speed_kmh = r.u16()?;
        c.throttle = r.f32()?;
        c.steer = r.f32()?;
        c.brake = r.f32()?;
        c.clutch = r.u8()?;
        c.gear = r.i8()?;
        c.engine_rpm = r.u16()?;
        c.drs = r.u8()? != 0;
        c.rev_lights_percent = r.u8()?;
        c.rev_lights_bits = r.u16()?;
        for t in c.brakes_temperature.iter_mut() {
            *t = r.u16()?;
        }
        for t in c.tyres_surface_temperature.iter_mut() {
            *t = r.u8()?;
        }
        for t in c.tyres_inner_temperature.iter_mut() {
            *t = r.u8()?;
        }
        c.engine_temperature = r.u8()?;
        for p in c.tyres_pressure_psi.iter_mut() {
            *p = r.f32()?;
        }
        for s in c.surface_type.iter_mut() {
            *s = r.u8()?;
        }
    }
    Ok(PacketCarTelemetry {
        header,
        cars,
        mfd_panel_index: r.u8()?,
        mfd_panel_index_secondary: r.u8()?,
        suggested_gear: r.i8()?,
    })
}

#[cfg(test)]
mod tests {
    use crate::{Packet, PacketId, parse, testutil::Writer};

    #[test]
    fn parses_full_packet() {
        let mut w = Writer::default();
        w.header(PacketId::CarTelemetry as u8, 0);
        for i in 0..24u16 {
            w.u16(200 + i)
                .f32(0.75)
                .f32(-0.25)
                .f32(0.0)
                .u8(0)
                .i8(6)
                .u16(11000);
            w.u8(1).u8(80).u16(0x7fff);
            for b in [500, 510, 620, 630] {
                w.u16(b);
            }
            for t in [95, 96, 90, 91] {
                w.u8(t);
            }
            for t in [100, 101, 98, 99] {
                w.u8(t);
            }
            w.u8(110);
            for p in [22.5, 22.5, 24.0, 24.0] {
                w.f32(p);
            }
            w.u8(0).u8(0).u8(0).u8(0);
        }
        w.u8(255).u8(255).i8(7);
        assert_eq!(w.len(), 1448);
        let Packet::CarTelemetry(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        let c = p.cars[5];
        assert_eq!(c.speed_kmh, 205);
        assert_eq!(c.throttle, 0.75);
        assert_eq!(c.gear, 6);
        assert!(c.drs);
        assert_eq!(c.brakes_temperature, [500, 510, 620, 630]);
        assert_eq!(c.tyres_pressure_psi[2], 24.0);
        assert_eq!(c.engine_temperature, 110);
        assert_eq!(p.suggested_gear, 7);
        assert_eq!(p.mfd_panel_index, 255);
    }
}
