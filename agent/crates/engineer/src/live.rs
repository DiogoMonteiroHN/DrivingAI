//! Treinador ao vivo: avalia cada curva durante a volta e decide quando falar,
//! conforme as preferências do piloto (à saída da curva ou antes dela na volta seguinte).

use drivingai_core::{Lap, Sample};

use crate::car_health::CarChange;
use crate::corners::{Corner, CornerAdvice, Finding, advise, compare, corner_brief};
use crate::official::{OfficialCorner, number_corners};
use crate::prefs::{CallTiming, DriverPrefs, Topic};
use crate::speech::Recorded;
use crate::zones::Zones;
use std::collections::BTreeMap;

/// Perda mínima (ms) numa curva para valer a pena falar.
pub const MIN_LOSS_MS: f32 = 80.0;
/// Antecedência (m) do aviso "antes da curva", contada a partir do início da travagem.
pub const BEFORE_CORNER_M: f32 = 350.0;
/// Até tantos metros antes da travagem se pode começar a dizê-lo: mais perto já não há tempo.
pub const BEFORE_CORNER_MIN_M: f32 = 100.0;

/// Quantas vezes se diz "trava mais tarde" numa curva sem a diferença baixar: à terceira, o piloto
/// não pode ou não quer, e a frase só tirava o lugar a outro conselho.
const LATER_TRIES: u8 = 2;
/// Quanto (m) tem de baixar para contar como melhoria.
const LATER_GAIN_M: f32 = 5.0;

/// O carro está em `d` (m, numa volta de `len` metros): já é tarde para começar a dizer o
/// conselho de uma curva que se trava em `brake_m` (perto demais, ou já passou).
pub fn too_late_for(brake_m: f32, d: f32, len: f32) -> bool {
    if !(d.is_finite() && len.is_finite() && len > 0.0) {
        return false;
    }
    // Uma curva logo a seguir à meta diz-se no fim da volta anterior.
    let ahead = (brake_m - d).rem_euclid(len);
    !(BEFORE_CORNER_MIN_M..=BEFORE_CORNER_M + 50.0).contains(&ahead)
}

/// Condições da pista. Cada uma tem a sua volta de referência: nunca se compara uma volta à
/// chuva com uma volta em seco.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Condition {
    /// Seco com a pista a 35 °C ou mais.
    DryHot,
    #[default]
    Dry,
    LightRain,
    HeavyRain,
}

/// Temperatura da pista (°C) a partir da qual o seco conta como "quente".
/// ⚠️ Valor inicial por confirmar com dados reais do jogo.
pub const HOT_TRACK_C: i8 = 35;

impl Condition {
    /// A partir do tempo do F1 25 (0 limpo, 1 pouco nublado, 2 nublado, 3 chuva fraca,
    /// 4 chuva forte, 5 tempestade) e da temperatura da pista.
    pub fn from_f1(weather: u8, track_temp_c: i8) -> Self {
        match weather {
            3 => Condition::LightRain,
            4 | 5 => Condition::HeavyRain,
            _ if track_temp_c >= HOT_TRACK_C => Condition::DryHot,
            _ => Condition::Dry,
        }
    }

    pub fn is_wet(self) -> bool {
        matches!(self, Condition::LightRain | Condition::HeavyRain)
    }
}

/// Uma mensagem pronta para o árbitro (passo 6) pôr na fila do rádio.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub corner: u8,
    pub topic: Topic,
    pub loss_ms: f32,
    pub text: String,
    /// Para dizer antes da curva: onde ela se trava (m na volta). Mais tarde já não serve
    /// ([`too_late_for`]).
    pub before_m: Option<f32>,
    /// É "trava mais tarde": a diferença medida (m), que a frase corta. Não se diz com um carro
    /// logo à frente, e conta para não insistir ([`LiveCoach::later_said`]).
    pub later_m: Option<f32>,
}

