//! Prioridades do stint: em corrida, em vez de um conselho por cada curva que corre mal, uma curva de
//! cada vez, e só uma onde o piloto perde tempo de forma repetida (`docs/ENGENHEIRO-EM-CORRIDA.md`,
//! secção 5).
//!
//! Cada passagem compara-se com a **melhor passagem limpa do piloto nessa curva**, nesta corrida, nesta
//! condição da pista e com um carro parecido ([`CarForm::change_since`]). Se ele erra sempre na mesma
//! curva, a melhor volta também tem o erro, e compará-las não o mostrava. De cada volta tira-se a perda
//! comum a todas as curvas: é dos pneus ou do peso, não do piloto.
//!
//! Uma curva reconhece-se pelo sítio, nunca pelo número: a referência pode mudar a meio da corrida, e o
//! ponto mais lento de uma chicane pode saltar de um lado para o outro. De cada passagem guardam-se só
//! as medidas; nenhuma volta inteira.
//!
//! Quem chama diz o que suja as passagens ([`Priorities::dirty`]) e o que se ouviu mesmo
//! ([`Priorities::heard`]): o que saiu da fila sem se ouvir não gasta nenhuma das vezes.

use std::mem::discriminant;

use drivingai_core::{Lap, Sample};

use crate::arbiter::{BEFORE_BRAKE_MS, BRAKE_GAP_MS, CORNER_KEY, HURRIED_MS, SayWindow, WINDOW_M};
use crate::car_health::{CarChange, CarForm};
use crate::corners::{
    Corner, CornerAdvice, Finding, MAX_CORNERS, SAME_APEX_M, can_be_told, findings,
    measure_like_samples, message, same_window, time_on,
};
use crate::fatigue::SMALL_TIP_MS;
use crate::live::{Call, LiveCoach, before_phrase, to_call};
use crate::orders::Orders;
use crate::prefs::{CallTiming, Detail, DriverPrefs, DrivingMode, Topic};
use crate::shadow::ShadowLine;
use crate::speech::Recorded;
use crate::speech::corrida::{
    MAIS_VELOCIDADE, PASSAGEM_ACELERADOR, PASSAGEM_CEDO, PASSAGEM_DEVAGAR, PASSAGEM_TARDE,
    com_numero, passagem, so_o_tempo,
};

mod slip;

pub use slip::{SLIP_KEY, SLIP_LAST_M, SLIP_WAIT_MS, Slip, Slipped, slip_text};

/// Contam as últimas passagens limpas na curva, dentro das últimas voltas, com o mesmo erro em pelo
/// menos tantas.
pub const PASSES: usize = 4;
pub const SAME_FINDING: usize = 3;
pub const WITHIN_LAPS: u8 = 6;
/// O mesmo quando não se sabe onde andam os outros carros.
pub const BLIND_PASSES: usize = 5;
pub const BLIND_SAME: usize = 4;
pub const BLIND_WITHIN: u8 = 7;
/// Perda mediana (ms) a partir da qual uma curva é prioridade.
pub const MIN_MEDIAN_MS: f32 = 150.0;
/// Um erro ora acima ora abaixo do limite também serve: perdeu tempo nas mesmas [`SAME_FINDING`], o erro
/// vê-se em tantas delas e ao meio de todas, e a perda mediana é pelo menos esta (ms).
pub const SEEN_IN: usize = 2;
pub const WEAK_MEDIAN_MS: f32 = 250.0;
/// Uma passagem com erro perde pelo menos isto (ms).
pub const PASS_LOSS_MS: f32 = 60.0;
/// Prioridades por stint, uma de cada vez, e quantas vezes se diz a mesma.
pub const MAX_PER_STINT: u8 = 2;
pub const MAX_TOLD: u8 = 2;
/// Passagens limpas seguidas, a fazer o que se pediu e a ganhar tempo, para um elogio.
pub const GOOD_IN_A_ROW: u8 = 2;
/// A menos disto (ms) da melhor passagem está "igual à referência".
pub const EQUAL_MS: f32 = 60.0;
/// Melhorou se perde pelo menos isto (ms) a menos do que perdia.
pub const BETTER_MS: f32 = 80.0;
/// Nas últimas voltas da corrida já não se fala de curvas.
pub const QUIET_LAST_LAPS: u8 = 2;
/// Curvas que podem ficar pelo meio, entre a reta onde se diz o conselho e a curva dele.
pub const CORNERS_BETWEEN: usize = 3;
/// Passagens más desde que se ouviu, sem haver maneira de dizer a segunda vez: larga-se a curva.
pub const BAD_UNSAID: usize = 3;

/// A quantos metros do sítio certo se conta que travou lá.
const THERE_M: f32 = 5.0;
/// Passagens limpas em que ele já travou aí, para se lhe pedir que trave mais tarde.
const BRAKED_THERE: usize = 2;
/// Depois do conselho, passar tantos km/h mais devagar do que em qualquer das passagens de antes, ou perder
/// tantos ms (e o dobro do costume): aconteceu outra coisa, e não é altura de pedir mais.
const ODD_KMH: f32 = 6.0;
const ODD_MS: f32 = 1_000.0;
/// Passagens guardadas por curva. As mais antigas foram com os pneus de há muitas voltas.
const MAX_PASSES: usize = 64;
/// Metros sem notícias que ainda são o mesmo troço sujo.
const DIRT_GAP_M: f32 = 50.0;
/// Troços sujos guardados, de todos os motivos juntos.
const MAX_DIRT: usize = 256;
/// Metros antes da janela da curva onde já se trava para ela (os mesmos de
/// [`measure_like_samples`]).
const APPROACH_M: f32 = 100.0;

/// Chaves das mensagens. A do conselho é a de sempre ([`CORNER_KEY`] e o número).
pub const ANNOUNCE_KEY: &str = "prioridade.anuncio";
pub const CONFIRM_KEY: &str = "prioridade.confirma";
/// Nome na sombra: o que uma curva perdia antes e depois do conselho, e o que perdia a segunda
/// candidata, que não se disse.
pub const SHADOW_RULE: &str = "prioridade.resultado";
/// Outra, uma linha por volta: quantas passagens não contaram, e porquê.
pub const PASSES_RULE: &str = "prioridade.passagens";

/// Uma volta que fechou.
#[derive(Debug, Clone, Copy)]
pub struct LapEnd<'a> {
    pub lap: &'a Lap,
    /// As curvas da sessão, com os números que o piloto ouve.
    pub corners: &'a [Corner],
    /// `false`: nenhuma passagem desta volta conta (Safety Car, boxes, primeira volta, pista a mudar).
    pub clean: bool,
    /// Voltas que faltam depois desta. `None`: não se sabe, e não se cala no fim.
    pub laps_left: Option<u8>,
    /// O carro com que ela acabou. `None`: este jogo não o diz.
    pub car: Option<CarForm>,
    /// Há um carro a menos de um segundo, ou ao lado? `None`: não se sabe onde andam.
    pub car_near: Option<bool>,
    pub orders: &'a Orders,
}

/// Onde vai o piloto.
#[derive(Debug, Clone, Copy)]
pub struct Here<'a> {
    pub d: f32,
    pub lap: u8,
    pub car: Option<CarForm>,
    pub car_near: Option<bool>,
    /// Voltas que faltam, a contar com esta.
    pub laps_left: Option<u8>,
    /// Já se mandou parar nesta volta: na seguinte são outros pneus, e já é outro stint.
    pub box_now: bool,
    pub orders: &'a Orders,
}

/// O que há a dizer.
#[derive(Debug, Clone, PartialEq)]
pub enum PriorityCall {
    /// "Onde perdeste mais tempo foi na curva N."
    Announce { corner: u8, topic: Topic },
    /// O que fazer lá, e onde o dizer (`None`: já, à saída da curva).
    Tip {
        call: Call,
        window: Option<SayWindow>,
    },
    /// Fez o que se pediu e está igual à melhor passagem dele.
    Equal { corner: u8, topic: Topic },
    /// Fez o que se pediu e melhorou em parte.
    Better { braking: bool, topic: Topic },
}

/// Uma passagem numa curva.
#[derive(Debug, Clone, Copy)]
struct Pass {
    lap: u8,
    stint: u16,
    /// Tempo no troço da curva, e a parte dele até ao ponto mais lento.
    ms: f32,
    into_ms: Option<f32>,
    /// A velocidade com que lá chegou.
    entry_kmh: Option<f32>,
    /// Como ele a fez.
    seen: Corner,
    clean: bool,
    car: Option<CarForm>,
}

impl Pass {
    /// O carro desta passagem faz o mesmo que o da outra? Sem se saber como está, só dentro do mesmo
    /// stint.
    fn like(&self, then: &Self) -> bool {
        match (&self.car, &then.car) {
            (Some(now), Some(then)) => now.change_since(then) == CarChange::Same,
            (None, None) => self.stint == then.stint,
            _ => false,
        }
    }

    /// Há quantas voltas foi, na volta `now`.
    fn age(&self, now: u8) -> u8 {
        now.wrapping_sub(self.lap)
    }

    /// O desgaste (%) do pneu mais gasto.
    fn wear(&self) -> Option<f32> {
        self.car?.wear_pct
    }
}

/// Uma curva da pista. O troço onde se mede não muda, para os tempos se poderem comparar.
#[derive(Debug, Clone)]
struct Site {
    place: Corner,
    /// A referência de agora também a tem: o número é o que o piloto ouve.
    known: bool,
    /// A referência de agora tem duas curvas neste troço: não é de nenhuma. O que se perde nele conta-se
    /// nelas, desde que se medem ([`Priorities::told_apart`]).
    split: bool,
    passes: Vec<Pass>,
}

impl Site {
    /// A melhor passagem limpa com que esta se pode comparar.
    fn best(&self, p: &Pass) -> Option<&Pass> {
        let same = self.passes.iter().filter(|b| b.clean && p.like(b));
        same.min_by(|a, b| a.ms.total_cmp(&b.ms))
    }

    /// O carro desta passagem daqui a `laps` voltas, ao desgaste das últimas do mesmo stint.
    fn ahead(&self, p: &Pass, laps: f32) -> Pass {
        let recent = |b: &&Pass| b.stint == p.stint && (1..WITHIN_LAPS).contains(&b.age(p.lap));
        let before = self
            .passes
            .iter()
            .filter(recent)
            .max_by_key(|b| b.age(p.lap));
        let rate = before.and_then(|b| Some((p.wear()? - b.wear()?) / f32::from(b.age(p.lap))));
        let more = rate.map_or(0.0, |r| r.max(0.0) * laps);
        let car = p.car.map(|c| CarForm {
            wear_pct: c.wear_pct.map(|w| w + more),
            ..c
        });
        Pass { car, ..*p }
    }

