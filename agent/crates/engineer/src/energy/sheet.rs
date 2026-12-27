//! A ficha de uma reta: o que a bateria e o carro fizeram entre a saída de uma curva e a travagem da
//! seguinte. A mesma conta serve para o que chega do jogo e para as voltas guardadas (canais de 5 em 5
//! metros): quem a chama só dá os pontos ([`Point`]).
//!
//! ⚠️ POR CONFIRMAR no jogo: que a potência elétrica fica mesmo a zero quando a bateria acaba, e com que
//! carga isso acontece. Em 2026 o regulamento corta-a também a velocidades altas, com bateria: por isso só
//! conta como "ficou sem bateria" se, além de não haver potência, a carga estiver no fundo ([`EMPTY_J`]).

use crate::corners::{Corner, MAX_CORNERS};

/// O mais curto (m) que conta como reta.
pub const STRAIGHT_M: f32 = 300.0;
/// Acelerador a fundo, e pé no travão (0 a 1).
pub(super) const FULL: f32 = 0.9;
pub(super) const BRAKING: f32 = 0.1;
/// Potência elétrica (W) abaixo da qual não ajuda.
pub(super) const NO_POWER_W: f32 = 5_000.0;
/// Carga (J) com que a bateria está no fundo: 5 % dos 4 MJ.
pub const EMPTY_J: f32 = 200_000.0;
/// Só interessa a bateria que acaba a esta distância (m) da travagem, ou antes.
pub const DRY_M: f32 = 150.0;
/// Duas passagens só se comparam se saíram da curva com esta diferença (km/h), no máximo.
const SAME_EXIT_KMH: f32 = 3.0;

/// Entre dois pontos mais afastados (m) do que isto não se sabe o que houve.
const MAX_GAP_M: f32 = 20.0;
/// De quantos em quantos metros se guarda o tempo, para comparar duas passagens no mesmo sítio.
const TRACE_M: f32 = 25.0;
/// A travar antes disto (m) ainda é a curva de trás.
const LEAVING_M: f32 = 100.0;
/// Travou antes desta parte da reta: não foi uma reta como as outras.
const WHOLE: f32 = 0.8;
/// Largou o acelerador a mais do que isto (m) da travagem: não foi a fundo até ao fim.
const LIFT_M: f32 = 100.0;
/// Uma falha mais curta do que isto (m) é do pedal ou de um pacote, não da bateria.
const BLINK_M: f32 = 10.0;
/// A parte da reta que tem de ser feita a fundo.
const FULL_PART: f32 = 0.9;
/// Pontos de uma reta, no máximo (60 por segundo durante 30 segundos, com folga).
pub(super) const MAX_POINTS: usize = 2_400;

/// Uma reta da pista: da saída a fundo de uma curva até à travagem da seguinte.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Straight {
    pub from_m: f32,
    /// Passa do comprimento da pista na reta que atravessa a meta.
    pub to_m: f32,
    /// O número da curva que a abre e da que a fecha. `None`: não há número certo.
    pub exit: Option<u8>,
    pub to: Option<u8>,
}

impl Straight {
    pub fn len_m(&self) -> f32 {
        self.to_m - self.from_m
    }

    /// A `d` metros vai-se nesta reta, numa volta de `track_m`?
    pub(super) fn holds(&self, d: f32, track_m: f32) -> bool {
        (self.from_m..self.to_m).contains(&d) || (self.from_m..self.to_m).contains(&(d + track_m))
    }

    /// É a mesma reta que `o`, medida noutra volta de referência?
    fn same(&self, o: &Self) -> bool {
        const M: f32 = 60.0;
        (self.from_m - o.from_m).abs() <= M && (self.to_m - o.to_m).abs() <= M
    }
}

/// As retas de uma volta. `zones`: todas as travagens da referência, por ordem; `named`: as mesmas, as que
/// têm número, com ele.
pub fn straights(zones: &[Corner], named: &[Corner], track_m: f32) -> Vec<Straight> {
    let zones = &zones[..zones.len().min(MAX_CORNERS)];
    let number = |z: &Corner| {
        let same = named.iter().find(|c| (c.apex_m - z.apex_m).abs() < 1.0);
        same.map(|c| c.number)
    };
    let next = |i: usize| match zones.get(i + 1) {
        Some(z) => (z, 0.0),
        None => (&zones[0], track_m),
    };
    let all = zones.iter().enumerate().map(|(i, z)| {
        let (to, turn) = next(i);
        Straight {
            from_m: z.throttle_m,
            to_m: to.brake_m + turn,
            exit: number(z),
            to: number(to),
        }
    });
    all.filter(|s| s.from_m >= 0.0 && (STRAIGHT_M..=track_m).contains(&s.len_m()))
        .collect()
}