#[derive(Debug, Default)]
pub struct LiveCoach {
    condition: Condition,
    reference: Option<Lap>,
    corners: Vec<Corner>,
    /// Todas as travagens da referência, também as que ficaram sem número oficial: em nenhuma
    /// delas se fala. Uma referência nova não as estraga (ver [`crate::zones`]).
    zones: Zones,
    /// Curvas oficiais da pista (vazio: numeração da app, pela ordem das travagens).
    official: Vec<OfficialCorner>,
    /// Zonas já numeradas nesta sessão com números oficiais: uma zona não muda de número.
    numbered: Vec<Corner>,
    /// Referências das outras condições, guardadas para quando o tempo voltar.
    others: BTreeMap<Condition, (Lap, Vec<Corner>, Zones)>,
    /// Próxima curva a avaliar na volta em curso.
    next: usize,
    /// Conselhos guardados para dizer antes da curva, na volta seguinte.
    pending_before: Vec<CornerAdvice>,
    /// Conselhos "antes da curva" já ditos nesta volta (por índice de curva).
    said_before: Vec<bool>,
    calls_this_lap: usize,
    /// Até onde (m) se andou devagar de propósito nesta volta ([`Self::not_racing`]).
    slow_until: f32,
    /// Até onde (m) se foi logo atrás de outro carro nesta volta ([`Self::close_behind`]).
    close_until: Option<f32>,
    /// As curvas desta volta que se travaram assim.
    followed: Vec<u8>,
    /// O carro de agora comparado com o da volta de referência ([`Self::set_car`]).
    car: CarChange,
    /// "Trava mais tarde" já ditos em cada curva: (vezes sem melhorar, diferença em m).
    later: BTreeMap<u8, (u8, f32)>,
    recorded: Recorded,
}

impl LiveCoach {
    pub fn new() -> Self {
        Self::default()
    }

    /// As frases que a voz tem gravadas: só dessas se fazem conselhos.
    pub fn set_recorded(&mut self, recorded: Recorded) {
        self.recorded = recorded;
    }

    pub fn condition(&self) -> Condition {
        self.condition
    }

    /// As condições mudaram (ex.: começou a chover): troca para a referência dessa condição.
    /// Devolve `true` se mudou; sem referência para a nova condição, fica sem conselhos de
    /// curva até haver uma volta boa nessas condições.
    pub fn set_condition(&mut self, c: Condition) -> bool {
        if c == self.condition {
            return false;
        }
        if let Some(r) = self.reference.take() {
            let (corners, zones) = (
                std::mem::take(&mut self.corners),
                std::mem::take(&mut self.zones),
            );
            self.others.insert(self.condition, (r, corners, zones));
        }
        self.condition = c;
        self.later.clear();
        match self.others.remove(&c) {
            Some((r, corners, zones)) => {
                self.reference = Some(r);
                (self.corners, self.zones) = (corners, zones);
            }
            None => {
                self.corners.clear();
                self.zones.clear();
            }
        }
        self.next = 0;
        self.pending_before.clear();
        self.said_before = vec![false; self.corners.len()];
        true
    }

    pub fn reference(&self) -> Option<&Lap> {
        self.reference.as_ref()
    }

    pub fn corners(&self) -> &[Corner] {
        &self.corners
    }

    /// Todas as travagens da referência, com ou sem número (para saber se o carro está numa
    /// curva; os números são os de [`Self::corners`]).
    pub fn braking_zones(&self) -> &[Corner] {
        self.zones.corners()
    }

    /// A pista tem numeração oficial: daqui em diante as curvas levam esses números. Só
    /// antes de haver referência: a meio da sessão uma curva nunca muda de número.
    pub fn set_official(&mut self, official: Vec<OfficialCorner>) {
        if self.reference.is_none() && self.others.is_empty() && self.numbered.is_empty() {
            self.official = official;
        }
    }

    /// As curvas oficiais da pista, todas (vazio se a numeração for a da app).
    pub fn official(&self) -> &[OfficialCorner] {
        &self.official
    }

    /// A referência de uma condição (a de agora ou outra guardada) e as curvas dela.
    pub fn reference_for(&self, c: Condition) -> Option<(&Lap, &[Corner])> {
        if c == self.condition {
            return self.reference.as_ref().map(|r| (r, &self.corners[..]));
        }
        self.others.get(&c).map(|(r, k, _)| (r, &k[..]))
    }

