//! Treinador ao vivo: avalia cada curva durante a volta e decide quando falar,
//! conforme as preferências do piloto (à saída da curva ou antes dela na volta seguinte).

use drivingai_core::{Lap, Sample};

use crate::budget::{Theme, limit};
use crate::car_health::CarChange;
use crate::corners::{
    Corner, CornerAdvice, Finding, advise, compare, corner_brief, detect_corners, renumber_like,
};
use crate::official::{OfficialCorner, number_corners};
use crate::orders::Orders;
use crate::prefs::{CallTiming, DriverPrefs, DrivingMode, Topic};
use crate::speech::Recorded;
use crate::zones::{Zones, same_place};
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
/// Com outros pneus (outro composto, ou mais gastos) só se manda travar mais tarde a partir desta
/// diferença (m): os pneus explicam uma dúzia de metros, e a frase pede no máximo 15. ⚠️ Primeira
/// estimativa (menos 10 % de aderência são 6 a 12 m), por confirmar com dados do jogo.
const OTHER_TYRES_LATER_M: f32 = 30.0;
/// Com um carro logo à frente é ele que dita a velocidade no meio da curva: só se fala dela a partir
/// desta diferença (km/h). ⚠️ Primeira estimativa, por confirmar com dados do jogo: com 10, quem
/// andava colado várias voltas quase não ouvia nada sobre curvas.
const CLOSE_SLOW_KMH: f32 = 7.0;
/// Voltas inteiras até a pista deixar de mudar, depois de começar ou de parar de chover, ou de se
/// trocar pneus de chuva por pneus de seco. O jogo não diz se ela está molhada. ⚠️ Primeira
/// estimativa, por confirmar com dados do jogo.
const SETTLE_LAPS: u8 = 3;
/// Tantos km/h acima da referência no mesmo sítio (Overtake, boost, reboque) e chega-se à travagem
/// antes do tempo dela.
pub const HURRIED_KMH: f32 = 5.0;
/// Uma curva guarda mais um sítio quando o ponto mais lento fica a mais disto (m) dos que já tem.
/// Bem menos do que os 50 m a que se reconhece um sítio: a parte de uma chicane entre dois deles
/// não pode levar outro número.
const PLACE_STEP_M: f32 = 25.0;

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

    /// A pista agarra o mesmo? Seco quente e seco fresco, sim; seco e chuva, ou chuva fraca e chuva
    /// forte, não.
    pub fn same_grip(self, other: Self) -> bool {
        self == other || !self.is_wet() && !other.is_wet()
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

/// O que se passou nas curvas de uma volta que muda o que é justo dizer delas. As curvas guardam-se
/// pelo número, que é o mesmo em toda a sessão (o ponto mais lento pode saltar com a referência).
#[derive(Debug, Clone, Default)]
struct LapNotes {
    /// Travadas com outro carro logo à frente ou ao lado ([`LiveCoach::close_behind`]).
    followed: Vec<u8>,
    /// Feitas devagar por obrigação ([`LiveCoach::not_racing`]): não se julgam.
    skipped: Vec<u8>,
    /// A pista ainda estava a mudar com a chuva.
    settling: bool,
    /// E a volta não ficou perto da referência: não mede as outras.
    changing: bool,
}

fn marked(list: &[u8], c: &Corner) -> bool {
    list.contains(&c.number)
}

fn mark(list: &mut Vec<u8>, c: &Corner, on: bool) {
    list.retain(|n| *n != c.number);
    if on {
        list.push(c.number);
    }
}

/// Se a volta de referência começa a menos disto da velocidade com que acaba, foi uma partida parada (ou
/// lançada devagar): da meta à primeira travagem, o tempo dela não é o de quem lá passa a fundo.
const STANDING: f32 = 0.9;

/// Voltas do piloto de que se guardam as curvas, para saber onde ele trava.
const OWN_LAPS: usize = 3;

/// O tempo ao longo da volta de referência, pronto a consultar em cada pacote: refaz-se só quando muda a
/// referência ou as travagens ([`LiveCoach::retime`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Timing {
    /// Numa partida parada, a primeira travagem depois da meta (m) e o tempo (ms) até lá à velocidade
    /// máxima da volta: o que falta nunca é menos do que isso.
    launched: Option<(f32, f32)>,
    /// A volta inteira (ms), com essa correção.
    lap_ms: f32,
    /// Onde começa (m) a reta mais comprida, e metade do tempo (ms) que ela demora.
    longest: Option<(f32, u32)>,
}

