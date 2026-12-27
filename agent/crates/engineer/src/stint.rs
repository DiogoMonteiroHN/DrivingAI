//! O que os pneus, a energia e o estratega têm a dizer ao piloto durante a corrida: poucas
//! frases, uma vez por volta no máximo, na reta da meta, e só com medidas do próprio jogo.
//!
//! - **Pneus.** O ritmo de desgaste mede-se na corrida (média das últimas [`WEAR_SAMPLES`]
//!   voltas limpas deste jogo de pneus; varia pouco dentro do mesmo composto). Com ele:
//!   se o jogo não aguenta até à paragem (ou até ao fim), [`SAVE_TYRES`] logo que se sabe;
//!   a [`WORN_AHEAD_LAPS`] voltas de passar o limite, "Pneus gastos" (o aviso de
//!   [`crate::car_health`], mais cedo). A meio do stint, uma leitura: [`REAR_TYRES`] se os
//!   de trás se gastam bem mais do que os da frente, ou [`SAVE_TYRES`] se vão chegar ao fim
//!   do stint com [`READING_PCT`] ou mais; se estão bem, cala-se (não há frase gravada).
//!   Só se pede para poupar quando se sabe onde o stint acaba (`Stint::laps_to_go`).
//! - **Energia.** "Tens combustível para mais N voltas." a meio da corrida e quando está à
//!   justa (menos de uma volta de folga), nunca mais voltas do que as que faltam. O consumo é
//!   o de [`crate::car_health`].
//! - **Estratega.** A distância para o carro da frente ou de trás quando está a encurtar, e
//!   de vez em quando numa volta calma (o jogo publica-a: `m_deltaToCarInFront`).
//!
//! Só frases já gravadas nas 4 línguas. Com Safety Car, nas boxes ou nas primeiras voltas,
//! cala-se; cada especialista tem um teto por corrida.
//!
//! ⚠️ POR CONFIRMAR no PC do Diogo com o F1 25: os limites (60 % de desgaste, a diferença
//! entre trás e frente) são uma primeira estimativa; falta ver de quanto em quanto tempo o
//! jogo atualiza a distância para o carro da frente, e se depois da primeira paragem a janela
//! (`m_pitStopWindowIdealLap`) passa a ser a da paragem seguinte.

use crate::car_health::{FUEL_MARGIN_LAPS, WORN, WORN_PCT};
use crate::lingua::Lingua;
use crate::para_voz::{extenso, feminino};

/// Voltas limpas para medir o ritmo de desgaste (as mais recentes).
pub const WEAR_SAMPLES: usize = 3;
/// Voltas antes do limite em que se diz "Pneus gastos".
pub const WORN_AHEAD_LAPS: f32 = 2.0;
/// Poupar pneus só ajuda se ainda faltarem tantas voltas.
pub const SAVE_MIN_LAPS: u8 = 3;
/// A leitura a meio do stint pede para poupar se os pneus vão acabar com tanto desgaste (%).
pub const READING_PCT: f32 = 45.0;
/// "Cuidado com a traseira": os de trás com mais tantos pontos (%) do que os da frente…
pub const REAR_MORE_PCT: f32 = 3.0;
/// … e pelo menos esta proporção.
pub const REAR_RATIO: f32 = 1.2;
/// Desgaste de uma volta que não pode ser verdade (%): não conta.
const MAX_WEAR_PER_LAP: f32 = 15.0;
/// O desgaste nunca desce no mesmo jogo de pneus: se desceu isto (pontos), é outro.
const NEW_SET_PCT: f32 = 1.0;

/// Combustível à justa: menos do que estas voltas de folga.
pub const FUEL_TIGHT_LAPS: f32 = 1.0;
/// Voltas entre duas leituras do combustível, e quantas por corrida.
pub const FUEL_EVERY_LAPS: u8 = 4;
pub const FUEL_MAX: u8 = 3;
/// Até quantas voltas há gravação.
const FUEL_LAPS_MAX: u8 = 60;