    /// Um flashback apagou as voltas com número `>= n`: esquece as referências que eram
    /// dessas voltas (nesta condição e nas outras). Devolve as condições que ficaram sem
    /// referência (sem conselhos de curva até haver outra: ver [`Self::set_reference_for`]).
    pub fn forget_laps_from(&mut self, n: u8) -> Vec<Condition> {
        let gone = |l: &Lap| l.number.wrapping_sub(n) < 100;
        let mut forgotten = Vec::new();
        self.others.retain(|c, (r, ..)| {
            if gone(r) {
                forgotten.push(*c);
            }
            !gone(r)
        });
        if !self.reference.as_ref().is_some_and(gone) {
            return forgotten;
        }
        forgotten.push(self.condition);
        self.reference = None;
        self.corners.clear();
        self.zones.clear();
        self.said_before.clear();
        self.pending_before.clear();
        self.next = 0;
        self.calls_this_lap = 0;
        forgotten
    }

    /// Depois de um flashback para `d` metros da volta (às vezes da volta anterior, com as
    /// amostras dela recuperadas): as curvas que já ficaram para trás não voltam a ser
    /// avaliadas, as janelas "antes da curva" já passadas não voltam a falar, e o limite de
    /// conselhos da volta conta os `calls_made` que ficaram (os desfeitos já não contam).
    pub fn resume_at(&mut self, d: f32, calls_made: usize) {
        self.next = self
            .corners
            .iter()
            .position(|c| c.window_m.1 > d)
            .unwrap_or(self.corners.len());
        let len = self.reference.as_ref().map_or(0.0, |r| r.track_length_m);
        self.said_before = self
            .corners
            .iter()
            .map(|c| d >= before_window(c, len).1)
            .collect();
        self.calls_this_lap = calls_made;
    }

    /// Usa esta volta como referência (melhor volta ou volta-alvo).
    pub fn set_reference(&mut self, lap: Lap) -> bool {
        self.install(lap, false)
    }

    /// Como [`Self::set_reference`], para qualquer condição: a de agora ou outra, que fica
    /// guardada para quando o tempo voltar.
    pub fn set_reference_for(&mut self, c: Condition, lap: Lap) -> bool {
        if c == self.condition {
            return self.set_reference(lap);
        }
        if !lap.usable() {
            return false;
        }
        let zones = Zones::default().with_reference(&lap);
        let corners = self.number(zones.corners());
        self.others.insert(c, (lap, corners, zones));
        true
    }

    /// As curvas destas travagens: com os números oficiais (uma zona que já tem número nesta
    /// sessão mantém-no) ou, sem tabela, pela ordem.
    fn number(&mut self, zones: &[Corner]) -> Vec<Corner> {
        if self.official.is_empty() {
            return zones.to_vec();
        }
        let corners = number_corners(&self.official, &self.numbered, zones);
        for c in &corners {
            if !self.numbered.iter().any(|n| n.number == c.number) {
                self.numbered.push(*c);
            }
        }
        corners
    }

    fn install(&mut self, lap: Lap, keep_pending: bool) -> bool {
        if !lap.usable() {
            return false;
        }
        let zones = self.zones.with_reference(&lap);
        self.corners = self.number(zones.corners());
        self.zones = zones;
        self.reference = Some(lap);
        self.later.clear();
        self.said_before = vec![false; self.corners.len()];
        self.next = 0;
        self.calls_this_lap = 0;
        if keep_pending {
            let corners = &self.corners;
            self.pending_before
                .retain(|a| corners.iter().any(|c| c.number == a.corner));
        } else {
            self.pending_before.clear();
        }
        true
    }

    /// Esquece os conselhos guardados para a volta seguinte: com Safety Car anda-se devagar, e
    /// o que se mediu (ou se ia dizer) não é a condução normal do piloto.
    pub fn forget_tips(&mut self) {
        self.pending_before.clear();
    }

    /// A `d` metros da volta não se vai ao ritmo normal (Safety Car, boxes): o que se fizer nas
    /// curvas que já começaram não se compara com a referência. Chama-se antes de
    /// [`Self::on_progress`], enquanto durar.
    pub fn not_racing(&mut self, d: f32) {
        self.slow_until = d;
    }

