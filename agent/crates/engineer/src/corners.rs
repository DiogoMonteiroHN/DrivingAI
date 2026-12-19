//! Motor de regras por curva: encontra as curvas numa volta de referência, mede cada curva
//! (ponto de travagem, velocidade mínima, mudança, ponto de aceleração) e compara outra volta
//! com a referência, dizendo onde se perde tempo e o que fazer — com as placas de travagem.
//!
//! Tudo local e determinista (sem IA): pensado para correr em menos de 1 ms por volta.

use drivingai_core::{Lap, Sample};

/// Queda mínima de velocidade (km/h) para contar como curva.
const MIN_DROP_KMH: f32 = 20.0;
/// Travão a partir do qual se considera que o piloto está a travar (0–1).
const BRAKE_ON: f32 = 0.10;
/// Acelerador a partir do qual se considera aceleração total (0–1).
const THROTTLE_FULL: f32 = 0.90;
/// Volante a partir do qual o carro já está a virar (−1–1).
const STEER_ON: f32 = 0.10;
/// Placas de travagem habituais (m antes da curva).
pub const BOARDS_M: [f32; 4] = [200.0, 150.0, 100.0, 50.0];
/// Distância (m) até uma placa para a frase usar a placa em vez de metros.
const BOARD_SNAP_M: f32 = 20.0;
/// Máximo de curvas por volta (proteção contra dados estranhos).
pub const MAX_CORNERS: usize = 40;

/// Uma curva, medida numa volta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    /// Número da curva (1, 2, 3…) pela ordem na volta.
    pub number: u8,
    /// Onde a velocidade é mínima (m).
    pub apex_m: f32,
    pub min_speed_kmh: f32,
    pub apex_gear: i8,
    /// Onde começa a travagem (m). Se o piloto só levanta o pé, onde larga o acelerador.
    pub brake_m: f32,
    /// Onde o carro começa a virar (m): é a "curva" para as placas de travagem.
    pub turn_in_m: f32,
    /// Onde volta ao acelerador a fundo (m).
    pub throttle_m: f32,
    /// Troço usado para comparar tempos: [início, fim] em metros.
    pub window_m: (f32, f32),
}

/// O que corrigir numa curva, da mais importante para a menos.
#[derive(Debug, Clone, PartialEq)]
pub enum Finding {
    /// Trava antes da referência (`by_m` metros mais cedo).
    BrakesEarly { by_m: f32 },
    /// Trava depois da referência e perde tempo (passa do ponto).
    BrakesLate { by_m: f32 },
    /// Velocidade mínima abaixo da referência.
    SlowApex { by_kmh: f32 },
    /// Acelera a fundo depois da referência.
    LateThrottle { by_m: f32 },
    /// Mudança diferente no ponto mais lento.
    Gear { yours: i8, target: i8 },
}

/// Conselho para uma curva.
#[derive(Debug, Clone, PartialEq)]
pub struct CornerAdvice {
    pub corner: u8,
    /// Tempo perdido na curva face à referência (ms). Negativo = ganho.
    pub loss_ms: f32,
    pub findings: Vec<Finding>,
    /// Frase curta para o rádio, em português de Portugal.
    pub message: String,
}

/// Encontra as curvas de uma volta (normalmente a melhor volta ou a volta-alvo).
pub fn detect_corners(lap: &Lap) -> Vec<Corner> {
    let s = lap.samples();
    let mut apexes: Vec<usize> = Vec::new();
    let mut peak = f32::MIN;
    let mut dip: Option<usize> = None;
    for (i, x) in s.iter().enumerate() {
        let v = x.speed_kmh;
        if !v.is_finite() {
            continue;
        }
        match dip {
            None => {
                if v > peak {
                    peak = v;
                } else if v < peak - MIN_DROP_KMH {
                    dip = Some(i);
                }
            }
            Some(m) => {
                if v < s[m].speed_kmh {
                    dip = Some(i);
                } else if v > s[m].speed_kmh + MIN_DROP_KMH {
                    apexes.push(m);
                    dip = None;
                    peak = v;
                    if apexes.len() >= MAX_CORNERS {
                        break;
                    }
                }
            }
        }
    }
    // Curva no fim da volta que não chegou a sair (ex.: última chicane antes da meta).
    if let Some(m) = dip
        && apexes.len() < MAX_CORNERS
    {
        apexes.push(m);
    }

    let len = lap.track_length_m;
    let mut out = Vec::with_capacity(apexes.len());
    for (k, &a) in apexes.iter().enumerate() {
        let lo = if k == 0 { 0 } else { (apexes[k - 1] + a) / 2 };
        let hi = apexes.get(k + 1).map_or(s.len() - 1, |&n| (a + n) / 2);
        let m = measure(&s[lo..=hi], a - lo);
        let start = (m.brake_m - 50.0).max(s[lo].distance_m);
        let end = (m.throttle_m + 100.0).min(s[hi].distance_m).min(len);
        out.push(Corner {
            number: (k + 1) as u8,
            window_m: (start, end.max(start)),
            ..m
        });
    }
    out
}