/// A distância está a encurtar se desceu isto (ms) numa volta.
pub const CLOSING_MS: u32 = 200;
/// Só interessa abaixo destas distâncias (ms): carro da frente, carro de trás.
pub const AHEAD_MS: u32 = 3_000;
pub const BEHIND_MS: u32 = 1_500;
/// Numa volta calma, a leitura vai até aqui (ms).
pub const CALM_GAP_MS: u32 = 5_000;
/// Voltas entre duas distâncias, e entre duas leituras calmas.
pub const GAP_EVERY_LAPS: u8 = 3;
pub const GAP_CALM_LAPS: u8 = 5;
/// Menos do que isto (ms) é estar lado a lado: é com o spotter.
const GAP_MIN_MS: u32 = 150;
/// Nas primeiras voltas o pelotão ainda se está a arrumar.
const FIRST_GAP_LAP: u8 = 3;

pub const SAVE_TYRES: &str = "Poupa os pneus, saídas suaves.";
pub const REAR_TYRES: &str = "Cuidado com a traseira na saída das curvas lentas.";

/// As frases inteiras e o pedaço gravado de cada uma (as outras têm números: [`pieces`]).
pub const PHRASES: [(&str, &str); 2] = [
    (SAVE_TYRES, "mode.save_tyres"),
    (REAR_TYRES, "tyres.rear_exit"),
];

/// Distância para outro carro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub car: usize,
    pub ms: u32,
}

/// O que se sabe no início de uma volta de corrida.
#[derive(Debug, Clone, Copy, Default)]
pub struct LapStart {
    /// A volta que começa agora e as voltas da corrida.
    pub lap: u8,
    pub total_laps: u8,
    /// Janela de paragem do jogo (volta ideal, última); 0 se não há.
    pub pit_window: (u8, u8),
    pub pit_stops: u8,
    pub in_pits: bool,
    /// Safety Car, virtual ou não.
    pub neutral: bool,
    /// Desgaste (%) de cada pneu, pela ordem do jogo (os de trás primeiro).
    pub wear: Option<[f32; 4]>,
    /// Voltas que o depósito dá ao consumo medido; `None` se não se sabe ou se acabou de se
    /// dizer para poupar.
    pub fuel_laps: Option<f32>,
    pub ahead: Option<Gap>,
    pub behind: Option<Gap>,
}

/// O que há a dizer nesta volta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StintCall {
    TyresWorn,
    SaveTyres,
    RearTyres,
    /// Voltas inteiras que o combustível ainda dá.
    FuelLaps(u8),
    /// Décimas de segundo.
    GapAhead(u8),
    GapBehind(u8),
}

impl StintCall {
    pub fn text(self) -> String {
        match self {
            StintCall::TyresWorn => WORN.into(),
            StintCall::SaveTyres => SAVE_TYRES.into(),
            StintCall::RearTyres => REAR_TYRES.into(),
            StintCall::FuelLaps(n) => fuel_text(n.into()),
            StintCall::GapAhead(t) => gap_text(t.into(), AHEAD),
            StintCall::GapBehind(t) => gap_text(t.into(), BEHIND),
        }
    }
}

const AHEAD: &str = "do carro da frente.";
const BEHIND: &str = "do carro de trás.";

fn fuel_text(n: u32) -> String {
    let voltas = if n == 1 { "volta" } else { "voltas" };
    format!(
        "Tens combustível para mais {} {voltas}.",
        feminino(n, Lingua::PtPt)
    )
}

/// "Estás a um segundo e duas décimas do carro da frente."
fn gap_text(tenths: u32, who: &str) -> String {
    let (s, d) = (tenths / 10, tenths % 10);
    let segundos = (s > 0).then(|| {
        let nome = if s == 1 { "segundo" } else { "segundos" };
        format!("{} {nome}", extenso(s, Lingua::PtPt))
    });
    let decimas = (d > 0).then(|| {
        let nome = if d == 1 { "décima" } else { "décimas" };
        format!("{} {nome}", feminino(d, Lingua::PtPt))
    });
    let quanto: Vec<String> = segundos.into_iter().chain(decimas).collect();
    format!("Estás a {} {who}", quanto.join(" e "))
}

/// Os pedaços gravados das frases com números, ou `None` se não for uma delas.
pub fn pieces(text: &str) -> Option<Vec<String>> {
    if text.starts_with("Tens combustível para mais ") {
        let n = (1..=FUEL_LAPS_MAX.into()).find(|&n| fuel_text(n) == text)?;
        return Some(vec![format!("fuel.laps.{n}")]);
    }
    if !text.starts_with("Estás a ") {
        return None;
    }
    let (who, family) = if text.ends_with(AHEAD) {
        (AHEAD, "gap.ahead")
    } else {
        (BEHIND, "gap.behind")
    };
    let t = (1..=100).find(|&t| gap_text(t, who) == text)?;
    Some(vec!["gap.start".into(), format!("{family}.{t}")])
}

