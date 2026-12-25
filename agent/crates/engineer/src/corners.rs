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
/// Dois toques no travão até esta distância (m) um do outro, sem o carro ganhar velocidade
/// entre eles, são a mesma travagem.
pub(crate) const SAME_BRAKING_GAP_M: f32 = 60.0;
/// Dois pontos mais lentos até esta distância (m) um do outro são a mesma curva.
pub(crate) const SAME_APEX_M: f32 = 50.0;
/// Quanto a velocidade (km/h) pode oscilar entre os dois toques (o jogo dá-a em inteiros).
const SAME_BRAKING_KMH: f32 = 1.0;
/// Distância (m) para cada lado do ponto mais lento onde a velocidade já tem de ser maior.
const DIP_SIDE_M: f32 = 15.0;
/// Volante a partir do qual o carro já está a virar (−1–1).
const STEER_ON: f32 = 0.10;
/// Placas de travagem habituais (m antes da curva).
pub const BOARDS_M: [f32; 4] = [200.0, 150.0, 100.0, 50.0];
/// Distância (m) até uma placa para a frase usar a placa em vez de metros.
const BOARD_SNAP_M: f32 = 20.0;
/// Distância máxima (m) dita ao piloto antes da curva.
const MAX_SPOKEN_M: f32 = 250.0;
/// Diferença (m) de travagem ou de acelerador a partir da qual não se diz o conselho: é má medição
/// ou outra maneira de fazer a curva. É também o maior número de metros que a voz tem gravado.
const MAX_GAP_ADVICE_M: f32 = 100.0;
/// Margem (m) antes da meta para o fim da janela da última curva.
const END_MARGIN_M: f32 = 30.0;
/// Máximo de curvas por volta (proteção contra dados estranhos).
pub const MAX_CORNERS: usize = 40;

/// Uma curva, medida numa volta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    /// Número da curva: o oficial da pista (ver [`crate::official`]) ou, sem ele, 1, 2, 3…
    /// pela ordem na volta.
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
    /// Frase curta para o rádio, em português de Portugal (a do primeiro problema).
    pub message: String,
    /// Uma frase para cada problema, pela mesma ordem de `findings` (para quando o piloto
    /// silenciou o tema do primeiro).
    pub messages: Vec<String>,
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
        // Fim da janela um pouco antes da meta: a volta em curso pode acabar uns metros antes.
        let end = (m.throttle_m + 100.0)
            .min(s[hi].distance_m)
            .min(len - END_MARGIN_M);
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
    measure_from(seg, apex, brake_start(seg, apex))
}

/// Onde começa a travagem (índice) para o ponto mais lento `apex`.
fn brake_start(seg: &[Sample], apex: usize) -> usize {
    // Travagem: andar para trás desde o ápice enquanto há travão; sem travão, onde largou
    // o acelerador.
    let mut brake = apex;
    let braking = seg[..=apex].iter().any(|x| x.brake >= BRAKE_ON);
    loop {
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
        // O piloto pode largar o travão a meio e voltar a travar: a travagem começa no
        // primeiro toque.
        match braking.then(|| earlier_tap(&seg[..=brake])).flatten() {
            Some(i) => brake = i,
            None => return brake,
        }
    }
}

