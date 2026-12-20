//! Pacote 2 — Lap Data (tempos, distância na volta, setores, avisos de todos os carros).

use crate::{Header, MAX_CARS, ParseError, reader::Reader};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LapData {
    pub last_lap_time_ms: u32,
    pub current_lap_time_ms: u32,
    /// Tempo do setor 1 em ms (minutos e ms já juntos).
    pub sector1_time_ms: u32,
    pub sector2_time_ms: u32,
    pub delta_to_car_in_front_ms: u32,
    pub delta_to_race_leader_ms: u32,
    /// Distância na volta em metros. Pode ser negativa antes de cruzar a linha.
    pub lap_distance_m: f32,
    pub total_distance_m: f32,
    pub safety_car_delta_s: f32,
    pub car_position: u8,
    pub current_lap_num: u8,
    /// 0 = nenhum, 1 = a entrar nas boxes, 2 = nas boxes
    pub pit_status: u8,
    pub num_pit_stops: u8,
    /// 0, 1 ou 2
    pub sector: u8,
    pub current_lap_invalid: bool,
    pub penalties_s: u8,
    pub total_warnings: u8,
    pub corner_cutting_warnings: u8,
    pub unserved_drive_through: u8,
    pub unserved_stop_go: u8,
    pub grid_position: u8,
    /// 0 garagem, 1 volta lançada, 2 volta de entrada, 3 volta de saída, 4 em pista
    pub driver_status: u8,
    pub result_status: u8,
    pub pit_lane_timer_active: bool,
    pub pit_lane_time_ms: u16,
    pub pit_stop_timer_ms: u16,
    pub pit_stop_should_serve_pen: bool,
    pub speed_trap_fastest_kmh: f32,
    /// 255 = não definido
    pub speed_trap_fastest_lap: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketLapData {
    pub header: Header,
    pub cars: [LapData; MAX_CARS],
    pub time_trial_pb_car_idx: u8,
    pub time_trial_rival_car_idx: u8,
}

fn min_ms(r: &mut Reader<'_>) -> Result<u32, ParseError> {
    let ms = u32::from(r.u16()?);
    let min = u32::from(r.u8()?);
    Ok(min * 60_000 + ms)
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketLapData, ParseError> {
    let mut cars = [LapData::default(); MAX_CARS];
    for c in cars.iter_mut() {
        c.last_lap_time_ms = r.u32()?;
        c.current_lap_time_ms = r.u32()?;
        c.sector1_time_ms = min_ms(r)?;
        c.sector2_time_ms = min_ms(r)?;
        c.delta_to_car_in_front_ms = min_ms(r)?;
        c.delta_to_race_leader_ms = min_ms(r)?;
        c.lap_distance_m = r.f32()?;
        c.total_distance_m = r.f32()?;
        c.safety_car_delta_s = r.f32()?;
        c.car_position = r.u8()?;
        c.current_lap_num = r.u8()?;
        c.pit_status = r.u8()?;
        c.num_pit_stops = r.u8()?;
        c.sector = r.u8()?;
        c.current_lap_invalid = r.u8()? != 0;
        c.penalties_s = r.u8()?;
        c.total_warnings = r.u8()?;
        c.corner_cutting_warnings = r.u8()?;
        c.unserved_drive_through = r.u8()?;
        c.unserved_stop_go = r.u8()?;
        c.grid_position = r.u8()?;
        c.driver_status = r.u8()?;
        c.result_status = r.u8()?;
        c.pit_lane_timer_active = r.u8()? != 0;
        c.pit_lane_time_ms = r.u16()?;
        c.pit_stop_timer_ms = r.u16()?;
        c.pit_stop_should_serve_pen = r.u8()? != 0;
        c.speed_trap_fastest_kmh = r.f32()?;
        c.speed_trap_fastest_lap = r.u8()?;
    }
    Ok(PacketLapData {
        header,
        cars,
        time_trial_pb_car_idx: r.u8()?,
        time_trial_rival_car_idx: r.u8()?,
    })
}

#[cfg(test)]
mod tests {
    use crate::{Packet, PacketId, parse, testutil::Writer};

    #[test]
    fn parses_full_packet() {
        let mut w = Writer::default();
        w.header(PacketId::LapData as u8, 0);
        for i in 0..24u8 {
            w.u32(104_301).u32(55_000);
            w.u16(30_912).u8(0); // S1 30.912
            w.u16(6_104).u8(1); // S2 1:06.104
            w.u16(1_200).u8(0).u16(5_000).u8(0);
            w.f32(2650.5).f32(12000.0).f32(0.0);
            w.u8(i + 1)
                .u8(4)
                .u8(0)
                .u8(0)
                .u8(1)
                .u8(1)
                .u8(0)
                .u8(2)
                .u8(1)
                .u8(0)
                .u8(0)
                .u8(5)
                .u8(1);
            w.u8(2).u8(0).u16(0).u16(0).u8(0).f32(320.5).u8(3);
        }
        w.u8(255).u8(255);
        assert_eq!(w.len(), 1399);
        let Packet::LapData(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        let c = p.cars[9];
        assert_eq!(c.last_lap_time_ms, 104_301);
        assert_eq!(c.sector1_time_ms, 30_912);
        assert_eq!(c.sector2_time_ms, 66_104);
        assert_eq!(c.lap_distance_m, 2650.5);
        assert_eq!(c.car_position, 10);
        assert!(c.current_lap_invalid);
        assert_eq!(c.corner_cutting_warnings, 1);
        assert_eq!(c.driver_status, 1);
        assert_eq!(c.speed_trap_fastest_kmh, 320.5);
        assert_eq!(p.time_trial_pb_car_idx, 255);
    }
}