/// Início de uma volta com um jogo de pneus.
#[derive(Debug, Clone, Copy)]
struct Wear {
    lap: u8,
    worst: f32,
    /// Houve Safety Car ou boxes nesta volta: o que ela gasta não é o normal.
    odd: bool,
}

/// O que já se disse: neste jogo de pneus, do combustível e das distâncias.
#[derive(Debug, Clone, Copy, Default)]
struct Told {
    worn: bool,
    save: bool,
    reading: bool,
    fuel: Option<u8>,
    fuel_count: u8,
    half: bool,
    gap: Option<u8>,
    gap_count: u8,
}

#[derive(Debug, Default)]
pub struct Stint {
    /// A última volta já lida.
    lap: Option<u8>,
    /// Desgaste no início das voltas deste jogo de pneus, a volta em que se montou e as
    /// paragens feitas até aí.
    wear: Vec<Wear>,
    first_lap: u8,
    stops: u8,
    last_ahead: Option<Gap>,
    last_behind: Option<Gap>,
    told: Told,
    /// A última frase entregue, e o que já se tinha dito antes dela ([`Self::unheard`]).
    last_call: Option<(StintCall, Told)>,
}

impl Stint {
    pub fn new() -> Self {
        Self::default()
    }

    /// Flashback para a volta `lap`: o início dela já tinha passado; o que veio depois não
    /// aconteceu. O que já se disse continua dito.
    pub fn on_flashback(&mut self, lap: u8) {
        self.wear.retain(|w| w.lap <= lap);
        if self.lap.is_some_and(|l| l > lap) {
            self.lap = Some(lap);
        }
        (self.last_ahead, self.last_behind) = (None, None);
    }

    /// A última frase saiu da fila sem se ouvir: não conta como dita. Na meta seguinte volta-se a
    /// ver o que há a dizer, com os números dessa altura.
    pub fn unheard(&mut self, call: StintCall) {
        if let Some((_, before)) = self.last_call.take_if(|(c, _)| *c == call) {
            self.told = before;
        }
    }

    /// Chama-se com cada estado do carro em corrida; só na primeira vez em cada volta há algo a
    /// dizer (nas outras vê-se se a volta deixou de ser normal).
    pub fn on_lap(&mut self, now: &LapStart) -> Option<StintCall> {
        if now.total_laps == 0 || now.lap == 0 || now.lap > now.total_laps {
            return None;
        }
        let quiet = now.neutral || now.in_pits;
        // Também na primeira vez: se já se passa a meta assim, a volta que acaba já não foi.
        if let Some(w) = self.wear.last_mut().filter(|_| quiet) {
            w.odd = true;
        }
        if self.lap.replace(now.lap) == Some(now.lap) {
            return None;
        }
        self.read_wear(now);
        let gap = self.gap(now, quiet);
        if quiet {
            return None;
        }
        let before = self.told;
        let call = self
            .tyres_urgent(now)
            .or_else(|| self.fuel(now))
            .or_else(|| self.tyres_reading(now))
            .or(gap)?;
        match call {
            StintCall::GapAhead(_) | StintCall::GapBehind(_) => {
                self.told.gap = Some(now.lap);
                self.told.gap_count += 1;
            }
            StintCall::FuelLaps(_) => {
                self.told.fuel = Some(now.lap);
                self.told.fuel_count += 1;
            }
            _ => {}
        }
        self.last_call = Some((call, before));
        Some(call)
    }

    fn read_wear(&mut self, now: &LapStart) {
        let Some(w) = now
            .wear
            .filter(|w| w.iter().all(|x| x.is_finite() && (0.0..=100.0).contains(x)))
        else {
            return;
        };
        let worst = w.iter().copied().fold(0.0_f32, f32::max);
        // Outro jogo de pneus (parou, ou o desgaste desceu), ou a sessão andou para trás.
        let stopped = std::mem::replace(&mut self.stops, now.pit_stops) != now.pit_stops;
        if stopped
            || self
                .wear
                .last()
                .is_none_or(|a| worst < a.worst - NEW_SET_PCT || now.lap <= a.lap)
        {
            self.wear.clear();
            self.first_lap = now.lap;
            let t = &mut self.told;
            (t.worn, t.save, t.reading) = (false, false, false);
            // O que se disse era dos pneus de antes.
            self.last_call = None;
        }
        self.wear.push(Wear {
            lap: now.lap,
            worst,
            odd: now.neutral || now.in_pits,
        });
    }