    /// A `d` metros da volta há um carro logo à frente ([`crate::spotter::close_ahead`]): trava-se
    /// mais cedo de propósito, e nas curvas que se travam assim não se manda travar mais tarde.
    /// Chama-se antes de [`Self::on_progress`], enquanto durar.
    pub fn close_behind(&mut self, d: f32) {
        self.close_until = Some(d);
    }

    /// O carro mudou desde a volta de referência ([`crate::car_health::CarForm::change_since`]):
    /// não se pede ao piloto o que só aquele carro dava. Devolve se ficou pior agora.
    pub fn set_car(&mut self, car: CarChange) -> bool {
        std::mem::replace(&mut self.car, car) < car
    }

    /// O piloto ouviu "trava mais tarde" na curva `corner`, com `by_m` metros de diferença.
    pub fn later_said(&mut self, corner: u8, by_m: f32) {
        let (times, gap) = self.later.entry(corner).or_insert((0, by_m));
        if by_m <= *gap - LATER_GAIN_M {
            (*times, *gap) = (0, by_m);
        }
        *times = times.saturating_add(1);
    }

    /// Saiu das boxes: outros pneus, outro carro. Volta a poder dizer-se o que o piloto não seguia.
    pub fn out_of_pits(&mut self) {
        self.later.clear();
    }

    /// Havia um carro logo à frente quando se travou para esta curva, nesta volta? (Os 100 m antes
    /// da janela são os mesmos onde [`crate::corners::measure_like_samples`] procura a travagem.)
    fn followed_in(&self, c: &Corner) -> bool {
        self.close_until.is_some_and(|m| m >= c.window_m.0 - 100.0)
    }

    /// Já se disse que chegue "trava mais tarde" nesta curva, e a diferença não baixou.
    fn insists(&self, corner: u8, by_m: f32) -> bool {
        self.later
            .get(&corner)
            .is_some_and(|&(times, gap)| times >= LATER_TRIES && by_m > gap - LATER_GAIN_M)
    }

    /// O conselho só com o que é justo pedir ao piloto, ou `None` se não sobra nada. `close`: a
    /// curva travou-se, ou vai travar-se, com um carro logo à frente.
    ///
    /// Travar mais tarde é o conselho perigoso: não se diz se os pneus travam pior do que na volta
    /// de referência. Com o carro partido também não se pede mais velocidade nem mais acelerador.
    fn fair(&self, mut a: CornerAdvice, close: bool) -> Option<CornerAdvice> {
        if a.findings.is_empty() {
            return (self.car != CarChange::Broken).then_some(a);
        }
        let fair = |f: &Finding| match f {
            Finding::BrakesEarly { by_m } => {
                self.car == CarChange::Same && !close && !self.insists(a.corner, *by_m)
            }
            Finding::SlowApex { .. } | Finding::LateThrottle { .. } => {
                self.car != CarChange::Broken
            }
            Finding::BrakesLate { .. } | Finding::Gear { .. } => true,
        };
        let left = a.findings.into_iter().zip(a.messages);
        (a.findings, a.messages) = left.filter(|(f, _)| fair(f)).unzip();
        a.message.clone_from(a.messages.first()?);
        Some(a)
    }

    /// Fechou uma volta feita, em parte, atrás do Safety Car: não ensina nada (nem referência,
    /// nem onde se trava) e não há nada a dizer sobre ela.
    pub fn on_slow_lap(&mut self) {
        self.forget_tips();
        self.followed.clear();
        self.next = 0;
        self.calls_this_lap = 0;
        self.said_before.iter_mut().for_each(|s| *s = false);
    }

    /// Briefing antes de sair: mudança e velocidade de cada curva.
    pub fn briefing(&self) -> Vec<String> {
        self.corners.iter().map(corner_brief).collect()
    }

