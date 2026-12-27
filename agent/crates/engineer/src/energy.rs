//! A bateria em corrida (carros de 2026 do F1 25): Overtake disponível, modo forte esquecido e retas onde ela
//! acaba, com uma ficha por reta ([`sheet`]).
//!
//! - **Fala:** "Overtake disponível." e "Volta ao modo de energia médio.". Nenhuma das duas precisa de voltas
//!   iguais: servem a quem conduz de forma irregular.
//! - **Em sombra** ([`crate::shadow`]): "ficou sem bateria numa reta" ([`RAN_OUT`]) e o resto, até se ver no
//!   jogo que os sinais querem dizer o que parecem.
//! - **Uma só percentagem** ([`battery_pct`]): o ecrã, a resposta por voz, o resumo e estas regras.
//!
//! Uma frase de bateria por volta, por esta ordem: Overtake, ficou sem bateria, modo esquecido.

pub mod sheet;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;

use crate::answers::{BATTERY_FULL_PCT, BATTERY_LOW_PCT};
use crate::corners::Corner;
use crate::shadow::{ShadowLine, Voice};
use crate::speech::corrida::{
    BATERIA_BAIXA, BATERIA_CHEIA, GUARDA_ENERGIA, LEVANTA_O_PE, MODO_MAXIMO, MODO_MEDIO, OVERTAKE,
    OVERTAKE_A_SAIDA, com_numero,
};
use sheet::{BRAKING, FULL, MAX_POINTS, NO_POWER_W, keep_limits};
pub use sheet::{Point, Straight, StraightSheet, straights};

/// Energia que o regulamento da F1 deixa usar da bateria (J): FIA 2026, artigo C5.2.9.
pub const BATTERY_J: f32 = 4.0e6;

/// A percentagem dos 4 MJ. `None`: mais do que isso, ou um valor impossível; não se sabe.
pub fn battery_pct(store_j: f32) -> Option<f32> {
    (0.0..=BATTERY_J)
        .contains(&store_j)
        .then_some(store_j / BATTERY_J * 100.0)
}

/// "Ficou sem bateria numa reta" passa a falar quando a análise das voltas guardadas o confirmar.
pub const RAN_OUT: Voice = Voice::Shadow;

/// Chaves das mensagens.
pub const OVERTAKE_KEY: &str = "energia.overtake";
pub const STRAIGHT_KEY: &str = "energia.reta";
pub const MODE_KEY: &str = "energia.modo";

/// Nomes na sombra. (A bateria que acaba numa reta usa [`STRAIGHT_KEY`].)
pub const LOW_RULE: &str = "energia.baixa";
pub const FULL_RULE: &str = "energia.cheia";
pub const HARVEST_RULE: &str = "energia.recarregar";
pub const SPARE_RULE: &str = "energia.sobra";
pub const BOOST_RULE: &str = "energia.boost";
pub const WING_RULE: &str = "energia.asa";
pub const DEFEND_RULE: &str = "energia.defende";
pub const DISTANCE_RULE: &str = "energia.distancia";

/// "Defende o interior.": só na sombra, ainda não é uma frase de corrida.
const DEFEND: &str = "Defende o interior.";

/// O Overtake diz-se no máximo de tantas em tantas voltas; o modo esquecido também.
pub const OVERTAKE_EVERY: u8 = 2;
pub const MODE_EVERY: u8 = 3;
/// Não se manda para o modo médio com estas voltas por andar: na última pode gastar o que tem.
const MODE_LAST_LAPS: u8 = 2;
/// A velocidade que sobe menos do que isto (km/h) num segundo já não paga o boost.
const FLAT_KMH: f32 = 5.0;
/// O mesmo, para o carro que já não ganha nada no fim da reta.
const STOPPED_KMH: f32 = 1.0;
/// Tempo (ms) perdido na reta a partir do qual vale a pena falar.
pub const LOST_MS: f32 = 80.0;
/// "Em 2 de 3 voltas", e duas vezes por corrida em cada reta.
const DRY_IN: usize = 2;
const DRY_OF: usize = 3;
const DRY_CALLS: usize = 2;
/// Do que ele costuma gastar e recuperar conta-se com estas voltas limpas.
const HABIT_LAPS: usize = 3;
/// A carga ao longo da volta guarda-se de tantos em tantos metros.
const PROFILE_M: f32 = 50.0;
const PROFILE_POINTS: usize = 200;
/// Voltas de que se guardam as fichas, e fichas no máximo.
const KEEP_LAPS: u8 = 12;
const MAX_SHEETS: usize = 240;
/// Linhas da sombra por volta, no máximo, e retas de cada regra.
const MAX_LINES: usize = 24;
const MAX_STRAIGHTS: usize = 6;
/// Travagem forte, e o que a carga tem de subir nela para não se dizer que está cheia.
const HARD_BRAKING: f32 = 0.5;
const RISES_J: f32 = 10_000.0;
/// A menos disto (J) do máximo visto, está no máximo.
const AT_MAX_J: f32 = 40_000.0;
/// Gastou mais: tantos joules acima da outra volta.
const MORE_J: f32 = 100_000.0;
/// Asa fechada: menos metros do que isto não se guardam.
const WING_M: f32 = 50.0;
/// "Defende" só à entrada de uma reta com este comprimento (m).
const DEFEND_M: f32 = 600.0;

/// O Overtake do carro do piloto, do pacote 16. Só existe com as regras de 2026.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Overtake {
    pub available: bool,
    pub active: bool,
    /// Desligado pela direção de prova.
    pub disabled: bool,
    /// O que o jogo diz que falta (m) até ficar disponível (0: nada). ⚠️ Por ver no jogo.
    pub distance_m: u16,
}

