//! A passagem que acabou de custar tempo: "Curva 8: mais três décimas. Travaste tarde."
//! (`docs/ENGENHEIRO-EM-CORRIDA.md`, secção 5).
//!
//! As prioridades só falam de erros que se repetem; quem conduz de forma irregular quase não os repete.
//! Aqui diz-se, à saída de uma curva, o que ela acabou de custar e porquê. É um facto do que aconteceu:
//! não pede metros nem manda fazer nada. Sem uma causa clara diz-se só o tempo, e só se foi muito.
//!
//! O tempo mede-se contra o que o próprio piloto já fez nessa curva, nesta corrida, com um carro
//! parecido, e sem o que se está a perder em todas as curvas. Na dúvida diz-se menos do que foi.

use super::*;

/// Chave da mensagem, e quanto tempo ela espera por uma reta (ms).
pub const SLIP_KEY: &str = "prioridade.passagem";
pub const SLIP_WAIT_MS: u64 = 15_000;
/// As curvas que acabam nos últimos metros da volta esperam pela meta: antes dela ainda se pode ir às
/// boxes.
pub const SLIP_LAST_M: f32 = 800.0;

/// Uma passagem custou claramente se perdeu pelo menos isto (ms) para a melhor: com 250 ouviam-se menos e o
/// acerto era o mesmo. Acima do outro já não foi um erro de condução normal.
const SLIP_COSTS_MS: f32 = 200.0;
const SLIP_TOO_MUCH_MS: f32 = 1_000.0;
/// Menos do que uma décima não se diz.
const SLIP_SAY_MS: f32 = 100.0;
/// Sem se saber porquê, só a partir de três décimas: é "Curva 8: mais três décimas.", e mais nada.
const SLIP_ALONE_MS: f32 = 300.0;
/// Passagens limpas com que comparar.
const SLIP_LIKE: usize = 3;
/// Chegou à curva mais devagar do que isto (km/h): o erro foi na anterior, a não ser que lá tenha passado o dobro
/// disso mais devagar. Aí a curva também custou, mas não se sabe porquê.
const SLIP_ENTRY_KMH: f32 = 10.0;
/// Travar cedo custa antes do ponto mais lento, e acelerar tarde custa depois: esta parte da perda, pelo
/// menos.
const SLIP_PART: f32 = 0.6;
/// Acelerar tarde é muitas vezes o fim de outro erro: só conta se a travagem não foi mais tarde do que isto
/// (m), nem a velocidade mais baixa (km/h).
const SLIP_CLEAN_BRAKE_M: f32 = 8.0;
const SLIP_CLEAN_KMH: f32 = 3.0;
/// "Travaste tarde." só se travou pelo menos tantos metros mais tarde do que costuma, e passou tantos km/h
/// mais devagar do que costuma. Senão a melhor passagem é que saiu do normal, ou o tempo não foi por isso.
const SLIP_LATER_M: f32 = 8.0;
const SLIP_LATER_KMH: f32 = 8.0;
/// Limites: uma por volta, a mesma curva só passadas estas voltas, e tantas por corrida.
const SLIP_SAME_CORNER: u8 = 5;
const SLIP_PER_RACE: usize = 8;
/// Curvas desta volta que chegam para se saber o que se perde em todas.
const SLIP_COMMON: usize = 3;
/// Depois disto (m) já não se está à saída da curva.
const SLIP_FRESH_M: f32 = 60.0;
/// A velocidade à entrada mede-se nos primeiros metros do troço.
const ENTRY_M: f32 = 10.0;

/// O que fez perder tempo nesta passagem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slipped {
    Late,
    Early,
    Slow,
    Throttle,
}

impl Slipped {
    const ALL: [Self; 4] = [Self::Late, Self::Early, Self::Slow, Self::Throttle];

    pub fn topic(self) -> Topic {
        match self {
            Self::Late | Self::Early => Topic::Braking,
            Self::Slow => Topic::CornerSpeed,
            Self::Throttle => Topic::Throttle,
        }
    }

