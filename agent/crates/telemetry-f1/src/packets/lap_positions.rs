//! Pacote 15 — Lap Positions (a posição de cada carro no **início** de cada volta).
//!
//! Campos e ordem da especificação oficial da EA (*Data Output from F1 25: 2026 Season Pack*
//! v1.2, "Lap Positions Packet"): 1231 bytes (cabeçalho de 29 + 2 + 50 voltas × 24 carros).

use crate::{Header, MAX_CARS, ParseError, reader::Reader};

/// Voltas num pacote (acima disso o jogo manda dois, com `lap_start` diferente).
pub const POSITIONS_LAPS: usize = 50;

#[derive(Debug, Clone, PartialEq)]
pub struct PacketLapPositions {
    pub header: Header,
    pub num_laps: u8,
    /// Índice da volta da primeira linha, a contar do 0.
    pub lap_start: u8,
    /// `[linha][carro]`; 0 = não há registo.
    pub positions: [[u8; MAX_CARS]; POSITIONS_LAPS],
}

impl PacketLapPositions {
    /// A posição do carro no início da volta `lap` (a contar do 1), se vier neste pacote.
    pub fn at_start_of(&self, lap: usize, car: usize) -> Option<u8> {
        let linha = lap
            .checked_sub(1)?
            .checked_sub(usize::from(self.lap_start))?;
        if linha >= usize::from(self.num_laps) {
            return None;
        }
        self.positions
            .get(linha)?
            .get(car)
            .copied()
            .filter(|&p| p > 0)
    }
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketLapPositions, ParseError> {
    let num_laps = r.u8()?;
    let lap_start = r.u8()?;
    let mut positions = [[0u8; MAX_CARS]; POSITIONS_LAPS];
    for l in positions.iter_mut() {
        for p in l.iter_mut() {
            *p = r.u8()?;
        }
    }
    Ok(PacketLapPositions {
        header,
        num_laps,
        lap_start,
        positions,
    })
}

#[cfg(test)]
mod tests {
    use crate::{Packet, PacketId, ParseError, parse, testutil::Writer};

    fn pacote(voltas: u8, desde: u8) -> Writer {
        let mut w = Writer::default();
        w.header(PacketId::LapPositions as u8, 0);
        w.u8(voltas).u8(desde);
        for l in 0..50u8 {
            for c in 0..24u8 {
                w.u8(if c == 23 { 0 } else { (l + c) % 24 + 1 });
            }
        }
        w
    }

    #[test]
    fn le_a_posicao_no_inicio_de_cada_volta() {
        let w = pacote(3, 0);
        assert_eq!(w.len(), 1231);
        let Packet::LapPositions(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        assert_eq!(p.at_start_of(1, 0), Some(1));
        assert_eq!(p.at_start_of(3, 5), Some(8));
        // Sem registo, volta fora do pacote, volta 0 e carro impossível.
        assert_eq!(p.at_start_of(1, 23), None);
        assert_eq!(p.at_start_of(4, 0), None);
        assert_eq!(p.at_start_of(0, 0), None);
        assert_eq!(p.at_start_of(1, 24), None);
        // O segundo pacote de uma corrida longa começa noutra volta. Um número de voltas
        // impossível não sai dos limites.
        let Packet::LapPositions(p) = parse(pacote(255, 50).bytes()).unwrap() else {
            panic!()
        };
        assert_eq!(p.at_start_of(50, 0), None);
        assert_eq!(p.at_start_of(51, 0), Some(1));
        assert_eq!(p.at_start_of(101, 0), None);
    }

    #[test]
    fn so_o_tamanho_exato() {
        let certo = pacote(1, 0).into_bytes();
        for n in [29, 31, 1230, 1232] {
            let mut b = certo.clone();
            b.resize(n, 0);
            assert_eq!(
                parse(&b),
                Err(ParseError::WrongSize {
                    packet_id: 15,
                    expected: 1231,
                    got: n
                })
            );
        }
    }
}