    /// Fim de volta: atualiza a referência se for a melhor e devolve o resumo da volta
    /// (as curvas onde mais se perdeu), já filtrado pelas preferências. De uma volta com
    /// passagem pelas boxes não se diz nada: há limitador.
    pub fn on_lap_closed(&mut self, lap: &Lap, prefs: &DriverPrefs) -> Vec<Call> {
        let mut followed = std::mem::take(&mut self.followed);
        let left = self.corners.iter().skip(self.next);
        followed.extend(left.filter(|c| self.followed_in(c)).map(|c| c.number));
        // Curvas que ficaram por avaliar durante a volta (ex.: a última antes da meta).
        if prefs.timing == CallTiming::BeforeCorner
            && !lap.pit
            && let Some(r) = &self.reference
        {
            for c in self.corners.iter().skip(self.next) {
                if let Some(a) = advise(lap.samples(), r, c, MIN_LOSS_MS)
                    .and_then(|a| self.fair(a, followed.contains(&c.number)))
                {
                    self.pending_before.retain(|p| p.corner != a.corner);
                    self.pending_before.push(before_phrase(a));
                }
            }
        }
        self.next = 0;
        self.calls_this_lap = 0;
        self.said_before.iter_mut().for_each(|s| *s = false);
        let summary = match &self.reference {
            Some(r) if !lap.pit && (r.number != lap.number || r.time_ms != lap.time_ms) => {
                compare(lap, r, &self.corners, MIN_LOSS_MS)
            }
            _ => Vec::new(),
        };
        let summary: Vec<CornerAdvice> = summary
            .into_iter()
            .filter_map(|a| {
                let close = followed.contains(&a.corner);
                self.fair(a, close)
            })
            .collect();
        if lap.is_complete() && !lap.pit && self.zones.on_lap(lap) {
            // Outra volta confirmou que esta curva agora se faz de outra maneira.
            let zones = std::mem::take(&mut self.zones);
            self.corners = self.number(zones.corners());
            self.zones = zones;
            self.said_before = vec![false; self.corners.len()];
            self.later.clear();
        }
        if self.is_better(lap) {
            self.install(lap.clone(), true);
        }
        summary
            .into_iter()
            .filter_map(|a| to_call(a, prefs, &self.recorded))
            .take(prefs.max_corner_calls_per_lap())
            .collect()
    }

    /// O tempo oficial da última volta chegou já depois de ela fechar com uma estimativa
    /// ([`Self::on_lap_closed`]). Se ela era a referência, fica com o tempo certo; senão passa a
    /// sê-lo, se for a melhor. Devolve se a referência passou a ser outra (quem chama retoma a
    /// volta em curso com [`Self::resume_at`]).
    pub fn on_lap_completed(&mut self, lap: &Lap) -> bool {
        if let Some(r) = self
            .reference
            .as_mut()
            .filter(|r| r.number == lap.number && r.time_estimated)
        {
            *r = lap.clone();
            return false;
        }
        self.is_better(lap) && self.install(lap.clone(), true)
    }

    /// Melhor do que a referência de agora? Um tempo estimado só serve de referência enquanto
    /// não houver um oficial.
    fn is_better(&self, lap: &Lap) -> bool {
        lap.usable()
            && self
                .reference
                .as_ref()
                .is_none_or(|r| (lap.time_estimated, lap.time_ms) < (r.time_estimated, r.time_ms))
    }

