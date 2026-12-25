//! As zonas de medição das curvas, de uma volta de referência para a seguinte.
//!
//! Uma chicane com duas travagens tem dois pontos quase igualmente lentos: a melhor volta pode
//! ter o mínimo (ou a travagem que se lê) na segunda parte e as outras na primeira. Se a zona
//! viesse só dessa volta, as seguintes ficavam por medir ou medidas uma centena de metros mais
//! à frente. Por isso, quando a referência muda:
//!
//! - uma curva que a volta nova também tem (o mesmo ponto lento, a travar perto do mesmo sítio)
//!   mantém a zona, com as medidas da volta nova;
//! - uma curva medida no mesmo sítio em [`HABIT_LAPS`] voltas, e que a volta nova trava a mais
//!   de [`SAME_BRAKING_GAP_M`], fica como estava até outra volta confirmar a mudança;
//! - o resto vem da volta nova.

use drivingai_core::Lap;

use crate::corners::{Corner, SAME_APEX_M, SAME_BRAKING_GAP_M, detect_corners, measure_like};

/// Voltas (além da de referência) a travar no mesmo sítio para ser esse o sítio do costume.
const HABIT_LAPS: u16 = 2;

/// O que se sabe de uma zona além das medidas.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Habit {
    /// Voltas medidas no mesmo sítio.
    laps: u16,
    /// A referência faz esta curva de outra maneira: a zona dela (`Some(None)`: não tem
    /// nenhuma), à espera de outra volta que o confirme.
    doubt: Option<Option<Corner>>,
}

/// As travagens de uma referência, por ordem na volta.
#[derive(Debug, Clone, Default)]
pub(crate) struct Zones {
    corners: Vec<Corner>,
    habits: Vec<Habit>,
}

/// As duas medidas são da mesma travagem da mesma curva?
fn same_place(a: &Corner, b: &Corner) -> bool {
    (a.apex_m - b.apex_m).abs() <= SAME_APEX_M
        && (a.brake_m - b.brake_m).abs() <= SAME_BRAKING_GAP_M
}

impl Zones {
    /// Zonas já conhecidas (por exemplo, as da sessão), sem se saber em quantas voltas.
    pub(crate) fn known(corners: &[Corner]) -> Self {
        Self {
            corners: corners.to_vec(),
            habits: vec![Habit::default(); corners.len()],
        }
    }

    pub(crate) fn corners(&self) -> &[Corner] {
        &self.corners
    }

    pub(crate) fn clear(&mut self) {
        self.corners.clear();
        self.habits.clear();
    }

    /// As zonas com `lap` como referência nova, a partir das de agora.
    pub(crate) fn with_reference(&self, lap: &Lap) -> Self {
        let mut found: Vec<(Corner, Option<Habit>)> =
            detect_corners(lap).into_iter().map(|c| (c, None)).collect();
        // As que são as mesmas de antes ficam com a história que tinham.
        let mut lost = Vec::new();
        for (old, habit) in self.corners.iter().zip(&self.habits) {
            match found
                .iter_mut()
                .find(|(c, h)| h.is_none() && same_place(c, old))
            {
                Some((_, h)) => {
                    *h = Some(Habit {
                        laps: habit.laps,
                        doubt: None,
                    });
                }
                None => lost.push((*old, *habit)),
            }
        }
        for (old, habit) in lost {
            let kept = match measure_like(lap, &old).filter(|m| same_place(m, &old)) {
                Some(m) => (m, None),
                None if habit.laps >= HABIT_LAPS => (old, Some(())),
                None => continue,
            };
            // O que a volta nova tem no lugar dela (a mesma travagem lida noutro sítio).
            let inside = |a: &Corner, b: &Corner| (b.window_m.0..=b.window_m.1).contains(&a.apex_m);
            let mut instead = None;
            found.retain(|(c, h)| {
                let here = h.is_none() && (inside(c, &old) || inside(&old, c));
                if here {
                    instead = Some(*c);
                }
                !here
            });
            found.push((
                kept.0,
                Some(Habit {
                    laps: habit.laps,
                    doubt: kept.1.map(|()| instead),
                }),
            ));
        }
        found.sort_by(|a, b| a.0.apex_m.total_cmp(&b.0.apex_m));
        for (i, (c, _)) in found.iter_mut().enumerate() {
            c.number = (i + 1).min(usize::from(u8::MAX)) as u8;
        }
        Self {
            corners: found.iter().map(|f| f.0).collect(),
            habits: found.iter().map(|f| f.1.unwrap_or_default()).collect(),
        }
    }

    /// Mais uma volta completa: conta onde se travou e, se for a segunda a fazer a curva como a
    /// referência, aceita a mudança. Devolve se alguma zona mudou.
    pub(crate) fn on_lap(&mut self, lap: &Lap) -> bool {
        let mut changed = false;
        let mut i = 0;
        while i < self.corners.len() {
            let (old, habit) = (self.corners[i], &mut self.habits[i]);
            if measure_like(lap, &old).is_some_and(|m| same_place(&m, &old)) {
                habit.laps = habit.laps.saturating_add(1);
                i += 1;
                continue;
            }
            match habit.doubt {
                Some(Some(new)) => {
                    if measure_like(lap, &new).is_some_and(|m| same_place(&m, &new)) {
                        self.corners[i] = Corner {
                            number: old.number,
                            ..new
                        };
                        *habit = Habit {
                            laps: 1,
                            doubt: None,
                        };
                        changed = true;
                    }
                    i += 1;
                }
                // A referência já não tem esta curva, e esta volta também não.
                Some(None) => {
                    self.corners.remove(i);
                    self.habits.remove(i);
                    changed = true;
                }
                None => i += 1,
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests;