    /// Quanto esta passagem perdeu para essa (ms).
    fn loss(&self, p: &Pass) -> Option<f32> {
        Some(p.ms - self.best(p)?.ms)
    }

    /// Como ele costuma fazer bem a curva: ao meio das duas melhores passagens limpas, com um carro igual,
    /// porque uma só pode ter sido sorte. (Se só há essa, é essa.) O tempo continua a ser o da melhor.
    fn usual(&self, best: &Pass) -> Pass {
        let same = |p: &&Pass| best.like(p) && p.like(best);
        let others = self.passes.iter().filter(same);
        let others = others.filter(|p| p.clean && p.lap != best.lap);
        let second = others.min_by(|a, b| a.ms.total_cmp(&b.ms));
        let seen = second.and_then(|p| middle(&[best, p]));
        Pass {
            seen: seen.unwrap_or(best.seen),
            ..*best
        }
    }

    /// O que se lhe pede para corrigir um erro do tipo de `kind`. É como costuma fazer bem, mas os metros
    /// contam-se até à melhor passagem: quem só acertou uma vez tem na segunda o erro que se quer corrigir, e
    /// o meio pedia-lhe só metade.
    fn target(&self, best: &Pass, kind: &Finding) -> Pass {
        let mut target = self.usual(best);
        let (seen, best) = (&mut target.seen, &best.seen);
        match kind {
            Finding::BrakesLate { .. } => *seen = *best,
            Finding::LateThrottle { .. } => seen.throttle_m = seen.throttle_m.min(best.throttle_m),
            // Nunca mais tarde do que travou na melhor.
            Finding::BrakesEarly { .. } | Finding::SlowApex { .. } | Finding::Gear { .. } => {
                seen.brake_m = seen.brake_m.min(best.brake_m);
            }
        }
        target
    }
}

/// Como ele fez a curva, ao meio destas passagens. `None` se travou numas e noutras só levantou o pé: ao
/// meio disso não há nada.
fn middle(all: &[&Pass]) -> Option<Corner> {
    let one = all.first()?.seen;
    if all.iter().any(|p| p.seen.braked != one.braked) {
        return None;
    }
    let of = |f: fn(&Corner) -> f32| median(all.iter().map(|p| f(&p.seen)).collect());
    Some(Corner {
        brake_m: of(|c| c.brake_m)?,
        min_speed_kmh: of(|c| c.min_speed_kmh)?,
        throttle_m: of(|c| c.throttle_m)?,
        ..one
    })
}

/// O mesmo sítio da pista: o ponto mais lento está perto, ou os dois troços são quase o mesmo (numa
/// chicane ele salta de um lado para o outro).
fn same_place(a: &Corner, b: &Corner) -> bool {
    let len = |c: &Corner| c.window_m.1 - c.window_m.0;
    let both = a.window_m.1.min(b.window_m.1) - a.window_m.0.max(b.window_m.0);
    near(a.apex_m, b.apex_m) || both > 0.5 * len(a).min(len(b))
}

/// O ponto mais lento de `a` cai no troço de `b`?
fn inside(a: &Corner, b: &Corner) -> bool {
    (b.window_m.0..=b.window_m.1).contains(&a.apex_m)
}

/// O número da curva de uma mensagem com um conselho.
fn of_corner(key: &str) -> Option<u8> {
    key.strip_prefix(CORNER_KEY)?.parse().ok()
}

/// Este carro já não é o que era sem nenhum dano?
fn damaged(car: &CarForm) -> bool {
    let whole = CarForm {
        damage_pct: [0; 5],
        brakes_pct: 0,
        puncture_pct: 0,
        ..*car
    };
    car.change_since(&whole) != CarChange::Same
}

/// Dois pontos mais lentos da mesma curva.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= SAME_APEX_M
}

fn median(mut v: Vec<f32>) -> Option<f32> {
    v.sort_by(f32::total_cmp);
    let k = v.len() / 2;
    Some(if v.len() % 2 == 1 {
        *v.get(k)?
    } else {
        (*v.get(k.checked_sub(1)?)? + v[k]) / 2.0
    })
}

/// A perda comum da volta `lap` ([`Priorities::common`]); 0 se nenhuma curva dela conta.
fn of_lap(common: &[(u8, f32)], lap: u8) -> f32 {
    common.iter().find(|c| c.0 == lap).map_or(0.0, |c| c.1)
}

/// A volta `l` (ou os metros `m` dela) veio depois de `d` metros da volta `lap`?
fn after(lap: u8, d: f32, l: u8, m: f32) -> bool {
    match l.wrapping_sub(lap) {
        0 => m > d,
        n => n < 100,
    }
}

/// Como correu uma passagem depois de se ter dito o que fazer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// Fez o que se pediu e ganhou tempo.
    Good,
    /// Ganhou tempo sem mudar nada: pode ter sido sorte.
    Luck,
    /// Fez o que se pediu e não ganhou nada: a causa é outra, e pedi-lo outra vez não serve de nada.
    Done,
    /// Nem o fez, nem ganhou tempo.
    Bad,
}

/// Uma passagem limpa na curva da prioridade, já julgada: a volta, onde acabou (m) e como correu.
#[derive(Debug, Clone)]
struct Judged {
    lap: u8,
    at_m: f32,
    how: Verdict,
    /// Como ele fez a curva.
    seen: Corner,
}

/// Uma vez que o piloto ouviu o conselho: onde, e a volta da passagem para que era.
#[derive(Debug, Clone, Copy)]
struct Told {
    at: (u8, f32),
    aim: u8,
}

/// Uma curva onde se perde tempo de forma repetida.
#[derive(Debug, Clone)]
struct Candidate {
    site: usize,
    finding: Finding,
    median_ms: f32,
    advice: CornerAdvice,
    /// O que ele faz bem lá: o alvo.
    target: Pass,
    /// Onde ele tem travado (m), se for antes do alvo.
    brake_m: f32,
}

/// A prioridade em curso, ou uma que já acabou neste stint.
#[derive(Debug, Clone)]
struct Open {
    /// Não se repete: distingue esta de outra na mesma curva.
    id: u32,
    apex_m: f32,
    c: Candidate,
    /// Como ele fazia bem a curva quando se lhe pediu isto. O alvo muda com os pneus; o que se pediu não.
    asked: Corner,
    /// Escolheu-se ao fechar esta volta.
    opened: u8,
    told: Vec<Told>,
    /// Passagens limpas desde que se escolheu.
    judged: Vec<Judged>,
    /// A última volta em que já se saiu desta curva.
    left: Option<u8>,
    /// A volta da passagem para que já se entregou o conselho.
    tried: Option<u8>,
    /// O número com que está entregue, sem se ter ouvido ainda, e o da última que se ouviu.
    sent: Option<u8>,
    heard: Option<u8>,
    /// Onde dizê-lo nesta volta (`None`: não cabe em lado nenhum).
    slot: Option<(u8, Option<Slot>)>,
    second: Option<Second>,
    /// Onde acabou.
    closed: (u8, f32),
}

/// Onde cabe o conselho, e se é com "A seguir, curva N".
#[derive(Debug, Clone, Copy)]
struct Slot {
    window: SayWindow,
    next: bool,
}

/// A segunda candidata, que não se disse: serve de medida na sombra.
#[derive(Debug, Clone)]
struct Second {
    apex_m: f32,
    before_ms: f32,
    text: String,
}

/// Um conselho que se ouviu, à espera de passagens para se saber o que valeu.
#[derive(Debug, Clone)]
struct Watch {
    apex_m: f32,
    before_ms: f32,
    told: Told,
    second: Option<Second>,
}

impl Open {
    fn braking(&self) -> bool {
        self.c.advice_topic() == Topic::Braking
    }

    /// As passagens desde a primeira vez que se ouviu o conselho.
    fn judged_since_told(&self) -> impl DoubleEndedIterator<Item = &Judged> {
        let first = self.told.first().map(|t| t.aim);
        let since = move |l: u8| first.is_some_and(|f| l.wrapping_sub(f) < 100);
        self.judged.iter().filter(move |j| since(j.lap))
    }

    /// Como elas correram.
    fn since_told(&self) -> impl DoubleEndedIterator<Item = Verdict> {
        self.judged_since_told().map(|j| j.how)
    }

    /// O que se pede agora. Depois de o ter ouvido, são os metros que ainda faltam nas passagens más que ele
    /// fez desde aí: dos de antes, já pode ter corrigido metade.
    fn asks(&self) -> Candidate {
        let bad = self.judged_since_told().filter(|j| j.how == Verdict::Bad);
        let left: Vec<Finding> = bad.filter_map(|j| self.still_wrong(&j.seen)).collect();
        let mut c = self.c.clone();
        if let Some(f) = typical(&left) {
            c.advice = advice(c.advice.corner, &c.target.seen, &f, c.median_ms);
            c.finding = f;
        }
        c
    }

    /// A última passagem depois da última vez que se disse.
    fn answer(&self) -> Option<Verdict> {
        let aim = self.told.last()?.aim;
        let last = self.judged.last()?;
        (last.lap.wrapping_sub(aim) < 100).then_some(last.how)
    }

    /// Na última passagem travou depois do sítio, e foi por isso que passou devagar ou com outra mudança:
    /// pedir-lho logo a seguir era o remédio contrário ([`Priorities::habits`]).
    fn late_instead(&self) -> bool {
        let target = &self.c.target.seen;
        let late = |c: &Corner| c.braked && target.braked && c.brake_m > target.brake_m + THERE_M;
        is_effect(&self.c.finding) && self.judged.last().is_some_and(|j| late(&j.seen))
    }

    /// Ainda não se disse, ou não melhorou e só se disse uma vez.
    fn wants_tip(&self) -> bool {
        self.told.is_empty()
            || self.told.len() < usize::from(MAX_TOLD)
                && self.answer() == Some(Verdict::Bad)
                && !self.late_instead()
    }

    /// Já se ouviu, falta a segunda vez, e na volta `lap` já se passou lá sem correr bem. (Se a última
    /// correu bem, ainda pode haver um elogio.)
    fn owes_the_second(&self, lap: u8) -> bool {
        let passed = |t: &Told| lap.wrapping_sub(t.aim) < 100;
        self.told.len() < usize::from(MAX_TOLD)
            && self.told.last().is_some_and(passed)
            && self.answer() != Some(Verdict::Good)
    }