/// O carro neste momento.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergyNow {
    pub lap: u8,
    /// Voltas que faltam, a contar com esta. `None`: não se sabe.
    pub laps_left: Option<u8>,
    pub d: f32,
    /// Tempo desde o princípio da volta (ms).
    pub t_ms: f32,
    pub speed_kmh: f32,
    pub throttle: f32,
    pub brake: f32,
    /// NaN: não se sabe.
    pub store_j: f32,
    /// 0 nenhum, 1 médio, 2 volta rápida, 3 o mais forte.
    pub mode: u8,
    /// Gasto e recuperado nesta volta, e o limite do que se pode recuperar em cada uma (J).
    pub deployed_j: f32,
    pub harvested_j: f32,
    pub harvest_limit_j: f32,
    /// NaN: o jogo ainda não a deu. Um canal em falta não é o mesmo que não haver potência elétrica.
    pub mguk_w: f32,
    /// O modo de reta da asa ativa está disponível e fechado.
    pub wing_closed: bool,
    pub compound: u8,
    /// Um carro ao lado, ou bandeira amarela: agora não se lhe fala da bateria.
    pub hold: bool,
    /// Um carro a menos de segundo e meio, ou não se sabe onde andam.
    pub traffic: bool,
    /// O piloto escolheu atacar ou defender: gasta a bateria de propósito.
    pub fighting: bool,
    /// O de trás tem o Overtake disponível e está a menos de um segundo.
    pub chased: bool,
    /// O jogo gere a bateria por ele.
    pub ers_assist: bool,
    /// Vai a andar a sério: da volta 2 em diante, sem Safety Car, amarelas nem boxes.
    pub racing: bool,
}

/// O que há a dizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnergyCall {
    /// `exit`: a saída de curva onde rende mais.
    OvertakeAvailable {
        exit: Option<u8>,
    },
    SaveFor {
        exit: u8,
    },
    ForgotMode,
}

impl EnergyCall {
    pub fn text(self) -> String {
        match self {
            Self::OvertakeAvailable { exit: None } => OVERTAKE.into(),
            Self::OvertakeAvailable { exit: Some(n) } => com_numero(OVERTAKE_A_SAIDA, n),
            Self::SaveFor { exit } => com_numero(GUARDA_ENERGIA, exit),
            Self::ForgotMode => MODO_MEDIO.into(),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::OvertakeAvailable { .. } => OVERTAKE_KEY,
            Self::SaveFor { .. } => STRAIGHT_KEY,
            Self::ForgotMode => MODE_KEY,
        }
    }
}

/// O que se mediu na corrida, para o resumo do fim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EnergyFacts {
    /// Metas passadas, e quantas com menos de 15 % da bateria.
    pub lines: u8,
    pub low: u8,
    /// A curva no fim da reta onde ficou mais vezes sem bateria, e em quantas voltas.
    pub ran_out: Option<(u8, u8)>,
}

/// Uma reta onde a bateria acaba, com as últimas passagens dele.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RanOut {
    pub straight: Straight,
    /// Em quantas das últimas três voltas.
    pub laps: usize,
    /// Quanto perdeu na última contra uma passagem parecida em que chegou (ms), se houver uma.
    pub lost_like_ms: Option<f32>,
    /// O mínimo que perdeu, só por essa passagem (ms).
    pub lost_alone_ms: f32,
}

impl RanOut {
    /// A regra: `sheets` são passagens da mesma reta, por ordem, e a última é a que se julga. `None`: nela não
    /// ficou sem bateria.
    pub fn of(sheets: &[&StraightSheet]) -> Option<Self> {
        let last = sheets.last().filter(|s| s.ran_out())?;
        let recent = sheets.iter().rev();
        let recent = recent.take_while(|s| usize::from(last.lap.wrapping_sub(s.lap)) < DRY_OF);
        let like = sheets.iter().filter(|s| s.like(last) && !s.ran_out());
        let best = like.min_by(|a, b| a.slower_ms(last).total_cmp(&b.slower_ms(last)));
        Some(Self {
            straight: last.straight,
            laps: recent.filter(|s| s.ran_out()).count(),
            lost_like_ms: best.map(|b| last.slower_ms(b)),
            lost_alone_ms: last.lost_alone_ms,
        })
    }

    /// Vale a pena falar? Quem não repete as voltas quase nunca tem uma parecida: chega o que perdeu na própria
    /// passagem.
    pub fn speaks(&self) -> bool {
        let lost = self
            .lost_like_ms
            .map_or(self.lost_alone_ms, |l| l.max(self.lost_alone_ms));
        self.laps >= DRY_IN && lost >= LOST_MS
    }
}

/// A volta de agora e as que ainda não fecharam.
#[derive(Debug, Clone, Copy)]
struct LapNow {
    lap: u8,
    store_j: f32,
    deployed_j: f32,
    harvested_j: f32,
    harvest_limit_j: f32,
    /// Voltas que faltavam, a contar com ela.
    laps_left: Option<u8>,
}

/// Uma volta que fechou.
#[derive(Debug, Clone, Copy)]
struct LapDone {
    end: LapNow,
    clean: bool,
}

/// Uma vez que o Overtake ficou disponível.
#[derive(Debug, Clone, Copy, Default)]
struct Opening {
    used: bool,
    told: bool,
}

/// A reta em que ele vai.
#[derive(Debug, Clone)]
struct Run {
    straight: Straight,
    lap: u8,
    /// Quanto durou essa volta, depois de passar a meta ([`lap_ms`]).
    lap_ms: Option<f32>,
    points: Vec<Point>,
}

/// Quanto durou uma volta em que o último ponto visto foi `last`: daí à meta vai um pacote ou dois, à mesma
/// velocidade. (O tempo oficial pode chegar segundos depois.)
fn lap_ms(last: &Point, track_m: f32) -> f32 {
    last.ms + (track_m - last.d) * 3_600.0 / last.speed_kmh.max(1.0)
}

