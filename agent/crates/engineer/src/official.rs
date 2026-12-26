//! Numeração oficial das curvas: a mesma dos mapas do circuito, das transmissões e dos
//! outros simuladores. O jogo não a publica; a tabela (`official/table.rs`) é gerada por
//! `scripts/curvas_oficiais.py`, que explica de onde vem cada número.
//!
//! Uma pista sem tabela confirmada continua numerada pela ordem das travagens: melhor sem
//! número oficial do que com um errado.

use crate::corners::{Corner, in_order, new_places, renumber_like};

mod table;

/// Uma pista com numeração oficial confirmada (posições no traçado do OpenStreetMap).
#[derive(Debug, Clone, Copy)]
struct OfficialTrack {
    /// `trackId` do F1 25.
    track_id: i8,
    /// Comprimento do traçado de onde saíram as posições (m).
    length_m: f32,
    /// Metros desde a meta de cada curva; a primeira é a curva 1.
    corners_m: &'static [u16],
}

/// Uma curva oficial da pista, em metros da volta do jogo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OfficialCorner {
    pub number: u8,
    pub at_m: f32,
}

/// Diferença máxima entre o comprimento da pista no jogo e o do traçado: acima disto não é o
/// mesmo circuito (outra variante) e a tabela não serve.
const MAX_LENGTH_DIFF: f32 = 0.03;
/// Distância máxima (m) do ponto mais lento à curva oficial mais próxima. Uma curva longa tem
/// uns 200–300 m e o ponto mais lento pode estar em qualquer lado dela.
const NEAR_M: f32 = 120.0;
/// Quando a curva mais próxima já é de outra travagem (chicane), aceita-se a do lado até aqui.
const NEXT_BEST_M: f32 = 60.0;

/// As curvas oficiais de uma pista do F1 25, à escala do comprimento que o jogo diz. Vazio se
/// a pista não tiver tabela confirmada ou se o comprimento não bater.
pub fn official_corners(track_id: i8, track_length_m: f32) -> Vec<OfficialCorner> {
    let Some(t) = table::TRACKS.iter().find(|t| t.track_id == track_id) else {
        return Vec::new();
    };
    let k = track_length_m / t.length_m;
    if !k.is_finite() || (k - 1.0).abs() > MAX_LENGTH_DIFF {
        return Vec::new();
    }
    t.corners_m
        .iter()
        .zip(1u8..)
        .map(|(&m, number)| OfficialCorner {
            number,
            at_m: f32::from(m) * k,
        })
        .collect()
}

/// Dá a cada zona de travagem (`current`) o número oficial da curva onde está o ponto mais
/// lento. As que já têm número nesta sessão (`fixed`, ver [`renumber_like`]) mantêm-no, mesmo que
/// o ponto mais lento já esteja mais perto de outra curva. Nunca há dois números iguais nem fora
/// de ordem, também face às que esta volta não tem, e uma zona sem curva oficial por perto fica
/// de fora.
///
/// Sem curvas oficiais (`official` vazio), é a numeração da app: a de `fixed` ou, se ainda
/// não houver, a ordem das travagens.
pub fn number_corners(
    official: &[OfficialCorner],
    fixed: &[Corner],
    current: &[Corner],
) -> Vec<Corner> {
    if official.is_empty() && fixed.is_empty() {
        return current.to_vec();
    }
    let mut out = renumber_like(official, fixed, current);
    // Um sítio que já teve número (dado agora à outra parte da chicane) não leva um diferente.
    let mut new = new_places(fixed, current);
    new.retain(|c| out.iter().all(|o| o.apex_m != c.apex_m));
    // Um par (zona, curva) de cada vez, do mais próximo para o mais afastado.
    while let Some((c, number)) = best_pair(official, fixed, &out, &new) {
        let i = out.partition_point(|o| o.apex_m < c.apex_m);
        out.insert(i, Corner { number, ..c });
        new.retain(|n| n.apex_m != c.apex_m);
    }
    out
}

/// A zona ainda sem número (`new`) mais próxima de uma curva oficial livre, sem trocar a ordem.
fn best_pair(
    official: &[OfficialCorner],
    fixed: &[Corner],
    numbered: &[Corner],
    new: &[Corner],
) -> Option<(Corner, u8)> {
    let mut best: Option<(f32, Corner, u8)> = None;
    for c in new {
        let gap = |o: &OfficialCorner| (o.at_m - c.apex_m).abs();
        let nearest = official.iter().map(gap).fold(f32::INFINITY, f32::min);
        for o in official {
            let d = gap(o);
            let max = if d <= nearest { NEAR_M } else { NEXT_BEST_M };
            if d <= max
                && best.is_none_or(|(b, ..)| d < b)
                && in_order(numbered, c, o.number)
                && in_order(fixed, c, o.number)
            {
                best = Some((d, *c, o.number));
            }
        }
    }
    best.map(|(_, c, n)| (c, n))
}

#[cfg(test)]
mod tests;
