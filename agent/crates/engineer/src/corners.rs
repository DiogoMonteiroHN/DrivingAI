//! Motor de regras por curva: encontra as curvas numa volta de referência, mede cada curva
//! (ponto de travagem, velocidade mínima, mudança, ponto de aceleração) e compara outra volta
//! com a referência, dizendo onde se perde tempo e o que fazer.
//!
//! Tudo local e determinista (sem IA): pensado para correr em menos de 1 ms por volta.

use drivingai_core::{Lap, Sample};

use crate::official::OfficialCorner;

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
/// Até onde (m) da curva oficial do seu número pode ir o ponto mais lento de uma zona quando salta:
/// as curvas de uma chicane estão a menos do que isto uma da outra.
const JUMP_M: f32 = 150.0;
/// Parte do troço mais comprido que dois troços têm em comum quando são a mesma zona lida inteira.
const SAME_WINDOW: f32 = 0.8;
/// Quanto a velocidade (km/h) pode oscilar entre os dois toques (o jogo dá-a em inteiros).
const SAME_BRAKING_KMH: f32 = 1.0;
/// Distância (m) para cada lado do ponto mais lento onde a velocidade já tem de ser maior.
const DIP_SIDE_M: f32 = 15.0;
/// Diferença (m) de travagem a partir da qual há alguma coisa a dizer.
const MIN_BRAKE_GAP_M: f32 = 15.0;
/// Diferença (m) de travagem ou de acelerador a partir da qual não se diz o conselho: é má medição
/// ou outra maneira de fazer a curva. É também o maior número de metros que a voz tem gravado.
const MAX_GAP_ADVICE_M: f32 = 100.0;
/// O máximo (m) que se manda travar mais tarde de cada vez, mesmo que a diferença seja maior: é
/// o conselho perigoso. Travar mais cedo não tem este limite.
const MAX_LATER_M: f32 = 15.0;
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
    /// Tocou no travão para esta curva (senão, só levantou o pé).
    pub braked: bool,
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
        braked: seg[brake].brake >= BRAKE_ON,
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

/// As duas medidas são da mesma zona de travagem: o ponto mais lento de uma cai no troço da
/// outra. Numa chicane, ou numa curva comprida, salta de um lado para o outro mais de
/// [`SAME_APEX_M`].
pub(crate) fn same_zone(a: &Corner, b: &Corner) -> bool {
    let inside = |a: &Corner, b: &Corner| (b.window_m.0..=b.window_m.1).contains(&a.apex_m);
    inside(a, b) || inside(b, a)
}

/// Os dois troços são quase o mesmo: a travagem e a saída são as mesmas, por mais longe que o ponto
/// mais lento salte (três curvas numa travagem só).
pub(crate) fn same_window(a: &Corner, b: &Corner) -> bool {
    let (a, b) = (a.window_m, b.window_m);
    a.1.min(b.1) - a.0.max(b.0) >= SAME_WINDOW * (a.1 - a.0).max(b.1 - b.0)
}

/// O ponto mais lento de `c` está longe ([`JUMP_M`]) da curva oficial com este número. Sem tabela
/// não se sabe.
fn far_from(official: &[OfficialCorner], number: u8, c: &Corner) -> bool {
    let mut it = official.iter().filter(|o| o.number == number);
    it.any(|o| (o.at_m - c.apex_m).abs() > JUMP_M)
}

/// `c` pode levar este número ao lado destas curvas já numeradas: nenhum repetido nem fora de
/// ordem.
pub(crate) fn in_order(numbered: &[Corner], c: &Corner, number: u8) -> bool {
    numbered.iter().all(|n| {
        (n.apex_m < c.apex_m && n.number < number) || (n.apex_m > c.apex_m && n.number > number)
    })
}

/// As zonas de agora que estão num sítio de `fixed` (para cada um, a do ponto mais lento mais
/// próximo, até 50 m): a posição do sítio em `fixed`, a zona e a distância (m) entre os dois.
fn at_places<'a>(fixed: &[Corner], current: &'a [Corner]) -> Vec<(usize, &'a Corner, f32)> {
    let closest = |f: &Corner| {
        let off = |c: &'a Corner| (c, (c.apex_m - f.apex_m).abs());
        let near = current.iter().map(off).filter(|(_, d)| *d <= SAME_APEX_M);
        near.min_by(|a, b| a.1.total_cmp(&b.1))
    };
    let places = fixed.iter().enumerate();
    places
        .filter_map(|(i, f)| closest(f).map(|(c, d)| (i, c, d)))
        .collect()
}

/// As zonas de agora em sítios que ainda não tiveram número (`fixed`: os que tiveram).
pub(crate) fn new_places(fixed: &[Corner], current: &[Corner]) -> Vec<Corner> {
    let known = at_places(fixed, current);
    let new = |c: &&Corner| known.iter().all(|(_, k, _)| k.apex_m != c.apex_m);
    current.iter().filter(new).copied().collect()
}