/// O modo forte: desde a última travagem com ele ligado.
#[derive(Debug, Clone, Copy, Default)]
struct Strong {
    /// A carga no princípio dessa travagem.
    store_j: Option<f32>,
    /// Metros seguidos a fundo, e o máximo desde essa travagem.
    flat_m: f32,
    best_m: f32,
    forgotten: bool,
}

/// As travagens fortes com a bateria no máximo.
#[derive(Debug, Clone, Copy, Default)]
struct Brim {
    from_j: Option<f32>,
    top_j: f32,
    times: u8,
}

#[derive(Debug)]
pub struct EnergyCoach {
    voice: Voice,
    track_m: f32,
    straights: Vec<Straight>,
    now: Option<EnergyNow>,
    /// Depois de um flashback, cala-se até fechar uma volta limpa.
    quiet: bool,
    // O Overtake.
    overtake: Option<Overtake>,
    seen: u8,
    opening: Option<Opening>,
    /// Nas últimas aberturas, usou-o sem ninguém lhe dizer?
    alone: VecDeque<bool>,
    // O que se disse, e em que volta.
    waiting: Option<EnergyCall>,
    said: Vec<(EnergyCall, u8)>,
    // Medidas.
    before: Option<Point>,
    run: Option<Run>,
    sheets: Vec<StraightSheet>,
    /// As fichas até aqui já deram as linhas da sombra.
    told: usize,
    laps: Vec<LapNow>,
    done: VecDeque<LapDone>,
    /// A carga ao longo da volta de agora, da que acabou e ainda não fechou, e das últimas limpas.
    profile: (u8, Vec<f32>),
    closing: (u8, Vec<f32>),
    profiles: VecDeque<(u8, Vec<f32>)>,
    strong: Strong,
    /// Tempo e velocidade do último segundo a fundo.
    pace: VecDeque<(f32, f32)>,
    brim: Brim,
    /// "Guarda energia" à espera da reta certa.
    save: Option<u8>,
    /// Onde ouviu, por perguntar, que pode gastar (volta e metros).
    may_spend: Option<(u8, f32)>,
    /// Vezes que gastou mais sem ganhar tempo, por reta (onde ela começa).
    boost: Vec<(f32, u8)>,
    shadow: Vec<ShadowLine>,
    // Factos da corrida.
    lines: Vec<(u8, f32)>,
    dry: Vec<(u8, u8)>,
}

impl Default for EnergyCoach {
    fn default() -> Self {
        Self {
            voice: RAN_OUT,
            track_m: 0.0,
            straights: Vec::new(),
            now: None,
            quiet: false,
            overtake: None,
            seen: 0,
            opening: None,
            alone: VecDeque::new(),
            waiting: None,
            said: Vec::new(),
            before: None,
            run: None,
            sheets: Vec::new(),
            told: 0,
            laps: Vec::new(),
            done: VecDeque::new(),
            profile: (0, Vec::new()),
            closing: (0, Vec::new()),
            profiles: VecDeque::new(),
            strong: Strong::default(),
            pace: VecDeque::new(),
            brim: Brim::default(),
            save: None,
            may_spend: None,
            boost: Vec::new(),
            shadow: Vec::new(),
            lines: Vec::new(),
            dry: Vec::new(),
        }
    }
}

/// O valor do meio. Com dois, `worst` escolhe.
fn usual(mut v: Vec<f32>, worst: fn(f32, f32) -> f32) -> Option<f32> {
    v.sort_by(f32::total_cmp);
    let n = v.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(v[n / 2]),
        _ => Some(worst(v[n / 2 - 1], v[n / 2])),
    }
}

/// `lap` já não aconteceu, depois de um flashback para a volta `to`?
fn undone(lap: u8, to: u8) -> bool {
    lap.wrapping_sub(to) < 100
}

impl EnergyCoach {
    /// As retas da volta de referência ([`straights`]), numa pista de `track_m` metros. O que se mediu nas que já
    /// não são retas esquece-se.
    pub fn set_track(&mut self, zones: &[Corner], named: &[Corner], track_m: f32) {
        if self.track_m != track_m {
            (self.track_m, self.run) = (track_m, None);
            self.straights.clear();
        }
        self.straights = keep_limits(&self.straights, straights(zones, named, track_m));
        let known = |s: &StraightSheet| self.straights.iter().any(|x| s.on(x));
        let new = self.sheets.split_off(self.told.min(self.sheets.len()));
        self.sheets.retain(known);
        self.told = self.sheets.len();
        self.sheets.extend(new.into_iter().filter(known));
    }

    /// Chegou um pacote do Overtake (`None`: o carro não o tem).
    pub fn on_overtake(&mut self, o: Option<Overtake>) {
        let Some(o) = o else {
            (self.overtake, self.seen, self.opening) = (None, 0, None);
            return;
        };
        self.distance_line(o);
        self.overtake = Some(o);
        let open = o.available && !o.disabled;
        self.seen = if open { self.seen.saturating_add(1) } else { 0 };
        if self.seen >= 2 && self.opening.is_none() {
            self.opening = Some(Opening::default());
        }
        if let Some(x) = &mut self.opening {
            x.used |= o.active;
        }
        // Enquanto o usa pode deixar de estar "disponível": ainda é a mesma abertura.
        if let Some(x) = self.opening.take_if(|_| !open && !o.active) {
            self.alone.push_back(x.used && !x.told);
            self.alone.keep_last(2);
        }
    }

    /// O que o jogo diz que falta para o Overtake: uma linha quando começa a contar e outra quando abre, para se
    /// ver o que o número quer dizer.
    fn distance_line(&mut self, o: Overtake) {
        let Some(n) = self.now.filter(|n| n.racing) else {
            return;
        };
        let before = self.overtake.unwrap_or_default();
        let starts = before.distance_m == 0 && o.distance_m > 0;
        let opens = !before.available && o.available;
        if starts || opens {
            let l = ShadowLine::new(n.lap, DISTANCE_RULE, "");
            self.line(
                l.value("faltavam_m", f32::from(o.distance_m))
                    .value("em_m", n.d)
                    .value("abriu", f32::from(u8::from(opens))),
            );
        }
    }