    /// Correu mal [`BAD_UNSAID`] vezes desde que se ouviu, e não houve maneira de dizer a segunda.
    fn never_said(&self) -> bool {
        let bad = self.since_told().filter(|v| *v == Verdict::Bad).count();
        self.sent.is_none() && bad >= BAD_UNSAID
    }

    /// Há voltas que não se vê uma passagem limpa lá: a vez é de outra curva.
    fn no_news(&self, lap: u8) -> bool {
        let Some(told) = self.told.last() else {
            return false;
        };
        let last = self.judged.last().map_or(told.aim, |j| j.lap);
        let ago = |l: u8| lap.wrapping_sub(l);
        ago(told.aim) < 128 && ago(told.aim) >= WITHIN_LAPS && ago(last) >= WITHIN_LAPS
    }

    fn in_a_row(&self, these: &[Verdict]) -> bool {
        let n = usize::from(GOOD_IN_A_ROW);
        let last = self.since_told().rev().take(n);
        last.filter(|x| these.contains(x)).count() == n
    }

    /// Fez bem as duas últimas voltas. Se pelo meio houve alguma que não conta (atrás de um carro, anulada),
    /// não se sabe se o erro lá voltou: são precisas três.
    fn deserves_praise(&self) -> bool {
        let mut laps = self.judged.iter().rev().map(|j| j.lap);
        let seen = laps.next().zip(laps.next());
        let together = seen.is_some_and(|(last, before)| last.wrapping_sub(before) == 1);
        let good = self.since_told().rev();
        let good = good.take_while(|v| *v == Verdict::Good).count();
        let enough = usize::from(GOOD_IN_A_ROW);
        good > enough || good == enough && together
    }

    /// Já se disse as vezes todas sem melhorar, melhorou sem mudar nada, ou mudou sem melhorar: larga-se,
    /// calado.
    fn given_up(&self) -> bool {
        self.told.len() >= usize::from(MAX_TOLD) && self.answer() == Some(Verdict::Bad)
            || self.in_a_row(&[Verdict::Luck, Verdict::Done])
    }

    /// Uma passagem que demorou `ms`, feita como `seen`. `common`: o que agora se perde em todas as curvas.
    fn verdict(&self, ms: f32, seen: &Corner, common: f32) -> Verdict {
        let (loss, target) = (ms - self.c.target.ms - common, &self.c.target.seen);
        let kind = discriminant(&self.c.finding);
        // Mais do que se pediu também é tê-lo feito.
        let done = match self.c.finding {
            Finding::BrakesEarly { .. } => seen.braked && seen.brake_m >= target.brake_m - THERE_M,
            Finding::BrakesLate { .. } => seen.braked && seen.brake_m <= target.brake_m + THERE_M,
            _ => findings(seen, target)
                .iter()
                .all(|f| discriminant(f) != kind),
        };
        // Perder menos do que dantes não chega: com o que ainda custa, continuava a ser prioridade.
        let better =
            loss < EQUAL_MS || loss < MIN_MEDIAN_MS && loss <= self.c.median_ms - BETTER_MS;
        match (done, better) {
            // Com pneus gastos o alvo pode já não ser o mesmo: se ainda tem o erro, não é de elogiar.
            (true, true) if self.has_it(seen) => Verdict::Luck,
            (true, true) => Verdict::Good,
            (true, false) => Verdict::Done,
            (false, true) => Verdict::Luck,
            (false, false) => Verdict::Bad,
        }
    }

    /// Uma passagem feita como `seen` ainda tem o erro que se lhe pediu para corrigir?
    fn has_it(&self, seen: &Corner) -> bool {
        let same = |f: &Finding| discriminant(f) == discriminant(&self.c.finding);
        findings(seen, &self.asked).iter().any(same)
    }

    /// O alvo para um carro como o de `now`: a melhor passagem de `s` que não tenha esse erro. `None`: com estes
    /// pneus já só há passagens com ele, e não se sabe o que lhe pedir.
    fn aim(&self, s: &Site, now: &Pass) -> Option<Pass> {
        let without = |p: &&Pass| p.clean && now.like(p) && !self.has_it(&p.seen);
        let good = s.passes.iter().filter(without);
        let good = good.min_by(|a, b| a.ms.total_cmp(&b.ms))?;
        Some(Pass {
            // O tempo é sempre o da melhor.
            ms: s.best(now)?.ms,
            ..s.target(good, &self.c.finding)
        })
    }

    /// O que falta a uma passagem feita como `seen` para ser o que se pediu, contra o alvo de agora. Nas
    /// travagens servem menos metros do que os que fazem um erro novo: já se sabe que o erro é esse.
    fn still_wrong(&self, seen: &Corner) -> Option<Finding> {
        let target = &self.c.target.seen;
        let off = seen.brake_m - target.brake_m;
        let braked = seen.braked && target.braked;
        let f = match self.c.finding {
            Finding::BrakesEarly { .. } => {
                (braked && off < -THERE_M).then_some(Finding::BrakesEarly { by_m: -off })
            }
            Finding::BrakesLate { .. } => {
                (braked && off > THERE_M).then_some(Finding::BrakesLate { by_m: off })
            }
            _ => {
                let same = |f: &Finding| discriminant(f) == discriminant(&self.c.finding);
                findings(seen, target).into_iter().find(same)
            }
        };
        f.filter(can_be_told)
    }
}

impl Candidate {
    fn advice_topic(&self) -> Topic {
        crate::live::topic_of(Some(&self.finding))
    }
}

/// Este problema pode vir de se ter travado tarde?
fn is_effect(f: &Finding) -> bool {
    matches!(f, Finding::SlowApex { .. } | Finding::Gear { .. })
}

/// Um problema com o tamanho a meio dos que se mediram (`all` são todos do mesmo tipo).
fn typical(all: &[Finding]) -> Option<Finding> {
    let size = |f: &Finding| match f {
        Finding::BrakesEarly { by_m }
        | Finding::BrakesLate { by_m }
        | Finding::LateThrottle { by_m } => *by_m,
        Finding::SlowApex { by_kmh } => *by_kmh,
        Finding::Gear { .. } => 0.0,
    };
    let v = median(all.iter().map(size).collect())?;
    Some(match all.last()? {
        Finding::BrakesEarly { .. } => Finding::BrakesEarly { by_m: v },
        Finding::BrakesLate { .. } => Finding::BrakesLate { by_m: v },
        Finding::LateThrottle { .. } => Finding::LateThrottle { by_m: v },
        Finding::SlowApex { .. } => Finding::SlowApex { by_kmh: v },
        gear => gear.clone(),
    })
}

/// O conselho para um só problema, na curva número `n`. A frase de velocidade com os dois números dura 5
/// a 6 s e não cabe antes de uma curva: em corrida é a curta.
fn advice(n: u8, target: &Corner, f: &Finding, loss_ms: f32) -> CornerAdvice {
    let text = match f {
        Finding::SlowApex { .. } => com_numero(MAIS_VELOCIDADE, n),
        _ => {
            let target = Corner {
                number: n,
                ..*target
            };
            message(&target, &target, Some(f))
        }
    };
    CornerAdvice {
        corner: n,
        loss_ms,
        findings: vec![f.clone()],
        message: text.clone(),
        messages: vec![text],
    }
}

/// A curva que ele faz logo antes desta, com número ou sem ele.
fn before<'a>(coach: &'a LiveCoach, corner: &Corner, len: f32) -> Option<&'a Corner> {
    previous(coach.quiet_zones(), corner, len)
}

/// A travagem de `zones` que vem logo antes desta curva, numa volta de `len` metros.
pub(crate) fn previous<'a>(zones: &'a [Corner], corner: &Corner, len: f32) -> Option<&'a Corner> {
    let back = |z: &Corner| (corner.brake_m - z.brake_m).rem_euclid(len);
    let others = zones
        .iter()
        .filter(|z| !same_place(z, corner) && !inside(z, corner) && !inside(corner, z));
    others.min_by(|a, b| back(a).total_cmp(&back(b)))
}

/// A reta antes desta curva, se lá couberem `need_ms` antes de ela se travar.
fn straight(coach: &LiveCoach, corner: &Corner, need_ms: u32, len: f32) -> Option<SayWindow> {
    let brake_m = corner.brake_m;
    let mut room = WINDOW_M;
    if let Some(z) = before(coach, corner, len) {
        // Do acelerador a fundo à saída da curva anterior até aqui; pode nunca lá chegar.
        let since = |d: f32| (d - z.brake_m).rem_euclid(len);
        room = room.min(since(brake_m) - since(z.throttle_m) - 1.0);
    }
    if room <= 0.0 {
        return None;
    }
    let from_m = (brake_m - room).rem_euclid(len);
    (coach.ms_until(from_m, brake_m)? >= need_ms).then_some(SayWindow { from_m, brake_m })
}

/// O árbitro pede uma folga a mais quando o carro já não é o da referência.
fn margin(coach: &LiveCoach, d: f32) -> u32 {
    if coach.hurried(d, 0.0) { HURRIED_MS } else { 0 }
}

/// O último sítio numa reta que deixa acabar a tempo uma frase que demora `need_ms`. `true`: é a reta
/// dessa curva ("A seguir"). Senão é a mais próxima antes dela onde caiba, com [`CORNERS_BETWEEN`] curvas
/// pelo meio no máximo, e só com os números oficiais: com os da app o piloto não sabia de que curva se
/// fala.
pub fn say_slot(coach: &LiveCoach, corner: &Corner, need_ms: u32) -> Option<(SayWindow, bool)> {
    let len = coach.reference()?.track_length_m;
    let need = need_ms
        .saturating_add(BEFORE_BRAKE_MS)
        .saturating_add(margin(coach, corner.brake_m));
    if let Some(w) = straight(coach, corner, need, len) {
        return Some((w, true));
    }
    if coach.official().is_empty() {
        return None;
    }
    let mut from = *corner;
    for _ in 0..CORNERS_BETWEEN {
        from = *before(coach, &from, len)?;
        if same_place(&from, corner) {
            // Deu a volta à pista.
            return None;
        }
        if let Some(w) = straight(coach, &from, need, len) {
            return Some((w, false));
        }
    }
    None
}

/// Mede a passagem por uma curva: o tempo no troço dela e como se fez. `None` se faltar um bocado.
fn measured(samples: &[Sample], place: &Corner) -> Option<(f32, Corner)> {
    let (w0, w1) = place.window_m;
    let ms = time_on(samples, w1)? - time_on(samples, w0)?;
    let seen = measure_like_samples(samples, place)?;
    (ms.is_finite() && ms > 0.0).then_some((ms, seen))
}