    /// Durante a volta, com as amostras até agora. Devolve o que dizer neste momento.
    pub fn on_progress(&mut self, samples: &[Sample], prefs: &DriverPrefs) -> Vec<Call> {
        let (Some(reference), Some(now)) = (&self.reference, samples.last()) else {
            return Vec::new();
        };
        let d = now.distance_m;
        // Volta nova, ou um flashback para antes disso.
        if d < self.slow_until {
            self.slow_until = 0.0;
        }
        self.close_until = self.close_until.filter(|&m| m <= d);
        // Flashback: volta para trás nas curvas já avaliadas.
        while self.next > 0
            && self
                .corners
                .get(self.next - 1)
                .is_some_and(|c| d < c.window_m.1)
        {
            self.next -= 1;
        }
        self.next = self.next.min(self.corners.len());
        let len = reference.track_length_m;
        let mut out = Vec::new();

        // Antes da curva: o que ficou guardado da volta anterior.
        if prefs.timing == CallTiming::BeforeCorner {
            for (i, c) in self.corners.iter().enumerate() {
                let (from, to) = before_window(c, len);
                if self.said_before.get(i).copied().unwrap_or(true) || !(from..to).contains(&d) {
                    continue;
                }
                self.said_before[i] = true;
                if let Some(pos) = self
                    .pending_before
                    .iter()
                    .position(|a| a.corner == c.number)
                {
                    let a = self.pending_before.remove(pos);
                    if self.calls_this_lap < prefs.max_corner_calls_per_lap()
                        && let Some(a) = self.fair(a, self.close_until == Some(d))
                        && let Some(call) = to_call(a, prefs, &self.recorded)
                    {
                        self.calls_this_lap += 1;
                        out.push(Call {
                            before_m: Some(c.brake_m),
                            ..call
                        });
                    }
                }
            }
        }

        // À saída da curva: avalia cada curva que acabou de passar.
        while let Some(c) = self.corners.get(self.next) {
            if d < c.window_m.1 {
                break;
            }
            self.next += 1;
            if c.window_m.0 < self.slow_until {
                continue;
            }
            let close = self.followed_in(c);
            self.followed.retain(|n| *n != c.number);
            if close {
                self.followed.push(c.number);
            }
            let Some(a) =
                advise(samples, reference, c, MIN_LOSS_MS).and_then(|a| self.fair(a, close))
            else {
                continue;
            };
            match prefs.timing {
                CallTiming::AfterCorner => {
                    if self.calls_this_lap < prefs.max_corner_calls_per_lap()
                        && let Some(call) = to_call(a, prefs, &self.recorded)
                    {
                        self.calls_this_lap += 1;
                        out.push(call);
                    }
                }
                CallTiming::BeforeCorner => {
                    self.pending_before.retain(|p| p.corner != a.corner);
                    self.pending_before.push(before_phrase(a));
                }
            }
        }
        out
    }
}

/// Onde dizer o aviso "antes da curva" (m na volta). Para curvas logo a seguir à meta,
/// o aviso é dito no fim da volta anterior.
fn before_window(c: &Corner, len: f32) -> (f32, f32) {
    let from = c.brake_m - BEFORE_CORNER_M;
    let to = c.brake_m - BEFORE_CORNER_MIN_M;
    if to >= 50.0 {
        (from.max(0.0), to)
    } else {
        (len + from, len)
    }
}

/// Tema de um problema.
fn topic_of(f: Option<&Finding>) -> Topic {
    match f {
        Some(Finding::BrakesEarly { .. }) | Some(Finding::BrakesLate { .. }) => Topic::Braking,
        Some(Finding::SlowApex { .. }) => Topic::CornerSpeed,
        Some(Finding::LateThrottle { .. }) => Topic::Throttle,
        Some(Finding::Gear { .. }) => Topic::Gears,
        None => Topic::CornerSpeed,
    }
}

/// O primeiro problema da curva que o modo de condução quer, cujo tema o piloto não silenciou e
/// cuja frase está gravada.
fn to_call(a: CornerAdvice, prefs: &DriverPrefs, recorded: &Recorded) -> Option<Call> {
    if a.loss_ms < prefs.mode.min_loss_ms() {
        return None;
    }
    if a.findings.is_empty() {
        let topic = topic_of(None);
        return (!prefs.is_muted(topic) && recorded.has(&a.message)).then_some(Call {
            corner: a.corner,
            topic,
            loss_ms: a.loss_ms,
            text: a.message,
            before_m: None,
            later_m: None,
        });
    }
    let (f, text) = a.findings.iter().zip(a.messages).find(|(f, text)| {
        prefs.mode.wants(f) && !prefs.is_muted(topic_of(Some(f))) && recorded.has(text)
    })?;
    Some(Call {
        corner: a.corner,
        topic: topic_of(Some(f)),
        loss_ms: a.loss_ms,
        text,
        before_m: None,
        later_m: match f {
            Finding::BrakesEarly { by_m } => Some(*by_m),
            _ => None,
        },
    })
}

/// "Curva 1: trava…" passa a "A seguir, curva 1: trava…" para ser dito antes de lá chegar.
pub(crate) fn before_phrase(mut a: CornerAdvice) -> CornerAdvice {
    let prefix = format!("Curva {}: ", a.corner);
    let n = a.corner;
    let convert = |m: &str| match m.strip_prefix(&prefix) {
        Some(rest) => format!("A seguir, curva {n}: {rest}"),
        None => m.to_string(),
    };
    a.message = convert(&a.message);
    a.messages = a.messages.iter().map(|m| convert(m)).collect();
    a
}

#[cfg(test)]
mod tests;
