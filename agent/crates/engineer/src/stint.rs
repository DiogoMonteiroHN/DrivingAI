//! O que os pneus, a energia e o estratega têm a dizer ao piloto durante a corrida: poucas
//! frases, uma vez por volta no máximo, na reta da meta, e só com medidas do próprio jogo.
//!
//! - **Pneus.** O ritmo de desgaste mede-se na corrida (média das últimas [`WEAR_SAMPLES`]
//!   voltas limpas deste jogo de pneus; varia pouco dentro do mesmo composto). Com ele:
//!   se o jogo não aguenta até à paragem (ou até ao fim), [`SAVE_TYRES`] logo que se sabe;
//!   a [`WORN_AHEAD_LAPS`] voltas de passar o limite, "Pneus gastos" (o aviso de
//!   [`crate::car_health`], mais cedo). A meio do stint, uma leitura: [`REAR_TYRES`] se os
//!   de trás se gastam bem mais do que os da frente, [`SAVE_TYRES`] se vão chegar ao fim do
//!   stint com [`READING_PCT`] ou mais, ou "Os pneus estão bem." se com menos.
//!   Só se pede para poupar quando se sabe onde o stint acaba (`Stint::sure`); sem o saber,
//!   fica na sombra ([`UNSURE`]). O que se mede está sempre na janela ([`Stint::view`]).
//! - **Energia.** "Tens combustível para mais N voltas." a meio da corrida e quando está à
//!   justa (menos de uma volta de folga), com as voltas que o depósito dá mesmo. O consumo é
//!   o de [`crate::car_health`], e enquanto falta, ou se poupa, é ele que fala.
//! - **Estratega.** A distância para o carro da frente ou de trás quando está a encurtar, e
//!   de vez em quando numa volta calma (o jogo publica-a: `m_deltaToCarInFront`).
//!
//! Fora das regras de corrida (uma corrida em modo de qualificação, [`LapStart::race_rules`] a
//! falso) fica tudo como antes delas: a leitura pede para poupar ou cala-se, e o combustível nunca
//! se diz para mais voltas do que as que faltam.
//!
//! Só frases já gravadas nas 4 línguas. Com Safety Car, nas boxes ou nas primeiras voltas,
//! cala-se; cada especialista tem um teto por corrida.
//!
//! ⚠️ POR CONFIRMAR no PC do Diogo com o F1 25: os limites (60 % de desgaste, a diferença
//! entre trás e frente) são uma primeira estimativa; falta ver de quanto em quanto tempo o
//! jogo atualiza a distância para o carro da frente, e se depois da primeira paragem a janela
//! (`m_pitStopWindowIdealLap`) passa a ser a da paragem seguinte.

use crate::car_health::{WORN, WORN_PCT, fuel_tolerance, fuel_too_close};
use crate::lingua::Lingua;
use crate::para_voz::{extenso, feminino};
use crate::shadow::ShadowLine;
use crate::speech::corrida::PNEUS_BEM;

/// Voltas limpas para medir o ritmo de desgaste (as mais recentes).
pub const WEAR_SAMPLES: usize = 3;
/// Voltas antes do limite em que se diz "Pneus gastos".
pub const WORN_AHEAD_LAPS: f32 = 2.0;
/// Poupar pneus só ajuda se ainda faltarem tantas voltas.
pub const SAVE_MIN_LAPS: u8 = 3;
/// A leitura a meio do stint pede para poupar se os pneus vão acabar com tanto desgaste (%).
pub const READING_PCT: f32 = 45.0;
/// "Cuidado com a traseira": os de trás com mais tantos pontos (%) do que os da frente…
pub const REAR_MORE_PCT: f32 = 1.5;
/// … e pelo menos esta proporção.
pub const REAR_RATIO: f32 = 1.2;
/// Os mesmos pontos, fora das regras de corrida.
const REAR_MORE_BEFORE_PCT: f32 = 3.0;
/// Sem o jogo dizer onde se para: uns pneus que acabassem a corrida com tanto (%), nem poupando um
/// quinto do desgaste chegavam lá abaixo de [`WORN_PCT`]. Há de haver uma paragem que não se conhece.
const ONE_SET_PCT: f32 = 75.0;
/// Desgaste de uma volta que não pode ser verdade (%): não conta.
const MAX_WEAR_PER_LAP: f32 = 15.0;
/// O desgaste nunca desce no mesmo jogo de pneus: se desceu isto (pontos), é outro.
pub const NEW_SET_PCT: f32 = 1.0;