    fn text(self) -> &'static str {
        match self {
            Self::Late => PASSAGEM_TARDE,
            Self::Early => PASSAGEM_CEDO,
            Self::Slow => PASSAGEM_DEVAGAR,
            Self::Throttle => PASSAGEM_ACELERADOR,
        }
    }

    /// O problema que lhe corresponde (o tamanho não conta).
    fn finding(self) -> Finding {
        match self {
            Self::Late => Finding::BrakesLate { by_m: 0.0 },
            Self::Early => Finding::BrakesEarly { by_m: 0.0 },
            Self::Slow => Finding::SlowApex { by_kmh: 0.0 },
            Self::Throttle => Finding::LateThrottle { by_m: 0.0 },
        }
    }
}

/// Uma passagem que custou claramente.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slip {
    pub corner: u8,
    pub apex_m: f32,
    /// Onde começa e onde acaba o troço (m): as últimas curvas esperam pela meta ([`SLIP_LAST_M`]).
    pub from_m: f32,
    pub end_m: f32,
    pub lap: u8,
    /// O que se diz (ms): contra o meio das duas melhores passagens, sem a perda comum. Uma só pode ter
    /// sido sorte.
    pub said_ms: f32,
    /// `None`: não se vê uma causa clara, e diz-se só o tempo.
    pub why: Option<Slipped>,
}

impl Slip {
    pub fn topic(&self) -> Topic {
        self.why.map_or(Topic::CornerSpeed, Slipped::topic)
    }
}

/// "Curva 8: mais três décimas. Travaste tarde." As décimas arredondam-se para baixo.
pub fn slip_text(s: &Slip) -> String {
    let tenths = (s.said_ms / 100.0) as usize;
    match s.why {
        Some(why) => passagem(s.corner, tenths, why.text()),
        None => so_o_tempo(s.corner, tenths),
    }
}

/// O que se sabe das passagens desta volta, e o que já se disse.
#[derive(Debug, Default)]
pub(super) struct Slips {
    lap: u8,
    /// As curvas desta volta de que já se saiu (m), com o que cada uma custou (ms). `None`: não conta.
    seen: Vec<(f32, Option<f32>)>,
    /// O que se ouviu nesta corrida: no máximo [`SLIP_PER_RACE`].
    told: Vec<SlipTold>,
    /// Onde são as curvas (m) de que ele se queixou depois de ouvir uma destas: uma por frase, no máximo.
    complaints: Vec<f32>,
}

#[derive(Debug, Clone, Copy)]
struct SlipTold {
    /// O número e as décimas que ouviu.
    corner: u8,
    said_ms: f32,
    /// A causa que ouviu.
    why: Option<Slipped>,
    apex_m: f32,
    /// A volta da passagem.
    lap: u8,
    /// Onde se ouviu.
    at: (u8, f32),
}

impl Slips {
    /// Outra volta, ou um flashback: o que se mediu já não serve.
    fn forget_lap(&mut self) {
        self.seen.clear();
    }

    pub(super) fn on_flashback(&mut self, lap: u8, d: f32) {
        self.forget_lap();
        self.told.retain(|t| !after(lap, d, t.at.0, t.at.1));
    }

    /// Ainda se pode dizer mais uma, desta curva na volta `lap`? (Nessa volta pode-se já ter ouvido a de uma
    /// das últimas curvas da anterior.)
    fn allow(&self, apex_m: f32, lap: u8) -> bool {
        let taken = |t: &SlipTold| {
            let ago = lap.wrapping_sub(t.lap);
            ago == 0 || t.at.0 == lap || near(t.apex_m, apex_m) && ago < SLIP_SAME_CORNER
        };
        self.told.len() < SLIP_PER_RACE && !self.dropped(apex_m) && !self.told.iter().any(taken)
    }

    /// Queixou-se do que ouviu desta curva: até ao fim da corrida não se fala dela sem ele perguntar.
    pub(super) fn dropped(&self, apex_m: f32) -> bool {
        self.complaints.iter().any(|a| near(*a, apex_m))
    }
}

