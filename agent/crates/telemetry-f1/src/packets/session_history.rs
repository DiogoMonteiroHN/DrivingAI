//! Pacote 11 — Session History (os tempos e os pneus de **um** carro em toda a sessão).
//!
//! Campos e ordem da especificação oficial da EA (*Data Output from F1 25: 2026 Season Pack*
//! v1.2, "Session History Packet"): 1460 bytes (cabeçalho de 29 + 7 + 100 voltas × 14 + 8 jogos
//! de pneus × 3). Cada pacote é de um carro; o jogo passa por todos.

use crate::{Header, ParseError, reader::Reader};

/// Voltas no pacote.
pub const HISTORY_LAPS: usize = 100;
/// Jogos de pneus no pacote.
pub const HISTORY_STINTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LapHistory {
    /// 0 = ainda não há (a volta que vai a meio).
    pub lap_time_ms: u32,
    pub sector1_time_ms: u32,
    pub sector2_time_ms: u32,
    pub sector3_time_ms: u32,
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
    pub laps: [LapHistory; HISTORY_LAPS],
    pub stints: [TyreStint; HISTORY_STINTS],
}

impl PacketSessionHistory {
    /// O índice do carro, validado contra o tamanho dos arrays.
    pub fn car(&self) -> Option<usize> {
        let i = usize::from(self.car_idx);
        (i < crate::MAX_CARS).then_some(i)
    }
}

fn min_ms(r: &mut Reader<'_>) -> Result<u32, ParseError> {
    let ms = u32::from(r.u16()?);
    let min = u32::from(r.u8()?);
    Ok(min * 60_000 + ms)
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketSessionHistory, ParseError> {
    let car_idx = r.u8()?;
    let num_laps = r.u8()?;
    let num_tyre_stints = r.u8()?;
    r.skip(4)?; // as voltas das melhores marcas: contam-se a partir dos tempos
    let mut laps = [LapHistory::default(); HISTORY_LAPS];
    for l in laps.iter_mut() {
        l.lap_time_ms = r.u32()?;
        l.sector1_time_ms = min_ms(r)?;
        l.sector2_time_ms = min_ms(r)?;
        l.sector3_time_ms = min_ms(r)?;
        l.valid_flags = r.u8()?;
    }
    let mut stints = [TyreStint::default(); HISTORY_STINTS];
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
                lap_time_ms: 90_099,
                sector1_time_ms: 30_100,
                sector2_time_ms: 65_200,
                sector3_time_ms: 28_300,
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
}
