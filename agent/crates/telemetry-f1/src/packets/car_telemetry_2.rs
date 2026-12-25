//! Pacote 16 — Car Telemetry 2 (asa ativa e modo de ultrapassagem dos carros de 2026).
//!
//! Campos e ordem da especificação oficial da EA (*Data Output from F1 25: 2026 Season Pack*
//! v1.2, "Car Telemetry 2 Packet"): 269 bytes (cabeçalho de 29 + 24 carros × 10).

use crate::{Header, MAX_CARS, ParseError, reader::Reader};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CarTelemetry2 {
    /// 0 = modo de curva, 1 = modo de reta.
    pub active_aero_mode: u8,
    pub active_aero_available: bool,
    /// 0 = não disponível; senão, disponível dentro de tantos metros.
    pub active_aero_distance_m: u16,
    pub overtake_available: bool,
    pub overtake_active: u8,
    pub overtake_distance_m: u16,
    /// O carro segue as regras de 2026: sem isto, os campos de cima não querem dizer nada.
    pub regulations_2026: bool,
    pub wrong_way: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketCarTelemetry2 {
    pub header: Header,
    pub cars: [CarTelemetry2; MAX_CARS],
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketCarTelemetry2, ParseError> {
    let mut cars = [CarTelemetry2::default(); MAX_CARS];
    for c in cars.iter_mut() {
        c.active_aero_mode = r.u8()?;
        c.active_aero_available = r.u8()? != 0;
        c.active_aero_distance_m = r.u16()?;
        c.overtake_available = r.u8()? != 0;
        c.overtake_active = r.u8()?;
        c.overtake_distance_m = r.u16()?;
        c.regulations_2026 = r.u8()? != 0;
        c.wrong_way = r.u8()? != 0;
    }
    Ok(PacketCarTelemetry2 { header, cars })
}

#[cfg(test)]
mod tests {
    use super::CarTelemetry2;
    use crate::{Packet, PacketId, ParseError, parse, testutil::Writer};

    fn pacote() -> Writer {
        let mut w = Writer::default();
        w.header(PacketId::CarTelemetry2 as u8, 0);
        for i in 0..24u16 {
            w.u8(1).u8(0).u16(300 + i).u8(1).u8(0).u16(50).u8(1).u8(0);
        }
        w
    }

    #[test]
    fn le_todos_os_campos_por_ordem() {
        let w = pacote();
        assert_eq!(w.len(), 269);
        let Packet::CarTelemetry2(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        assert_eq!(
            p.cars[23],
            CarTelemetry2 {
                active_aero_mode: 1,
                active_aero_available: false,
                active_aero_distance_m: 323,
                overtake_available: true,
                overtake_active: 0,
                overtake_distance_m: 50,
                regulations_2026: true,
                wrong_way: false,
            }
        );
    }

    #[test]
    fn so_o_tamanho_exato() {
        let certo = pacote().into_bytes();
        for n in [29, 268, 270] {
            let mut b = certo.clone();
            b.resize(n, 0);
            assert_eq!(
                parse(&b),
                Err(ParseError::WrongSize {
                    packet_id: 16,
                    expected: 269,
                    got: n
                })
            );
        }
    }
}