impl Pass {
    /// Mede a passagem da volta `lap` pela curva `place`. `None` se faltar um bocado.
    pub(super) fn measure(
        samples: &[Sample],
        place: &Corner,
        (lap, stint): (u8, u16),
        clean: bool,
        car: Option<CarForm>,
    ) -> Option<Self> {
        let (ms, seen) = measured(samples, place)?;
        let from = place.window_m.0;
        let since = |d: f32| Some(time_on(samples, d)? - time_on(samples, from)?);
        let first = since(from + ENTRY_M).filter(|t| *t > 0.0);
        Some(Self {
            lap,
            stint,
            ms,
            into_ms: since(place.apex_m).filter(|t| t.is_finite()),
            // (Metros por milissegundo, em km/h.)
            entry_kmh: first
                .map(|t| ENTRY_M / t * 3_600.0)
                .filter(|v| v.is_finite()),
            seen,
            clean,
            car,
        })
    }
}

impl Priorities {
    /// O carro andou: se acabou de sair de uma curva que custou claramente mais do que ele costuma fazer, diz-se,
    /// com a causa se se vir. Só quando [`Self::on_progress`] não teve nada a dizer.
    pub fn slip(
        &mut self,
        samples: &[Sample],
        h: &Here,
        coach: &LiveCoach,
        prefs: &DriverPrefs,
    ) -> Option<Slip> {
        if !h.d.is_finite() {
            return None;
        }
        if self.slips.lap != h.lap {
            self.slips.lap = h.lap;
            self.slips.forget_lap();
        }
        let mut out = None;
        for i in 0..self.sites.len() {
            let s = &self.sites[i];
            let (place, end_m) = (s.place, s.place.window_m.1);
            let seen = self.slips.seen.iter().any(|x| x.0 == place.apex_m);
            if !s.known || seen || h.d < end_m {
                continue;
            }
            let clean = !self.is_dirty(h.lap, &place) && !h.orders.corner_taken(place.number);
            let now = clean.then_some((h.lap, self.stint));
            let pass = now.and_then(|now| Pass::measure(samples, &place, now, clean, h.car));
            let loss = pass.as_ref().and_then(|p| s.loss(p));
            if let Some(p) = pass.filter(|_| h.d - end_m <= SLIP_FRESH_M) {
                let slip = self.judge(s, &p, self.common_now(place.apex_m));
                out = slip
                    .filter(|x| self.slip_can_go(x, h, coach, prefs))
                    .or(out);
            }
            self.slips.seen.push((place.apex_m, loss));
        }
        out
    }

    /// Pode-se dizer agora, pelas vezes que já se falou e pelo que se passa?
    pub fn slip_can_go(&self, s: &Slip, h: &Here, coach: &LiveCoach, prefs: &DriverPrefs) -> bool {
        self.slips.allow(s.apex_m, s.lap) && self.slip_serves(s, h, coach, prefs)
    }

    /// O que se passa ainda deixa dizê-la? (Uma volta anulada, um dano ou uma ordem podem vir enquanto ela
    /// espera pela vez.)
    pub fn slip_serves(&self, s: &Slip, h: &Here, coach: &LiveCoach, prefs: &DriverPrefs) -> bool {
        let f = s.why.map(Slipped::finding);
        let mine = |o: &&Open| near(o.apex_m, s.apex_m);
        // Da curva da prioridade, só antes de se ouvir o conselho, e nunca o contrário do que ele vai pedir.
        // (Sem se saber a causa, pode ser a contrária.)
        let same = |o: &Open| {
            f.as_ref()
                .is_some_and(|f| discriminant(&o.c.finding) == discriminant(f))
        };
        let left_to_it = |o: &Open| !o.told.is_empty() || !same(o);
        // Um pneu que escorrega explica tudo menos ter travado tarde.
        let slides = s.why != Some(Slipped::Late) && self.slipping.contains(&s.apex_m);
        // Uma ordem de poupar explica algumas causas: sem se saber qual foi, pode ser uma dessas.
        let wants = |w: Slipped| h.orders.wants(prefs.mode, &w.finding());
        let wanted = s
            .why
            .map_or_else(|| Slipped::ALL.into_iter().all(wants), wants);
        let place = self.site(s.apex_m).filter(|x| x.known);
        prefs.detail != Detail::Minimal
            && !prefs.is_muted(s.topic())
            && h.laps_left.is_none_or(|l| l > QUIET_LAST_LAPS)
            // Vai parar já: na volta seguinte são outros pneus.
            && !h.box_now
            && !coach.condition().is_wet()
            && h.car.is_some_and(|c| !damaged(&c))
            && self.void.is_none_or(|v| v.0 != s.lap)
            && place.is_some_and(|x| x.place.number == s.corner)
            && !self.open.as_ref().filter(mine).is_some_and(left_to_it)
            && !self.closed.iter().any(|o| mine(&o))
            && wanted
            && !h.orders.corner_taken(s.corner)
            && !slides
            && !self.too_small(s.said_ms)
            && self.recorded.can_say(&slip_text(s))
    }