    fn line(&mut self, l: ShadowLine) {
        if self.shadow.len() < MAX_LINES {
            self.shadow.push(l);
        }
    }

    /// O carro andou. Devolve o que há a dizer agora, uma vez; [`Self::heard`] ou [`Self::unheard`] dizem o que
    /// lhe aconteceu.
    pub fn on_now(&mut self, n: &EnergyNow) -> Option<EnergyCall> {
        self.follow_lap(n);
        let before = self.now.replace(*n);
        if !n.racing {
            self.forget_place();
            return None;
        }
        // Metros desde o último ponto. Ao passar a meta, a distância volta a zero.
        let step = before
            .filter(|b| b.racing)
            .and_then(|b| match n.lap.wrapping_sub(b.lap) {
                0 => Some(n.d - b.d),
                1 => Some(n.d + (self.track_m - b.d).max(0.0)),
                _ => None,
            });
        self.measure(n);
        self.follow_mode(n, before.as_ref(), step);
        self.follow_brim(n, before.as_ref());
        if self.quiet || self.waiting.is_some() || self.said_in(n.lap) {
            return None;
        }
        let call = self.overtake_call(n);
        let call = call.or_else(|| self.save_call(n));
        let call = call.or_else(|| self.is_forgotten().then_some(EnergyCall::ForgotMode));
        self.waiting = call;
        call
    }

    fn follow_lap(&mut self, n: &EnergyNow) {
        let new = LapNow {
            lap: n.lap,
            store_j: n.store_j,
            deployed_j: n.deployed_j,
            harvested_j: n.harvested_j,
            harvest_limit_j: n.harvest_limit_j,
            laps_left: n.laps_left,
        };
        match self.laps.last_mut().filter(|l| l.lap == n.lap) {
            Some(l) => *l = new,
            None => {
                self.laps.push(new);
                let extra = self.laps.len().saturating_sub(HABIT_LAPS);
                self.laps.drain(..extra);
            }
        }
    }

    /// Deixou de andar a sério: o que ia a meio não conta.
    fn forget_place(&mut self) {
        (self.run, self.before, self.strong) = (None, None, Strong::default());
        self.pace.clear();
        self.brim.from_j = None;
        self.brim.times = 0;
        self.profile.1.clear();
    }

    /// Junta este ponto à carga ao longo da volta.
    fn follow_charge(&mut self, n: &EnergyNow) {
        if self.profile.0 != n.lap {
            self.closing = std::mem::replace(&mut self.profile, (n.lap, Vec::new()));
        }
        let (k, charge) = ((n.d / PROFILE_M).max(0.0) as usize, &mut self.profile.1);
        if k < PROFILE_POINTS {
            if charge.len() <= k {
                charge.resize(k + 1, f32::NAN);
            }
            charge[k] = n.store_j;
        }
    }

    /// Junta este ponto à reta em que vai, e à carga ao longo da volta.
    fn measure(&mut self, n: &EnergyNow) {
        if self.track_m <= 0.0 {
            return;
        }
        self.follow_charge(n);
        let point = Point {
            d: n.d,
            ms: n.t_ms,
            speed_kmh: n.speed_kmh,
            throttle: n.throttle,
            brake: n.brake,
            store_j: n.store_j,
            mguk_w: n.mguk_w,
            mode: n.mode,
            wing_closed: n.wing_closed,
            overtake: self.overtake.is_some_and(|o| o.active),
            traffic: n.traffic || n.hold,
        };
        if let Some(mut run) = self.run.take() {
            let shift = match n.lap.wrapping_sub(run.lap) {
                0 => Some((0.0, 0.0)),
                1 => {
                    let last = run.points.last();
                    let whole = run.lap_ms.or(last.map(|p| lap_ms(p, self.track_m)));
                    run.lap_ms = whole;
                    whole.map(|ms| (self.track_m, ms))
                }
                _ => None,
            };
            if let Some((d, ms)) = shift.filter(|_| run.points.len() < MAX_POINTS) {
                let p = Point {
                    d: point.d + d,
                    ms: point.ms + ms,
                    ..point
                };
                if run.points.last().is_none_or(|l| p.d > l.d) {
                    run.points.push(p);
                }
                let over = p.d >= run.straight.to_m
                    || p.brake >= BRAKING && p.d >= run.straight.from_m + 100.0;
                if over {
                    self.keep(&run, n.compound);
                } else {
                    self.run = Some(run);
                }
            }
        }
        let before = self.before.replace(point).filter(|b| b.d < n.d);
        if let (None, Some(b)) = (&self.run, before) {
            let starts = |s: &&Straight| b.d <= s.from_m && s.from_m < n.d;
            if let Some(s) = self.straights.iter().find(starts).copied() {
                if n.chased && s.len_m() >= DEFEND_M {
                    self.defend_line(n, &s);
                }
                self.run = Some(Run {
                    straight: s,
                    lap: n.lap,
                    lap_ms: None,
                    points: vec![b, point],
                });
            }
        }
    }

    fn keep(&mut self, run: &Run, compound: u8) {
        let sheet = StraightSheet::of(run.straight, run.lap, compound, &run.points);
        let Some(s) = sheet.filter(|_| self.sheets.len() < MAX_SHEETS) else {
            return;
        };
        self.sheets.push(s);
    }

    fn defend_line(&mut self, n: &EnergyNow, s: &Straight) {
        if self.shadow.iter().any(|l| l.rule == DEFEND_RULE) {
            return;
        }
        let mut l = ShadowLine::new(n.lap, DEFEND_RULE, DEFEND).value("reta_m", s.len_m());
        l.corner = s.to;
        self.line(l);
    }