/// As retas novas, com os limites das de antes nas que são as mesmas: os tempos só se comparam no mesmo troço.
pub(super) fn keep_limits(old: &[Straight], new: Vec<Straight>) -> Vec<Straight> {
    let kept = new
        .into_iter()
        .map(|n| match old.iter().find(|o| o.same(&n)) {
            Some(o) => Straight {
                exit: n.exit,
                to: n.to,
                ..*o
            },
            None => n,
        });
    kept.collect()
}

/// O carro num ponto da reta. `d` e `ms` não voltam a zero na meta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub d: f32,
    pub ms: f32,
    pub speed_kmh: f32,
    pub throttle: f32,
    pub brake: f32,
    pub store_j: f32,
    /// Negativa a recuperar.
    pub mguk_w: f32,
    pub mode: u8,
    /// O modo de reta da asa ativa está disponível e fechado.
    pub wing_closed: bool,
    pub overtake: bool,
    /// Um carro a menos de segundo e meio, ou ao lado.
    pub traffic: bool,
}

impl Point {
    fn measured(&self) -> bool {
        let v = [self.d, self.ms, self.speed_kmh, self.throttle, self.brake];
        v.iter()
            .chain([&self.store_j, &self.mguk_w])
            .all(|x| x.is_finite())
    }

    pub(super) fn flat_out(&self) -> bool {
        self.throttle >= FULL && self.brake < BRAKING
    }
}

/// O que se passou numa reta, numa volta.
#[derive(Debug, Clone, PartialEq)]
pub struct StraightSheet {
    pub lap: u8,
    pub straight: Straight,
    /// Composto dos pneus (0: não se sabe).
    pub compound: u8,
    pub exit_kmh: f32,
    pub max_kmh: f32,
    /// Onde travou, e quanto demorou até lá.
    pub end_m: f32,
    pub time_ms: f32,
    pub store_in_j: f32,
    pub store_out_j: f32,
    pub spent_j: f32,
    pub harvested_j: f32,
    /// O modo de energia no fim da reta.
    pub mode: u8,
    /// Daqui até largar o acelerador não houve potência elétrica, e a carga que havia aqui.
    pub no_power_from_m: Option<f32>,
    pub store_dry_j: f32,
    /// Tempo que perdeu daí em diante por andar mais devagar do que ia: é o mínimo, sem precisar de outra volta.
    pub lost_alone_ms: f32,
    /// Quanto a velocidade subiu no último segundo a fundo (km/h).
    pub last_gain_kmh: f32,
    /// Foi a fundo até ao fim.
    pub flat_out: bool,
    pub wing_closed_m: f32,
    pub overtake: bool,
    pub traffic: bool,
    /// Tempo desde o princípio da reta, de 25 em 25 metros.
    trace: Vec<f32>,
}

/// Tempo (ms) e velocidade a `d` metros, em linha reta entre os dois pontos à volta.
fn at(points: &[Point], d: f32) -> Option<(f32, f32)> {
    let i = points.partition_point(|p| p.d < d);
    let b = points.get(i)?;
    let Some(a) = i.checked_sub(1).map(|i| &points[i]) else {
        return (b.d - d < 1.0).then_some((b.ms, b.speed_kmh));
    };
    let f = (d - a.d) / (b.d - a.d);
    Some((
        a.ms + (b.ms - a.ms) * f,
        a.speed_kmh + (b.speed_kmh - a.speed_kmh) * f,
    ))
}

/// Onde começa o troço a fundo e sem potência elétrica que vai até ao último destes pontos (o comprimento deles,
/// se nem no fim é assim). Um tremer do pedal ou da potência não o interrompe.
fn dry_from(flat: &[Point]) -> usize {
    let mut from = flat.len();
    for (i, p) in flat.iter().enumerate().rev() {
        let since = flat.get(from).map_or(0.0, |f| f.d - p.d);
        if p.flat_out() && p.mguk_w <= NO_POWER_W {
            from = i;
        } else if from == flat.len() || since > BLINK_M {
            break;
        }
    }
    from
}

