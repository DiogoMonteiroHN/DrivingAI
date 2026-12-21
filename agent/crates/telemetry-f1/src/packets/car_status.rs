//! Pacote 7 — Car Status (estado de cada carro: ajudas, combustível, pneus, ERS).
//!
//! Campos e ordem da especificação oficial da EA (*Data Output from F1 25: 2026 Season Pack*
//! v1.2, "Car Status Packet"): 1445 bytes (cabeçalho de 29 + 24 carros × 59).

use crate::{Header, MAX_CARS, ParseError, reader::Reader};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CarStatus {
    /// 0 desligado, 1 médio, 2 total.
    pub traction_control: u8,
    /// 0 desligado, 1 ligado.
    pub anti_lock_brakes: u8,
    /// 0 pobre, 1 normal, 2 rica, 3 máxima.
    pub fuel_mix: u8,
    /// Repartição da travagem (% à frente).
    pub front_brake_bias: u8,
    pub pit_limiter: bool,
    pub fuel_in_tank: f32,
    pub fuel_capacity: f32,
    /// Combustível em voltas (o valor do MFD).
    pub fuel_remaining_laps: f32,
    pub max_rpm: u16,
    pub idle_rpm: u16,
    pub max_gears: u8,
    pub drs_allowed: bool,
    /// 0 = DRS não disponível; senão, disponível dentro de tantos metros.
    pub drs_activation_distance: u16,
    /// Composto real (16 = C5 … 20 = C1, 21 = C0, 22 = C6, 7 = intermédio, 8 = chuva; outros
    /// valores nas categorias clássicas e F2).
    pub actual_tyre_compound: u8,
    /// Composto visual (16 macio, 17 médio, 18 duro, 7 intermédio, 8 chuva).
    pub visual_tyre_compound: u8,
    /// Voltas do jogo de pneus atual.
    pub tyres_age_laps: u8,
    /// −1 desconhecida, 0 nenhuma, 1 verde, 2 azul, 3 amarela.
    pub vehicle_fia_flags: i8,
    /// Potência do motor de combustão e do MGU-K (W).
    pub engine_power_ice: f32,
    pub engine_power_mguk: f32,
    /// Energia na bateria do ERS (J).
    pub ers_store_energy: f32,
    /// 0 nenhum, 1 médio, 2 volta rápida, 3 ataque.
    pub ers_deploy_mode: u8,
    pub ers_harvested_this_lap_mguk: f32,
    pub ers_harvested_this_lap_mguh: f32,
    pub ers_harvested_limit_per_lap: f32,
    pub ers_deployed_this_lap: f32,
    pub network_paused: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketCarStatus {
    pub header: Header,
    pub cars: [CarStatus; MAX_CARS],
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketCarStatus, ParseError> {
    let mut cars = [CarStatus::default(); MAX_CARS];
    for c in cars.iter_mut() {
        c.traction_control = r.u8()?;
        c.anti_lock_brakes = r.u8()?;
        c.fuel_mix = r.u8()?;
        c.front_brake_bias = r.u8()?;
        c.pit_limiter = r.u8()? != 0;
        c.fuel_in_tank = r.f32()?;
        c.fuel_capacity = r.f32()?;
        c.fuel_remaining_laps = r.f32()?;
        c.max_rpm = r.u16()?;
        c.idle_rpm = r.u16()?;
        c.max_gears = r.u8()?;
        c.drs_allowed = r.u8()? != 0;
        c.drs_activation_distance = r.u16()?;
        c.actual_tyre_compound = r.u8()?;
        c.visual_tyre_compound = r.u8()?;
        c.tyres_age_laps = r.u8()?;
        c.vehicle_fia_flags = r.i8()?;
        c.engine_power_ice = r.f32()?;
        c.engine_power_mguk = r.f32()?;
        c.ers_store_energy = r.f32()?;
        c.ers_deploy_mode = r.u8()?;
        c.ers_harvested_this_lap_mguk = r.f32()?;
        c.ers_harvested_this_lap_mguh = r.f32()?;
        c.ers_harvested_limit_per_lap = r.f32()?;
        c.ers_deployed_this_lap = r.f32()?;
        c.network_paused = r.u8()? != 0;
    }
    Ok(PacketCarStatus { header, cars })
}

#[cfg(test)]
mod tests {
    use super::CarStatus;
    use crate::{Packet, PacketId, parse, testutil::Writer};

    #[test]
    fn parses_every_field_in_order() {
        let mut w = Writer::default();
        w.header(PacketId::CarStatus as u8, 0);
        // Cada campo com um valor diferente: uma troca de campos vizinhos falha o teste.
        for i in 0..24u8 {
            w.u8(2).u8(1).u8(3).u8(56).u8(1);
            w.f32(30.0 + f32::from(i)).f32(110.0).f32(4.5);
            w.u16(13_000).u16(4_000).u8(8).u8(1).u16(120);
            w.u8(18).u8(17).u8(3).i8(-1);
            w.f32(560_000.0).f32(120_000.0).f32(2_500_000.0).u8(2);
            w.f32(1.5).f32(2.5).f32(3.5).f32(4.5).u8(1);
        }
        assert_eq!(w.len(), 1445);
        let Packet::CarStatus(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        assert_eq!(
            p.cars[0],
            CarStatus {
                traction_control: 2,
                anti_lock_brakes: 1,
                fuel_mix: 3,
                front_brake_bias: 56,
                pit_limiter: true,
                fuel_in_tank: 30.0,
                fuel_capacity: 110.0,
                fuel_remaining_laps: 4.5,
                max_rpm: 13_000,
                idle_rpm: 4_000,
                max_gears: 8,
                drs_allowed: true,
                drs_activation_distance: 120,
                actual_tyre_compound: 18,
                visual_tyre_compound: 17,
                tyres_age_laps: 3,
                vehicle_fia_flags: -1,
                engine_power_ice: 560_000.0,
                engine_power_mguk: 120_000.0,
                ers_store_energy: 2_500_000.0,
                ers_deploy_mode: 2,
                ers_harvested_this_lap_mguk: 1.5,
                ers_harvested_this_lap_mguh: 2.5,
                ers_harvested_limit_per_lap: 3.5,
                ers_deployed_this_lap: 4.5,
                network_paused: true,
            }
        );
        assert_eq!(p.cars[23].fuel_in_tank, 53.0);
    }
}