    /// Travou duas vezes seguidas com o modo forte ligado, com uma reta a sério pelo meio, e a carga desceu?
    fn follow_mode(&mut self, n: &EnergyNow, before: Option<&EnergyNow>, step: Option<f32>) {
        let flat = n.throttle >= FULL && n.brake < BRAKING;
        // (Na volta nova o tempo volta a zero.)
        if !flat || step.is_none() || before.is_some_and(|b| b.lap != n.lap) {
            self.pace.clear();
        }
        if flat {
            self.pace.push_back((n.t_ms, n.speed_kmh));
            // Fica um ponto com mais de um segundo.
            while self.pace.get(1).is_some_and(|p| n.t_ms - p.0 >= 1_000.0) || self.pace.len() > 256
            {
                self.pace.pop_front();
            }
        }
        if !(2..=3).contains(&n.mode) || self.overtake.is_some_and(|o| o.active) {
            self.strong = Strong::default();
            return;
        }
        let s = &mut self.strong;
        s.flat_m = if flat {
            s.flat_m + step.unwrap_or(0.0).max(0.0)
        } else {
            0.0
        };
        s.best_m = s.best_m.max(s.flat_m);
        let braking = |b: &EnergyNow| b.brake >= BRAKING;
        if braking(n) && !before.is_some_and(braking) {
            if let Some(store) = s.store_j {
                s.forgotten |= s.best_m >= sheet::STRAIGHT_M && n.store_j < store;
            }
            (s.store_j, s.best_m) = (Some(n.store_j), 0.0);
        }
    }

    /// No máximo que se viu, e já não sobe a travar?
    fn follow_brim(&mut self, n: &EnergyNow, before: Option<&EnergyNow>) {
        let b = &mut self.brim;
        b.top_j = b.top_j.max(n.store_j);
        let hard = |x: &EnergyNow| x.brake >= HARD_BRAKING;
        match b.from_j {
            None if hard(n) && !before.is_some_and(hard) => b.from_j = Some(n.store_j),
            Some(from) if n.brake < BRAKING => {
                b.from_j = None;
                let full = from >= b.top_j - AT_MAX_J && n.store_j - from < RISES_J;
                b.times = if full { b.times.saturating_add(1) } else { 0 };
                let (times, top) = (b.times, b.top_j);
                if times == 2 && !n.ers_assist && !self.shadow.iter().any(|l| l.rule == FULL_RULE) {
                    let l = ShadowLine::new(n.lap, FULL_RULE, BATERIA_CHEIA);
                    self.line(
                        l.value("pct", from / BATTERY_J * 100.0)
                            .value("maximo_pct", top / BATTERY_J * 100.0),
                    );
                }
            }
            _ => {}
        }
    }

    fn said_in(&self, lap: u8) -> bool {
        self.said.iter().any(|(_, l)| *l == lap)
    }

    /// Há quantas voltas se ouviu isto. `None`: nunca.
    fn since(&self, key: &str, lap: u8) -> Option<u8> {
        let last = self.said.iter().rev().find(|(c, _)| c.key() == key);
        last.map(|(_, l)| lap.saturating_sub(*l))
    }

    fn may_repeat(&self, key: &str, lap: u8, every: u8) -> bool {
        self.since(key, lap).is_none_or(|n| n >= every)
    }

    /// O Overtake está aberto, ele não o está a usar, e tem bateria para isso.
    fn overtake_open(&self, n: &EnergyNow) -> bool {
        let open = |o: Overtake| o.available && !o.active && !o.disabled;
        n.racing
            && !n.hold
            && self.overtake.is_some_and(open)
            && battery_pct(n.store_j).is_some_and(|p| p >= BATTERY_LOW_PCT)
    }

    fn overtake_call(&self, n: &EnergyNow) -> Option<EnergyCall> {
        let knows = self.alone.len() == 2 && self.alone.iter().all(|a| *a);
        let new = self.opening.is_some_and(|x| !x.used && !x.told);
        let now = new && self.seen >= 2 && self.overtake_open(n) && !knows;
        let flat = n.throttle >= FULL && n.brake < BRAKING;
        (now && flat && self.may_repeat(OVERTAKE_KEY, n.lap, OVERTAKE_EVERY)).then(|| {
            EnergyCall::OvertakeAvailable {
                exit: self.best_exit(n),
            }
        })
    }

    /// A saída da curva onde o Overtake rende mais, se a energia lá chegar.
    fn best_exit(&self, n: &EnergyNow) -> Option<u8> {
        let here = |s: &&Straight| s.holds(n.d, self.track_m);
        let ahead = |s: &&Straight| s.from_m > n.d;
        let all = self.straights.iter().filter(|s| here(s) || ahead(s));
        let gains = all
            .clone()
            .filter_map(|s| Some((s, self.overtake_gain(s)?)));
        let best = gains.max_by(|a, b| a.1.total_cmp(&b.1)).map(|(s, _)| s);
        let s = best.or_else(|| all.max_by(|a, b| a.len_m().total_cmp(&b.len_m())))?;
        // Se é a reta em que já vai, chega dizer-lhe que o tem.
        (!here(&s) && self.lasts_until(n, s)).then_some(s.exit)?
    }

    /// Quanto ganhou com o Overtake nesta reta, contra passagens parecidas sem ele. `None`: menos de duas.
    fn overtake_gain(&self, s: &Straight) -> Option<f32> {
        let on = || self.sheets.iter().filter(|x| x.on(s));
        let gains = on().filter(|x| x.overtake).filter_map(|x| {
            let without = on().filter(|o| !o.overtake && o.like(x));
            without.map(|o| o.slower_ms(x)).min_by(f32::total_cmp)
        });
        let gains: Vec<f32> = gains.collect();
        let enough = gains.len() >= 2;
        usual(gains, f32::min).filter(|g| enough && *g > 0.0)
    }