impl Timing {
    fn of(r: &Lap, zones: &[Corner]) -> Self {
        let mut t = Self {
            launched: standing_start(r, zones),
            lap_ms: r.time_ms as f32,
            longest: None,
        };
        if let Some((m, ms)) = t.launched {
            t.lap_ms += ms - r.time_at(m).unwrap_or(ms);
        }
        t.longest = zones
            .iter()
            .map(|c| (c.throttle_m + 1.0).rem_euclid(r.track_length_m))
            .filter(|&from| !crate::in_corner(zones, from))
            .filter_map(|from| Some((from, t.next_brake_ms(r, zones, from)?)))
            .max_by_key(|&(_, ms)| ms)
            .map(|(from, ms)| (from, ms / 2));
        t
    }

    /// Tempo (ms) da meta até `d`.
    fn clock(&self, r: &Lap, d: f32) -> Option<f32> {
        let t = r.time_at(d)?;
        Some(match self.launched {
            Some((m, ms)) if d <= m => ms * d / m,
            Some((m, ms)) => t - r.time_at(m)? + ms,
            None => t,
        })
    }

    fn until(&self, r: &Lap, d: f32, to_m: f32) -> Option<u32> {
        let len = r.track_length_m;
        if !(d.is_finite() && to_m.is_finite() && len.is_finite() && len > 0.0) {
            return None;
        }
        let (d, to_m) = (d.rem_euclid(len), to_m.rem_euclid(len));
        let ahead = self.clock(r, to_m)? - self.clock(r, d)?;
        let ms = if to_m < d { ahead + self.lap_ms } else { ahead };
        ms.is_finite().then(|| ms.max(0.0) as u32)
    }

    /// Mede-se só a travagem que vem a seguir.
    fn next_brake_ms(&self, r: &Lap, zones: &[Corner], d: f32) -> Option<u32> {
        let ahead = |c: &Corner| (c.brake_m - d).rem_euclid(r.track_length_m);
        let next = zones.iter().min_by(|a, b| ahead(a).total_cmp(&ahead(b)))?;
        self.until(r, d, next.brake_m)
    }
}

/// A volta `r` começou parada (ou devagar)? Ver [`Timing::launched`].
fn standing_start(r: &Lap, zones: &[Corner]) -> Option<(f32, f32)> {
    let (first, last) = (r.samples().first()?, r.samples().last()?);
    if first.speed_kmh >= last.speed_kmh * STANDING {
        return None;
    }
    let brake_m = zones.iter().map(|c| c.brake_m).min_by(f32::total_cmp)?;
    let top = r.samples().iter().map(|s| s.speed_kmh).fold(0.0, f32::max) / 3.6;
    let ms = brake_m / top * 1_000.0;
    (brake_m > 0.0 && ms.is_finite()).then_some((brake_m, ms))
}