/// Numeração fixa das curvas numa sessão: cada curva da referência nova recebe o número que já
/// tem em `fixed`; as que não correspondem a nenhuma ficam de fora. Reconhece-se uma curva pelo
/// ponto mais lento (até 50 m) ou, se ele saltou, por ser a mesma zona de travagem
/// ([`same_zone`]). Nunca há dois números iguais nem fora de ordem.
///
/// O troço de medição acaba depois da curva e pode apanhar a seguinte: com tabela (`official`), uma
/// zona de outro troço só leva o número se estiver perto da curva oficial dele ([`JUMP_M`]).
///
/// `fixed` pode ter o mesmo número em dois sítios: a zona já teve o ponto mais lento em ambos. Se
/// passarem a ser duas curvas, fica com ele a do primeiro.
///
/// O que nunca muda de número é o sítio. Uma travagem que já se leu como duas curvas, cada uma com
/// o seu, leva o da parte onde estiver o ponto mais lento quando se lê outra vez inteira: aí a
/// mesma travagem pode ter mais de um número na sessão.
pub fn renumber_like(
    official: &[OfficialCorner],
    fixed: &[Corner],
    current: &[Corner],
) -> Vec<Corner> {
    let mut pairs: Vec<(u8, f32, u8, Corner)> = Vec::new();
    for (i, c, off) in at_places(fixed, current) {
        let number = fixed[i].number;
        let again = fixed[..i].iter().any(|f| f.number == number);
        pairs.push((u8::from(again), off, number, *c));
    }
    for c in new_places(fixed, current) {
        let zone = fixed.iter().filter(|f| {
            same_zone(f, &c) && (same_window(f, &c) || !far_from(official, f.number, &c))
        });
        pairs.extend(zone.map(|f| (2, (c.apex_m - f.apex_m).abs(), f.number, c)));
    }
    pairs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut out: Vec<Corner> = Vec::new();
    for (_, _, number, c) in pairs {
        if in_order(&out, &c, number) {
            out.push(Corner { number, ..c });
        }
    }
    out.sort_by(|a, b| a.apex_m.total_cmp(&b.apex_m));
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
    if let Some(Finding::BrakesEarly { by_m }) = findings.first_mut() {
        // Uma curva à espera de que outra volta confirme uma travagem nova (ver [`crate::zones`])
        // ainda tem a de antes: nunca se manda travar depois do que a própria referência fez.
        let there = measure_like(reference, corner).filter(|r| r.braked);
        let gap = there.map_or(0.0, |r| r.brake_m.min(corner.brake_m) - m.brake_m);
        if gap > MIN_BRAKE_GAP_M {
            *by_m = gap;
        } else {
            findings.remove(0);
        }
    }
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

/// O que há a corrigir na curva `mine`, medida como `target` ([`measure_like`]), do primeiro para o último.
pub(crate) fn findings(mine: &Corner, target: &Corner) -> Vec<Finding> {
    let mut f = Vec::new();
    // Só travagem com travagem: o pé levanta-se antes de onde se travaria.
    let brake = if mine.braked && target.braked {
        mine.brake_m - target.brake_m
    } else {
        0.0
    };
    if brake < -MIN_BRAKE_GAP_M {
        f.push(Finding::BrakesEarly { by_m: -brake });
    } else if brake > MIN_BRAKE_GAP_M && mine.min_speed_kmh < target.min_speed_kmh - 5.0 {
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
pub(crate) fn can_be_told(f: &Finding) -> bool {
    match f {
        Finding::BrakesEarly { by_m }
        | Finding::BrakesLate { by_m }
        | Finding::LateThrottle { by_m } => *by_m <= MAX_GAP_ADVICE_M,
        Finding::SlowApex { .. } | Finding::Gear { .. } => true,
    }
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
///
/// A travagem diz-se só pela diferença para a referência do próprio piloto. Placas ("na placa dos
/// 100") ou metros até à curva, só quando a pista tiver as posições reais das placas, medidas e
/// confirmadas; hoje nenhuma tem. Contadas a partir de onde o piloto começa a virar o volante,
/// davam "Trava nos 50." a quem vira cedo, onde a placa é a dos 100. As frases das placas
/// continuam gravadas, por usar, e [`crate::speech::pieces`] conhece-as.
pub(crate) fn message(target: &Corner, mine: &Corner, f: Option<&Finding>) -> String {
    let n = target.number;
    match f {
        Some(Finding::BrakesEarly { by_m }) => format!(
            "Curva {n}: trava {} metros mais tarde.",
            round5(by_m.min(MAX_LATER_M))
        ),
        Some(Finding::BrakesLate { by_m }) => {
            format!("Curva {n}: trava {} metros mais cedo.", round5(*by_m))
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

/// Briefing de uma curva para iniciantes: mudança e velocidade (onde travar não se diz: ver
/// [`message`]).
pub fn corner_brief(c: &Corner) -> String {
    let gear = if c.apex_gear > 0 {
        format!("em {}, ", ordinal(c.apex_gear))
    } else {
        String::new()
    };
    format!(
        "Curva {}: {gear}{} km/h no meio.",
        c.number,
        kmh5(c.min_speed_kmh)
    )
}

#[cfg(test)]
mod tests;