/// As medidas da curva, com a travagem a começar em `brake`.
fn measure_from(seg: &[Sample], apex: usize, brake: usize) -> Corner {
    let a = seg[apex];
    let mut turn = apex;
    while turn > brake && seg[turn - 1].steer.abs() >= STEER_ON {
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

/// O fim do toque no travão antes do que começa na última amostra, se for a mesma travagem (ver
/// [`SAME_BRAKING_GAP_M`]).
fn earlier_tap(seg: &[Sample]) -> Option<usize> {
    let (now, before) = seg.split_last()?;
    before
        .iter()
        .enumerate()
        .rev()
        .take_while(|(_, x)| {
            now.distance_m - x.distance_m <= SAME_BRAKING_GAP_M
                && x.speed_kmh >= now.speed_kmh - SAME_BRAKING_KMH
        })
        .find(|(_, x)| x.brake >= BRAKE_ON)
        .map(|(i, _)| i)
}

/// O início do toque no travão mais perto de onde a referência trava (`want`, a menos de
/// [`SAME_BRAKING_GAP_M`]), se for uma travagem para esta curva. Numa chicane com duas
/// travagens, um nada de velocidade ganha entre elas muda a que se lê: conta a da referência.
///
/// Um toque leve muito antes, de que o carro logo recupera, não é: até à travagem lida, a
/// velocidade tem de ficar pelo menos [`MIN_DROP_KMH`] abaixo da do toque, sem recuperar outro
/// tanto (seria outra curva).
fn tap_near(seg: &[Sample], apex: usize, read: usize, want: f32) -> Option<usize> {
    let on = |i: usize| seg[i].brake >= BRAKE_ON;
    let same_corner = |i: usize| {
        let released = (i..apex).find(|&k| !on(k)).unwrap_or(apex);
        let (mut low, mut top) = (f32::MAX, f32::MIN);
        for x in &seg[released..read.max(released)] {
            low = low.min(x.speed_kmh);
            top = top.max(x.speed_kmh);
            if x.speed_kmh >= low + MIN_DROP_KMH {
                return false;
            }
        }
        i >= read || seg[i].speed_kmh >= top + MIN_DROP_KMH
    };
    let off = |i: usize| (seg[i].distance_m - want).abs();
    (0..=apex)
        .filter(|&i| on(i) && (i == 0 || !on(i - 1)))
        .filter(|&i| off(i) <= SAME_BRAKING_GAP_M && same_corner(i))
        .min_by(|&a, &b| off(a).total_cmp(&off(b)))
}

/// O ponto mais lento da curva da referência, em `seg` (só a partir de `w0`). Numa chicane com
/// dois pontos quase iguais, o que está onde a referência o tem.
fn apex_like(seg: &[Sample], w0: f32, reference: &Corner) -> Option<usize> {
    let slowest = |max_off: f32| {
        seg.iter()
            .enumerate()
            .filter(|(_, x)| {
                x.distance_m >= w0
                    && x.speed_kmh.is_finite()
                    && (x.distance_m - reference.apex_m).abs() <= max_off
            })
            .min_by(|a, b| a.1.speed_kmh.total_cmp(&b.1.speed_kmh))
            .map(|(i, _)| i)
    };
    let all = slowest(f32::INFINITY)?;
    if (seg[all].distance_m - reference.apex_m).abs() <= SAME_APEX_M {
        return Some(all);
    }
    // Só se for mesmo um ponto lento (a velocidade sobe dos dois lados), e quase tão lento.
    let near = slowest(SAME_APEX_M).filter(|&i| {
        let up = |x: Option<&Sample>| x.is_some_and(|x| x.speed_kmh > seg[i].speed_kmh);
        let far = |x: &&Sample| (x.distance_m - seg[i].distance_m).abs() >= DIP_SIDE_M;
        seg[i].speed_kmh <= seg[all].speed_kmh + MIN_DROP_KMH
            && up(seg[..i].iter().rev().find(far))
            && up(seg[i..].iter().find(far))
    });
    near.or(Some(all))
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
    // O ápice procura-se só dentro da janela da curva (os 100 m antes servem só para
    // encontrar o início da travagem), para não apanhar a curva anterior.
    let apex = apex_like(seg, w0, reference)?;
    let mut brake = brake_start(seg, apex);
    if (seg[brake].distance_m - reference.brake_m).abs() > SAME_BRAKING_GAP_M
        && let Some(i) = tap_near(seg, apex, brake, reference.brake_m)
    {
        brake = i;
    }
    Some(Corner {
        number: reference.number,
        window_m: reference.window_m,
        ..measure_from(seg, apex, brake)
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

/// O que se guarda de cada curva numa volta (para a análise curva a curva no site).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerMetric {
    /// Número da curva da referência (1, 2, 3…).
    pub corner: u8,
    /// Onde começa a travagem (m).
    pub brake_m: f32,
    pub min_speed_kmh: f32,
    /// Onde volta ao acelerador a fundo (m).
    pub throttle_m: f32,
    /// Tempo no troço da curva face à referência (ms; positivo = mais lento). `None` se não
    /// havia referência com que comparar ([`lap_measures`]).
    pub delta_ms: Option<i32>,
}

/// Mede cada curva da referência numa volta, com a numeração das curvas recebidas
/// (`corners`: quem chama mantém a numeração fixa na sessão). Só medidas reais: uma curva
/// entra só se a volta cobrir o troço inteiro (desde 100 m antes da janela até ao fim dela),
/// se a travagem começar dentro do troço e se houver acelerador a fundo antes do fim. Voltas
/// de saída, de entrada nas boxes ou cortadas por um flashback ficam sem essas curvas.
pub fn lap_metrics(lap: &Lap, reference: &Lap, corners: &[Corner]) -> Vec<CornerMetric> {
    measure_all(lap, Some(reference), corners)
}

/// As mesmas medidas sem referência com que comparar (a volta que é ela própria a referência,
/// ou uma sessão sem nenhuma volta válida): `delta_ms` fica `None`, nunca um zero inventado.
pub fn lap_measures(lap: &Lap, corners: &[Corner]) -> Vec<CornerMetric> {
    measure_all(lap, None, corners)
}

fn measure_all(lap: &Lap, reference: Option<&Lap>, corners: &[Corner]) -> Vec<CornerMetric> {
    let mine = lap.samples();
    let refs = reference.map(Lap::samples);
    let cobre = |s: &[Sample], w0: f32, w1: f32| {
        s.first().is_some_and(|f| f.distance_m <= w0 - 100.0)
            && s.last().is_some_and(|l| l.distance_m >= w1)
    };
    corners
        .iter()
        .take(MAX_CORNERS)
        .filter_map(|c| {
            let (w0, w1) = c.window_m;
            if !cobre(mine, w0, w1) || refs.is_some_and(|r| !cobre(r, w0, w1)) {
                return None;
            }
            let m = measure_like(lap, c)?;
            // Travagem "no início do troço" ou acelerador "no fim" = não se mediu (o piloto
            // já travava antes, ou nunca acelerou a fundo dentro da janela).
            let primeira = mine[mine.partition_point(|x| x.distance_m < w0 - 100.0)].distance_m;
            let ultima = mine[mine
                .partition_point(|x| x.distance_m <= w1)
                .saturating_sub(1)]
            .distance_m;
            if m.brake_m <= primeira + 0.5 || m.throttle_m >= ultima - 0.5 {
                return None;
            }
            let troco = |s: &[Sample]| Some(time_on(s, w1)? - time_on(s, w0)?);
            let delta_ms = match refs {
                None => None,
                Some(refs) => Some(
                    troco(mine)
                        .zip(troco(refs))
                        .map(|(a, b)| (a - b).round())
                        .filter(|d| d.is_finite() && d.abs() <= 60_000.0)
                        .map(|d| d as i32)?,
                ),
            };
            let ok = |v: f32| v.is_finite() && v >= 0.0;
            (ok(m.brake_m) && ok(m.min_speed_kmh) && ok(m.throttle_m)).then_some(CornerMetric {
                corner: c.number,
                brake_m: m.brake_m,
                min_speed_kmh: m.min_speed_kmh,
                throttle_m: m.throttle_m,
                delta_ms,
            })
        })
        .collect()
}

/// Numeração fixa das curvas numa sessão: as curvas da referência nova recebem o número da
/// curva fixada com o ápice mais próximo (até 50 m); as que não correspondem ficam de fora.
pub fn renumber_like(fixed: &[Corner], current: &[Corner]) -> Vec<Corner> {
    // Para cada curva fixada, a curva atual com o ápice mais próximo (até 50 m); nunca duas
    // curvas com o mesmo número (ex.: chicane que a primeira referência viu como uma só).
    let mut out: Vec<Corner> = fixed
        .iter()
        .filter_map(|f| {
            let c = current
                .iter()
                .filter(|c| (c.apex_m - f.apex_m).abs() <= SAME_APEX_M)
                .min_by(|a, b| {
                    (a.apex_m - f.apex_m)
                        .abs()
                        .total_cmp(&(b.apex_m - f.apex_m).abs())
                })?;
            Some(Corner {
                number: f.number,
                ..*c
            })
        })
        .collect();
    out.sort_by(|a, b| a.apex_m.total_cmp(&b.apex_m));
    // A mesma curva atual não pode servir duas fixadas.
    out.dedup_by(|a, b| a.apex_m == b.apex_m);
    out
}

/// Conselho para uma curva, a partir das amostras do piloto (volta completa ou em curso)
/// e da volta de referência. `None` se não perder pelo menos `min_loss_ms`, ou se o que há a
/// corrigir são só metros a mais para se dizerem ([`MAX_GAP_ADVICE_M`]).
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
    let mut findings = findings(&m, corner);
    let found = !findings.is_empty();
    findings.retain(can_be_told);
    if found && findings.is_empty() {
        return None;
    }
    let messages: Vec<String> = if findings.is_empty() {
        vec![message(corner, &m, None)]
    } else {
        findings
            .iter()
            .map(|f| message(corner, &m, Some(f)))
            .collect()
    };
    let message = messages[0].clone();
    Some(CornerAdvice {
        corner: corner.number,
        loss_ms: loss,
        findings,
        message,
        messages,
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

/// Os metros deste problema cabem num conselho ([`MAX_GAP_ADVICE_M`])?
fn can_be_told(f: &Finding) -> bool {
    match f {
        Finding::BrakesEarly { by_m }
        | Finding::BrakesLate { by_m }
        | Finding::LateThrottle { by_m } => *by_m <= MAX_GAP_ADVICE_M,
        Finding::SlowApex { .. } | Finding::Gear { .. } => true,
    }
}

/// Distância até à curva (m) dita como placa ("placa dos 100") ou em metros.
///
/// Por agora a "curva" é o ponto onde o carro começa a virar. Quando a pista tiver as
/// posições reais das placas guardadas (medidas e confirmadas), passam a usar-se essas.
/// Devolve `None` para distâncias que não fazem sentido dizer (negativas, NaN, > 250 m).
pub fn board_phrase(metres_before_corner: f32) -> Option<String> {
    let m = metres_before_corner;
    if !m.is_finite() || m <= 0.0 || m > MAX_SPOKEN_M {
        return None;
    }
    Some(match board(m) {
        Some(b) => format!("na placa dos {b}"),
        None => format!("a {} metros", ((m / 10.0).round() as u32 * 10).max(10)),
    })
}

/// Placa mais próxima (200/150/100/50) se estiver perto, senão `None`.
fn board(m: f32) -> Option<u32> {
    if !m.is_finite() || m <= 0.0 || m > MAX_SPOKEN_M {
        return None;
    }
    BOARDS_M
        .iter()
        .find(|b| (m - **b).abs() <= BOARD_SNAP_M)
        .map(|b| *b as u32)
}

fn round5(m: f32) -> i32 {
    ((m / 5.0).round() as i32 * 5).max(5)
}

/// Velocidade dita ao piloto, de 5 em 5 km/h (como os pedaços de voz gravados).
fn kmh5(v: f32) -> i32 {
    if v.is_finite() {
        ((v / 5.0).round() as i32 * 5).max(0)
    } else {
        0
    }
}

fn ordinal(g: i8) -> String {
    format!("{g}.ª")
}

/// Frase do rádio para um problema da curva, com números.
pub(crate) fn message(target: &Corner, mine: &Corner, f: Option<&Finding>) -> String {
    let n = target.number;
    match f {
        Some(Finding::BrakesEarly { by_m }) | Some(Finding::BrakesLate { by_m }) => {
            let later = matches!(f, Some(Finding::BrakesEarly { .. }));
            // As placas estão na pista: mede-se tudo a partir da mesma curva (a da referência).
            let corner = target.turn_in_m;
            match (board(corner - mine.brake_m), board(corner - target.brake_m)) {
                (Some(a), Some(b)) if a != b => {
                    format!("Curva {n}: estás a travar na placa dos {a}. Trava nos {b}.")
                }
                (_, Some(b)) if later => format!(
                    "Curva {n}: trava {} metros mais tarde, perto da placa dos {b}.",
                    round5(*by_m)
                ),
                _ => format!(
                    "Curva {n}: trava {} metros {}.",
                    round5(*by_m),
                    if later { "mais tarde" } else { "mais cedo" }
                ),
            }
        }
        Some(Finding::SlowApex { .. }) => {
            // De 5 em 5 (como a voz gravada), mas mantendo a diferença certa: arredonda o
            // alvo e a diferença, não os dois números à parte (102,6 vs 97,4 → 105 vs 100).
            let t = kmh5(target.min_speed_kmh);
            let gap = kmh5(target.min_speed_kmh - mine.min_speed_kmh).max(5);
            format!(
                "Curva {n}: leva mais velocidade, {t} km/h no meio em vez de {}.",
                (t - gap).max(0)
            )
        }
        Some(Finding::LateThrottle { by_m }) => format!(
            "Curva {n}: acelera a fundo {} metros mais cedo.",
            round5(*by_m)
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
    let brake = match board_phrase(c.turn_in_m - c.brake_m) {
        Some(p) => format!(" trava {}", p.replacen("na placa dos", "nos", 1)),
        None => String::new(),
    };
    let sep = if brake.is_empty() { "" } else { "," };
    format!(
        "Curva {}:{brake}{sep}{gear}, {} km/h no meio.",
        c.number,
        kmh5(c.min_speed_kmh)
    )
    .replace(":,", ":")
    .replace(",,", ",")
}

#[cfg(test)]
mod tests;