impl StraightSheet {
    /// A ficha desta reta. `points`: do ponto antes de ela começar até à travagem, por ordem. `None`: falta um
    /// bocado ou um canal, ou não foi uma reta como as outras.
    pub fn of(straight: Straight, lap: u8, compound: u8, points: &[Point]) -> Option<Self> {
        let braked = |p: &Point| p.brake >= BRAKING && p.d >= straight.from_m + LEAVING_M;
        let end = points
            .iter()
            .position(|p| braked(p) || p.d >= straight.to_m);
        let points = &points[..=end?];
        let in_order = |w: &[Point]| w[1].d > w[0].d && w[1].d - w[0].d <= MAX_GAP_M;
        if !points.iter().all(Point::measured) || !points.windows(2).all(in_order) {
            return None;
        }
        let end_m = points.last()?.d.min(straight.to_m);
        if end_m - straight.from_m < straight.len_m() * WHOLE {
            return None;
        }
        let (start_ms, exit_kmh) = at(points, straight.from_m)?;
        let steps = ((end_m - straight.from_m) / TRACE_M) as usize;
        let trace = (0..=steps).map(|k| at(points, straight.from_m + k as f32 * TRACE_M));
        let trace: Option<Vec<f32>> = trace.map(|t| Some(t?.0 - start_ms)).collect();
        let inside = &points[points.partition_point(|p| p.d < straight.from_m)..];
        let first = inside.first()?;
        // Largar o acelerador um pouco antes de travar é normal.
        let flat = inside.iter().rposition(Point::flat_out);
        let flat = flat.map_or(&inside[..0], |i| &inside[..=i]);
        let metres = |of: &dyn Fn(&Point) -> bool| -> f32 {
            let w = inside.windows(2).filter(|w| of(&w[0]));
            w.map(|w| w[1].d - w[0].d).sum()
        };
        let (mut spent_j, mut harvested_j) = (0.0, 0.0);
        for w in inside.windows(2) {
            let change = w[1].store_j - w[0].store_j;
            if change < 0.0 {
                spent_j -= change;
            } else {
                harvested_j += change;
            }
        }
        let dry = &flat[dry_from(flat)..];
        let lost: f32 = dry.first().map_or(0.0, |from| {
            let w = dry.windows(2).map(|w| {
                let at_speed = (w[1].d - w[0].d) * 3_600.0 / from.speed_kmh.max(1.0);
                (w[1].ms - w[0].ms) - at_speed
            });
            w.sum()
        });
        let last = flat.last();
        let gain = last.and_then(|l| {
            let before = flat.iter().rev().find(|p| p.ms <= l.ms - 1_000.0)?;
            Some(l.speed_kmh - before.speed_kmh)
        });
        Some(Self {
            lap,
            straight,
            compound,
            exit_kmh,
            max_kmh: inside.iter().map(|p| p.speed_kmh).fold(0.0, f32::max),
            end_m,
            time_ms: at(points, end_m)?.0 - start_ms,
            store_in_j: first.store_j,
            store_out_j: inside.last()?.store_j,
            spent_j,
            harvested_j,
            mode: last.unwrap_or(first).mode,
            no_power_from_m: dry.first().map(|p| p.d),
            store_dry_j: dry.first().map_or(f32::NAN, |p| p.store_j),
            lost_alone_ms: lost.max(0.0),
            last_gain_kmh: gain.unwrap_or(f32::NAN),
            flat_out: last.is_some_and(|p| end_m - p.d <= LIFT_M)
                && metres(&Point::flat_out) >= (end_m - first.d - LIFT_M) * FULL_PART,
            wing_closed_m: metres(&|p| p.wing_closed && p.flat_out()),
            overtake: inside.iter().any(|p| p.overtake),
            traffic: inside.iter().any(|p| p.traffic),
            trace: trace?,
        })
    }

    /// Quantos metros andou sem potência elétrica até travar.
    pub fn without_power_m(&self) -> f32 {
        self.no_power_from_m.map_or(0.0, |d| self.end_m - d)
    }

    /// A bateria acabou bem antes da travagem, com o pé a fundo.
    pub fn ran_out(&self) -> bool {
        self.flat_out && self.without_power_m() >= DRY_M && self.store_dry_j <= EMPTY_J
    }

    /// É a mesma reta?
    pub(super) fn on(&self, s: &Straight) -> bool {
        self.straight.from_m == s.from_m && self.straight.to_m == s.to_m
    }

    /// Dá para comparar o tempo das duas? Os mesmos pneus, a mesma velocidade à saída da curva, a fundo e sem
    /// carros perto.
    pub(super) fn like(&self, o: &Self) -> bool {
        let clear = |s: &Self| s.flat_out && !s.traffic;
        self.on(&o.straight)
            && self.compound == o.compound
            && (self.exit_kmh - o.exit_kmh).abs() <= SAME_EXIT_KMH
            && clear(self)
            && clear(o)
    }

    /// Quanto esta demorou a mais do que `o` (ms), no último sítio aonde as duas chegaram sem travar.
    pub(super) fn slower_ms(&self, o: &Self) -> f32 {
        let mut same = self.trace.iter().zip(&o.trace);
        same.next_back().map_or(0.0, |(a, b)| a - b)
    }
}