/// Porque é que o que se fez num troço não conta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Um carro logo à frente, logo atrás ou ao lado.
    Ahead,
    Behind,
    Beside,
    /// Devagar por obrigação: amarela, Safety Car, boxes. Ou caiu lá um flashback.
    Slow,
}

/// Um troço da pista que não conta: a volta, e de onde até onde (m).
#[derive(Debug, Clone, Copy)]
struct Dirt {
    lap: u8,
    why: Why,
    from: f32,
    to: f32,
}

impl Dirt {
    /// Apanha esta curva, na volta `lap`? Já conta onde se trava para ela.
    fn touches(&self, lap: u8, place: &Corner) -> bool {
        let (w0, w1) = (place.window_m.0 - APPROACH_M, place.window_m.1);
        self.lap == lap && self.from <= w1 && self.to >= w0
    }
}

/// O stint de antes da última paragem: um flashback pode voltar a ele.
#[derive(Debug)]
struct OldStint {
    left: (u8, f32),
    stint: u16,
    closed: Vec<Open>,
    announced: Vec<Announced>,
}

/// Um anúncio que se ouviu: a curva (m), e a volta e os metros onde.
type Announced = (f32, u8, f32);

#[derive(Debug, Default)]
pub struct Priorities {
    sites: Vec<Site>,
    /// O stint em que se vai, e quantos já houve (um flashback volta a um, e o seguinte é outro).
    stint: u16,
    stints: u16,
    before: Option<Box<OldStint>>,
    ids: u32,
    dirt: Vec<Dirt>,
    /// A última volta que o jogo anulou, e onde (m).
    void: Option<(u8, f32)>,
    /// Curvas onde se pediu para levantar o pé, e em que volta.
    lifted: Vec<(f32, u8)>,
    /// Curvas onde o pneu já escorrega.
    slipping: Vec<f32>,
    /// O piloto está em ritmo ([`crate::fatigue::in_rhythm`]).
    rhythm: bool,
    open: Option<Open>,
    /// As que já acabaram neste stint: não se volta a elas.
    closed: Vec<Open>,
    /// As curvas de que já se ouviu o anúncio neste stint.
    announced: Vec<Announced>,
    /// A curva (m) que ele ouviu, por perguntar, ser aquela onde perde mais tempo.
    answered: Option<(f32, u8)>,
    watches: Vec<Watch>,
    shadow: Vec<ShadowLine>,
    /// A última volta que fechou, e quanto mede a pista (m).
    lap: u8,
    len_m: f32,
    /// A passagem que acabou de custar tempo, para quem quase não repete erros.
    slips: slip::Slips,
    recorded: Recorded,
}

impl Priorities {
    /// As frases que a voz tem gravadas: um erro sem frase não faz prioridade.
    pub fn set_recorded(&mut self, r: Recorded) {
        self.recorded = r;
    }

    /// Saiu das boxes, a `d` metros da volta `lap`: larga a prioridade e volta a haver [`MAX_PER_STINT`].
    /// As passagens ficam, com o carro delas, mas as que dizem se um erro se repete são só as deste stint.
    pub fn new_stint(&mut self, lap: u8, d: f32) {
        self.finish();
        self.close((lap, d));
        self.before = Some(Box::new(OldStint {
            left: (lap, d),
            stint: self.stint,
            closed: std::mem::take(&mut self.closed),
            announced: std::mem::take(&mut self.announced),
        }));
        self.answered = None;
        self.stints = self.stints.wrapping_add(1);
        self.stint = self.stints;
    }

    /// O piloto está em ritmo: não se interrompe por menos de [`SMALL_TIP_MS`].
    pub fn set_rhythm(&mut self, on: bool) {
        self.rhythm = on;
    }

    fn too_small(&self, loss_ms: f32) -> bool {
        self.rhythm && loss_ms < SMALL_TIP_MS
    }

    fn next_id(&mut self) -> u32 {
        self.ids = self.ids.wrapping_add(1);
        self.ids
    }

    /// A pista já não agarra o mesmo (chuva): o que se mediu era de outra.
    pub fn new_condition(&mut self) {
        self.finish();
        self.close((self.lap, f32::MAX));
        self.sites.clear();
        self.answered = None;
    }

    /// O que se fizer a `d` metros da volta não conta: vai-se devagar por obrigação ([`Why::Slow`]).
    pub fn dirty(&mut self, lap: u8, d: f32) {
        self.dirty_by(lap, d, Why::Slow);
    }

    /// O que se fizer a `d` metros da volta não conta, por este motivo. Suja a curva que lá está, não a
    /// volta toda. Chama-se enquanto durar, uma vez por cada motivo.
    pub fn dirty_by(&mut self, lap: u8, d: f32, why: Why) {
        if !d.is_finite() {
            return;
        }
        let full = self.dirt.len() >= MAX_DIRT;
        let last = self.dirt.iter_mut().rev().find(|r| r.why == why);
        match last.filter(|r| r.lap == lap && d >= r.from) {
            Some(r) if full || d - r.to <= DIRT_GAP_M => r.to = r.to.max(d),
            _ => {
                if full {
                    self.dirt.remove(0);
                }
                self.dirt.push(Dirt {
                    lap,
                    why,
                    from: d,
                    to: d,
                });
            }
        }
    }

    /// O jogo anulou a volta `lap`, a `d` metros dela: nada do que se fez ou fizer nela conta. Chama-se
    /// enquanto durar.
    pub fn void_lap(&mut self, lap: u8, d: f32) {
        if self.void.is_none_or(|v| v.0 != lap) {
            self.void = Some((lap, d));
            self.forget_verdicts(lap);
        }
    }

    /// Nenhuma passagem da volta `lap` conta: as que já se tinham julgado também não.
    fn forget_verdicts(&mut self, lap: u8) {
        if let Some(o) = &mut self.open {
            o.judged.retain(|j| j.lap != lap);
        }
    }

    fn is_dirty(&self, lap: u8, place: &Corner) -> bool {
        self.dirt.iter().any(|r| r.touches(lap, place))
            || self.void.is_some_and(|v| v.0 == lap)
            || self.lifted_on(place.apex_m, |l| l == lap)
    }

    fn lifted_on(&self, apex_m: f32, lap: impl Fn(u8) -> bool) -> bool {
        self.lifted.iter().any(|&(a, l)| near(a, apex_m) && lap(l))
    }

