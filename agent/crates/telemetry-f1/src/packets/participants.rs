//! Pacote 4 — Participants (quem vai em cada carro).
//!
//! Campos e ordem da especificação oficial da EA (*Data Output from F1 25: 2026 Season Pack*
//! v1.2, "Participants Packet"): 1470 bytes (cabeçalho de 29 + 1 + 24 carros × 60).
//!
//! **Pessoas.** O nome, o id de rede, a plataforma, a nacionalidade e a libré **não se leem**,
//! nem o número de corrida de quem não é IA (foi a pessoa que o escolheu): esses bytes
//! saltam-se aqui, para que nada do resto da app os possa guardar ou escrever no registo.

use crate::{Header, MAX_CARS, ParseError, reader::Reader};

/// `m_driverId` de um humano em rede (e de um lugar vazio).
const SEM_PILOTO: u16 = 65_535;
/// `m_teamId` de um lugar vazio.
const SEM_EQUIPA: u16 = 65_535;

/// Bytes de um carro depois da equipa e antes do número: `m_myTeam`.
const ANTES_DO_NUMERO: usize = 1;
/// Bytes de um carro depois do número: nacionalidade (1), nome (32), telemetria pública (1),
/// mostrar nomes (1), nível técnico (2), plataforma (1), número de cores (1) e cores (12).
const DEPOIS_DO_NUMERO: usize = 51;

/// Um piloto da IA, como o jogo o identifica (nunca uma pessoa que está a jogar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiDriver {
    pub driver_id: u16,
    pub race_number: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Participant {
    /// Só se o jogo diz que é a IA e lhe dá um piloto; `None` = pessoa ou lugar vazio.
    pub ai: Option<AiDriver>,
    /// `None` = o jogo não a diz (lugar vazio).
    pub team_id: Option<u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PacketParticipants {
    pub header: Header,
    /// Carros em pista, como o jogo os conta (não é um limite dos índices).
    pub num_active_cars: u8,
    pub cars: [Participant; MAX_CARS],
}

pub(crate) fn read(header: Header, r: &mut Reader<'_>) -> Result<PacketParticipants, ParseError> {
    let num_active_cars = r.u8()?;
    let mut cars = [Participant::default(); MAX_CARS];
    for c in cars.iter_mut() {
        let ai_controlled = r.u8()? == 1;
        let driver_id = r.u16()?;
        r.skip(2)?; // id de rede
        let team = r.u16()?;
        r.skip(ANTES_DO_NUMERO)?;
        c.ai = if ai_controlled && driver_id != SEM_PILOTO {
            Some(AiDriver {
                driver_id,
                race_number: r.u8()?,
            })
        } else {
            r.skip(1)?;
            None
        };
        c.team_id = (team != SEM_EQUIPA).then_some(team);
        r.skip(DEPOIS_DO_NUMERO)?;
    }
    Ok(PacketParticipants {
        header,
        num_active_cars,
        cars,
    })
}

#[cfg(test)]
mod tests {
    use super::{AiDriver, Participant};
    use crate::{Packet, PacketId, ParseError, parse, testutil::Writer};

    /// Um carro, campo a campo. Os campos que não se leem levam valores que dariam nas vistas.
    fn carro(w: &mut Writer, ia: u8, piloto: u16, equipa: u16, numero: u8) {
        w.u8(ia).u16(piloto).u16(0x7E7E).u16(equipa).u8(1);
        w.u8(numero).u8(0x7E);
        for _ in 0..32 {
            w.u8(0x7E);
        }
        w.u8(1).u8(1).u16(0x7E7E).u8(0x7E).u8(4);
        for _ in 0..12 {
            w.u8(0x7E);
        }
    }

    fn pacote() -> Writer {
        let mut w = Writer::default();
        w.header(PacketId::Participants as u8, 0);
        w.u8(22);
        for i in 0..24u8 {
            match i {
                // O jogador e um humano em rede: o número não pode passar.
                0 => carro(&mut w, 0, 9, 478, 44),
                1 => carro(&mut w, 0, 65_535, 477, 33),
                // Contradição do jogo (IA sem piloto): conta como pessoa.
                2 => carro(&mut w, 1, 65_535, 476, 99),
                // Lugar vazio.
                23 => carro(&mut w, 0, 65_535, 65_535, 0),
                _ => carro(&mut w, 1, 100 + u16::from(i), 480, 10 + i),
            }
        }
        w
    }

    #[test]
    fn le_a_ia_e_nunca_o_numero_de_uma_pessoa() {
        let w = pacote();
        assert_eq!(w.len(), 1470);
        let Packet::Participants(p) = parse(w.bytes()).unwrap() else {
            panic!()
        };
        assert_eq!(p.num_active_cars, 22);
        let pessoa = |equipa| Participant {
            ai: None,
            team_id: Some(equipa),
        };
        assert_eq!(p.cars[0], pessoa(478));
        assert_eq!(p.cars[1], pessoa(477));
        assert_eq!(p.cars[2], pessoa(476));
        assert_eq!(
            p.cars[11],
            Participant {
                ai: Some(AiDriver {
                    driver_id: 111,
                    race_number: 21,
                }),
                team_id: Some(480),
            }
        );
        assert_eq!(p.cars[23], Participant::default());
    }

    #[test]
    fn o_que_nao_se_le_nao_aparece_em_lado_nenhum() {
        // O nome, o id de rede, a nacionalidade, a plataforma e a libré vêm a 0x7E: 126 e
        // 32 382 não podem sair no que se lê, nem no texto de depuração.
        let Packet::Participants(p) = parse(pacote().bytes()).unwrap() else {
            panic!()
        };
        let texto = format!("{:?}", p.cars);
        for proibido in ["126", "32382", "~", "44", "33", "99"] {
            assert!(!texto.contains(proibido), "{proibido}: {texto}");
        }
    }

    #[test]
    fn so_o_tamanho_exato() {
        let certo = pacote().into_bytes();
        for n in [0, 28, 29, 30, 1469, 1471, 2000] {
            let mut b = certo.clone();
            b.resize(n, 0);
            assert!(parse(&b).is_err(), "{n} bytes");
        }
        let mut b = certo;
        b.push(0);
        assert_eq!(
            parse(&b),
            Err(ParseError::WrongSize {
                packet_id: 4,
                expected: 1470,
                got: 1471
            })
        );
    }

    #[test]
    fn dados_malformados_nao_rebentam() {
        // Tudo a 255: IA só com 1, e sem piloto nem equipa.
        let mut b = pacote().into_bytes();
        b[29..].fill(255);
        let Packet::Participants(p) = parse(&b).unwrap() else {
            panic!()
        };
        assert!(p.cars.iter().all(|c| *c == Participant::default()));
        assert_eq!(p.num_active_cars, 255);
    }
}
