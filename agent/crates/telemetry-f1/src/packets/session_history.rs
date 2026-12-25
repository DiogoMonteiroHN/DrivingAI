//! Pacote 11 — Session History (tempos de todas as voltas de um carro nesta sessão). O jogo
//! manda um carro de cada vez, em roda; depois da classificação final manda-os todos.

use crate::{Header, ParseError, reader::Reader};

/// Voltas que cabem no pacote.
pub const MAX_HISTORY_LAPS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LapHistory {
    /// Tempo da volta (0 = ainda sem tempo).
    pub time_ms: u32,
    pub sector1_ms: u32,
    pub sector2_ms: u32,
    pub sector3_ms: u32,
    /// 0x01 volta válida, 0x02 setor 1, 0x04 setor 2, 0x08 setor 3
    pub valid_flags: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketSessionHistory {
    pub header: Header,
    /// O carro destas voltas.
    pub car_idx: u8,
    /// Voltas no pacote, com a que está a decorrer.
    pub num_laps: u8,
    pub laps: [LapHistory; MAX_HISTORY_LAPS],
}

impl PacketSessionHistory {
    /// A volta `number` (1, 2, 3…), se já está acabada: com tempo e com o terceiro setor.
    pub fn finished_lap(&self, number: u8) -> Option<&LapHistory> {
        if number > self.num_laps {
            return None;
        }
        self.laps
            .get(usize::from(number).checked_sub(1)?)
            .filter(|l| l.time_ms > 0 && l.sector3_ms > 0)
    }
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketSessionHistory, ParseError> {
    let car_idx = r.u8()?;
    let num_laps = r.u8()?;
    // Jogos de pneus e melhores voltas/setores: não os usamos.
    r.skip(5)?;
    let mut laps = [LapHistory::default(); MAX_HISTORY_LAPS];
    for l in laps.iter_mut() {
        l.time_ms = r.u32()?;
        l.sector1_ms = r.min_ms()?;
        l.sector2_ms = r.min_ms()?;
        l.sector3_ms = r.min_ms()?;
        l.valid_flags = r.u8()?;
    }
    Ok(PacketSessionHistory {
        header,
        car_idx,
        num_laps,
        laps,
    })
}

#[cfg(test)]
mod tests {
    use crate::{Packet, PacketId, parse, testutil::Writer};

    #[test]
    fn parses_full_packet() {
        let mut w = Writer::default();
        w.header(PacketId::SessionHistory as u8, 3);
        w.u8(3).u8(3).u8(1).u8(2).u8(2).u8(2).u8(1);
        for t in [90_123u32, 89_456] {
            w.u32(t).u16(28_000).u8(0).u16(1_000).u8(1);
            w.u16((t - 89_000) as u16).u8(0).u8(0x0F);
        }
        // Volta 3, a decorrer: dois setores feitos, sem tempo.
        w.u32(0).u16(28_500).u8(0).u16(900).u8(1).u16(0).u8(0).u8(0);
        w.zeros(97 * 14 + 8 * 3);
        assert_eq!(w.len(), 1460);
        let Packet::SessionHistory(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        assert_eq!((p.car_idx, p.num_laps), (3, 3));
        let l = p.finished_lap(2).unwrap();
        assert_eq!(
            (l.time_ms, l.sector1_ms, l.sector2_ms, l.sector3_ms),
            (89_456, 28_000, 61_000, 456)
        );
        assert_eq!(l.valid_flags, 0x0F);
        assert_eq!(p.finished_lap(1).map(|l| l.time_ms), Some(90_123));
        assert_eq!(p.laps[2].sector2_ms, 60_900);
        for n in [0, 3, 4, 100, 255] {
            assert_eq!(p.finished_lap(n), None, "volta {n}");
        }
    }

    #[test]
    fn a_wrong_number_of_laps_never_reads_out_of_bounds() {
        let mut w = Writer::default();
        w.header(PacketId::SessionHistory as u8, 0);
        w.u8(0).u8(255).zeros(5);
        for _ in 0..100 {
            w.u32(90_000).zeros(6).u16(30_000).u8(0).u8(0);
        }
        w.zeros(24);
        let Packet::SessionHistory(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        assert!(p.finished_lap(100).is_some());
        for n in [0, 101, 255] {
            assert_eq!(p.finished_lap(n), None, "volta {n}");
        }
    }
}