/// Quem já ouviu que estes pneus estão bem só ouve outra coisa se vierem a acabar o stint com mais tantos
/// pontos (%) do que [`READING_PCT`]: a conta mexe um pouco de volta para volta, e dizia uma coisa numa e o
/// contrário na outra.
pub const FINE_SLACK_PCT: f32 = 5.0;
/// Sem se saber da paragem, só se diz que estão bem se não chegarem a gastos ([`WORN_PCT`]) nestas voltas
/// [nosso].
pub const FINE_LAPS: u8 = 5;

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
/// Voltas entre duas distâncias para o carro do mesmo lado (o da frente ou o de trás), e entre uma distância
/// qualquer e uma leitura calma.
pub const GAP_EVERY_LAPS: u8 = 3;
pub const GAP_CALM_LAPS: u8 = 5;
/// A distância para o mesmo carro só se diz outra vez se mudou pelo menos isto (ms). A quem se aproxima basta
/// estar [`CLOSING_MS`] mais perto do que o que se disse, ou ter passado para baixo de [`GAP_CLOSE_MS`].
pub const GAP_NEWS_MS: u32 = 500;
/// A menos disto (ms) já pode tentar passar.
pub const GAP_CLOSE_MS: u32 = 1_000;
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

/// Regra em sombra: pedia-se para poupar os pneus, se se soubesse que não há outra paragem.
pub const UNSURE: &str = "pneus.sem_certeza";

/// Distância para outro carro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub car: usize,
    pub ms: u32,
}

/// O que se sabe no início de uma volta de corrida.
#[derive(Debug, Clone, Copy, Default)]
pub struct LapStart {
    /// Valem as regras de voz de corrida.
    pub race_rules: bool,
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
    /// Os pneus têm algum problema além do desgaste (um furo, quentes demais, de seco com a pista
    /// molhada): não se diz que estão bem.
    pub tyre_trouble: bool,
    /// Voltas que o depósito dá ao consumo medido; `None` se não se sabe, se acabou de se dizer
    /// para poupar, ou se só dá tantas por se estar a poupar.
    pub fuel_laps: Option<f32>,
    /// Está em vigor a ordem de poupar combustível: as leituras à justa ficam caladas.
    pub saving_fuel: bool,
    pub ahead: Option<Gap>,
    pub behind: Option<Gap>,
}

/// O que há a dizer nesta volta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StintCall {
    TyresWorn,
    /// Não chegam ao fim do stint abaixo do limite.
    SaveTyres,
    /// Chegam, mas gastos: a mesma frase, sem pressa.
    EaseTyres,
    RearTyres,
    TyresOk,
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
            StintCall::SaveTyres | StintCall::EaseTyres => SAVE_TYRES.into(),
            StintCall::RearTyres => REAR_TYRES.into(),
            StintCall::TyresOk => PNEUS_BEM.into(),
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

/// Quantas voltas diz esta frase que o combustível dá? `None`: não é uma dessas.
pub fn fuel_laps_said(text: &str) -> Option<u8> {
    text.starts_with("Tens combustível para mais ")
        .then(|| (1..=FUEL_LAPS_MAX).find(|&n| fuel_text(n.into()) == text))?
}

/// Esta frase diz a distância para o carro da frente (`true`) ou para o de trás? `None`: não é uma dessas.
pub fn gap_said_ahead(text: &str) -> Option<bool> {
    let who = [(AHEAD, true), (BEHIND, false)];
    let who = who.into_iter().find(|(w, _)| text.ends_with(w))?;
    text.starts_with("Estás a ").then_some(who.1)
}