    /// A energia de agora, com o que ele costuma gastar e recuperar até lá, chega para o que costuma gastar
    /// nessa reta?
    fn lasts_until(&self, n: &EnergyNow, s: &Straight) -> bool {
        let k = |d: f32| (d / PROFILE_M) as usize;
        let change = self.profiles.iter().filter_map(|(_, p)| {
            let c = p.get(k(s.from_m))? - p.get(k(n.d))?;
            c.is_finite().then_some(c)
        });
        let spends = self.sheets.iter().rev().filter(|x| x.on(s));
        let spends = spends.take(HABIT_LAPS).map(|x| x.spent_j);
        let change = usual(change.collect(), f32::min);
        let spends = usual(spends.collect(), f32::max);
        change.zip(spends).is_some_and(|(c, s)| n.store_j + c >= s)
    }

    fn save_call(&self, n: &EnergyNow) -> Option<EnergyCall> {
        let exit = self.save?;
        let s = self.straights.iter().find(|s| s.exit == Some(exit))?;
        let flat = n.throttle >= FULL && n.brake < BRAKING;
        (self.voice.speaks() && flat && !n.traffic && !n.hold && !n.ers_assist && s.from_m > n.d)
            .then_some(EnergyCall::SaveFor { exit })
    }

    /// Ainda se pode dizer que se esqueceu do modo forte ligado? Com um carro perto, a atacar ou a defender, ou
    /// com o Overtake por usar, gasta-a de propósito. Com ela cheia pode gastar: é o que se responde a quem
    /// pergunta, e quem o ouviu há menos de uma volta não ouve o contrário.
    fn mode_left_on(&self, n: &EnergyNow) -> bool {
        let overtake = self.overtake.is_some_and(|o| o.available && !o.disabled);
        self.strong.forgotten
            && n.racing
            && !n.ers_assist
            && !n.hold
            && !n.traffic
            && !n.fighting
            && !overtake
            && !battery_pct(n.store_j).is_some_and(|p| p >= BATTERY_FULL_PCT)
            && !self
                .may_spend
                .is_some_and(|(lap, d)| lap == n.lap || lap.wrapping_add(1) == n.lap && n.d < d)
            && n.laps_left.is_some_and(|l| l > MODE_LAST_LAPS)
    }

    /// Neste momento o boost já não rende: a fundo há um segundo, o carro quase não ganha velocidade ou não há
    /// potência elétrica. Uma travagem ou o pé levantado começam a conta outra vez.
    fn boost_is_idle(&self, n: &EnergyNow) -> bool {
        let gain = self.pace.front().filter(|p| n.t_ms - p.0 >= 1_000.0);
        gain.is_some_and(|p| n.speed_kmh - p.1 < FLAT_KMH || n.mguk_w <= NO_POWER_W)
    }

    /// O modo forte ficou ligado sem razão, e neste momento já não está a render.
    fn is_forgotten(&self) -> bool {
        let n = self.now;
        let n = n.filter(|n| self.mode_left_on(n) && self.boost_is_idle(n));
        n.is_some_and(|n| self.may_repeat(MODE_KEY, n.lap, MODE_EVERY))
    }

    /// Perguntou pela bateria: ficou com o modo forte ligado, e ainda não lho disseram há pouco?
    pub fn forgot_mode(&self) -> bool {
        let n = self.now.filter(|n| !self.quiet && self.mode_left_on(n));
        n.is_some_and(|n| self.may_repeat(MODE_KEY, n.lap, MODE_EVERY))
    }

    /// Uma frase que espera pela vez ainda é verdade, e ainda é altura dela? A do modo não passa da reta em que
    /// nasceu: à saída da curva seguinte o boost volta a ajudar.
    pub fn still_true(&self, key: &str) -> bool {
        let Some(n) = self.now.filter(|n| n.racing) else {
            return false;
        };
        match key {
            OVERTAKE_KEY => self.overtake_open(&n),
            STRAIGHT_KEY => !n.traffic && !n.hold,
            MODE_KEY => self.mode_left_on(&n) && self.boost_is_idle(&n),
            _ => false,
        }
    }

    /// Fechou a volta `lap`. `clean`: foi uma volta normal. Devolve as linhas da sombra.
    pub fn on_lap(&mut self, lap: u8, clean: bool) -> Vec<ShadowLine> {
        self.quiet &= !clean;
        // Já pode ir na volta seguinte: o tempo oficial chega depois da meta.
        let of_lap = |p: &&mut (u8, Vec<f32>)| p.0 == lap;
        let profile = [&mut self.profile, &mut self.closing]
            .into_iter()
            .find(of_lap);
        if let Some(p) = profile.filter(|_| clean) {
            self.profiles.push_back((lap, std::mem::take(&mut p.1)));
            self.profiles.keep_last(HABIT_LAPS);
        }
        if let Some(end) = self.laps.iter().find(|l| l.lap == lap).copied() {
            self.line_crossed(end, clean);
        }
        self.straight_lines();
        let old = |s: &StraightSheet| undone(s.lap, lap.wrapping_sub(KEEP_LAPS));
        self.sheets.retain(old);
        self.told = self.sheets.len();
        std::mem::take(&mut self.shadow)
    }

    /// Passou a meta.
    fn line_crossed(&mut self, end: LapNow, clean: bool) {
        let assist = self.now.is_some_and(|n| n.ers_assist);
        self.lines.retain(|(l, _)| *l != end.lap);
        let Some(pct) = battery_pct(end.store_j) else {
            // O que gastou e recuperou vem noutros campos: mostra-se, mas não conta para o costume dele.
            self.lap_done(end, false);
            return;
        };
        self.lines.push((end.lap, pct));
        let mj = |j: f32| j / 1.0e6;
        if pct <= BATTERY_LOW_PCT {
            self.line(
                ShadowLine::new(end.lap, LOW_RULE, BATERIA_BAIXA)
                    .value("pct", pct)
                    .value("gasto_mj", mj(end.deployed_j))
                    .value("recuperado_mj", mj(end.harvested_j))
                    .value("limite_mj", mj(end.harvest_limit_j)),
            );
        }
        if !assist {
            self.harvest_line(end, pct);
            self.spare_line(end, pct);
        }
        self.lap_done(end, clean);
    }