#[derive(Debug, Default)]
pub struct LiveCoach {
    condition: Condition,
    reference: Option<Lap>,
    corners: Vec<Corner>,
    /// Todas as travagens da referência, também as que ficaram sem número oficial: em nenhuma
    /// delas se fala. Uma referência nova não as estraga (ver [`crate::zones`]).
    zones: Zones,
    timing: Timing,
    /// Curvas oficiais da pista (vazio: numeração da app, pela ordem das travagens).
    official: Vec<OfficialCorner>,
    /// Os sítios que já tiveram número nesta sessão, pela ordem em que o tiveram: um sítio não muda
    /// de número. Uma zona em que o ponto mais lento saltou está cá mais de uma vez.
    numbered: Vec<Corner>,
    /// Referências das outras condições, guardadas para quando o tempo voltar.
    others: BTreeMap<Condition, (Lap, Vec<Corner>, Zones)>,
    /// A última condição em que houve referência, antes desta.
    before: Option<Condition>,
    /// As curvas que o piloto fez nas últimas [`OWN_LAPS`] voltas: (número da volta, curvas).
    own: Vec<(u8, Vec<Corner>)>,
    /// Onde se cala o que pode esperar ([`Self::quiet_zones`]), e o tempo entre essas travagens.
    quiet: Vec<Corner>,
    quiet_timing: Timing,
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
    /// As curvas desta volta que se fizeram assim, e as das voltas que já fecharam: um flashback
    /// pode reabrir uma, e o resumo do fim fala delas.
    notes: LapNotes,
    closed: BTreeMap<u8, LapNotes>,
    /// Voltas por fechar até a pista deixar de mudar com a chuva ([`Self::track_changed`]).
    settling: u8,
    /// Pediu-se ao piloto para poupar estes pneus ([`Self::save_tyres`]).
    saving_tyres: bool,
    /// O carro de agora comparado com o da volta de referência ([`Self::set_car`]).
    car: CarChange,
    /// "Trava mais tarde" já ditos em cada curva: (vezes sem melhorar, diferença em m).
    later: BTreeMap<u8, (u8, f32)>,
    /// Em corrida, o que já se mandou fazer e ainda vale ([`Self::set_race`]).
    race: Option<Orders>,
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
            self.before = Some(self.condition);
        }
        if !c.same_grip(self.condition) {
            self.later.clear();
        }
        self.condition = c;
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
        self.retime();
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

    /// Onde se cala o que pode esperar: as travagens da referência, a começar onde o piloto trava mais
    /// cedo, e as curvas que ele faz e ela não tem. Sem referência nesta condição, as da condição de antes.
    /// Não servem para medir nem para aconselhar.
    pub fn quiet_zones(&self) -> &[Corner] {
        &self.quiet
    }

    /// A volta com que se mede o tempo até essas travagens: a referência, ou a da condição de antes
    /// enquanto não houver uma nesta.
    fn clock(&self) -> Option<&Lap> {
        let before = || Some(&self.others.get(&self.before?)?.0);
        self.reference.as_ref().or_else(before)
    }

    /// Mudou a referência ou as travagens dela.
    fn retime(&mut self) {
        let r = self.reference.as_ref();
        self.timing = r.map_or_else(Timing::default, |r| Timing::of(r, self.zones.corners()));
        self.requiet();
    }

    /// Mudou a referência, ou o que o piloto faz.
    fn requiet(&mut self) {
        let old = self.before.and_then(|c| self.others.get(&c));
        let zones = match (&self.reference, old) {
            (None, Some((_, _, zones))) => zones,
            _ => &self.zones,
        };
        let mut quiet = zones.corners().to_vec();
        for own in self.own.iter().flat_map(|l| &l.1) {
            // A mesma curva: da travagem ao acelerador a fundo, os dois troços tocam-se.
            let same = |z: &&mut Corner| own.brake_m <= z.throttle_m && z.brake_m <= own.throttle_m;
            match quiet.iter_mut().find(same) {
                Some(z) => z.brake_m = z.brake_m.min(own.brake_m),
                None => quiet.push(*own),
            }
        }
        let r = self.clock();
        self.quiet_timing = r.map_or_else(Timing::default, |r| Timing::of(r, &quiet));
        self.quiet = quiet;
    }

    /// Quanto demora (ms), na volta de referência, a ir de `d` até `to_m` (metros na volta). Dá a
    /// volta à meta se for preciso. `None` sem referência ou com uma distância que não é um número.
    ///
    /// Mede-se na referência e não com a velocidade do momento: a meio de uma reta o carro ainda
    /// acelera. Se ela começou parada (a volta 1 de uma corrida), a reta da meta conta-se com o carro
    /// já lançado.
    pub fn ms_until(&self, d: f32, to_m: f32) -> Option<u32> {
        self.timing.until(self.reference.as_ref()?, d, to_m)
    }

    /// Quanto tempo (ms) há para falar antes de o piloto travar: 0 se já vai numa curva
    /// ([`Self::quiet_zones`]). `None` se ainda não houve nenhuma volta com que o medir.
    pub fn free_ms(&self, d: f32) -> Option<u32> {
        let r = self.clock()?;
        if crate::in_corner(&self.quiet, d) {
            return Some(0);
        }
        self.quiet_timing.next_brake_ms(r, &self.quiet, d)
    }

    /// Quanto falta (ms) para a próxima travagem ([`Self::braking_zones`]).
    pub fn ms_to_next_brake(&self, d: f32) -> Option<u32> {
        let r = self.reference.as_ref()?;
        self.timing.next_brake_ms(r, self.braking_zones(), d)
    }

    /// `d` está na primeira metade da reta mais comprida da volta (em tempo, da aceleração a fundo à
    /// travagem seguinte)? É o melhor sítio para uma frase que não cabe em mais nenhum.
    pub fn on_longest_straight(&self, d: f32) -> bool {
        let t = &self.quiet_timing;
        self.clock()
            .zip(t.longest)
            .is_some_and(|(r, (from, half))| t.until(r, from, d).is_some_and(|since| since <= half))
    }

    /// A `d` metros, a `speed_kmh`: pode-se chegar à travagem mais cedo do que diz a referência? Vai
    /// mais depressa do que nela, o carro já não é o mesmo (outros pneus), ou a referência ainda é a da
    /// pista de antes ([`Self::set_condition`]).
    pub fn hurried(&self, d: f32, speed_kmh: f32) -> bool {
        let Some(r) = &self.reference else {
            return self.clock().is_some();
        };
        let faster = r
            .sample_near(d)
            .is_some_and(|s| speed_kmh >= s.speed_kmh + HURRIED_KMH);
        faster || self.car != CarChange::Same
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
        // A volta `n` já tinha fechado e volta a estar em curso.
        if let Some(notes) = self.closed.remove(&n) {
            self.notes = notes;
        }
        self.closed.retain(|l, _| l.wrapping_sub(n) >= 100);
        self.own.retain(|(l, _)| l.wrapping_sub(n) >= 100);
        let mut forgotten = Vec::new();
        self.others.retain(|c, (r, ..)| {
            if gone(r) {
                forgotten.push(*c);
            }
            !gone(r)
        });
        if !self.reference.as_ref().is_some_and(gone) {
            self.requiet();
            return forgotten;
        }
        forgotten.push(self.condition);
        self.reference = None;
        self.corners.clear();
        self.zones.clear();
        self.retime();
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

    /// Já se sabe que números levam as curvas: a pista tem tabela, ou alguma já teve número.
    pub fn has_numbers(&self) -> bool {
        !self.official.is_empty() || !self.numbered.is_empty()
    }

    /// As curvas destas travagens com o número da sessão, que fica guardado: o que já tiveram ou,
    /// se são novas, o oficial. Sem tabela, a primeira referência numera-as pela ordem e as que
    /// só aparecem depois ficam sem número.
    pub fn number(&mut self, zones: &[Corner]) -> Vec<Corner> {
        let corners = number_corners(&self.official, &self.numbered, zones);
        for c in &corners {
            let mut same = self.numbered.iter().filter(|n| n.number == c.number);
            if !same.any(|n| (n.apex_m - c.apex_m).abs() <= PLACE_STEP_M) {
                self.numbered.push(*c);
            }
        }
        corners
    }

    /// As curvas destas travagens que já têm número nesta sessão.
    pub fn numbered(&self, zones: &[Corner]) -> Vec<Corner> {
        renumber_like(&self.official, &self.numbered, zones)
    }

    /// Passa a ter estas zonas. Um conselho guardado só vale para a mesma travagem: se a curva
    /// (com o mesmo número) agora se trava noutro sítio, "trava mais tarde" já não é para ali.
    fn set_zones(&mut self, zones: Zones) {
        let corners = self.number(zones.corners());
        let before = std::mem::replace(&mut self.corners, corners);
        self.zones = zones;
        let find = |k: &[Corner], n: u8| k.iter().find(|c| c.number == n).copied();
        self.pending_before.retain(|a| {
            let (old, new) = (find(&before, a.corner), find(&self.corners, a.corner));
            old.zip(new).is_some_and(|(x, y)| same_place(&x, &y))
        });
        self.later.clear();
        self.said_before = vec![false; self.corners.len()];
    }

    fn install(&mut self, lap: Lap, keep_pending: bool) -> bool {
        if !lap.usable() {
            return false;
        }
        if !keep_pending {
            self.pending_before.clear();
        }
        self.set_zones(self.zones.with_reference(&lap));
        self.reference = Some(lap);
        self.retime();
        self.next = 0;
        self.calls_this_lap = 0;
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

    /// A `d` metros da volta há um carro logo à frente ([`crate::spotter::close_ahead`]) ou ao
    /// lado: trava-se mais cedo de propósito, e nas curvas que se travam assim não se manda travar
    /// mais tarde. Chama-se antes de [`Self::on_progress`], enquanto durar.
    pub fn close_behind(&mut self, d: f32) {
        self.close_until = Some(d);
    }

    /// O carro mudou desde a volta de referência ([`crate::car_health::CarForm::change_since`]):
    /// não se pede ao piloto o que só aquele carro dava. Devolve se ficou pior agora.
    pub fn set_car(&mut self, car: CarChange) -> bool {
        std::mem::replace(&mut self.car, car) < car
    }

    /// Em corrida (`Some`), quem conta os conselhos de cada volta é o orçamento
    /// ([`crate::budget`]), pelo que se ouve, e nenhum conselho vai contra as ordens em vigor. Fora
    /// dela (`None`) vale o máximo por volta das preferências.
    pub fn set_race(&mut self, orders: Option<&Orders>) {
        if self.race.as_ref() != orders {
            self.race = orders.cloned();
        }
    }

    /// Ainda se pode entregar um conselho nesta volta?
    fn room(&self, prefs: &DriverPrefs) -> bool {
        self.race.is_some() || self.calls_this_lap < prefs.max_corner_calls_per_lap()
    }

    fn call(&self, a: CornerAdvice, prefs: &DriverPrefs) -> Option<Call> {
        let none = Orders::default();
        to_call(
            a,
            prefs,
            self.race.as_ref().unwrap_or(&none),
            &self.recorded,
        )
    }

    /// O piloto ouviu "trava mais tarde" na curva `corner`, com `by_m` metros de diferença.
    pub fn later_said(&mut self, corner: u8, by_m: f32) {
        let (times, gap) = self.later.entry(corner).or_insert((0, by_m));
        if by_m <= *gap - LATER_GAIN_M {
            (*times, *gap) = (0, by_m);
        }
        *times = times.saturating_add(1);
    }

    /// Saiu das boxes: outros pneus, outro carro. Volta a poder dizer-se o que o piloto não seguia,
    /// e o que gasta os pneus.
    pub fn out_of_pits(&mut self) {
        self.later.clear();
        self.saving_tyres = false;
    }

    /// O piloto ouviu "poupa os pneus": com estes, já não se lhe pede o que os gasta (travar mais
    /// tarde, acelerar mais cedo).
    pub fn save_tyres(&mut self) {
        self.saving_tyres = true;
    }

    /// Começou ou parou de chover a meio desta volta: a pista vai molhando ou secando, e durante
    /// [`SETTLE_LAPS`] voltas nenhuma mede bem as outras. Acaba mais cedo se houver uma perto da
    /// referência.
    pub fn track_changed(&mut self) {
        // Mais a volta que está a meio.
        self.settling = SETTLE_LAPS + 1;
        self.pending_before.clear();
    }

    /// Saiu das boxes com pneus de seco em vez dos de chuva: pode já não chover há voltas, mas a
    /// pista ainda está a secar. Como [`Self::track_changed`], a contar com a volta de saída.
    pub fn track_drying(&mut self) {
        self.settling = self.settling.max(SETTLE_LAPS);
    }

    /// Na volta `n`, que já fechou, a pista ainda estava a mudar com a chuva: não mede as outras.
    pub fn changing_in(&self, n: u8) -> bool {
        self.closed.get(&n).is_some_and(|l| l.changing)
    }

    /// Um flashback voltou para antes de a pista mudar.
    pub fn track_settled(&mut self) {
        self.settling = 0;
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

    /// O conselho só com o que é justo pedir ao piloto agora, ou `None` se não sobra nada. `close`: a
    /// curva travou-se, ou vai travar-se, com um carro logo à frente ou ao lado.
    pub(crate) fn fair(&self, a: CornerAdvice, close: bool) -> Option<CornerAdvice> {
        // Com a pista a mudar, a referência é de outra pista: como um carro que já não faz o mesmo.
        let car = if self.settling > 0 {
            CarChange::Broken
        } else {
            self.car
        };
        let corner = a.corner;
        fair_with(a, car, close, |f| {
            let insists = matches!(f, Finding::BrakesEarly { by_m } if self.insists(corner, *by_m));
            !insists && (!self.saving_tyres || DrivingMode::SaveTyres.wants(f))
        })
    }

    /// O mesmo para uma curva de uma volta que já fechou (a volta `n`, com o carro comparado com o
    /// da melhor volta): para o resumo do fim da sessão.
    pub fn fair_in_lap(
        &self,
        n: u8,
        c: &Corner,
        car: CarChange,
        a: CornerAdvice,
    ) -> Option<CornerAdvice> {
        let Some(notes) = self.closed.get(&n) else {
            return fair_with(a, car, false, |_| true);
        };
        if marked(&notes.skipped, c) {
            return None;
        }
        let car = if notes.settling {
            CarChange::Broken
        } else {
            car
        };
        fair_with(a, car, marked(&notes.followed, c), |_| true)
    }

    /// Fechou uma volta feita, em parte, atrás do Safety Car, ou com a pista a mudar a meio dela:
    /// não ensina nada (nem referência, nem onde se trava) e não há nada a dizer sobre ela.
    pub fn on_slow_lap(&mut self) {
        self.forget_tips();
        self.notes = LapNotes::default();
        self.settling = self.settling.saturating_sub(1);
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
        let mut notes = std::mem::take(&mut self.notes);
        notes.settling = self.settling > 0;
        for c in self.corners.iter().skip(self.next) {
            // Só se junta: se a volta demorou a fechar, a contagem já é da seguinte, e as marcas
            // destas curvas já estão feitas.
            if self.followed_in(c) {
                notes.followed.push(c.number);
            }
            if c.window_m.0 < self.slow_until {
                notes.skipped.push(c.number);
            }
        }
        // Curvas que ficaram por avaliar durante a volta (ex.: a última antes da meta).
        if prefs.timing == CallTiming::BeforeCorner
            && !lap.pit
            && let Some(r) = &self.reference
        {
            for c in self.corners.iter().skip(self.next) {
                if marked(&notes.skipped, c) {
                    continue;
                }
                if let Some(a) = advise(lap.samples(), r, c, MIN_LOSS_MS)
                    .and_then(|a| self.fair(a, marked(&notes.followed, c)))
                {
                    self.pending_before.retain(|p| p.corner != a.corner);
                    self.pending_before.push(before_phrase(a));
                }
            }
        }
        self.next = 0;
        let said = std::mem::take(&mut self.calls_this_lap) > 0;
        self.said_before.iter_mut().for_each(|s| *s = false);
        let summary = match &self.reference {
            Some(r) if !lap.pit && (r.number != lap.number || r.time_ms != lap.time_ms) => {
                compare(lap, r, &self.corners, MIN_LOSS_MS)
            }
            _ => Vec::new(),
        };
        let mut summary: Vec<CornerAdvice> = summary
            .into_iter()
            .filter_map(|a| {
                let c = self.corners.iter().find(|c| c.number == a.corner)?;
                if marked(&notes.skipped, c) {
                    return None;
                }
                self.fair(a, marked(&notes.followed, c))
            })
            .collect();
        if prefs.mode.is_busy() {
            // "Perdes tempo aqui" não diz o que fazer: só se mais nada saiu nesta volta.
            summary.retain(|a| !(said && a.findings.is_empty()));
            summary.sort_by_key(|a| a.findings.is_empty());
        }
        let near =
            |r: &Lap| lap.usable() && lap.time_ms <= r.time_ms.saturating_add(r.time_ms / 100);
        self.settling = if self.reference.as_ref().is_some_and(near) {
            0
        } else {
            notes.changing = notes.settling;
            self.settling.saturating_sub(1)
        };
        self.closed.insert(lap.number, notes);
        if lap.is_complete() && !lap.pit {
            self.own.retain(|(n, _)| *n != lap.number);
            self.own.push((lap.number, detect_corners(lap)));
            let old = self.own.len().saturating_sub(OWN_LAPS);
            self.own.drain(..old);
        }
        if lap.is_complete() && !lap.pit && self.zones.on_lap(lap) {
            // Outra volta confirmou que esta curva agora se faz de outra maneira.
            let zones = std::mem::take(&mut self.zones);
            self.set_zones(zones);
            self.retime();
        }
        if !(self.is_better(lap) && self.install(lap.clone(), true)) {
            self.requiet();
        }
        let max = match self.race {
            Some(_) => limit(prefs.detail, Theme::Corner).into(),
            None => prefs.max_corner_calls_per_lap(),
        };
        summary
            .into_iter()
            .filter_map(|a| self.call(a, prefs))
            .take(max)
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
            self.retime();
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
                    // A vez da volta é para um problema concreto, se o houver mais à frente.
                    let ahead = |p: &CornerAdvice| {
                        let mut left = self.corners.iter().zip(&self.said_before);
                        !p.findings.is_empty() && left.any(|(c, s)| c.number == p.corner && !s)
                    };
                    if prefs.mode.is_busy()
                        && a.findings.is_empty()
                        && self.pending_before.iter().any(ahead)
                    {
                        continue;
                    }
                    if self.room(prefs)
                        && let Some(a) = self.fair(a, self.close_until == Some(d))
                        && let Some(call) = self.call(a, prefs)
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
            let slow = c.window_m.0 < self.slow_until;
            let close = self.followed_in(c);
            mark(&mut self.notes.skipped, c, slow);
            mark(&mut self.notes.followed, c, close);
            if slow {
                continue;
            }
            let Some(a) =
                advise(samples, reference, c, MIN_LOSS_MS).and_then(|a| self.fair(a, close))
            else {
                continue;
            };
            match prefs.timing {
                // "Perdes tempo aqui" não diz o que fazer: em corrida espera pela meta, e só se diz
                // se mais nada saiu nesta volta ([`Self::on_lap_closed`]).
                CallTiming::AfterCorner if prefs.mode.is_busy() && a.findings.is_empty() => {}
                CallTiming::AfterCorner => {
                    if self.room(prefs)
                        && let Some(call) = self.call(a, prefs)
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

/// O conselho só com os problemas que é justo apontar com este carro (`car`, face ao da volta de
/// referência) e que `ok` aceita, ou `None` se não sobra nada. `close`: com um carro logo à frente
/// ou ao lado.
///
/// Travar mais tarde é o conselho perigoso: não se diz com outro carro por perto nem com um carro que
/// trava pior; com outros pneus, só se a diferença for bem maior do que eles explicam. Com o carro
/// partido também não se pede mais velocidade nem mais acelerador.
fn fair_with(
    mut a: CornerAdvice,
    car: CarChange,
    close: bool,
    ok: impl Fn(&Finding) -> bool,
) -> Option<CornerAdvice> {
    if a.findings.is_empty() {
        // O tempo perde-se por causa do carro, deste ou do da frente.
        return (car != CarChange::Broken && !close).then_some(a);
    }
    let fair = |f: &Finding| match f {
        Finding::BrakesEarly { by_m } => {
            let same_car = match car {
                CarChange::Same => true,
                CarChange::Tyres => *by_m >= OTHER_TYRES_LATER_M,
                CarChange::Worse | CarChange::Broken => false,
            };
            same_car && !close
        }
        Finding::SlowApex { by_kmh } => {
            car != CarChange::Broken && (!close || *by_kmh >= CLOSE_SLOW_KMH)
        }
        Finding::LateThrottle { .. } => car != CarChange::Broken,
        Finding::BrakesLate { .. } | Finding::Gear { .. } => true,
    };
    let all = a.findings.into_iter().zip(a.messages);
    let mut left: Vec<_> = all.filter(|(f, _)| ok(f) && fair(f)).collect();
    if close {
        // Atrás de outro carro, é a saída da curva que dá para o passar.
        left.sort_by_key(|(f, _)| matches!(f, Finding::SlowApex { .. } | Finding::Gear { .. }));
    }
    (a.findings, a.messages) = left.into_iter().unzip();
    a.message.clone_from(a.messages.first()?);
    Some(a)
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
pub(crate) fn topic_of(f: Option<&Finding>) -> Topic {
    match f {
        Some(Finding::BrakesEarly { .. }) | Some(Finding::BrakesLate { .. }) => Topic::Braking,
        Some(Finding::SlowApex { .. }) => Topic::CornerSpeed,
        Some(Finding::LateThrottle { .. }) => Topic::Throttle,
        Some(Finding::Gear { .. }) => Topic::Gears,
        None => Topic::CornerSpeed,
    }
}

/// O primeiro problema da curva que o modo de condução e as ordens em vigor querem, cujo tema o
/// piloto não silenciou e cuja frase está gravada.
pub(crate) fn to_call(
    a: CornerAdvice,
    prefs: &DriverPrefs,
    orders: &Orders,
    recorded: &Recorded,
) -> Option<Call> {
    if a.loss_ms < prefs.mode.min_loss_ms() || orders.corner_taken(a.corner) {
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
        orders.wants(prefs.mode, f) && !prefs.is_muted(topic_of(Some(f))) && recorded.has(text)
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