    /// Ouviu-se, na volta `lap` aos `d` metros: conta para os limites.
    pub fn slip_heard(&mut self, s: &Slip, lap: u8, d: f32) {
        if self.slips.told.len() < SLIP_PER_RACE {
            self.slips.told.push(SlipTold {
                corner: s.corner,
                said_ms: s.said_ms,
                why: s.why,
                apex_m: s.apex_m,
                lap: s.lap,
                at: (lap, d),
            });
        }
    }

    /// Saiu da fila sem se ouvir, ou foi cortada a meio e já não se repete: não conta como dita.
    pub fn slip_unheard(&mut self, s: &Slip) {
        self.slips.told.pop_if(|t| t.lap == s.lap);
    }

    /// O que ele ouviu há menos de uma volta que uma curva lhe tinha custado: o número dela e os ms.
    pub fn just_lost(&self, lap: u8, d: f32) -> Option<(u8, f32)> {
        self.just_told(lap, d).map(|t| (t.corner, t.said_ms))
    }

    fn just_told(&self, lap: u8, d: f32) -> Option<&SlipTold> {
        let recent = |t: &&SlipTold| t.at.0 == lap || t.at.0.wrapping_add(1) == lap && d < t.at.1;
        self.slips.told.last().filter(recent)
    }

    /// Queixou-se do que acabou de ouvir ("não dá para travar mais tarde na curva 8"): larga-se essa curva, também
    /// como prioridade. A quem só ouviu o tempo serve qualquer causa. `false`: não era disso.
    pub fn drop_slip(&mut self, corner: Option<u8>, topic: Topic, lap: u8, d: f32) -> bool {
        let about = |w: Slipped| w.topic() == topic;
        let any = || Slipped::ALL.into_iter().any(about);
        let mine =
            |t: &&SlipTold| t.why.map_or_else(any, about) && corner.is_none_or(|n| n == t.corner);
        let Some(apex_m) = self.just_told(lap, d).filter(mine).map(|t| t.apex_m) else {
            return false;
        };
        if !self.slips.dropped(apex_m) {
            self.slips.complaints.push(apex_m);
        }
        true
    }

    /// Quantas já se ouviram nesta corrida.
    #[cfg(test)]
    pub(super) fn slips_told(&self) -> usize {
        self.slips.told.len()
    }

    /// O que agora se perde em todas as curvas (ms): o meio das outras já feitas nesta volta ou o da última
    /// que fechou, o maior dos dois.
    fn common_now(&self, apex_m: f32) -> f32 {
        let others = self.slips.seen.iter().filter(|x| x.0 != apex_m);
        let mut now: Vec<f32> = others.filter_map(|x| x.1).collect();
        now.sort_by(f32::total_cmp);
        let now = (now.len() >= SLIP_COMMON).then(|| now[now.len() / 2]);
        let before = self.lost_elsewhere(apex_m);
        now.map_or(before, |n| n.max(before)).max(0.0)
    }

    /// O que esta curva custou na volta em curso (ms), sem o que se perde em todas, se foi dela que ele ouviu falar
    /// agora. As outras já feitas não contam: a meio da volta, só essas levavam uma passagem a mais.
    pub(super) fn lost_now(&self, apex_m: f32) -> Option<f32> {
        let now = self.lap.wrapping_add(1);
        let last = self.slips.told.last().filter(|t| t.lap == now);
        let heard = self.slips.lap == now && last.is_some_and(|t| t.apex_m == apex_m);
        let here = self.slips.seen.iter().find(|x| heard && x.0 == apex_m)?;
        Some((here.1? - self.common_now(apex_m)).max(0.0))
    }