    fn lap_done(&mut self, end: LapNow, clean: bool) {
        self.done.push_back(LapDone { end, clean });
        self.done.keep_last(HABIT_LAPS);
    }

    /// Três metas quase sem bateria, com margem para recuperar mais: levantar no fim da reta em que o carro já
    /// não ganhava velocidade.
    fn harvest_line(&mut self, end: LapNow, pct: f32) {
        let low = self
            .lines
            .iter()
            .rev()
            .take(3)
            .filter(|(_, p)| *p < BATTERY_LOW_PCT);
        let room = end.harvested_j < end.harvest_limit_j;
        let stopped = |s: &&StraightSheet| s.last_gain_kmh < STOPPED_KMH && s.straight.to.is_some();
        let sheets = self
            .sheets
            .iter()
            .filter(|s| s.lap == end.lap)
            .filter(stopped);
        let longest = sheets.max_by(|a, b| a.straight.len_m().total_cmp(&b.straight.len_m()));
        let Some((s, to)) = longest.and_then(|s| Some((s, s.straight.to?))) else {
            return;
        };
        if low.count() == 3 && room {
            let l = ShadowLine::new(end.lap, HARVEST_RULE, com_numero(LEVANTA_O_PE, to));
            self.line(
                l.at_corner(to)
                    .value("pct", pct)
                    .value("subiu_kmh", s.last_gain_kmh)
                    .value("falta_mj", (end.harvest_limit_j - end.harvested_j) / 1.0e6),
            );
        }
    }

    /// Faltam duas voltas, ou uma, e tem mais do que costuma gastar numa.
    fn spare_line(&mut self, end: LapNow, pct: f32) {
        let clean = self
            .done
            .iter()
            .filter(|d| d.clean)
            .map(|d| d.end.deployed_j);
        let Some(spends) = usual(clean.collect(), f32::max) else {
            return;
        };
        let longest = self.straights.iter();
        let longest = longest.max_by(|a, b| a.len_m().total_cmp(&b.len_m()));
        let exit = longest.and_then(|s| s.exit);
        let last = end.laps_left.is_some_and(|l| (2..=3).contains(&l));
        if let Some(n) = exit.filter(|_| last && end.store_j > spends) {
            let l = ShadowLine::new(end.lap, SPARE_RULE, com_numero(MODO_MAXIMO, n));
            self.line(
                l.at_corner(n)
                    .value("pct", pct)
                    .value("costuma_gastar_mj", spends / 1.0e6),
            );
        }
    }

    /// As retas que acabaram desde a última meta.
    fn straight_lines(&mut self) {
        let assist = self.now.is_some_and(|n| n.ers_assist);
        self.save = None;
        let new = self.told.min(self.sheets.len())..self.sheets.len();
        let mut wing: Vec<(f32, u8, Straight)> = Vec::new();
        for i in new {
            let s = self.sheets[i].clone();
            if s.wing_closed_m >= WING_M {
                wing.push((s.wing_closed_m, s.lap, s.straight));
            }
            if s.ran_out() {
                self.ran_out_line(i, &s, assist);
            } else if !assist {
                self.boost_line(i, &s);
            }
        }
        wing.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (m, lap, s) in wing.into_iter().take(MAX_STRAIGHTS) {
            let mut l = ShadowLine::new(lap, WING_RULE, "").value("fechada_m", m);
            l.corner = s.exit;
            self.line(l);
        }
    }

    fn ran_out_line(&mut self, i: usize, s: &StraightSheet, assist: bool) {
        if let Some(to) = s.straight.to {
            self.dry.retain(|x| *x != (s.lap, to));
            if self.dry.len() < 512 {
                self.dry.push((s.lap, to));
            }
        }
        let same: Vec<&StraightSheet> = self.sheets[..=i]
            .iter()
            .filter(|x| x.on(&s.straight))
            .collect();
        let Some(r) = RanOut::of(&same) else {
            return;
        };
        let exit = s.straight.exit;
        let asked = |n: u8| {
            let same = |c: &&(EnergyCall, u8)| c.0 == EnergyCall::SaveFor { exit: n };
            self.said.iter().filter(same).count()
        };
        let speaks = r.speaks() && !assist && !s.traffic;
        let say = exit.filter(|n| speaks && asked(*n) < DRY_CALLS);
        self.save = say.or(self.save);
        let mut l = ShadowLine::new(
            s.lap,
            STRAIGHT_KEY,
            say.map_or(String::new(), |n| com_numero(GUARDA_ENERGIA, n)),
        );
        l.corner = exit;
        self.line(
            l.value("sem_potencia_m", s.without_power_m())
                .value("pct", s.store_dry_j / BATTERY_J * 100.0)
                .value("voltas", r.laps as f32)
                .value("perdeu_ms", r.lost_like_ms.unwrap_or(f32::NAN))
                .value("perdeu_so_ms", r.lost_alone_ms)
                .value("com_carros", f32::from(u8::from(s.traffic))),
        );
    }

