//! Pacote 10 — Car Damage (desgaste e danos de cada carro).
//!
//! Campos e ordem da especificação oficial da EA (*Data Output from F1 25: 2026 Season Pack*
//! v1.2, "Car Damage Packet"): 1133 bytes (cabeçalho de 29 + 24 carros × 46). As rodas vêm
//! na ordem do jogo: traseira esquerda, traseira direita, dianteira esquerda, dianteira direita.

use crate::{Header, MAX_CARS, ParseError, reader::Reader};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CarDamage {
    /// Desgaste de cada pneu (%).
    pub tyres_wear: [f32; 4],
    /// Dano de cada pneu (%).
    pub tyres_damage: [u8; 4],
    pub brakes_damage: [u8; 4],
    pub tyre_blisters: [u8; 4],
    pub front_left_wing_damage: u8,
    pub front_right_wing_damage: u8,
    pub rear_wing_damage: u8,
    pub floor_damage: u8,
    pub diffuser_damage: u8,
    pub sidepod_damage: u8,
    pub drs_fault: bool,
    pub ers_fault: bool,
    pub gearbox_damage: u8,
    pub engine_damage: u8,
    pub engine_mguh_wear: u8,
    pub engine_es_wear: u8,
    pub engine_ce_wear: u8,
    pub engine_ice_wear: u8,
    pub engine_mguk_wear: u8,
    pub engine_tc_wear: u8,
    pub engine_blown: bool,
    pub engine_seized: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketCarDamage {
    pub header: Header,
    pub cars: [CarDamage; MAX_CARS],
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketCarDamage, ParseError> {
    let mut cars = [CarDamage::default(); MAX_CARS];
    for c in cars.iter_mut() {
        for v in c.tyres_wear.iter_mut() {
            *v = r.f32()?;
        }
        for v in c.tyres_damage.iter_mut() {
            *v = r.u8()?;
        }
        for v in c.brakes_damage.iter_mut() {
            *v = r.u8()?;
        }
        for v in c.tyre_blisters.iter_mut() {
            *v = r.u8()?;
        }
        c.front_left_wing_damage = r.u8()?;
        c.front_right_wing_damage = r.u8()?;
        c.rear_wing_damage = r.u8()?;
        c.floor_damage = r.u8()?;
        c.diffuser_damage = r.u8()?;
        c.sidepod_damage = r.u8()?;
        c.drs_fault = r.u8()? != 0;
        c.ers_fault = r.u8()? != 0;
        c.gearbox_damage = r.u8()?;
        c.engine_damage = r.u8()?;
        c.engine_mguh_wear = r.u8()?;
        c.engine_es_wear = r.u8()?;
        c.engine_ce_wear = r.u8()?;
        c.engine_ice_wear = r.u8()?;
        c.engine_mguk_wear = r.u8()?;
        c.engine_tc_wear = r.u8()?;
        c.engine_blown = r.u8()? != 0;
        c.engine_seized = r.u8()? != 0;
    }
    Ok(PacketCarDamage { header, cars })
}

#[cfg(test)]
mod tests {
    use super::CarDamage;
    use crate::{Packet, PacketId, parse, testutil::Writer};

    #[test]
    fn parses_every_field_in_order() {
        let mut w = Writer::default();
        w.header(PacketId::CarDamage as u8, 0);
        // Cada campo com um valor diferente: uma troca de campos vizinhos falha o teste.
        for i in 0..24u8 {
            w.f32(10.0).f32(11.0).f32(12.0 + f32::from(i)).f32(13.0);
            w.u8(1).u8(2).u8(3).u8(4);
            w.u8(5).u8(6).u8(7).u8(8);
            w.u8(9).u8(10).u8(11).u8(12);
            w.u8(25).u8(26).u8(27).u8(28).u8(29).u8(30).u8(0).u8(1);
            w.u8(31)
                .u8(32)
                .u8(33)
                .u8(34)
                .u8(35)
                .u8(36)
                .u8(37)
                .u8(38)
                .u8(0)
                .u8(1);
        }
        assert_eq!(w.len(), 1133);
        let Packet::CarDamage(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        assert_eq!(
            p.cars[0],
            CarDamage {
                tyres_wear: [10.0, 11.0, 12.0, 13.0],
                tyres_damage: [1, 2, 3, 4],
                brakes_damage: [5, 6, 7, 8],
                tyre_blisters: [9, 10, 11, 12],
                front_left_wing_damage: 25,
                front_right_wing_damage: 26,
                rear_wing_damage: 27,
                floor_damage: 28,
                diffuser_damage: 29,
                sidepod_damage: 30,
                drs_fault: false,
                ers_fault: true,
                gearbox_damage: 31,
                engine_damage: 32,
                engine_mguh_wear: 33,
                engine_es_wear: 34,
                engine_ce_wear: 35,
                engine_ice_wear: 36,
                engine_mguk_wear: 37,
                engine_tc_wear: 38,
                engine_blown: false,
                engine_seized: true,
            }
        );
        assert_eq!(p.cars[23].tyres_wear[2], 35.0);
    }
}