/// Os pedaços gravados das frases com números, ou `None` se não for uma delas.
pub fn pieces(text: &str) -> Option<Vec<String>> {
    if let Some(n) = fuel_laps_said(text) {
        return Some(vec![format!("fuel.laps.{n}")]);
    }
    let (who, family) = if gap_said_ahead(text)? {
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

/// Os de trás (os primeiros, pela ordem do jogo) gastam-se bem mais do que os da frente?
fn rear_wears_more(w: [f32; 4], race_rules: bool) -> bool {
    let (rear, front) = (w[0].max(w[1]), w[2].max(w[3]));
    let more = if race_rules {
        REAR_MORE_PCT
    } else {
        REAR_MORE_BEFORE_PCT
    };
    rear >= front + more && rear >= front * REAR_RATIO
}

/// Os pneus para a janela da app, medidos na última passagem pela meta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StintView {
    /// Desgaste (%) do pneu mais gasto, e o que vai ter no fim do stint a este ritmo (`None` até
    /// haver voltas medidas). Sem se saber onde ele acaba, conta-se até ao fim da corrida.
    pub worst_now: f32,
    pub worst_at_end: Option<f32>,
    /// Quanto (pontos %) os do lado esquerdo estão mais gastos do que os do direito.
    pub left_right_diff: f32,
}

/// O que já se disse: neste jogo de pneus, do combustível e das distâncias.
#[derive(Debug, Clone, Copy, Default)]
struct Told {
    worn: bool,
    save: bool,
    reading: bool,
    /// Já ouviu, por perguntar ou não, que estes pneus estão bem.
    fine: bool,
    fuel: Option<u8>,
    fuel_count: u8,
    half: bool,
    gap_count: u8,
    /// A última distância dita para o carro da frente, e para o de trás.
    ahead: GapTold,
    behind: GapTold,
}

/// Uma distância que se disse, e em que volta.
#[derive(Debug, Clone, Copy, Default)]
struct GapTold {
    lap: Option<u8>,
    gap: Option<Gap>,
}

/// As décimas que se dizem de uma distância.
fn spoken_tenths(ms: u32) -> u8 {
    u8::try_from((ms.saturating_add(50)) / 100).unwrap_or(u8::MAX)
}

impl GapTold {
    /// Este carro está mais longe ou mais perto [`GAP_NEWS_MS`] do que o que se disse, já é outro, ou passou
    /// para baixo de [`GAP_CLOSE_MS`]?
    fn news(&self, g: &Gap) -> bool {
        let same = self.gap.filter(|s| s.car == g.car);
        same.is_none_or(|s| s.ms.abs_diff(g.ms) >= GAP_NEWS_MS) || self.under_a_second(g)
    }

    /// Disse-se que este carro estava a um segundo ou mais, e já não está? (Se o número que ele ouve for outro:
    /// 1,04 s e 0,99 s dizem-se os dois "um segundo".)
    fn under_a_second(&self, g: &Gap) -> bool {
        let same = self.gap.filter(|s| s.car == g.car);
        same.is_some_and(|s| {
            s.ms >= GAP_CLOSE_MS
                && g.ms < GAP_CLOSE_MS
                && spoken_tenths(s.ms) != spoken_tenths(g.ms)
        })
    }

    /// Está mais perto [`CLOSING_MS`] do que o que se disse?
    fn nearer(&self, g: &Gap) -> bool {
        self.gap.is_some_and(|s| s.ms >= g.ms + CLOSING_MS)
    }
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
    view: Option<StintView>,
    /// O que se diria se se soubesse onde o stint acaba (uma vez por jogo de pneus).
    unsure: Option<ShadowLine>,
    unsure_set: bool,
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
            (self.lap, self.view) = (Some(lap), None);
        }
        (self.last_ahead, self.last_behind) = (None, None);
    }

    /// A última frase saiu da fila sem se ouvir: não conta como dita. Na meta seguinte volta-se a
    /// ver o que há a dizer, com os números dessa altura. (Só ela: o que entretanto se ouviu de outra
    /// coisa continua dito.)
    pub fn unheard(&mut self, call: StintCall) {
        let Some((_, before)) = self.last_call.take_if(|(c, _)| *c == call) else {
            return;
        };
        let t = &mut self.told;
        match call {
            StintCall::FuelLaps(_) => {
                (t.fuel, t.fuel_count, t.half) = (before.fuel, before.fuel_count, before.half);
            }
            StintCall::GapAhead(_) => (t.ahead, t.gap_count) = (before.ahead, before.gap_count),
            StintCall::GapBehind(_) => (t.behind, t.gap_count) = (before.behind, before.gap_count),
            _ => {
                (t.worn, t.save) = (before.worn, before.save);
                (t.reading, t.fine) = (before.reading, before.fine);
            }
        }
    }

    /// Os pneus na última passagem pela meta. `None`: estes ainda não se mediram.
    pub fn view(&self) -> Option<StintView> {
        self.view
    }

    /// Na volta `lap` já se disse, fora daqui, quantas voltas o combustível dá: a leitura a meio da
    /// corrida já não é precisa, e as outras contam a partir daí.
    pub fn fuel_told(&mut self, lap: u8) {
        (self.told.fuel, self.told.half) = (Some(lap), true);
        // Uma leitura que ainda esperasse pela vez já não apaga isto.
        self.last_call
            .take_if(|(c, _)| matches!(c, StintCall::FuelLaps(_)));
    }

    /// O que ficou por dizer por não se saber se há outra paragem.
    pub fn take_shadow(&mut self) -> Option<ShadowLine> {
        self.unsure.take()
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
        if !self.same_tyres(now) {
            self.view = None;
        }
        if self.lap.replace(now.lap) == Some(now.lap) {
            return None;
        }
        self.read_wear(now);
        self.measure(now);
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
                let ahead = matches!(call, StintCall::GapAhead(_));
                self.gap_told(now.lap, ahead, if ahead { now.ahead } else { now.behind });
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

    /// Os pneus de agora são os que se leram na última passagem pela meta? Quem os troca já depois dela traz
    /// outros, e as contas feitas com os de antes não são destes.
    fn same_tyres(&self, now: &LapStart) -> bool {
        let least = self.wear.last().map_or(0.0, |w| w.worst - NEW_SET_PCT);
        now.pit_stops == self.stops && !now.wear.is_some_and(|w| w.iter().all(|x| *x < least))
    }

    /// Disse-se uma distância na volta `lap`.
    fn gap_told(&mut self, lap: u8, ahead: bool, gap: Option<Gap>) {
        let t = &mut self.told;
        let lap = Some(lap);
        *(if ahead { &mut t.ahead } else { &mut t.behind }) = GapTold { lap, gap };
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
            (t.worn, t.save, t.reading, t.fine) = (false, false, false, false);
            self.unsure_set = false;
            // O que se disse era dos pneus de antes.
            self.last_call = None;
        }
        self.wear.push(Wear {
            lap: now.lap,
            worst,
            odd: now.neutral || now.in_pits,
        });
    }

    /// O que a janela mostra dos pneus, no início desta volta.
    fn measure(&mut self, now: &LapStart) {
        let Some((w, worst)) = now.wear.zip(self.worst(now)) else {
            return;
        };
        let (to_go, _) = Self::laps_to_go(now);
        self.view = Some(StintView {
            worst_now: worst,
            worst_at_end: self
                .wear_rate()
                .map(|r| (worst + r * f32::from(to_go)).min(100.0)),
            left_right_diff: (w[0] + w[2] - w[1] - w[3]) / 2.0,
        });
    }

    /// Pedia-se para poupar, se se soubesse que os pneus vão até ao fim: fica na sombra.
    fn unsure(&mut self, lap: u8, end: f32) {
        if !std::mem::replace(&mut self.unsure_set, true) {
            self.unsure = Some(ShadowLine::new(lap, UNSURE, SAVE_TYRES).value("no_fim_pct", end));
        }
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
    /// da paragem que falta, até à última da janela, ou até ao fim. O segundo valor diz se é o jogo
    /// que diz onde se para.
    ///
    /// Depois da primeira paragem só a volta ideal conta, se ainda está para vir (é a da paragem
    /// seguinte, ou parou-se antes dela e o stint não acaba mais cedo).
    fn laps_to_go(now: &LapStart) -> (u8, bool) {
        let (ideal, latest) = now.pit_window;
        let first = now.pit_stops == 0;
        let stop = [Some(ideal), first.then_some(latest)]
            .into_iter()
            .flatten()
            .find(|&v| v >= now.lap && v < now.total_laps);
        let end = stop.unwrap_or(now.total_laps);
        (end - now.lap + 1, stop.is_some())
    }

    /// Estes pneus fazem mesmo essas voltas, e acabam-nas com `end` %? `known`: o jogo diz onde se
    /// para.
    ///
    /// Sem ele o dizer, tanto podem ir até ao fim como haver uma paragem que não se conhece: contam-se
    /// as voltas até ao fim, mas só se pede para poupar por causa delas antes da primeira paragem, e se
    /// um jogo ainda lá pode chegar ([`ONE_SET_PCT`]). ⚠️ POR CONFIRMAR: ver o topo do ficheiro.
    fn sure(now: &LapStart, known: bool, end: f32) -> bool {
        known || now.pit_stops == 0 && (end < ONE_SET_PCT || !now.race_rules)
    }

    /// Com que desgaste (%) chegam estes pneus à paragem, se é antes do fim e se sabe quando, e ao fim da
    /// corrida, ao ritmo medido. `None`: não se sabe quanto se gasta por volta, ou são outros desde a meta.
    pub fn wear_at_the_end(&self, now: &LapStart) -> Option<(Option<f32>, f32)> {
        let to_go = Self::laps_left(now).filter(|_| self.same_tyres(now))?;
        let (worst, rate) = (self.worst(now)?, self.wear_rate()?);
        let after = |laps: u8| worst + rate * f32::from(laps);
        let race = now.total_laps - now.lap + 1;
        let stop = (Self::laps_to_go(now).1 && to_go < race).then(|| after(to_go));
        Some((stop, after(race)))
    }

    /// O desgaste (%) do pior daqui a [`FINE_LAPS`] voltas, ou no fim da corrida se é antes, ao ritmo medido.
    pub fn wear_soon(&self, now: &LapStart) -> Option<f32> {
        Self::laps_left(now).filter(|_| self.same_tyres(now))?;
        let race = now.total_laps - now.lap + 1;
        Some(self.worst(now)? + self.wear_rate()? * f32::from(race.min(FINE_LAPS)))
    }

    /// Voltas até à paragem ou até ao fim, contando com esta. `None` fora de uma corrida.
    pub fn laps_left(now: &LapStart) -> Option<u8> {
        let racing = now.lap > 0 && now.lap <= now.total_laps;
        racing.then(|| Self::laps_to_go(now).0)
    }

    /// O que nesta volta se pede ou se avisa destes pneus, tenha-se dito ou não: as contas de
    /// [`Self::tyres_urgent`] e de [`Self::tyres_reading`], para quem pergunta ouvir o mesmo. `None`: não há
    /// nada a pedir, ou não se sabe (são outros desde a meta).
    pub fn asks(&self, now: &LapStart) -> Option<StintCall> {
        Self::laps_left(now).filter(|_| self.same_tyres(now))?;
        let (worst, rate) = (self.worst(now)?, self.wear_rate()?);
        let (to_go, known) = Self::laps_to_go(now);
        if worst + WORN_AHEAD_LAPS * rate >= WORN_PCT && to_go >= 2 {
            return Some(StintCall::TyresWorn);
        }
        let end = worst + rate * f32::from(to_go);
        let save = to_go >= SAVE_MIN_LAPS && Self::sure(now, known, end);
        let half = now.lap.saturating_sub(self.first_lap) >= to_go;
        if save && end >= WORN_PCT {
            Some(StintCall::SaveTyres)
        } else if half && now.wear.is_some_and(|w| rear_wears_more(w, now.race_rules)) {
            Some(StintCall::RearTyres)
        } else {
            (save && half && end >= self.ease_from()).then_some(StintCall::EaseTyres)
        }
    }

    /// O piloto já ouviu que estes pneus estão bem.
    pub fn said_fine(&self) -> bool {
        self.told.fine
    }

    /// Desgaste (%) no fim do stint a partir do qual a leitura a meio pede para poupar.
    fn ease_from(&self) -> f32 {
        READING_PCT + if self.told.fine { FINE_SLACK_PCT } else { 0.0 }
    }

    /// O piloto perguntou pelos pneus e ouviu isto ([`StintCall::text`]): conta como dito daqui, para não o
    /// ouvir outra vez.
    pub fn answered(&mut self, text: &str) {
        let t = &mut self.told;
        match text {
            PNEUS_BEM => t.fine = true,
            SAVE_TYRES => (t.save, t.reading) = (true, true),
            REAR_TYRES => t.reading = true,
            WORN => (t.worn, t.save) = (true, true),
            _ => return,
        }
        // O que esperava pela vez já não apaga isto.
        self.last_call
            .take_if(|(c, _)| !matches!(c, StintCall::FuelLaps(_)) && c.text() == text);
    }

    /// Quem perguntou pelo combustível na volta `lap` ouviu quantas voltas ele dá: a leitura seguinte conta a
    /// partir daí.
    pub fn fuel_answered(&mut self, lap: u8) {
        self.told.fuel = Some(lap);
        self.last_call
            .take_if(|(c, _)| matches!(c, StintCall::FuelLaps(_)));
    }

    /// Quem perguntou, na volta `lap`, a que distância está o carro da frente (`ahead`) ou o de trás ouviu
    /// esta: vale como uma leitura.
    pub fn gap_answered(&mut self, lap: u8, ahead: bool, gap: Gap) {
        self.gap_told(lap, ahead, Some(gap));
        self.last_call.take_if(|(c, _)| match c {
            StintCall::GapAhead(_) => ahead,
            StintCall::GapBehind(_) => !ahead,
            _ => false,
        });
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
        let (to_go, known) = Self::laps_to_go(now);
        if worst + WORN_AHEAD_LAPS * rate >= WORN_PCT && to_go >= 2 {
            // Já não vai a tempo de poupar.
            (self.told.worn, self.told.save) = (true, true);
            return Some(StintCall::TyresWorn);
        }
        let end = worst + rate * f32::from(to_go);
        if self.told.save || to_go < SAVE_MIN_LAPS || end < WORN_PCT {
            return None;
        }
        if !Self::sure(now, known, end) {
            self.unsure(now.lap, end);
            return None;
        }
        self.told.save = true;
        Some(StintCall::SaveTyres)
    }

    /// A leitura a meio do stint, uma vez por jogo de pneus.
    fn tyres_reading(&mut self, now: &LapStart) -> Option<StintCall> {
        let w = now.wear.filter(|_| !self.told.reading && !self.told.save)?;
        let (worst, rate) = (self.worst(now)?, self.wear_rate()?);
        let (to_go, known) = Self::laps_to_go(now);
        if now.lap - self.first_lap < to_go {
            return None;
        }
        let end = worst + rate * f32::from(to_go);
        let sure = Self::sure(now, known, end);
        let call = if rear_wears_more(w, now.race_rules) {
            StintCall::RearTyres
        } else if !now.race_rules {
            self.told.reading = true;
            if !sure || end < READING_PCT || to_go < 2 {
                return None;
            }
            self.told.save = true;
            StintCall::SaveTyres
        } else if to_go < SAVE_MIN_LAPS {
            // Já não muda nada.
            return None;
        } else if end < self.ease_from() {
            // Contou-se até onde eles podem ter de ir: mesmo sem se saber da paragem, é verdade.
            if now.tyre_trouble {
                return None;
            }
            self.told.reading = true;
            // Quem perguntou por eles já ouviu isto mesmo, e continua a ser verdade.
            return (!std::mem::replace(&mut self.told.fine, true)).then_some(StintCall::TyresOk);
        } else if sure {
            self.told.save = true;
            StintCall::EaseTyres
        } else {
            self.unsure(now.lap, end);
            return None;
        };
        self.told.reading = true;
        Some(call)
    }

    fn fuel(&mut self, now: &LapStart) -> Option<StintCall> {
        let has = now.fuel_laps.filter(|f| f.is_finite() && *f >= 1.0)?;
        // Voltas que faltam, contando com a que começa.
        let to_go = now.total_laps - now.lap + 1;
        let spare = has - f32::from(to_go);
        let half = !self.told.half && u16::from(now.lap) * 2 > u16::from(now.total_laps);
        let tight = spare < FUEL_TIGHT_LAPS && !now.saving_fuel;
        // Em corrida o número quer dizer que chega: se não chega, quem fala é "Poupa combustível". Senão, só se
        // cala quando falta tão pouco que é o erro da medida.
        let error = fuel_tolerance(to_go.into(), now.race_rules);
        if to_go < 2 || spare < 0.0 && (now.race_rules || spare >= -error) {
            return None;
        }
        // "Para mais cinco voltas", com cinco por fazer e menos folga do que o erro da medida: não se promete.
        if now.race_rules && fuel_too_close(has, to_go.into()) {
            return None;
        }
        let rested = self
            .told
            .fuel
            .is_none_or(|l| now.lap >= l.saturating_add(FUEL_EVERY_LAPS));
        if self.told.fuel_count >= FUEL_MAX || !rested || !(half || tight) {
            return None;
        }
        self.told.half |= half;
        // O número verdadeiro, mesmo que faltem menos voltas: é com ele que o piloto decide.
        let mut says = has as u8;
        if !now.race_rules {
            says = says.min(to_go);
        }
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
        let (ahead, behind) = (self.told.ahead, self.told.behind);
        let rested = |l: Option<u8>, laps: u8| l.is_none_or(|l| now.lap.saturating_sub(l) >= laps);
        let any = ahead.lap.max(behind.lap);
        let max = (now.total_laps / 3).clamp(2, 8);
        if quiet || now.lap < FIRST_GAP_LAP || self.told.gap_count >= max {
            return None;
        }
        let near = |g: Option<Gap>, max: u32| g.filter(|g| (GAP_MIN_MS..=max).contains(&g.ms));
        let closing = |g: &Gap, before: Option<Gap>| {
            before.is_some_and(|b| b.car == g.car && b.ms >= g.ms + CLOSING_MS)
        };
        let tenths = |g: Gap| spoken_tenths(g.ms);
        // Aproxima-se, e é notícia. (O descanso é por carro: saber do da frente não cala o de trás.)
        let arrives = |g: &Gap, before: Option<Gap>, said: &GapTold| {
            if !now.race_rules {
                return rested(any, GAP_EVERY_LAPS) && closing(g, before);
            }
            rested(said.lap, GAP_EVERY_LAPS)
                && (said.under_a_second(g)
                    || closing(g, before) && (said.news(g) || said.nearer(g)))
        };
        // Numa volta calma, o mesmo carro à mesma distância já o sabe.
        let calm = |g: &Gap, said: &GapTold| {
            rested(any, GAP_CALM_LAPS) && (!now.race_rules || said.news(g))
        };
        if let Some(g) = near(now.behind, BEHIND_MS).filter(|g| arrives(g, before.1, &behind)) {
            Some(StintCall::GapBehind(tenths(g)))
        } else if let Some(g) = near(now.ahead, AHEAD_MS).filter(|g| arrives(g, before.0, &ahead)) {
            Some(StintCall::GapAhead(tenths(g)))
        } else if let Some(g) = near(now.ahead, CALM_GAP_MS).filter(|g| calm(g, &ahead)) {
            Some(StintCall::GapAhead(tenths(g)))
        } else {
            near(now.behind, CALM_GAP_MS)
                .filter(|g| calm(g, &behind))
                .map(|g| StintCall::GapBehind(tenths(g)))
        }
    }
}

#[cfg(test)]
mod tests;