    /// Gastou mais do que numa volta parecida, e não foi mais rápido: pela segunda vez nesta reta.
    fn boost_line(&mut self, i: usize, s: &StraightSheet) {
        let others = self.sheets[..i].iter().filter(|o| o.like(s));
        let worse = others.filter(|o| s.spent_j - o.spent_j >= MORE_J && s.slower_ms(o) >= 0.0);
        let Some(o) = worse.max_by(|a, b| s.slower_ms(a).total_cmp(&s.slower_ms(b))) else {
            return;
        };
        let (more, slower) = (s.spent_j - o.spent_j, s.slower_ms(o));
        let from = s.straight.from_m;
        let times = match self.boost.iter_mut().find(|b| b.0 == from) {
            Some(b) => {
                b.1 = b.1.saturating_add(1);
                b.1
            }
            None => {
                self.boost.push((from, 1));
                1
            }
        };
        if let Some(n) = s.straight.exit.filter(|_| times >= 2) {
            let l = ShadowLine::new(s.lap, BOOST_RULE, com_numero(GUARDA_ENERGIA, n));
            self.line(
                l.at_corner(n)
                    .value("gastou_a_mais_kj", more / 1_000.0)
                    .value("perdeu_ms", slower),
            );
        }
    }

    /// O piloto ouviu a frase com esta chave, na volta `lap` (ou ela não pode ser dita: não se insiste).
    pub fn heard(&mut self, key: &str, lap: u8) {
        let known = match key {
            OVERTAKE_KEY => EnergyCall::OvertakeAvailable { exit: None },
            MODE_KEY => EnergyCall::ForgotMode,
            STRAIGHT_KEY => match self
                .waiting
                .or(self.save.map(|exit| EnergyCall::SaveFor { exit }))
            {
                Some(c @ EnergyCall::SaveFor { .. }) => c,
                _ => return,
            },
            _ => return,
        };
        self.waiting.take_if(|c| c.key() == key);
        if self.said.len() < 512 {
            self.said.push((known, lap));
        }
        match key {
            OVERTAKE_KEY => {
                if let Some(x) = &mut self.opening {
                    x.told = true;
                }
            }
            MODE_KEY => self.strong = Strong::default(),
            _ => self.save = None,
        }
    }

    /// Perguntou pela bateria e, a `d` metros da volta `lap`, ouviu que está cheia e pode gastar.
    pub fn told_to_spend(&mut self, lap: u8, d: f32) {
        self.may_spend = Some((lap, d));
    }

    /// Saiu da fila sem se ouvir: se ainda for verdade, volta-se a dizer.
    pub fn unheard(&mut self, key: &str) {
        if self.waiting.take_if(|c| c.key() == key).is_some() {
            return;
        }
        // Já tinha começado e um aviso cortou-a: afinal não o soube.
        let Some(i) = self.said.iter().rposition(|(c, _)| c.key() == key) else {
            return;
        };
        match self.said.remove(i).0 {
            EnergyCall::OvertakeAvailable { .. } => {
                if let Some(x) = &mut self.opening {
                    x.told = false;
                }
            }
            EnergyCall::SaveFor { exit } => self.save = Some(exit),
            EnergyCall::ForgotMode => {}
        }
    }

    /// Flashback para `d` metros da volta `lap`: o que veio depois não aconteceu.
    pub fn on_flashback(&mut self, lap: u8, d: f32) {
        self.forget_place();
        self.quiet = true;
        self.now = None;
        (self.seen, self.opening, self.save) = (0, None, None);
        let track_m = self.track_m;
        self.sheets.retain(|s| match lap.wrapping_sub(s.lap) {
            0 => s.end_m <= d,
            // A que passa a meta acaba já nesta volta.
            1 => s.end_m - track_m <= d,
            _ => !undone(s.lap, lap),
        });
        self.told = self.told.min(self.sheets.len());
        self.laps.retain(|l| !undone(l.lap, lap));
        self.done.retain(|x| !undone(x.end.lap, lap));
        self.profiles.retain(|(l, _)| !undone(*l, lap));
        self.closing.1.clear();
        self.lines.retain(|(l, _)| !undone(*l, lap));
        self.dry.retain(|(l, _)| !undone(*l, lap));
        self.shadow.retain(|l| !undone(l.lap, lap));
    }

    /// O que chega do jogo deixou de ser do carro dele.
    pub fn away(&mut self) {
        self.forget_place();
        (self.now, self.seen, self.opening, self.save) = (None, 0, None, None);
        self.laps.clear();
        self.quiet = true;
    }

    pub fn new_session(&mut self) {
        *self = Self {
            voice: self.voice,
            ..Self::default()
        };
    }

    /// O que se mediu até agora.
    pub fn facts(&self) -> EnergyFacts {
        let count = |to: u8| self.dry.iter().filter(|(_, t)| *t == to).count();
        let most = self.dry.iter().map(|(_, to)| *to);
        let most = most.max_by_key(|to| (count(*to), std::cmp::Reverse(*to)));
        let byte = |n: usize| u8::try_from(n).unwrap_or(u8::MAX);
        EnergyFacts {
            lines: byte(self.lines.len()),
            low: byte(
                self.lines
                    .iter()
                    .filter(|(_, p)| *p < BATTERY_LOW_PCT)
                    .count(),
            ),
            ran_out: most.map(|to| (to, byte(count(to)))),
        }
    }

    /// O gasto e o recuperado (J) na última volta, para quem vai na volta `now`. `None`: essa não se mediu, ou
    /// ainda não fechou; a de antes não serve.
    pub fn last_lap(&self, now: u8) -> Option<(f32, f32)> {
        let l = self.done.back()?.end;
        let l = Some(l).filter(|l| now <= l.lap.saturating_add(1))?;
        let real = |j: f32| (0.0..=1.0e8).contains(&j);
        (real(l.deployed_j) && real(l.harvested_j)).then_some((l.deployed_j, l.harvested_j))
    }

    /// As fichas das retas das últimas voltas.
    pub fn sheets(&self) -> &[StraightSheet] {
        &self.sheets
    }
}

/// Fica só com os últimos.
trait KeepLast {
    fn keep_last(&mut self, n: usize);
}

impl<T> KeepLast for VecDeque<T> {
    fn keep_last(&mut self, n: usize) {
        while self.len() > n {
            self.pop_front();
        }
    }
}