    /// Onde estão agora as curvas da sessão, e com que número. Primeiro cada uma fica com o sítio que tem o
    /// ponto mais lento mais perto; só depois, com as que sobram, serve ter quase o mesmo troço. A que não
    /// tem par ganha um sítio dela.
    fn place(&mut self, corners: &[Corner]) {
        let mut pairs: Vec<(u8, f32, usize, usize)> = Vec::new();
        for (k, s) in self.sites.iter_mut().enumerate() {
            s.known = false;
            // (A que veio da volta de antes pode apanhar o ponto mais lento da seguinte: essa é uma só.)
            s.split = corners.iter().filter(|c| inside(c, &s.place)).count() > 1
                && !corners.iter().any(|c| same_window(c, &s.place));
            if s.split {
                continue;
            }
            for (i, c) in corners.iter().enumerate() {
                let off = (s.place.apex_m - c.apex_m).abs();
                if near(s.place.apex_m, c.apex_m) {
                    pairs.push((0, off, i, k));
                } else if same_place(&s.place, c) {
                    // Entre dois sítios da mesma travagem, o que já tinha este número.
                    pairs.push((1 + u8::from(s.place.number != c.number), off, i, k));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut alone = vec![true; corners.len()];
        for (_, _, i, k) in pairs {
            let s = &mut self.sites[k];
            if alone[i] && !s.known {
                (s.known, s.place.number, alone[i]) = (true, corners[i].number, false);
            }
        }
        let alone = corners.iter().zip(alone).filter(|x| x.1).map(|x| x.0);
        for c in alone.filter(|c| c.apex_m.is_finite()) {
            if self.sites.len() >= MAX_CORNERS {
                return;
            }
            let mut place = *c;
            // É o ponto mais lento que distingue um sítio dos outros.
            while self.site(place.apex_m).is_some() {
                place.apex_m = place.apex_m.next_up();
            }
            self.sites.push(Site {
                place,
                known: true,
                split: false,
                passes: Vec::new(),
            });
        }
    }

    fn site(&self, apex_m: f32) -> Option<&Site> {
        self.sites.iter().find(|s| s.place.apex_m == apex_m)
    }

    /// Fechou uma volta: guarda as passagens dela e escolhe a prioridade, se houver uma.
    pub fn on_lap(
        &mut self,
        e: &LapEnd,
        coach: &LiveCoach,
        prefs: &DriverPrefs,
    ) -> Option<PriorityCall> {
        let n = e.lap.number;
        (self.lap, self.len_m) = (n, e.lap.track_length_m);
        // Um flashback pode tê-la fechado duas vezes.
        for s in &mut self.sites {
            s.passes.retain(|p| p.age(n) != 0 && p.age(n) < 128);
        }
        // As marcas da que está em curso ficam; as desta também, se um flashback a reabrir.
        let recent = |l: u8| l.wrapping_sub(n) < 128;
        let done = if e.clean { self.measure(e) } else { None };
        self.dirt.retain(|r| recent(r.lap));
        self.lifted.retain(|&(_, l)| recent(l));
        if !e.clean {
            self.forget_verdicts(n);
            return None;
        }
        self.write_shadow(false);
        if self.open.as_ref().is_some_and(|o| o.no_news(n)) || self.stuck(e, coach, prefs) {
            self.close((n, f32::MAX));
        }
        if self.open.as_ref().is_none_or(|o| o.told.is_empty()) {
            self.choose(e, coach, prefs);
        } else if !self.aim_again(None) {
            self.close((n, f32::MAX));
        }
        done.or_else(|| self.announce(e, prefs))
    }

    /// Já se ouviu uma vez: o alvo passa a ser o de agora, que ele pode entretanto ter feito melhor. `car`: o
    /// carro, se não é o da última passagem. `false`: com ele já não há nenhum.
    fn aim_again(&mut self, car: Option<CarForm>) -> bool {
        let Some(o) = &mut self.open else {
            return true;
        };
        let Some(s) = self.sites.get(o.c.site) else {
            return true;
        };
        let stint = self.stint;
        let mine = || {
            let last = s.passes.iter().rev();
            last.filter(move |p| p.clean && p.stint == stint)
        };
        let Some(last) = mine().next() else {
            return car.is_none();
        };
        let now = Pass {
            car: car.or(last.car),
            ..*last
        };
        let Some(target) = o.aim(s, &now) else {
            return false;
        };
        let brakes = mine().take(PASSES).map(|p| p.seen.brake_m);
        (o.c.brake_m, o.c.target) = (brakes.fold(target.seen.brake_m, f32::min), target);
        true
    }

    /// Ouviu-se uma vez, falta a segunda, e já não se pode ou não se consegue dizer: enquanto ficasse
    /// aberta, calava todas as outras curvas. Um carro perto só nesta volta não conta.
    fn stuck(&self, e: &LapEnd, coach: &LiveCoach, prefs: &DriverPrefs) -> bool {
        let owes = |o: &&Open| o.owes_the_second(e.lap.number);
        let Some(o) = self.open.as_ref().filter(owes) else {
            return false;
        };
        let Some(s) = self.sites.get(o.c.site).filter(|s| s.known) else {
            return true;
        };
        let c = o.asks();
        let (f, loss) = (&c.finding, c.median_ms);
        let a = advice(s.place.number, &c.target.seen, f, loss);
        o.never_said()
            || self.too_small(loss)
            || !self.allowed(f, o.apex_m, (e.car, e.car_near), coach, prefs, false)
            || self.call(&a, false, coach, prefs, e.orders).is_none()
            || !self.has_room(&c, coach, prefs)
    }

    /// Junta as passagens desta volta, e julga a da prioridade se ainda não se julgou à saída dela.
    fn measure(&mut self, e: &LapEnd) -> Option<PriorityCall> {
        let (n, samples) = (e.lap.number, e.lap.samples());
        self.place(e.corners);
        for i in 0..self.sites.len() {
            let place = self.sites[i].place;
            let clean = !self.is_dirty(n, &place) && !e.orders.corner_taken(place.number);
            let Some(pass) = Pass::measure(samples, &place, (n, self.stint), clean, e.car) else {
                continue;
            };
            let passes = &mut self.sites[i].passes;
            if passes.len() >= MAX_PASSES {
                passes.remove(0);
            }
            passes.push(pass);
        }
        let quiet = e.laps_left.is_some_and(|l| l <= QUIET_LAST_LAPS);
        self.leave_corner(samples, n).filter(|_| !quiet)
    }

    /// O carro acabou de sair da curva da prioridade (ou a volta já fechou): como correu?
    fn leave_corner(&mut self, samples: &[Sample], lap: u8) -> Option<PriorityCall> {
        // (Se a volta demorou a fechar, pode já se ter saído da mesma curva na seguinte.)
        let gone = |o: &&Open| o.left.is_some_and(|l| l.wrapping_sub(lap) < 100);
        let o = self.open.as_ref().filter(|o| !gone(o))?;
        let place = self.site(o.apex_m)?.place;
        let common = self.lost_elsewhere(o.apex_m);
        let passed = measured(samples, &place).filter(|_| !self.is_dirty(lap, &place));
        let judged = passed.and_then(|(ms, seen)| {
            let how = o.verdict(ms, &seen, common);
            let odd = self.odd(o, ms - o.c.target.ms - common, &seen);
            (how != Verdict::Bad || !odd).then_some(Judged {
                lap,
                at_m: place.window_m.1,
                how,
                seen,
            })
        });
        let o = self.open.as_mut()?;
        o.left = Some(lap);
        o.judged.push(judged?);
        // O que se pede pode ter mudado, e com isso o tempo que a frase leva.
        o.slot = None;
        let (topic, braking) = (o.c.advice_topic(), o.braking());
        let end = (lap, place.window_m.1);
        if o.deserves_praise() {
            let ms = measured(samples, &place)?.0 - o.c.target.ms;
            self.close(end);
            return Some(if ms < EQUAL_MS {
                PriorityCall::Equal {
                    corner: place.number,
                    topic,
                }
            } else {
                PriorityCall::Better { braking, topic }
            });
        }
        if o.given_up() {
            self.close(end);
        }
        None
    }

    /// Esta passagem, que perdeu `loss` ms, saiu muito do que ele costuma fazer lá ([`ODD_KMH`], [`ODD_MS`])?
    /// "Trava mais cedo" serve na mesma: ter corrido muito mal é mais uma razão. E passar ainda mais devagar é
    /// o erro de quem se pediu mais velocidade (ou outra mudança).
    fn odd(&self, o: &Open, loss: f32, seen: &Corner) -> bool {
        if matches!(o.c.finding, Finding::BrakesLate { .. }) {
            return false;
        }
        let before = |p: &&Pass| {
            p.clean && p.stint == self.stint && o.opened.wrapping_sub(p.lap) < WITHIN_LAPS
        };
        let all = self.site(o.apex_m).into_iter().flat_map(|s| &s.passes);
        let slowest = all.filter(before).map(|p| p.seen.min_speed_kmh);
        let slower = seen.min_speed_kmh <= slowest.fold(f32::MAX, f32::min) - ODD_KMH;
        slower && !is_effect(&o.c.finding) || loss > ODD_MS.max(2.0 * o.c.median_ms)
    }

    /// A prioridade acabou. A que ninguém ouviu não conta para as do stint.
    fn close(&mut self, at: (u8, f32)) {
        if let Some(mut o) = self.open.take()
            && !o.told.is_empty()
        {
            o.closed = at;
            self.closed.push(o);
        }
    }

    /// A perda comum a todas as curvas limpas de cada uma das últimas voltas (ms).
    fn common(&self) -> Vec<(u8, f32)> {
        (0..BLIND_WITHIN)
            .filter_map(|k| {
                let lap = self.lap.wrapping_sub(k);
                let all = self.sites.iter().filter(|s| !s.split).filter_map(|s| {
                    let mut here = s.passes.iter().filter(|p| p.lap == lap && p.clean);
                    s.loss(here.next()?)
                });
                Some((lap, median(all.collect())?))
            })
            .collect()
    }

    /// O que se perdia nas outras curvas (ms), na última volta em que se mediram pelo menos duas: o que
    /// esta também perde só por isso. Havendo duas ao meio, a que perde menos: não se desculpa de mais.
    fn lost_elsewhere(&self, apex_m: f32) -> f32 {
        let other = |s: &&Site| !s.split && s.place.apex_m != apex_m;
        let others = || self.sites.iter().filter(other);
        let mut laps = (0..BLIND_WITHIN).map(|k| {
            let lap = self.lap.wrapping_sub(k);
            let mut all: Vec<f32> = others()
                .filter_map(|s| s.loss(s.passes.iter().find(|p| p.lap == lap && p.clean)?))
                .collect();
            all.sort_by(f32::total_cmp);
            all
        });
        let last = laps.find(|all| all.len() >= 2);
        last.map_or(0.0, |all| all[(all.len() - 1) / 2])
    }

    /// Só se escolhe uma curva se o alvo dela ainda servir quando se disser o que fazer lá, na volta seguinte:
    /// quantas voltas faltam, da meta, até lá. (Diz-se antes da curva, e essa é a folga. A reta de uma das
    /// primeiras pode ser a do fim da volta.)
    fn laps_to_the_tip(&self, apex_m: f32) -> f32 {
        let along = apex_m / self.len_m;
        let first = apex_m <= WINDOW_M + APPROACH_M || !along.is_finite();
        if first { 1.0 } else { along.min(1.0) }
    }

    /// Os erros que se repetem nesta curva, do primeiro a corrigir para o último, com a perda mediana, o que
    /// se pede e onde ele tem travado. `strict`: não se sabe onde andam os outros carros.
    fn habits(
        &self,
        s: &Site,
        common: &[(u8, f32)],
        strict: bool,
    ) -> Vec<(Finding, f32, Pass, f32)> {
        let mine = |within: u8| {
            let now = self.lap;
            let ok = move |p: &&Pass| p.clean && p.stint == self.stint && p.age(now) < within;
            s.passes.iter().rev().filter(ok)
        };
        let laps = self.laps_to_the_tip(s.place.apex_m);
        let last = mine(BLIND_WITHIN).next().map(|last| s.ahead(last, laps));
        let Some(best) = last.and_then(|last| s.best(&last)) else {
            return Vec::new();
        };
        let (passes, same, within) = if strict {
            (BLIND_PASSES, BLIND_SAME, BLIND_WITHIN)
        } else {
            (PASSES, SAME_FINDING, WITHIN_LAPS)
        };
        let last: Vec<&Pass> = mine(within).take(passes).collect();
        // (Nunca mais do que para a passagem que se lhe vai pedir.)
        let loss = |p: &Pass| s.loss(p).map(|l| l.min(p.ms - best.ms));
        let net = |p: &Pass| loss(p).map_or(0.0, |l| l - of_lap(common, p.lap));
        let wrong = |p: &&Pass| net(p) >= PASS_LOSS_MS;
        let bad: Vec<&Pass> = last.iter().copied().filter(wrong).collect();
        let Some(loss) = median(last.iter().map(|p| net(p)).collect()) else {
            return Vec::new();
        };
        if last.len() < passes || bad.len() < same || loss < MIN_MEDIAN_MS {
            return Vec::new();
        }
        let usual = s.usual(best);
        let does = middle(&bad);
        // Um exemplo de cada tipo, pela ordem em que se corrigem.
        let kinds = [
            Finding::BrakesEarly { by_m: 0.0 },
            Finding::BrakesLate { by_m: 0.0 },
            Finding::SlowApex { by_kmh: 0.0 },
            Finding::LateThrottle { by_m: 0.0 },
            Finding::Gear {
                yours: 0,
                target: 0,
            },
        ];
        let mut out = Vec::new();
        for kind in &kinds {
            let target = s.target(best, kind);
            // Acelerar tarde vê-se contra o costume: contra uma só passagem, era sorte vezes de mais.
            let throttle = matches!(kind, Finding::LateThrottle { .. });
            let against = if throttle { &usual.seen } else { &target.seen };
            // Quem trava depois do ponto passa devagar por isso: mais velocidade era o remédio errado.
            let late = |c: &Corner| c.brake_m > target.seen.brake_m + THERE_M;
            let this = |c: &Corner| {
                let mut all = findings(c, against).into_iter();
                all.find(|f| discriminant(f) == discriminant(kind) && can_be_told(f))
                    .filter(|_| !(is_effect(kind) && late(c)))
            };
            let seen: Vec<Finding> = bad.iter().filter_map(|p| this(&p.seen)).collect();
            // Uma mudança de caixa não tem meio.
            let has_middle = !matches!(kind, Finding::Gear { .. });
            let strong = seen.len() >= same;
            let found = if strong {
                typical(&seen)
            } else if seen.len() >= SEEN_IN && loss >= WEAK_MEDIAN_MS && has_middle {
                does.as_ref().and_then(this)
            } else {
                None
            };
            // Os metros são até ao que se pede.
            let found = found.map(|f| match f {
                Finding::LateThrottle { by_m } => Finding::LateThrottle {
                    by_m: by_m + against.throttle_m - target.seen.throttle_m,
                },
                f => f,
            });
            let Some(found) = found.filter(can_be_told) else {
                continue;
            };
            if matches!(kind, Finding::BrakesEarly { .. }) {
                // Só se pede o que ele já fez: travou aí mais do que uma vez, com um carro igual.
                let there = |p: &&Pass| {
                    p.clean
                        && target.like(p)
                        && p.seen.braked
                        && p.seen.brake_m >= target.seen.brake_m - THERE_M
                };
                if s.passes.iter().filter(there).count() < BRAKED_THERE {
                    continue;
                }
            }
            let first = last.iter().map(|p| p.seen.brake_m);
            let brake_m = first.fold(target.seen.brake_m, f32::min);
            out.push((strong, (found, loss, target, brake_m)));
        }
        // Primeiro o que se viu as vezes todas; em cada grupo, a causa antes do efeito.
        out.sort_by_key(|(strong, _)| !strong);
        out.into_iter().map(|(_, habit)| habit).collect()
    }

    /// As curvas que podem ser prioridade agora, da que mais custa para a que menos custa.
    fn candidates(&self, e: &LapEnd, coach: &LiveCoach, prefs: &DriverPrefs) -> Vec<Candidate> {
        let (common, strict) = (self.common(), e.car_near.is_none());
        let mut out: Vec<Candidate> = Vec::new();
        for (site, s) in self.sites.iter().enumerate() {
            let (n, apex_m) = (s.place.number, s.place.apex_m);
            if !s.known
                || self.closed.iter().any(|o| near(o.apex_m, apex_m))
                || self.slips.dropped(apex_m)
                || self.used_besides(apex_m) >= usize::from(MAX_PER_STINT)
                || self.lifted_recently(apex_m, e.lap.number)
            {
                continue;
            }
            for (finding, median_ms, target, brake_m) in self.habits(s, &common, strict) {
                let a = advice(n, &target.seen, &finding, median_ms);
                if self.too_small(median_ms)
                    || !self.allowed(&finding, apex_m, (e.car, e.car_near), coach, prefs, false)
                    || self.call(&a, false, coach, prefs, e.orders).is_none()
                {
                    continue;
                }
                out.push(Candidate {
                    site,
                    finding,
                    median_ms,
                    advice: a,
                    target,
                    brake_m,
                });
                break;
            }
        }
        out.sort_by(|a, b| b.median_ms.total_cmp(&a.median_ms));
        out
    }

    /// As prioridades que o piloto já ouviu neste stint, sem contar com a desta curva.
    fn used_besides(&self, apex_m: f32) -> usize {
        let told = self.closed.iter().map(|o| o.apex_m);
        let only = |a: &f32| !self.closed.iter().any(|o| near(o.apex_m, *a));
        told.chain(self.announced.iter().map(|a| a.0).filter(only))
            .filter(|a| !near(*a, apex_m))
            .count()
    }

    /// Nesta curva pediu-se para levantar o pé nesta volta ou na anterior: nunca duas ordens opostas em
    /// duas voltas seguidas.
    fn lifted_recently(&self, apex_m: f32, lap: u8) -> bool {
        self.lifted_on(apex_m, |l| lap.wrapping_sub(l) <= 1)
    }

    /// As regras deste passo para pedir isto. O resto é de [`LiveCoach::fair`] e de [`to_call`].
    /// `now`: é para dizer já, e um carro perto conta.
    fn allowed(
        &self,
        f: &Finding,
        apex_m: f32,
        (car, car_near): (Option<CarForm>, Option<bool>),
        coach: &LiveCoach,
        prefs: &DriverPrefs,
        now: bool,
    ) -> bool {
        let slips = self.slipping.contains(&apex_m);
        let nobody = match car_near {
            Some(near) => !(now && near),
            None => false,
        };
        // À chuva a pista pode ir a pior de volta para volta: mais devagar já não é culpa dele, e só se
        // pede que trave mais cedo.
        let dry = !coach.condition().is_wet();
        match f {
            // À saída da curva ainda há outras antes de lá voltar. Com dano nunca se pede, nem que ele já
            // o tenha feito assim; e sem se saber como está o carro também não.
            Finding::BrakesEarly { .. } => {
                dry && !slips
                    && nobody
                    && prefs.race_timing == CallTiming::BeforeCorner
                    && car.is_some_and(|c| !damaged(&c))
            }
            // Sem se saber como está o carro, passar devagar pode ser a asa partida.
            Finding::SlowApex { .. } => dry && !slips && car.is_some(),
            Finding::Gear { .. } => dry && car.is_some(),
            Finding::LateThrottle { .. } => dry && !slips,
            Finding::BrakesLate { .. } => true,
        }
    }

    /// O conselho pronto a dizer, se agora for justo e o piloto o quiser ouvir.
    fn call(
        &self,
        a: &CornerAdvice,
        close: bool,
        coach: &LiveCoach,
        prefs: &DriverPrefs,
        orders: &Orders,
    ) -> Option<Call> {
        to_call(coach.fair(a.clone(), close)?, prefs, orders, &self.recorded)
    }

    /// Escolhe a prioridade, se ainda se pode ter outra neste stint. A que ninguém ouviu escolhe-se outra
    /// vez em cada volta: pode já não ser aquela.
    fn choose(&mut self, e: &LapEnd, coach: &LiveCoach, prefs: &DriverPrefs) {
        let old = self.open.take();
        if e.laps_left.is_some_and(|l| l <= QUIET_LAST_LAPS) {
            return;
        }
        let mut all = self.candidates(e, coach, prefs);
        // Onde o conselho não cabe em lado nenhum, a vez é da seguinte: dizer só a curva não ajudava, e
        // gastava uma das que há neste stint.
        let Some(i) = all.iter().position(|c| self.has_room(c, coach, prefs)) else {
            return;
        };
        let c = all.remove(i);
        let second = all.first().map(|c| Second {
            apex_m: self.sites[c.site].place.apex_m,
            before_ms: c.median_ms,
            text: c.advice.message.clone(),
        });
        let apex_m = self.sites[c.site].place.apex_m;
        // A mesma de antes, com o que se mediu agora.
        let same =
            |o: &Open| o.apex_m == apex_m && discriminant(&o.c.finding) == discriminant(&c.finding);
        let asked = c.target.seen;
        self.open = Some(match old.filter(same) {
            Some(o) => Open {
                c,
                asked,
                second,
                slot: None,
                ..o
            },
            None => Open {
                id: self.next_id(),
                apex_m,
                c,
                asked,
                opened: e.lap.number,
                told: Vec::new(),
                judged: Vec::new(),
                left: Some(e.lap.number),
                tried: None,
                sent: None,
                heard: None,
                slot: None,
                second,
                closed: (0, 0.0),
            },
        });
    }

    fn announce(&self, e: &LapEnd, prefs: &DriverPrefs) -> Option<PriorityCall> {
        let o = self.open.as_ref().filter(|o| o.told.is_empty())?;
        self.announces(&o.c, e, prefs)
            .then(|| PriorityCall::Announce {
                corner: self.sites[o.c.site].place.number,
                topic: o.c.advice_topic(),
            })
    }

    /// "Onde perdeste mais tempo foi na curva N." é verdade desta, e é altura de o dizer?
    fn announces(&self, c: &Candidate, e: &LapEnd, prefs: &DriverPrefs) -> bool {
        let site = &self.sites[c.site];
        let known = self.sites.iter().filter(|s| s.known);
        let first = known.map(|s| s.place.apex_m).fold(f32::MAX, f32::min);
        // Perguntou nesta volta, e com ela a conta mudou: não ouve outra curva um minuto depois da resposta.
        let before = e.lap.number.wrapping_sub(1);
        if prefs.detail == Detail::Minimal
            || e.car_near == Some(true)
            || site.place.apex_m == first
            || self.announced.iter().any(|a| near(a.0, site.place.apex_m))
            || (self.answered).is_some_and(|(m, line)| line == before || near(m, site.place.apex_m))
        {
            return false;
        }
        let common = self.common();
        // A contar também o que perdeu atrás de outros, porque foi lá que o perdeu, e só com as passagens
        // limpas, como em [`Self::losses`]: a quem pergunta não se diz outra curva.
        let worst = |counts: fn(&Pass) -> bool| {
            let total = |s| self.lost_lately(s, &common, counts).0;
            let mine = total(site);
            self.sites.iter().all(|s| total(s) <= mine)
        };
        worst(|_| true) && worst(|p| p.clean)
    }

    /// O que se perdeu ao todo neste sítio (ms) nas últimas voltas do stint, e em quantas passagens. Só nas que
    /// `counts`.
    fn lost_lately(
        &self,
        s: &Site,
        common: &[(u8, f32)],
        counts: impl Fn(&Pass) -> bool,
    ) -> (f32, usize) {
        let here = s.passes.iter().filter(|p| counts(p));
        here.filter(|p| p.stint == self.stint && p.age(self.lap) < WITHIN_LAPS)
            .filter(|p| !(s.split && self.told_apart(s, p.lap)))
            .filter_map(|p| Some((s.loss(p)? - of_lap(common, p.lap)).max(0.0)))
            .fold((0.0, 0), |(ms, n), x| (ms + x, n + 1))
    }

    /// Onde ele perde tempo, para lhe responder: o número de cada curva e os ms por volta, da que perde mais
    /// para a que perde menos. É a conta do anúncio, com o que custou nesta volta a curva de que ele acabou de
    /// ouvir falar. Não pede um erro que se repita, mas só conta as passagens limpas: o que perdeu com uma
    /// amarela, atrás de um carro ou por se lhe pedir para levantar o pé não é onde ele perde. Sem número: não é
    /// de uma curva só, ou ele não a conhece. Vazia: ainda não há [`SAME_FINDING`] voltas dessas deste stint.
    pub fn losses(&self) -> Vec<(Option<u8>, f32)> {
        let common = self.common();
        let mut all: Vec<(Option<u8>, f32, f32)> = Vec::new();
        for s in &self.sites {
            let (ms, n) = self.lost_lately(s, &common, |p| p.clean);
            if n >= SAME_FINDING {
                let now = self.lost_now(s.place.apex_m);
                let (ms, n) = (ms + now.unwrap_or(0.0), n + usize::from(now.is_some()));
                let named = s.known && !s.split;
                all.push((named.then_some(s.place.number), ms, ms / n as f32));
            }
        }
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        all.into_iter().map(|w| (w.0, w.2)).collect()
    }

    /// Perguntou onde perde tempo, e ouviu que é nesta curva: o anúncio dela já não é preciso.
    pub fn answered(&mut self, corner: u8) {
        let mut known = self.sites.iter().filter(|s| s.known);
        let here = known.find(|s| s.place.number == corner);
        let here = here.map(|s| (s.place.apex_m, self.lap));
        self.answered = here.or(self.answered);
    }

    /// Na volta `lap` já se mediram as curvas que estão dentro deste troço, que era de duas? O que se
    /// perdeu antes disso só está nele.
    fn told_apart(&self, s: &Site, lap: u8) -> bool {
        let known = self.sites.iter().filter(|x| x.known && !x.split);
        let mut within = known.filter(|x| inside(&x.place, &s.place));
        within.any(|x| x.passes.iter().any(|p| p.lap == lap))
    }

    /// Há onde dizer o conselho: numa reta antes da curva, ou à saída dela. (Se ele o pediu à saída, é lá.)
    fn has_room(&self, c: &Candidate, coach: &LiveCoach, prefs: &DriverPrefs) -> bool {
        prefs.race_timing == CallTiming::AfterCorner
            || self.slot(c, coach).is_some()
            || self.fits_at_the_exit(c, coach)
    }

    /// Onde dizer o conselho: na reta antes da curva, a acabar antes de ele travar lá.
    fn slot(&self, c: &Candidate, coach: &LiveCoach) -> Option<Slot> {
        let place = self.sites.get(c.site)?.place;
        let corner = Corner {
            brake_m: c.brake_m,
            ..place
        };
        let ms = |a: &CornerAdvice| self.recorded.ms(&a.message);
        let next = before_phrase(c.advice.clone());
        if let Some((window, true)) = say_slot(coach, &corner, ms(&next)) {
            return Some(Slot { window, next: true });
        }
        // "Mais tarde" e "acelera mais cedo" só com "A seguir": são perigosos na curva errada.
        if matches!(
            c.finding,
            Finding::BrakesEarly { .. } | Finding::LateThrottle { .. }
        ) {
            return None;
        }
        let (window, _) = say_slot(coach, &corner, ms(&c.advice))?;
        Some(Slot {
            window,
            next: false,
        })
    }

    /// O conselho cabe à saída da curva, antes da travagem seguinte? É para a volta seguinte, e "mais
    /// tarde" não se diz lá: ainda há outras curvas antes de lá voltar.
    fn fits_at_the_exit(&self, c: &Candidate, coach: &LiveCoach) -> bool {
        let Some(s) = self.sites.get(c.site) else {
            return false;
        };
        let end_m = s.place.window_m.1;
        let need = self
            .recorded
            .ms(&c.advice.message)
            .saturating_add(BRAKE_GAP_MS);
        !matches!(c.finding, Finding::BrakesEarly { .. })
            && coach
                .free_ms(end_m)
                .is_some_and(|ms| ms > need.saturating_add(margin(coach, end_m)))
    }

    /// O carro andou. Só há alguma coisa a ver com uma prioridade em curso.
    pub fn on_progress(
        &mut self,
        samples: &[Sample],
        h: &Here,
        coach: &LiveCoach,
        prefs: &DriverPrefs,
    ) -> Option<PriorityCall> {
        if h.orders.fuel && !h.orders.lift.is_empty() {
            for s in &self.sites {
                let new = (s.place.apex_m, h.lap);
                if h.orders.corner_taken(s.place.number) && !self.lifted.contains(&new) {
                    self.lifted.push(new);
                }
            }
        }
        let o = self.open.as_ref()?;
        let changed = |then: CarForm| h.car.map(|c| c.change_since(&then) != CarChange::Same);
        // Outro carro: aquele alvo já não é para este. Se só os pneus se gastaram, pode haver outro que seja.
        if o.c.target.car.and_then(changed) == Some(true) && !self.aim_again(h.car) {
            self.close((h.lap, h.d));
            return None;
        }
        let o = self.open.as_ref()?;
        let quiet = h.laps_left.is_some_and(|l| l <= QUIET_LAST_LAPS);
        let end_m = self.site(o.apex_m)?.place.window_m.1;
        if h.d >= end_m && o.left != Some(h.lap) {
            let done = self.leave_corner(samples, h.lap).filter(|_| !quiet);
            if done.is_some() {
                return done;
            }
            // Foi o que ele pediu, ou então antes dela não cabe.
            let at_exit = |c: &Candidate| {
                prefs.race_timing == CallTiming::AfterCorner
                    || self.slot(c, coach).is_none() && self.fits_at_the_exit(c, coach)
            };
            if !quiet && self.open.as_ref().is_some_and(|o| at_exit(&o.asks())) {
                return self.tip_at_the_exit(h, coach, prefs);
            }
        }
        if quiet || prefs.race_timing == CallTiming::AfterCorner {
            return None;
        }
        self.tip_before(h, coach, prefs)
    }

    /// Correu mal agora mesmo: diz-se já, para a volta seguinte.
    fn tip_at_the_exit(
        &mut self,
        h: &Here,
        coach: &LiveCoach,
        prefs: &DriverPrefs,
    ) -> Option<PriorityCall> {
        let o = self.open.as_ref()?;
        // (É para a volta seguinte.)
        let bad = o
            .judged
            .last()
            .is_some_and(|j| j.lap == h.lap && j.how == Verdict::Bad);
        if !bad || o.late_instead() || h.box_now || !o.wants_tip() {
            return None;
        }
        let call = self.tip(h, false, coach, prefs)?;
        let o = self.open.as_mut()?;
        (o.tried, o.sent) = (Some(h.lap.wrapping_add(1)), Some(call.corner));
        Some(PriorityCall::Tip { call, window: None })
    }

    fn tip_before(
        &mut self,
        h: &Here,
        coach: &LiveCoach,
        prefs: &DriverPrefs,
    ) -> Option<PriorityCall> {
        let o = self.open.as_ref()?;
        let len = coach.reference()?.track_length_m;
        let brake_m = o.c.brake_m;
        let aim = h.lap.wrapping_add(u8::from(h.d > brake_m));
        if o.tried == Some(aim) || h.box_now && aim != h.lap || !o.wants_tip() {
            return None;
        }
        let slot = match o.slot {
            Some((lap, slot)) if lap == h.lap => slot,
            _ => {
                let slot = self.slot(&o.asks(), coach);
                self.open.as_mut()?.slot = Some((h.lap, slot));
                slot
            }
        }?;
        if !slot.window.contains(h.d, len) {
            return None;
        }
        let call = self.tip(h, slot.next, coach, prefs)?;
        // Já vai a meio da reta: se não acaba a tempo, fica para a volta seguinte.
        let need = self.recorded.ms(&call.text).saturating_add(BEFORE_BRAKE_MS);
        let fits = coach.ms_until(h.d, slot.window.brake_m)? >= need;
        let o = self.open.as_mut()?;
        (o.tried, o.sent) = (Some(aim), fits.then_some(call.corner));
        fits.then_some(PriorityCall::Tip {
            call: Call {
                before_m: Some(brake_m),
                ..call
            },
            window: Some(slot.window),
        })
    }

    /// O conselho da prioridade, com o que se passa agora.
    fn tip(&self, h: &Here, next: bool, coach: &LiveCoach, prefs: &DriverPrefs) -> Option<Call> {
        let o = self.open.as_ref()?;
        let c = o.asks();
        if self.lifted_recently(o.apex_m, h.lap)
            || self.too_small(c.median_ms)
            || !self.allowed(
                &c.finding,
                o.apex_m,
                (h.car, h.car_near),
                coach,
                prefs,
                true,
            )
        {
            return None;
        }
        // O número pode ter mudado com a referência.
        let n = self.site(o.apex_m)?.place.number;
        let a = advice(n, &c.target.seen, &c.finding, c.median_ms);
        let a = if next { before_phrase(a) } else { a };
        self.call(&a, h.car_near == Some(true), coach, prefs, h.orders)
    }

    /// O que a prioridade pede ainda se pode pedir agora? Para uma frase que fala dela sem ser o conselho.
    pub fn could_ask(&self, h: &Here, coach: &LiveCoach, prefs: &DriverPrefs) -> bool {
        self.what_to_do(h, coach, prefs).is_some()
    }

    /// O que a prioridade pede (PT-PT), se se puder pedir agora: para mostrar.
    pub fn what_to_do(&self, h: &Here, coach: &LiveCoach, prefs: &DriverPrefs) -> Option<String> {
        let over = h.laps_left.is_some_and(|l| l <= QUIET_LAST_LAPS);
        let tip = self.tip(h, false, coach, prefs).filter(|_| !over)?;
        Some(tip.text)
    }

    /// O conselho que espera pela vez vai contra o que entretanto se mandou fazer?
    pub fn contradicts(&self, orders: &Orders, mode: DrivingMode) -> bool {
        self.open.as_ref().is_some_and(|o| {
            o.sent
                .is_some_and(|n| !orders.wants(mode, &o.c.finding) || orders.corner_taken(n))
        })
    }

    /// O anúncio desta curva ainda leva ao conselho dela, com estas ordens? Senão, "onde perdeste mais tempo" não
    /// tinha seguimento.
    pub fn announce_serves(&self, orders: &Orders, mode: DrivingMode) -> bool {
        self.open.as_ref().is_some_and(|o| {
            let number = self.site(o.apex_m).map(|s| s.place.number);
            orders.wants(mode, &o.c.finding) && !number.is_some_and(|n| orders.corner_taken(n))
        })
    }

    /// Uma mensagem com esta chave começou a ouvir-se, a `d` metros da volta `lap`.
    pub fn heard(&mut self, key: &str, lap: u8, d: f32) {
        let Some(o) = &mut self.open else {
            return;
        };
        if key == ANNOUNCE_KEY {
            self.announced.push((o.apex_m, lap, d));
        }
        if let Some(n) = o.sent.take_if(|n| of_corner(key) == Some(*n)) {
            o.heard = Some(n);
            let told = Told {
                at: (lap, d),
                aim: lap.wrapping_add(u8::from(d > o.c.brake_m)),
            };
            if o.told.is_empty() {
                self.watches.push(Watch {
                    apex_m: o.apex_m,
                    before_ms: o.c.median_ms,
                    told,
                    second: o.second.clone(),
                });
            }
            o.told.push(told);
        }
    }

    /// Uma mensagem com esta chave saiu da fila sem se ouvir, ou foi cortada e já não se repete: não
    /// conta como dita.
    pub fn unheard(&mut self, key: &str) {
        let Some(o) = &mut self.open else {
            return;
        };
        if key == ANNOUNCE_KEY {
            self.announced.pop_if(|a| near(a.0, o.apex_m));
            return;
        }
        let n = of_corner(key);
        if n.is_none() || o.sent.take_if(|s| Some(*s) == n).is_some() {
            return;
        }
        if o.heard == n
            && let Some(t) = o.told.pop()
        {
            self.watches.retain(|w| w.told.at != t.at);
        }
    }

    /// Flashback para `d` metros da volta `lap`: o que veio depois não aconteceu, e o conselho pode voltar
    /// a sair. A curva onde ele caiu não conta.
    pub fn on_flashback(&mut self, lap: u8, d: f32) {
        let after = |l: u8, m: f32| after(lap, d, l, m);
        for s in &mut self.sites {
            s.passes.retain(|p| !after(p.lap, f32::MAX));
        }
        self.dirt.retain(|r| !after(r.lap, r.from));
        for r in self.dirt.iter_mut().filter(|r| r.lap == lap) {
            r.to = r.to.min(d);
        }
        self.lifted.retain(|&(a, l)| !after(l, a));
        self.void = self.void.filter(|v| !after(v.0, v.1));
        self.watches.retain(|w| !after(w.told.at.0, w.told.at.1));
        if let Some(b) = self.before.take_if(|b| after(b.left.0, b.left.1)) {
            self.open = None;
            (self.stint, self.closed, self.announced) = (b.stint, b.closed, b.announced);
        }
        self.announced.retain(|a| !after(a.1, a.2));
        while self
            .closed
            .last()
            .is_some_and(|o| after(o.closed.0, o.closed.1))
        {
            self.open = self.closed.pop();
        }
        self.open = self.open.take().filter(|o| !after(o.opened, f32::MAX));
        if let Some(o) = &mut self.open {
            o.told.retain(|t| !after(t.at.0, t.at.1));
            o.judged.retain(|j| !after(j.lap, j.at_m));
            (o.tried, o.sent, o.slot) = (None, None, None);
            // As passagens de antes já se julgaram.
            o.left = match o.judged.last() {
                Some(j) if j.lap == lap => Some(lap),
                _ => Some(lap.wrapping_sub(1)),
            };
        }
        self.lap = lap.wrapping_sub(1);
        self.slips.on_flashback(lap, d);
        self.dirty(lap, d);
    }

    /// O piloto queixou-se de um conselho (desta curva, se a disse): larga-se. `false`: não havia nenhum.
    pub fn drop_corner(&mut self, corner: Option<u8>, topic: Topic) -> bool {
        let here = corner.is_none_or(|n| self.current() == Some(n));
        let mine = |o: &Open| here && o.c.advice_topic() == topic;
        let Some(mut o) = self.open.take_if(|o| mine(o)) else {
            return false;
        };
        o.closed = (self.lap.wrapping_add(1), 0.0);
        self.closed.push(o);
        true
    }

    /// Nesta curva o pneu já escorrega: não se pede "mais tarde", "mais velocidade" nem "mais cedo no
    /// acelerador".
    pub fn set_slipping(&mut self, corner: u8, on: bool) {
        let known = self.sites.iter().filter(|s| s.known);
        let mut here = known.filter(|s| s.place.number == corner);
        if let Some(a) = here.next().map(|s| s.place.apex_m) {
            self.slipping.retain(|x| *x != a);
            if on {
                self.slipping.push(a);
            }
        }
    }

    /// O número da curva da prioridade em curso.
    pub fn current(&self) -> Option<u8> {
        Some(self.site(self.current_apex_m()?)?.place.number)
    }

    /// O que distingue a prioridade em curso das outras: muda quando ela muda.
    pub fn current_id(&self) -> Option<u32> {
        self.open.as_ref().map(|o| o.id)
    }

    /// Onde ela é (m).
    pub fn current_apex_m(&self) -> Option<f32> {
        self.open.as_ref().map(|o| o.apex_m)
    }

    /// A curva onde, na volta `lap` que acabou de fechar, ainda houve tempo a ganhar na travagem.
    pub fn braking_left(&self, lap: u8) -> Option<u8> {
        let o = self.open.as_ref().filter(|o| o.braking())?;
        let s = self.site(o.apex_m)?;
        let p = s.passes.iter().rev().find(|p| p.lap == lap && p.clean)?;
        let kind = discriminant(&o.c.finding);
        let wrong = |f: &Finding| discriminant(f) == kind;
        let still = findings(&p.seen, &o.c.target.seen).iter().any(wrong);
        (still && p.ms - o.c.target.ms >= PASS_LOSS_MS).then_some(s.place.number)
    }

    /// O stint ou a corrida acabou: o que os conselhos valeram mede-se com as passagens que houver.
    pub fn finish(&mut self) {
        self.write_shadow(true);
    }

    /// Escreve na sombra os conselhos que já têm passagens que cheguem (`end`: com as que houver).
    fn write_shadow(&mut self, end: bool) {
        let common = self.common();
        let mut left = Vec::new();
        for w in std::mem::take(&mut self.watches) {
            // As passagens limpas depois do conselho e antes da volta `until`, com a perda comum tirada.
            let since = |apex_m: f32, until: Option<u8>| -> Vec<f32> {
                let Some(s) = self.site(apex_m) else {
                    return Vec::new();
                };
                let from = |l: u8, l0: u8| l.wrapping_sub(l0) < 100;
                let after = |p: &&Pass| {
                    p.clean && from(p.lap, w.told.aim) && !until.is_some_and(|u| from(p.lap, u))
                };
                s.passes
                    .iter()
                    .filter(after)
                    .filter_map(|p| {
                        let c = common.iter().find(|c| c.0 == p.lap)?.1;
                        Some(s.loss(p)? - c)
                    })
                    .collect()
            };
            let mine = since(w.apex_m, None);
            // (O que se ouviu para a volta seguinte ainda não tem passagens: também espera.)
            let old = (WITHIN_LAPS..128).contains(&self.lap.wrapping_sub(w.told.aim));
            if !end && !old && mine.len() < PASSES {
                left.push(w);
                continue;
            }
            let Some(after_ms) = median(mine) else {
                continue;
            };
            // A segunda pode entretanto ter tido a vez dela: daí em diante já não serve de medida.
            let told = |s: &Second| {
                let all = self.closed.iter().chain(&self.open);
                let mut here = all.filter(|o| o.apex_m == s.apex_m);
                here.find_map(|o| Some(o.told.first()?.aim))
            };
            let second = w.second.as_ref().and_then(|s| {
                let told = told(s);
                Some((s, told, median(since(s.apex_m, told))?))
            });
            let text = match second {
                Some((s, None, _)) => s.text.as_str(),
                _ => "",
            };
            let mut line = ShadowLine::new(self.lap, SHADOW_RULE, text)
                .value("antes_ms", w.before_ms)
                .value("depois_ms", after_ms);
            if let Some(s) = self.site(w.apex_m) {
                line = line.at_corner(s.place.number);
            }
            if let Some((s, _, after_ms)) = second {
                line = line
                    .value("segunda_antes_ms", s.before_ms)
                    .value("segunda_depois_ms", after_ms);
                if let Some(site) = self.site(s.apex_m) {
                    line = line.value("segunda_curva", site.place.number.into());
                }
            }
            self.shadow.push(line);
        }
        self.watches = left;
    }

    /// Quantas passagens da volta que fechou não contaram, e porquê (uma pode ter mais do que um motivo), e
    /// o que o jogo não disse. Só contagens, para a sombra: chama-se depois de [`Self::on_lap`].
    pub fn uncounted(&self, e: &LapEnd) -> ShadowLine {
        let n = e.lap.number;
        let known = || self.sites.iter().filter(|s| s.known);
        // Numa volta que não conta, os sítios não se acertaram com as curvas dela.
        let places: Vec<Corner> = if e.clean {
            known().map(|s| s.place).collect()
        } else {
            e.corners.iter().take(MAX_CORNERS).copied().collect()
        };
        let counted = known().filter(|s| s.passes.iter().any(|p| p.lap == n && p.clean));
        // (Se a seguinte também vem anulada, `void` já é dela quando esta fecha.)
        let void = !e.lap.valid || self.void.is_some_and(|v| v.0 == n);
        let all = |yes: bool| if yes { places.len() } else { 0 };
        let by = |why: Why| {
            let here = |p: &&Corner| self.dirt.iter().any(|r| r.why == why && r.touches(n, p));
            places.iter().filter(here).count()
        };
        let lift =
            |p: &&Corner| e.orders.corner_taken(p.number) || self.lifted_on(p.apex_m, |l| l == n);
        // Contava, se não fosse só um carro atrás: é com isto que se decide se deve continuar a sujar.
        let only_behind = |p: &&Corner| {
            let mut here = self.dirt.iter().filter(|r| r.touches(n, p)).peekable();
            e.clean && here.peek().is_some() && here.all(|r| r.why == Why::Behind) && !lift(p)
        };
        let counts = [
            ("curvas", places.len()),
            ("contaram", counted.count()),
            ("carro_frente", by(Why::Ahead)),
            ("carro_atras", by(Why::Behind)),
            ("so_carro_atras", places.iter().filter(only_behind).count()),
            ("carro_lado", by(Why::Beside)),
            ("devagar", by(Why::Slow)),
            ("levantar", places.iter().filter(lift).count()),
            ("anulada", all(void)),
            // Primeira volta, boxes, Safety Car, um toque ou a pista a mudar: a volta toda.
            ("volta_a_parte", all(!e.clean && !void)),
            ("sem_estado_do_carro", usize::from(e.car.is_none())),
            ("sem_os_outros_carros", usize::from(e.car_near.is_none())),
        ];
        let line = ShadowLine::new(n, PASSES_RULE, "");
        counts
            .into_iter()
            .fold(line, |l, (name, k)| l.value(name, k as f32))
    }

    /// O que os conselhos valeram, medido desde a última leitura.
    pub fn take_shadow(&mut self) -> Vec<ShadowLine> {
        std::mem::take(&mut self.shadow)
    }
}

#[cfg(test)]
mod tests;
