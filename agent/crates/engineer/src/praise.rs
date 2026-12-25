//! Elogios: poucos, e só com uma medida por trás. A melhor volta da sessão do piloto (uma volta
//! que conta, mais rápida do que todas as outras nas mesmas condições) e, uma vez, o ritmo
//! ([`crate::in_rhythm`]), que também explica porque é que o engenheiro passa a falar menos.
//! Frases já gravadas nas 4 línguas.

use drivingai_core::Lap;

/// Não se diz "Melhor volta pessoal!": aqui só se conhecem as voltas desta sessão.
pub const GOOD_LAP: &str = "Boa volta!";
pub const IN_RHYTHM: &str = "Estás em ritmo, continua assim.";

/// Só a partir desta volta que conta: as primeiras são quase sempre mais rápidas do que as
/// anteriores.
pub const MIN_LAPS: usize = 3;
/// Voltas entre dois elogios, e quantos por sessão.
pub const EVERY_LAPS: u8 = 5;
pub const MAX: u8 = 4;

/// Os elogios já ditos nesta sessão.
#[derive(Debug, Default)]
pub struct Praise {
    said: Option<u8>,
    count: u8,
    /// "Estás em ritmo" já se disse nesta sessão.
    rhythm_said: bool,
}

impl Praise {
    /// Fechou uma volta. `laps`: as voltas que contam, nas condições de agora (se a que
    /// fechou não conta, a última é a mesma de antes, e já se decidiu);
    /// `in_rhythm`: se com ela o piloto está em ritmo.
    pub fn on_lap(&mut self, laps: &[&Lap], in_rhythm: bool) -> Option<&'static str> {
        let (last, others) = laps.split_last()?;
        let best = laps.len() >= MIN_LAPS && others.iter().all(|l| last.time_ms < l.time_ms);
        let text = if best {
            GOOD_LAP
        } else if in_rhythm && !self.rhythm_said {
            IN_RHYTHM
        } else {
            return None;
        };
        // Um flashback para trás do último elogio não o apaga (já se ouviu), mas a conta das
        // voltas recomeça aí.
        if self.count >= MAX
            || self
                .said
                .is_some_and(|l| last.number.abs_diff(l) < EVERY_LAPS)
        {
            return None;
        }
        self.said = Some(last.number);
        self.count += 1;
        self.rhythm_said |= text == IN_RHYTHM;
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testlaps::{make_lap, track};

    /// Diz em que voltas se elogia, com estes tempos (ms); `ritmo`: a partir de que volta.
    fn elogios(tempos: &[u32], ritmo: usize) -> Vec<(u8, &'static str)> {
        let laps: Vec<Lap> = (1u8..)
            .zip(tempos)
            .map(|(n, &t)| {
                let mut l = make_lap(n, &track());
                l.time_ms = t;
                l
            })
            .collect();
        let mut p = Praise::default();
        (1..=laps.len())
            .filter_map(|n| {
                let ate: Vec<&Lap> = laps[..n].iter().collect();
                p.on_lap(&ate, n >= ritmo).map(|t| (n as u8, t))
            })
            .collect()
    }

    #[test]
    fn the_best_lap_is_praised_but_not_every_time() {
        // As duas primeiras não contam; a 4 é a melhor; a 5 também, mas é logo a seguir.
        let t = [90_000, 89_000, 89_500, 88_900, 88_800, 89_100];
        assert_eq!(elogios(&t, 99), [(4, GOOD_LAP)]);
        // Cinco voltas depois, sim. Um tempo igual ao melhor não é a melhor volta.
        let t = [
            90_000, 89_500, 89_000, 89_000, 89_300, 89_300, 89_300, 88_500,
        ];
        assert_eq!(elogios(&t, 99), [(3, GOOD_LAP), (8, GOOD_LAP)]);
        // Sempre a melhorar (o carro fica mais leve): há um teto.
        let t: Vec<u32> = (0..60).map(|n| 90_000 - n * 10).collect();
        assert_eq!(elogios(&t, 99).len(), usize::from(MAX));
    }

    #[test]
    fn the_rhythm_is_said_once() {
        let mut t = vec![89_050; 14];
        assert_eq!(elogios(&t, 5), [(5, IN_RHYTHM)]);
        assert_eq!(elogios(&t, 99), []);
        // Se a melhor volta acabou de ser elogiada, fica para depois.
        t[3] = 89_000;
        assert_eq!(elogios(&t, 5), [(4, GOOD_LAP), (9, IN_RHYTHM)]);
    }
}
