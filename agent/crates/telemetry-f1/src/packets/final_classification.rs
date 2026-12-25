//! Pacote 8 — Final Classification (a classificação no fim da sessão).
//!
//! Campos e ordem da especificação oficial da EA (*Data Output from F1 25: 2026 Season Pack*
//! v1.2, "Final Classification Packet"): 1134 bytes (cabeçalho de 29 + 1 + 24 carros × 46).

use crate::{Header, MAX_CARS, ParseError, reader::Reader};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FinalClassification {
    pub position: u8,
    pub num_laps: u8,
    pub grid_position: u8,
    pub num_pit_stops: u8,
    /// 0 inválido, 1 inativo, 2 ativo, 3 terminou, 4 não terminou, 5 desclassificado, 6 não
    /// classificado, 7 retirado.
    pub result_status: u8,
    pub best_lap_time_ms: u32,
    /// Total de penalizações (s).
    pub penalties_s: u8,
    pub num_penalties: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketFinalClassification {
    pub header: Header,
    pub num_cars: u8,
    pub cars: [FinalClassification; MAX_CARS],
}

pub(crate) fn read(
    header: Header,
    r: &mut Reader<'_>,
) -> Result<PacketFinalClassification, ParseError> {
    let num_cars = r.u8()?;
    let mut cars = [FinalClassification::default(); MAX_CARS];
    for c in cars.iter_mut() {
        c.position = r.u8()?;
        c.num_laps = r.u8()?;
        c.grid_position = r.u8()?;
        r.skip(1)?; // pontos
        c.num_pit_stops = r.u8()?;
        c.result_status = r.u8()?;
        r.skip(1)?; // razão do resultado
        c.best_lap_time_ms = r.u32()?;
        r.skip(8)?; // tempo total (double)
        c.penalties_s = r.u8()?;
        c.num_penalties = r.u8()?;
        r.skip(1 + 3 * 8)?; // jogos de pneus: já vêm no pacote 11
    }
    Ok(PacketFinalClassification {
        header,
        num_cars,
        cars,
    })
}

#[cfg(test)]
mod tests {
    use super::FinalClassification;
    use crate::{Packet, PacketId, ParseError, parse, testutil::Writer};

    fn pacote() -> Writer {
        let mut w = Writer::default();
        w.header(PacketId::FinalClassification as u8, 0);
        w.u8(22);
        for i in 0..24u8 {
            // Cada campo com um valor diferente: uma troca de vizinhos falha o teste.
            w.u8(i + 1).u8(57).u8(5).u8(25).u8(2).u8(3).u8(9);
            w.u32(88_123).u64(5_400.5f64.to_bits());
            w.u8(15).u8(4).u8(6);
            for k in 0..24 {
                w.u8(100 + k);
            }
        }
        w
    }

    #[test]
    fn le_todos_os_campos_por_ordem() {
        let w = pacote();
        assert_eq!(w.len(), 1134);
        let Packet::FinalClassification(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        assert_eq!(p.num_cars, 22);
        assert_eq!(
            p.cars[23],
            FinalClassification {
                position: 24,
                num_laps: 57,
                grid_position: 5,
                num_pit_stops: 2,
                result_status: 3,
                best_lap_time_ms: 88_123,
                penalties_s: 15,
                num_penalties: 4,
            }
        );
    }

    #[test]
    fn so_o_tamanho_exato() {
        let certo = pacote().into_bytes();
        for n in [29, 30, 1133, 1135] {
            let mut b = certo.clone();
            b.resize(n, 0);
            assert_eq!(
                parse(&b),
                Err(ParseError::WrongSize {
                    packet_id: 8,
                    expected: 1134,
                    got: n
                })
            );
        }
    }
}