    /// Esta passagem custou claramente? (E, se se vir, porquê.) `common`: o que se perde em todas as curvas.
    fn judge(&self, s: &Site, p: &Pass, common: f32) -> Option<Slip> {
        let same = |b: &&Pass| b.clean && b.lap != p.lap && p.like(b);
        let mut like: Vec<&Pass> = s.passes.iter().filter(same).collect();
        like.sort_by(|a, b| a.ms.total_cmp(&b.ms));
        let (&best, &second) = like.first().zip(like.get(1))?;
        let half = median(like.iter().map(|b| b.ms).collect())?;
        let net = p.ms - best.ms - common;
        let costs = (SLIP_COSTS_MS..=SLIP_TOO_MUCH_MS).contains(&net);
        // E pior do que ele costuma fazer.
        if like.len() < SLIP_LIKE || !costs || p.ms <= half {
            return None;
        }
        let arrived = best.entry_kmh? - p.entry_kmh?;
        let from_before = arrived >= SLIP_ENTRY_KMH;
        if from_before && best.seen.min_speed_kmh - p.seen.min_speed_kmh < 2.0 * arrived {
            return None;
        }
        let said_ms = p.ms - (best.ms + second.ms) / 2.0 - common;
        if said_ms < SLIP_SAY_MS {
            return None;
        }
        let why = reason(p, &like).filter(|_| !from_before);
        if why.is_none() && said_ms < SLIP_ALONE_MS {
            return None;
        }
        Some(Slip {
            corner: s.place.number,
            apex_m: s.place.apex_m,
            from_m: s.place.window_m.0,
            end_m: s.place.window_m.1,
            lap: p.lap,
            said_ms,
            why,
        })
    }
}

/// Travou mais tarde do que costuma, e passou mais devagar do que costuma?
fn later(p: &Pass, like: &[&Pass]) -> bool {
    let usual = |f: fn(&Corner) -> f32| {
        let braked = like.iter().filter(|b| b.seen.braked);
        median(braked.map(|b| f(&b.seen)).collect())
    };
    usual(|c| c.brake_m).is_some_and(|m| p.seen.brake_m >= m + SLIP_LATER_M)
        && usual(|c| c.min_speed_kmh).is_some_and(|v| p.seen.min_speed_kmh <= v - SLIP_LATER_KMH)
}

/// Porque é que esta passagem foi pior do que as duas melhores: a primeira causa que se vir. `like`: as que
/// se podem comparar com ela, a melhor primeiro.
fn reason(p: &Pass, like: &[&Pass]) -> Option<Slipped> {
    let (&best, &second) = like.first().zip(like.get(1))?;
    let usual = middle(&[best, second]).unwrap_or(best.seen);
    let there = usual.brake_m.min(best.seen.brake_m);
    // Que parte da perda foi antes do ponto mais lento.
    let into = (p.into_ms? - best.into_ms?) / (p.ms - best.ms).max(1.0);
    let has = |against: &Corner, why: Slipped| {
        let kind = discriminant(&why.finding());
        let mut all = findings(&p.seen, against).into_iter();
        all.any(|f| discriminant(&f) == kind)
    };
    let early = Corner {
        brake_m: there,
        ..usual
    };
    // Acelerar tarde é muitas vezes o fim de outro erro: só se diz quando o resto da curva foi igual.
    let alone = p.seen.brake_m <= there + SLIP_CLEAN_BRAKE_M
        && p.seen.min_speed_kmh >= usual.min_speed_kmh - SLIP_CLEAN_KMH;
    if has(&best.seen, Slipped::Late) && later(p, like) {
        Some(Slipped::Late)
    } else if into >= SLIP_PART && has(&early, Slipped::Early) {
        Some(Slipped::Early)
    } else if p.seen.brake_m <= there + THERE_M && has(&usual, Slipped::Slow) {
        Some(Slipped::Slow)
    } else if alone && 1.0 - into >= SLIP_PART && has(&usual, Slipped::Throttle) {
        Some(Slipped::Throttle)
    } else {
        None
    }
}