    /// O desgaste por volta medido neste jogo de pneus (%), com voltas limpas que cheguem.
    fn wear_rate(&self) -> Option<f32> {
        let laps: Vec<f32> = self
            .wear
            .windows(2)
            .rev()
            .filter(|w| w[1].lap == w[0].lap + 1 && !w[0].odd)
            .map(|w| w[1].worst - w[0].worst)
            .filter(|d| *d > 0.0 && *d <= MAX_WEAR_PER_LAP)
            .take(WEAR_SAMPLES)
            .collect();
        (laps.len() == WEAR_SAMPLES).then(|| laps.iter().sum::<f32>() / WEAR_SAMPLES as f32)
    }

    /// Voltas que estes pneus ainda têm de fazer, contando com a que começa: até à volta ideal
    /// da paragem que falta, até à última da janela, ou até ao fim. O segundo valor diz se se
    /// sabe mesmo.
    ///
    /// Depois da primeira paragem só se sabe se a volta ideal ainda está para vir (é a da
    /// paragem seguinte, ou parou-se antes dela e o stint não acaba mais cedo). Se já passou,
    /// tanto pode ir até ao fim como haver outra paragem que o jogo não disse: contam-se as
    /// voltas até ao fim, mas não se pede para poupar pneus por causa delas. ⚠️ POR CONFIRMAR:
    /// ver o topo do ficheiro.
    fn laps_to_go(now: &LapStart) -> (u8, bool) {
        let (ideal, latest) = now.pit_window;
        let first = now.pit_stops == 0;
        let stop = [Some(ideal), first.then_some(latest)]
            .into_iter()
            .flatten()
            .find(|&v| v >= now.lap && v < now.total_laps);
        let end = stop.unwrap_or(now.total_laps);
        (end - now.lap + 1, first || stop.is_some())
    }

    /// Com que desgaste (%) chegam estes pneus à paragem, se é antes do fim e se sabe quando, e ao fim da
    /// corrida, ao ritmo medido. `None`: não se sabe quanto se gasta por volta.
    pub fn wear_at_the_end(&self, now: &LapStart) -> Option<(Option<f32>, f32)> {
        let to_go = Self::laps_left(now)?;
        let (worst, rate) = (self.worst(now)?, self.wear_rate()?);
        let after = |laps: u8| worst + rate * f32::from(laps);
        let race = now.total_laps - now.lap + 1;
        let stop = (Self::laps_to_go(now).1 && to_go < race).then(|| after(to_go));
        Some((stop, after(race)))
    }

    /// Voltas até à paragem ou até ao fim, contando com esta. `None` fora de uma corrida.
    pub fn laps_left(now: &LapStart) -> Option<u8> {
        let racing = now.lap > 0 && now.lap <= now.total_laps;
        racing.then(|| Self::laps_to_go(now).0)
    }

    /// Nesta volta pedia-se para poupar estes pneus, tenha-se dito ou não: as contas de
    /// [`Self::tyres_urgent`] e de [`Self::tyres_reading`].
    pub fn asks_to_save(&self, now: &LapStart) -> bool {
        let known = Self::laps_left(now).and(self.worst(now).zip(self.wear_rate()));
        let Some((worst, rate)) = known else {
            return false;
        };
        let (to_go, sure) = Self::laps_to_go(now);
        let end = worst + rate * f32::from(to_go);
        let half = now.lap.saturating_sub(self.first_lap) >= to_go;
        sure && to_go >= SAVE_MIN_LAPS
            // Daqui em diante diz-se que estão gastos.
            && worst + WORN_AHEAD_LAPS * rate < WORN_PCT
            && (end >= WORN_PCT || half && end >= READING_PCT)
    }

    /// O pneu mais gasto no início desta volta (%).
    fn worst(&self, now: &LapStart) -> Option<f32> {
        self.wear
            .last()
            .filter(|w| w.lap == now.lap)
            .map(|w| w.worst)
    }