/// Mede uma curva num troço de amostras, a partir do índice do ponto mais lento.
fn measure(seg: &[Sample], apex: usize) -> Corner {
    let a = seg[apex];
    // Travagem: andar para trás desde o ápice enquanto há travão; sem travão, onde largou
    // o acelerador.
    let mut brake = apex;
    let braking = seg[..=apex].iter().any(|x| x.brake >= BRAKE_ON);
    while brake > 0 {
        let p = seg[brake - 1];
        let still = if braking {
            p.brake >= BRAKE_ON || seg[brake].brake < BRAKE_ON
        } else {
            p.throttle < THROTTLE_FULL
        };
        if !still {
            break;
        }
        brake -= 1;
    }
    let mut turn = apex;
    while turn > 0 && seg[turn - 1].steer.abs() >= STEER_ON {
        turn -= 1;
    }
    let throttle = seg[apex..]
        .iter()
        .find(|x| x.throttle >= THROTTLE_FULL)
        .unwrap_or(&seg[seg.len() - 1]);
    Corner {
        number: 0,
        apex_m: a.distance_m,
        min_speed_kmh: a.speed_kmh,
        apex_gear: a.gear,
        brake_m: seg[brake].distance_m,
        turn_in_m: seg[turn].distance_m,
        throttle_m: throttle.distance_m,
        window_m: (0.0, 0.0),
    }
}

/// Mede, noutra volta, a mesma curva da referência (procura perto do ápice de referência).
pub fn measure_like(lap: &Lap, reference: &Corner) -> Option<Corner> {
    measure_like_samples(lap.samples(), reference)
}

/// Como [`measure_like`], mas sobre amostras soltas (por exemplo, a volta em curso).
pub fn measure_like_samples(s: &[Sample], reference: &Corner) -> Option<Corner> {
    let (w0, w1) = reference.window_m;
    let lo = s.partition_point(|x| x.distance_m < w0 - 100.0);
    let hi = s.partition_point(|x| x.distance_m <= w1);
    if hi <= lo {
        return None;
    }
    let seg = &s[lo..hi];
    let apex = seg
        .iter()
        .enumerate()
        .filter(|(_, x)| x.speed_kmh.is_finite())
        .min_by(|a, b| a.1.speed_kmh.total_cmp(&b.1.speed_kmh))?
        .0;
    Some(Corner {
        number: reference.number,
        window_m: reference.window_m,
        ..measure(seg, apex)
    })
}

/// Tempo (ms) na distância `d`, interpolado entre amostras. `None` fora das amostras.
pub fn time_on(s: &[Sample], d: f32) -> Option<f32> {
    let (first, last) = (s.first()?, s.last()?);
    if !d.is_finite() || d < first.distance_m || d > last.distance_m {
        return None;
    }
    let i = s.partition_point(|x| x.distance_m < d);
    let after = s[i.min(s.len() - 1)];
    let before = if i == 0 { after } else { s[i - 1] };
    let span = after.distance_m - before.distance_m;
    if span <= 0.0 {
        return Some(after.time_ms as f32);
    }
    let k = (d - before.distance_m) / span;
    Some(before.time_ms as f32 + k * (after.time_ms as f32 - before.time_ms as f32))
}

/// Conselho para uma curva, a partir das amostras do piloto (volta completa ou em curso)
/// e da volta de referência. `None` se não perder pelo menos `min_loss_ms`.
pub fn advise(
    mine: &[Sample],
    reference: &Lap,
    corner: &Corner,
    min_loss_ms: f32,
) -> Option<CornerAdvice> {
    let (w0, w1) = corner.window_m;
    let loss = (time_on(mine, w1)? - time_on(mine, w0)?)
        - (reference.time_at(w1)? - reference.time_at(w0)?);
    if !loss.is_finite() || loss < min_loss_ms {
        return None;
    }
    let m = measure_like_samples(mine, corner)?;
    let findings = findings(&m, corner);
    let message = message(corner, &m, &findings);
    Some(CornerAdvice {
        corner: corner.number,
        loss_ms: loss,
        findings,
        message,
    })
}

