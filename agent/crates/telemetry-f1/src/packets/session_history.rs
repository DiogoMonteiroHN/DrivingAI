//! Pacote 11 — Session History (os tempos e os pneus de **um** carro em toda a sessão). O jogo
//! manda um carro de cada vez, em roda; depois da classificação final manda-os todos.
//!
//! Campos e ordem da especificação oficial da EA (*Data Output from F1 25: 2026 Season Pack*
//! v1.2, "Session History Packet"): 1460 bytes (cabeçalho de 29 + 7 + 100 voltas × 14 + 8 jogos
//! de pneus × 3).

use crate::{Header, ParseError, reader::Reader};

/// Voltas no pacote.
pub const MAX_HISTORY_LAPS: usize = 100;
/// Jogos de pneus no pacote.
pub const MAX_HISTORY_STINTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LapHistory {
    /// 0 = ainda não há (a volta que vai a meio).
    pub time_ms: u32,
    pub sector1_ms: u32,
    pub sector2_ms: u32,
    pub sector3_ms: u32,
    /// `0x01` volta válida, `0x02`, `0x04` e `0x08` setores 1, 2 e 3 válidos. ⚠️ Vêm ligados
    /// mesmo nas voltas sem tempo.
    pub valid_flags: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TyreStint {
    /// Volta em que o jogo de pneus acabou (255 = o que está montado).
    pub end_lap: u8,
    pub actual_compound: u8,
    pub visual_compound: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketSessionHistory {
    pub header: Header,
    /// O carro deste pacote. Vem da rede: pode ser ≥ 24 (ver [`Self::car`]).
    pub car_idx: u8,
    /// Voltas no pacote, **a contar com a que vai a meio**. Pode passar de 100.
    pub num_laps: u8,
    pub num_tyre_stints: u8,
    pub laps: [LapHistory; MAX_HISTORY_LAPS],
    pub stints: [TyreStint; MAX_HISTORY_STINTS],
}

impl PacketSessionHistory {
    /// O índice do carro, validado contra o tamanho dos arrays.
    pub fn car(&self) -> Option<usize> {
        let i = usize::from(self.car_idx);
        (i < crate::MAX_CARS).then_some(i)
    }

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
    let num_tyre_stints = r.u8()?;
    r.skip(4)?; // as voltas das melhores marcas: contam-se a partir dos tempos
    let mut laps = [LapHistory::default(); MAX_HISTORY_LAPS];
    for l in laps.iter_mut() {
        l.time_ms = r.u32()?;
        l.sector1_ms = r.min_ms()?;
        l.sector2_ms = r.min_ms()?;
        l.sector3_ms = r.min_ms()?;
        l.valid_flags = r.u8()?;
    }
    let mut stints = [TyreStint::default(); MAX_HISTORY_STINTS];
    for s in stints.iter_mut() {
        s.end_lap = r.u8()?;
        s.actual_compound = r.u8()?;
        s.visual_compound = r.u8()?;
    }
    Ok(PacketSessionHistory {
        header,
        car_idx,
        num_laps,
        num_tyre_stints,
        laps,
        stints,
    })
}

#[cfg(test)]
mod tests {
    use super::{LapHistory, TyreStint};
    use crate::{Packet, PacketId, ParseError, parse, testutil::Writer};

    fn pacote(carro: u8) -> Writer {
        let mut w = Writer::default();
        w.header(PacketId::SessionHistory as u8, 0);
        w.u8(carro).u8(12).u8(2).u8(5).u8(6).u8(7).u8(8);
        for i in 0..100u16 {
            w.u32(90_000 + u32::from(i));
            w.u16(30_100).u8(0).u16(5_200).u8(1).u16(28_300).u8(0);
            w.u8(0x0B);
        }
        for i in 0..8u8 {
            w.u8(10 + i).u8(18).u8(17);
        }
        w
    }

    #[test]
    fn le_todos_os_campos_por_ordem() {
        let w = pacote(6);
        assert_eq!(w.len(), 1460);
        let Packet::SessionHistory(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        assert_eq!((p.car(), p.num_laps, p.num_tyre_stints), (Some(6), 12, 2));
        assert_eq!(
            p.laps[99],
            LapHistory {
                time_ms: 90_099,
                sector1_ms: 30_100,
                sector2_ms: 65_200,
                sector3_ms: 28_300,
                valid_flags: 0x0B,
            }
        );
        assert_eq!(
            p.stints[7],
            TyreStint {
                end_lap: 17,
                actual_compound: 18,
                visual_compound: 17,
            }
        );
    }

    #[test]
    fn carro_impossivel_nao_e_um_carro() {
        for i in [24, 200, 255] {
            let Packet::SessionHistory(p) = parse(pacote(i).bytes()).unwrap() else {
                panic!()
            };
            assert_eq!(p.car(), None, "{i}");
        }
    }

    #[test]
    fn so_o_tamanho_exato() {
        let certo = pacote(0).into_bytes();
        for n in [29, 36, 1459, 1461] {
            let mut b = certo.clone();
            b.resize(n, 0);
            assert_eq!(
                parse(&b),
                Err(ParseError::WrongSize {
                    packet_id: 11,
                    expected: 1460,
                    got: n
                })
            );
        }
    }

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