    fn tyres_urgent(&mut self, now: &LapStart) -> Option<StintCall> {
        let worst = self.worst(now).filter(|_| !self.told.worn)?;
        let rate = self.wear_rate()?;
        let (to_go, sure) = Self::laps_to_go(now);
        if worst + WORN_AHEAD_LAPS * rate >= WORN_PCT && to_go >= 2 {
            // Já não vai a tempo de poupar.
            (self.told.worn, self.told.save) = (true, true);
            return Some(StintCall::TyresWorn);
        }
        if !self.told.save
            && sure
            && to_go >= SAVE_MIN_LAPS
            && worst + rate * f32::from(to_go) >= WORN_PCT
        {
            self.told.save = true;
            return Some(StintCall::SaveTyres);
        }
        None
    }

    /// A leitura a meio do stint, uma vez por jogo de pneus.
    fn tyres_reading(&mut self, now: &LapStart) -> Option<StintCall> {
        let w = now.wear.filter(|_| !self.told.reading && !self.told.save)?;
        let (worst, rate) = (self.worst(now)?, self.wear_rate()?);
        let (to_go, sure) = Self::laps_to_go(now);
        if now.lap - self.first_lap < to_go {
            return None;
        }
        self.told.reading = true;
        let (rear, front) = (w[0].max(w[1]), w[2].max(w[3]));
        if rear >= front + REAR_MORE_PCT && rear >= front * REAR_RATIO {
            return Some(StintCall::RearTyres);
        }
        let end = worst + rate * f32::from(to_go);
        if !sure || end < READING_PCT || to_go < 2 {
            return None;
        }
        self.told.save = true;
        Some(StintCall::SaveTyres)
    }

    fn fuel(&mut self, now: &LapStart) -> Option<StintCall> {
        let has = now.fuel_laps.filter(|f| f.is_finite() && *f >= 1.0)?;
        // Voltas que faltam, contando com a que começa.
        let to_go = now.total_laps - now.lap + 1;
        let spare = has - f32::from(to_go);
        // Falta tão pouco que é o erro da medida: na dúvida, cala-se.
        if to_go < 2 || (-FUEL_MARGIN_LAPS..0.0).contains(&spare) {
            return None;
        }
        let rested = self
            .told
            .fuel
            .is_none_or(|l| now.lap >= l.saturating_add(FUEL_EVERY_LAPS));
        let half = !self.told.half && u16::from(now.lap) * 2 > u16::from(now.total_laps);
        if self.told.fuel_count >= FUEL_MAX || !rested || !(half || spare < FUEL_TIGHT_LAPS) {
            return None;
        }
        self.told.half |= half;
        // Mais voltas do que as que faltam não lhe servem de nada.
        let says = (has as u8).min(to_go);
        (says <= FUEL_LAPS_MAX).then_some(StintCall::FuelLaps(says))
    }

    /// A distância que vale a pena dizer nesta volta (guarda sempre as de agora).
    fn gap(&mut self, now: &LapStart, quiet: bool) -> Option<StintCall> {
        let before = (self.last_ahead, self.last_behind);
        (self.last_ahead, self.last_behind) = if quiet {
            (None, None)
        } else {
            (now.ahead, now.behind)
        };
        let since = self.told.gap.map(|l| now.lap.saturating_sub(l));
        let max = (now.total_laps / 3).clamp(2, 8);
        if quiet
            || now.lap < FIRST_GAP_LAP
            || self.told.gap_count >= max
            || since.is_some_and(|s| s < GAP_EVERY_LAPS)
        {
            return None;
        }
        let near = |g: Option<Gap>, max: u32| g.filter(|g| (GAP_MIN_MS..=max).contains(&g.ms));
        let closing = |g: &Gap, before: Option<Gap>| {
            before.is_some_and(|b| b.car == g.car && b.ms >= g.ms + CLOSING_MS)
        };
        let tenths = |g: Gap| ((g.ms + 50) / 100) as u8;
        let calm = since.is_none_or(|s| s >= GAP_CALM_LAPS);
        if let Some(g) = near(now.behind, BEHIND_MS).filter(|g| closing(g, before.1)) {
            Some(StintCall::GapBehind(tenths(g)))
        } else if let Some(g) = near(now.ahead, AHEAD_MS).filter(|g| closing(g, before.0)) {
            Some(StintCall::GapAhead(tenths(g)))
        } else if let Some(g) = near(now.ahead, CALM_GAP_MS).filter(|_| calm) {
            Some(StintCall::GapAhead(tenths(g)))
        } else {
            near(now.behind, CALM_GAP_MS)
                .filter(|_| calm)
                .map(|g| StintCall::GapBehind(tenths(g)))
        }
    }
}

#[cfg(test)]
mod tests;