/// Compara uma volta com a referência e devolve os conselhos, da curva onde se perde mais
/// tempo para a que se perde menos. Só curvas com perda acima de `min_loss_ms`.
pub fn compare(
    lap: &Lap,
    reference: &Lap,
    corners: &[Corner],
    min_loss_ms: f32,
) -> Vec<CornerAdvice> {
    if !lap.is_complete() {
        return Vec::new();
    }
    let mut out: Vec<CornerAdvice> = corners
        .iter()
        .filter_map(|c| advise(lap.samples(), reference, c, min_loss_ms))
        .collect();
    out.sort_by(|a, b| b.loss_ms.total_cmp(&a.loss_ms));
    out
}

fn findings(mine: &Corner, target: &Corner) -> Vec<Finding> {
    let mut f = Vec::new();
    let brake = mine.brake_m - target.brake_m;
    if brake < -15.0 {
        f.push(Finding::BrakesEarly { by_m: -brake });
    } else if brake > 15.0 && mine.min_speed_kmh < target.min_speed_kmh - 5.0 {
        f.push(Finding::BrakesLate { by_m: brake });
    }
    let apex = target.min_speed_kmh - mine.min_speed_kmh;
    if apex > 5.0 {
        f.push(Finding::SlowApex { by_kmh: apex });
    }
    let thr = mine.throttle_m - target.throttle_m;
    if thr > 20.0 {
        f.push(Finding::LateThrottle { by_m: thr });
    }
    if mine.apex_gear != target.apex_gear && mine.apex_gear > 0 && target.apex_gear > 0 {
        f.push(Finding::Gear {
            yours: mine.apex_gear,
            target: target.apex_gear,
        });
    }
    f
}

/// Distância até à curva (m) dita como placa ("placa dos 100") ou em metros.
///
/// Por agora a "curva" é o ponto onde o carro começa a virar. Quando a pista tiver as
/// posições reais das placas guardadas (medidas e confirmadas), passam a usar-se essas.
pub fn board_phrase(metres_before_corner: f32) -> String {
    let m = metres_before_corner.max(0.0);
    match BOARDS_M.iter().find(|b| (m - **b).abs() <= BOARD_SNAP_M) {
        Some(b) => format!("na placa dos {}", *b as u32),
        None => format!("a {} metros", (m / 10.0).round() as u32 * 10),
    }
}

fn ordinal(g: i8) -> String {
    format!("{g}.ª")
}

/// Frase do rádio para a curva: só o problema principal, com números.
fn message(target: &Corner, mine: &Corner, f: &[Finding]) -> String {
    let n = target.number;
    let before = |c: &Corner| c.turn_in_m - c.brake_m;
    match f.first() {
        Some(Finding::BrakesEarly { .. }) | Some(Finding::BrakesLate { .. }) => format!(
            "Curva {n}: estás a travar {}. Trava {}.",
            board_phrase(before(mine)),
            board_phrase(before(target)).replacen("na placa dos", "nos", 1)
        ),
        Some(Finding::SlowApex { .. }) => format!(
            "Curva {n}: leva mais velocidade, {} km/h no meio em vez de {}.",
            target.min_speed_kmh.round() as i32,
            mine.min_speed_kmh.round() as i32
        ),
        Some(Finding::LateThrottle { by_m }) => format!(
            "Curva {n}: acelera a fundo {} metros mais cedo.",
            (by_m / 5.0).round() as i32 * 5
        ),
        Some(Finding::Gear { target: g, .. }) => {
            format!("Curva {n}: faz a curva em {}.", ordinal(*g))
        }
        None => format!("Curva {n}: perdes tempo aqui, segue a linha da referência."),
    }
}

/// Briefing de uma curva para iniciantes: placa, mudança e velocidade.
pub fn corner_brief(c: &Corner) -> String {
    let gear = if c.apex_gear > 0 {
        format!(", em {}", ordinal(c.apex_gear))
    } else {
        String::new()
    };
    format!(
        "Curva {}: trava {}{gear}, {} km/h no meio.",
        c.number,
        board_phrase(c.turn_in_m - c.brake_m).replacen("na placa dos", "nos", 1),
        c.min_speed_kmh.round() as i32
    )
}

#[cfg(test)]
mod tests;
