//! Desgaste dos pneus, dano na asa da frente e combustível (passo 3.5, parte 4). Lê só campos
//! publicados pelo F1 25 (especificação oficial "Data Output from F1 25: 2026 Season Pack"
//! v1.2): `m_tyresWear` e `m_front{Left,Right}WingDamage` (pacote 10, Car Damage) e
//! `m_fuelInTank` (pacote 7, Car Status). Só frases já gravadas nas 4 línguas.
//!
//! - **Pneus gastos:** quando o pneu mais gasto passa de [`WORN_PCT`]; uma vez por jogo de
//!   pneus (volta a poder dizer-se quando o desgaste desce [`NEW_SET_DROP_PCT`] pontos de uma
//!   vez: outro jogo, novo ou usado).
//! - **Asa da frente:** quando o dano do lado pior passa de [`WING_PCT`]; volta a poder
//!   dizer-se depois de reparada (abaixo de [`WING_FIXED_PCT`]).
//! - **Combustível (só em corrida):** o consumo por volta mede-se pela descida de
//!   `m_fuelInTank` entre o início de voltas seguidas (não se usa `m_fuelRemainingLaps`, cujo
//!   significado exato — voltas que restam ou margem para o fim — a especificação não diz; o
//!   ecrã ao vivo mostra-o conforme a sessão, ver `painel.rs` no `pipeline`). Só contam voltas
//!   inteiras e a ritmo de corrida: uma volta com Safety Car, bandeira vermelha, boxes ou um
//!   flashback, ou que não se viu começar (a app abriu a meio), gasta menos ou não se sabe
//!   quanto gastou, e o piloto ouviria mais voltas do que as que tem. Sem duas voltas dessas
//!   não se diz nada; com elas, vale a média das últimas, mesmo depois de um Safety Car.
//!   Se o que está no depósito não chega às voltas que faltam (para lá do erro da medida:
//!   [`fuel_tolerance`]), diz para poupar; no máximo de [`FUEL_REPEAT_LAPS`] em
//!   [`FUEL_REPEAT_LAPS`] voltas. Enquanto só chegar porque o piloto está a poupar
//!   ([`FuelState::Saving`]), a ordem continua, calada: se ele deixasse, voltava a faltar. A conta
//!   só fecha ([`FuelState::Enough`]) quando chega também ao que se gastava antes, com
//!   [`FUEL_SPARE_LAPS`] de sobra, e esse consumo guarda-se até o piloto ouvir que já chega
//!   ([`CarHealth::enough_told`]). À chuva, ou com outro tipo de pneus, gasta-se outra coisa: a medida
//!   recomeça. Mas quem está a poupar continua a poupar: o que ele gasta à chuva não diz o que gastava sem
//!   poupar, e a conta só fecha com o que se gastou numa pista pelo menos tão seca. Se nunca se mediu
//!   ([`CarHealth::unsaved_unknown`]), conta-se por cima: o que gasta agora e mais um quinto
//!   ([`UNSAVED_FACTOR`]).
//!   As voltas que restam ([`CarHealth::fuel_laps`]) diz-as o [`crate::stint`], que também
//!   adianta "Pneus gastos" quando mede o ritmo de desgaste ([`CarHealth::claim_worn`]).
//!
//! ⚠️ POR CONFIRMAR no PC do Diogo com o F1 25: os limites [`WORN_PCT`] e [`WING_PCT`] são
//! uma primeira estimativa. A bateria (`m_ersStoreEnergy`) não se usa: a especificação não
//! diz a capacidade, e sem ela "bateria baixa/cheia" seria inventado. Também não há campo de
//! furo (só a percentagem de dano de cada pneu): "Furo." não se diz.

use crate::fuel_lift::fuel_laps;
use crate::speech::corrida::POUPA_MAIS;

/// Desgaste (%) do pneu mais gasto a partir do qual se diz "pneus gastos".
pub const WORN_PCT: f32 = 60.0;
/// Descida do desgaste (pontos %) de um pacote para o outro que quer dizer outro jogo de pneus.
pub const NEW_SET_DROP_PCT: f32 = 20.0;
/// Dano (%) da asa da frente (lado pior) a partir do qual se avisa.
pub const WING_PCT: u8 = 20;
/// Dano (%) abaixo do qual a asa conta como reparada.
pub const WING_FIXED_PCT: u8 = 5;
/// O erro da conta do combustível, em voltas: no máximo isto, e esta parte das que faltam.
pub const FUEL_MARGIN_LAPS: f32 = 0.3;
const FUEL_MARGIN_PART: f32 = 0.03;
/// Voltas a mais que o depósito tem de dar para se dizer que já chega a quem está a poupar: o consumo mede-se
/// com um erro, e quem deixa de poupar já não volta atrás.
pub const FUEL_SPARE_LAPS: f32 = 0.2;
/// Sem se ter medido o que se gasta sem poupar, conta-se com tantas vezes a volta que gastou mais [nosso]: só a
/// levantar o pé antes das travagens não se poupa tanto.
pub const UNSAVED_FACTOR: f32 = 1.2;
/// Mudanças de pista ou de tipo de pneu que se guardam, para um flashback as poder desfazer.
const MAX_PACES: usize = 16;
/// "Poupa combustível" não se repete antes de tantas voltas.
pub const FUEL_REPEAT_LAPS: u8 = 3;
/// Desgaste (pontos %) a mais do que na volta de referência a partir do qual os pneus já não dão o
/// que davam. ⚠️ Primeira estimativa, por confirmar com dados do jogo.
pub const WORSE_WEAR_PCT: f32 = 20.0;
/// Dano (pontos %) a mais numa peça a partir do qual o carro trava pior do que na volta de
/// referência. Já não agarra o mesmo a partir de [`WING_PCT`], quando também se avisa o piloto.
/// ⚠️ Primeira estimativa, por confirmar com dados do jogo.
pub const WORSE_DAMAGE_PCT: u8 = 10;
/// Voltas medidas para o consumo (as mais recentes), e quantas são precisas.
const FUEL_SAMPLES: usize = 3;
const FUEL_MIN_SAMPLES: usize = 2;
/// Voltas medidas que se guardam: chega para a corrida mais comprida.
const FUEL_KEPT: usize = 120;
/// Consumo ou depósito (kg) que não pode ser verdade.
const FUEL_MAX_KG: f32 = 400.0;

pub const WORN: &str = "Pneus gastos, estamos a perder aderência.";
pub const FRONT_WING: &str = "Dano na asa da frente.";
pub const SAVE_FUEL: &str = "Poupa combustível, levanta o pé antes das travagens.";

/// Esta frase pede para poupar combustível: da primeira vez, ou a quem já o ouviu e continua a não chegar?
pub fn asks_to_save_fuel(text: &str) -> bool {
    text == SAVE_FUEL || text == POUPA_MAIS
}

/// As frases e o pedaço gravado de cada uma.
pub const PHRASES: [(&str, &str); 3] = [
    (WORN, "tyres.worn"),
    (FRONT_WING, "damage.front_wing"),
    (SAVE_FUEL, "mode.save_fuel"),
];

/// O que há a dizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthCall {
    TyresWorn,
    FrontWing,
    SaveFuel,
}

impl HealthCall {
    /// O aviso com este texto.
    pub fn from_text(text: &str) -> Option<Self> {
        if asks_to_save_fuel(text) {
            return Some(Self::SaveFuel);
        }
        [Self::TyresWorn, Self::FrontWing]
            .into_iter()
            .find(|c| c.text() == text)
    }

    pub fn text(self) -> &'static str {
        match self {
            HealthCall::TyresWorn => WORN,
            HealthCall::FrontWing => FRONT_WING,
            HealthCall::SaveFuel => SAVE_FUEL,
        }
    }
}

/// O que o jogo diz do combustível e da corrida neste momento.
#[derive(Debug, Clone, Copy, Default)]
pub struct FuelNow {
    pub fuel_kg: f32,
    pub lap: u8,
    /// Voltas da corrida (0: não se sabe).
    pub total_laps: u8,
    pub race: bool,
    /// O carro está a passar a meta, a começar esta volta. Só interessa no primeiro estado de
    /// cada volta: se não for, a volta não se mede.
    pub at_start: bool,
    /// Nas boxes, com Safety Car ou virtual: o que esta volta gasta não é o normal.
    pub odd: bool,
    /// O piloto já acabou a corrida: o que se gasta a seguir não é dela.
    pub finished: bool,
    /// Valem as regras de voz de corrida ([`fuel_tolerance`]).
    pub race_rules: bool,
    /// O que muda o que se gasta. `None`: ainda não se sabe.
    pub grip: Option<Grip>,
}

/// Quanto chove (0: nada, 1: chuva fraca, 2: chuva forte), e se os pneus são de chuva.
pub type Grip = (u8, bool);

/// O combustível chega ao fim da corrida?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FuelState {
    /// Chega.
    Enough,
    /// Só chega porque o piloto está a poupar.
    Saving,
    /// Não chega, ao que se gasta agora.
    Short,
}

/// Com `left` voltas por fazer, quanto pode ser só o erro da medida (voltas). Fora das regras de corrida
/// (uma corrida em modo de qualificação) fica a folga de sempre, igual em todas as voltas.
pub fn fuel_tolerance(left: f32, race_rules: bool) -> f32 {
    if race_rules {
        (left * FUEL_MARGIN_PART).clamp(0.0, FUEL_MARGIN_LAPS)
    } else {
        FUEL_MARGIN_LAPS
    }
}

/// Em corrida, dizer quantas voltas inteiras o depósito dá prometia o fim (`to_go` voltas), com menos folga do
/// que o erro da medida?
pub fn fuel_too_close(laps: f32, to_go: f32) -> bool {
    let error = fuel_tolerance(to_go, true).max(FUEL_SPARE_LAPS);
    laps.floor() >= to_go && laps - to_go < error
}

/// A pista e o tipo de pneu que houve antes, e a volta em que mudaram.
#[derive(Debug, Clone, Copy)]
struct OldPace {
    lap: u8,
    grip: Grip,
    before_kg: Option<f32>,
    /// O que lá se gastava por volta (kg) sem poupar. `None`: não se sabe.
    normal_kg: Option<f32>,
}

/// A volta em curso: o combustível com que começou, se se viu, e se está a ser normal.
#[derive(Debug, Clone, Copy)]
struct FuelLap {
    lap: u8,
    start_kg: Option<f32>,
    odd: bool,
}

/// O que no carro muda o que ele trava e o que agarra nas curvas.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CarForm {
    /// Composto visual dos pneus (0: não se sabe).
    pub compound: u8,
    /// Desgaste (%) do pneu mais gasto.
    pub wear_pct: Option<f32>,
    /// Dano (%) na asa da frente (esquerda e direita), na asa de trás, no fundo e no difusor.
    pub damage_pct: [u8; 5],
    /// Dano (%) do travão mais estragado. ⚠️ Por confirmar quando é que o jogo o dá.
    pub brakes_pct: u8,
    /// Dano (%) do pneu mais estragado para lá do desgaste dele (um furo).
    pub puncture_pct: u8,
}

/// O carro de agora comparado com o da volta de referência.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum CarChange {
    /// Faz o mesmo (ou não se sabe).
    #[default]
    Same,
    /// Outros pneus: mais gastos, ou outro composto. Trava um pouco mais cedo.
    Tyres,
    /// Trava pior e não se sabe quanto: um toque, ou travões estragados. Também quando o jogo não
    /// diz como está o carro.
    Worse,
    /// Já não agarra o que agarrava: dano a sério, pneus gastos, ou pneus de chuva em vez de secos
    /// (também com a pista ainda molhada e sem chover).
    Broken,
}

impl CarForm {
    /// Intermédios ou pneus de chuva; nos clássicos (10) e na F2 (15), os de chuva.
    pub fn wet_tyres(&self) -> bool {
        matches!(self.compound, 7 | 8 | 10 | 15)
    }

    /// Pneus de seco (`false` também quando não se sabe).
    pub fn dry_tyres(&self) -> bool {
        self.compound != 0 && !self.wet_tyres()
    }

    /// O que não se sabe da volta de referência conta como um carro novo.
    pub fn change_since(&self, then: &Self) -> CarChange {
        let other = self.compound != 0 && then.compound != 0 && self.compound != then.compound;
        let wear = self
            .wear_pct
            .filter(|w| *w >= then.wear_pct.unwrap_or(0.0) + WORSE_WEAR_PCT);
        let parts = self.damage_pct.iter().zip(then.damage_pct);
        let hit = parts.map(|(now, then)| now.saturating_sub(then)).max();
        let hit = hit.unwrap_or(0);
        if hit >= WING_PCT
            || self.puncture_pct >= then.puncture_pct.saturating_add(WING_PCT)
            || other && self.wet_tyres() != then.wet_tyres()
            || wear.is_some_and(|w| w >= WORN_PCT)
        {
            CarChange::Broken
        } else if hit >= WORSE_DAMAGE_PCT
            || self.brakes_pct >= then.brakes_pct.saturating_add(WING_PCT)
        {
            CarChange::Worse
        } else if other || wear.is_some() {
            CarChange::Tyres
        } else {
            CarChange::Same
        }
    }

    /// O carro com que se fez uma volta, a partir de como a acabou e de como a começou: se bateu a
    /// meio dela, conta o dano que tinha antes.
    pub fn over_a_lap(self, start: &Self) -> Self {
        Self {
            damage_pct: std::array::from_fn(|i| self.damage_pct[i].min(start.damage_pct[i])),
            brakes_pct: self.brakes_pct.min(start.brakes_pct),
            puncture_pct: self.puncture_pct.min(start.puncture_pct),
            ..self
        }
    }
}

#[derive(Debug, Default)]
pub struct CarHealth {
    worn_said: bool,
    /// Desgaste do pneu mais gasto no último pacote.
    last_wear: Option<f32>,
    wing_said: bool,
    fuel_lap: Option<FuelLap>,
    /// (volta, consumo) das voltas normais desta corrida.
    fuel_used: Vec<(u8, f32)>,
    fuel_said_lap: Option<u8>,
    /// (volta, voltas que o depósito dá ao começá-la).
    fuel_laps: Option<(u8, f32)>,
    /// A última conta: chega ao fim?
    fuel: Option<FuelState>,
    /// O que se gastava por volta (kg) antes de se pedir para poupar. Fica até o piloto saber que já chega.
    /// Infinito: a pista ficou mais seca do que era, e o que se gasta nela sem poupar nunca se mediu
    /// ([`Self::unsaved`]).
    before_kg: Option<f32>,
    /// O mesmo, de quando se lhe disse que já chega: volta, se a frase foi cortada.
    told_kg: Option<f32>,
    /// A pista e os pneus com que se mede o consumo, e o que houve antes deles.
    grip: Option<Grip>,
    old_paces: Vec<OldPace>,
    /// (volta, kg) do último estado do carro em corrida.
    tank: Option<(u8, f32)>,
}

impl CarHealth {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Flashback para a volta `lap`: essa volta já não se mede, e as que vieram depois não
    /// aconteceram. As anteriores contam na mesma. Os avisos ditos continuam ditos (o desgaste
    /// e o dano voltam a valer pelo pacote seguinte).
    pub fn on_flashback(&mut self, lap: u8) {
        self.fuel_used.retain(|u| u.0 < lap);
        self.fuel_lap = Some(FuelLap {
            lap,
            start_kg: None,
            odd: true,
        });
        (self.fuel_laps, self.fuel, self.tank) = (None, None, None);
        // Voltou para antes de começar a chover, ou de trocar o tipo de pneu.
        while let Some(o) = self.old_paces.pop_if(|o| lap <= o.lap) {
            (self.grip, self.before_kg) = (Some(o.grip), o.before_kg);
        }
    }

    /// Começou ou parou de chover, ou são outros pneus (era `old`, é `new`): o que se gastava até aqui já não
    /// serve de medida, nem esta volta. A ordem de poupar, se está em vigor, continua.
    fn other_pace(&mut self, lap: u8, old: Grip, new: Grip) {
        let measured = Some(self.recent()).filter(|r| r.len() >= FUEL_MIN_SAMPLES);
        let measured = measured.map(|r| r.iter().sum::<f32>() / r.len() as f32);
        let known = |b: f32| b.is_finite().then_some(b);
        if self.old_paces.len() >= MAX_PACES {
            self.old_paces.remove(0);
        }
        self.old_paces.push(OldPace {
            lap,
            grip: old,
            before_kg: self.before_kg,
            normal_kg: self.before_kg.map_or(measured, known),
        });
        self.before_kg = self.before_kg.map(|_| self.most_used(new));
        (self.fuel_laps, self.fuel) = (None, None);
    }

    /// O que se gasta no máximo por volta (kg), sem poupar, com esta pista e estes pneus: o que se gastou
    /// noutra pelo menos tão seca. Infinito: não se sabe.
    fn most_used(&self, g: Grip) -> f32 {
        let as_dry = |o: &&OldPace| o.grip.0 <= g.0 && o.grip.1 <= g.1;
        let all = self.old_paces.iter().filter(as_dry);
        let most = all.filter_map(|o| o.normal_kg).reduce(f32::max);
        most.unwrap_or(f32::INFINITY)
    }

    /// O consumo (kg) das voltas normais com esta pista e este tipo de pneus, da última para a primeira.
    fn this_pace(&self) -> impl Iterator<Item = f32> {
        self.this_pace_after(0)
    }

    /// O mesmo, só das voltas depois da volta `lap`.
    fn this_pace_after(&self, lap: u8) -> impl Iterator<Item = f32> {
        let since = self.old_paces.last().map_or(0, |o| o.lap).max(lap);
        let mine = self.fuel_used.iter().rev().filter(move |u| u.0 > since);
        mine.map(|u| u.1)
    }

    /// O das últimas.
    fn recent(&self) -> Vec<f32> {
        self.this_pace().take(FUEL_SAMPLES).collect()
    }

    /// Só ao que ele gastou depois da volta `lap`, o depósito não chega às `left` voltas que faltam? Sem voltas
    /// medidas que cheguem não se sabe: `false`.
    pub fn short_since(&self, lap: u8, left: f32) -> bool {
        let used: Vec<f32> = self.this_pace_after(lap).take(FUEL_SAMPLES).collect();
        let tank = self.tank.filter(|_| used.len() >= FUEL_MIN_SAMPLES);
        tank.and_then(|t| fuel_laps(t.1, &used))
            .is_some_and(|n| n + fuel_tolerance(left, true) < left)
    }

    /// O que se conta que ele gaste por volta (kg) se deixar de poupar: o que se mediu ou, sem medida, a volta
    /// que gastou mais desde que a pista mudou, vezes [`UNSAVED_FACTOR`]. `None`: não está a poupar por ordem.
    fn unsaved(&self) -> Option<f32> {
        let most = || self.this_pace().reduce(f32::max);
        self.before_kg.map(|b| match b.is_finite() {
            true => b,
            false => most().map_or(b, |m| m * UNSAVED_FACTOR),
        })
    }

    /// Está a poupar por ordem, e nunca se mediu o que gasta sem poupar com a pista assim.
    pub fn unsaved_unknown(&self) -> bool {
        self.before_kg.is_some_and(|b| !b.is_finite())
    }

    /// A volta em curso deixou de ser normal (bandeira vermelha): não serve para o consumo.
    pub fn lap_is_odd(&mut self) {
        if let Some(l) = &mut self.fuel_lap {
            l.odd = true;
        }
    }

    /// Voltas que o combustível dava ao começar a volta `lap`, ao consumo medido na corrida.
    pub fn fuel_laps(&self, lap: u8) -> Option<f32> {
        self.fuel_laps.filter(|f| f.0 == lap).map(|f| f.1)
    }

    /// O combustível chega às voltas que faltam? É a conta da última passagem pela meta; `None`
    /// enquanto não se souber.
    pub fn fuel_state(&self) -> Option<FuelState> {
        self.fuel
    }

    /// É preciso poupar combustível (também se só chega por se estar a poupar)? `None`: não se sabe.
    pub fn short_of_fuel(&self) -> Option<bool> {
        self.fuel.map(|f| f != FuelState::Enough)
    }

    /// Voltas que o depósito dá neste momento da volta `lap` a quem deixar de poupar: ao que se gastava
    /// antes, ou ao de agora se for mais. Sem essa medida só se sabe que dá pelo menos tantas, e isso só
    /// serve para dizer que chega.
    pub fn fuel_laps_now(&self, lap: u8) -> Option<f32> {
        let known = !self.unsaved_unknown() || self.fuel == Some(FuelState::Enough);
        self.fuel_laps_using(lap, self.unsaved()).filter(|_| known)
    }

    /// As mesmas voltas, a gastar `per_lap` kg em cada uma, ou o de agora se for mais. `None`: não se sabe.
    pub fn fuel_laps_using(&self, lap: u8, per_lap: Option<f32>) -> Option<f32> {
        let known = per_lap.is_none_or(f32::is_finite);
        let (_, kg) = self.tank.filter(|t| known && t.0 == lap)?;
        let now = fuel_laps(kg, &self.recent())?;
        Some(per_lap.map_or(now, |b| now.min(kg / b)))
    }

    /// O piloto já sabe que pode deixar de poupar, ou nunca soube que tinha de o fazer: daqui em diante
    /// conta o que se gasta. Dá com que consumo se fez a conta, para [`Self::enough_unheard`].
    pub fn enough_told(&mut self) -> Option<f32> {
        let kg = self.unsaved();
        self.told_kg = self.before_kg.take();
        kg
    }

    /// Afinal não o soube (a frase foi cortada). O que se contou por cima, por nunca se ter medido, não passa a
    /// ser uma medida.
    pub fn enough_unheard(&mut self, before_kg: Option<f32>) {
        let told = self.told_kg.take().filter(|_| before_kg.is_some());
        self.before_kg = self.before_kg.or(told).or(before_kg);
    }

    /// Na volta `lap` disse-se quantas voltas o depósito dá: "poupa combustível" conta a partir daí as suas
    /// [`FUEL_REPEAT_LAPS`].
    pub fn fuel_told(&mut self, lap: u8) {
        self.fuel_said_lap = Some(lap);
    }

    /// Quanto se gastou (kg) na volta `lap`, se foi uma volta normal.
    pub fn fuel_used_in(&self, lap: u8) -> Option<f32> {
        self.fuel_used.iter().find(|u| u.0 == lap).map(|u| u.1)
    }

    /// Quanto se gastava por volta (kg) antes de se pedir para poupar, com esta pista e estes pneus. `None`:
    /// não se mediu com eles.
    pub fn fuel_before(&self) -> Option<f32> {
        let here = self.old_paces.last().is_none_or(|o| o.before_kg.is_none());
        self.before_kg.filter(|_| here)
    }

    /// Voltas de combustível que sobraram na última volta (`total`), ao consumo médio da corrida toda.
    pub fn fuel_left(&self, total: u8) -> Option<f32> {
        let (_, kg) = self.tank.filter(|t| t.0 == total)?;
        let per_lap: Vec<f32> = self.fuel_used.iter().map(|u| u.1).collect();
        fuel_laps(kg, &per_lap).filter(|_| per_lap.len() >= FUEL_SAMPLES)
    }

    /// "Pneus gastos" vai ser dito já, antes do limite. `false` se já se disse para este jogo.
    pub fn claim_worn(&mut self) -> bool {
        !std::mem::replace(&mut self.worn_said, true)
    }

    /// Este aviso saiu da fila sem se ouvir: volta a dizer-se se ainda for verdade (os pneus e a asa
    /// no pacote de danos seguinte, o combustível na próxima passagem pela meta).
    pub fn unheard(&mut self, call: HealthCall) {
        match call {
            HealthCall::TyresWorn => self.worn_said = false,
            HealthCall::FrontWing => self.wing_said = false,
            HealthCall::SaveFuel => self.fuel_said_lap = None,
        }
    }

    /// Pacote de danos do carro do piloto.
    pub fn on_damage(
        &mut self,
        tyres_wear: [f32; 4],
        wing_left: u8,
        wing_right: u8,
    ) -> Vec<HealthCall> {
        let mut out = Vec::new();
        let wear = tyres_wear
            .iter()
            .copied()
            .filter(|w| w.is_finite() && (0.0..=100.0).contains(w))
            .fold(None, |m: Option<f32>, w| Some(m.map_or(w, |m| m.max(w))));
        if let Some(w) = wear {
            if self.last_wear.is_some_and(|l| w <= l - NEW_SET_DROP_PCT) {
                self.worn_said = false;
            }
            self.last_wear = Some(w);
            if w >= WORN_PCT && !self.worn_said {
                self.worn_said = true;
                out.push(HealthCall::TyresWorn);
            }
        }
        // Um lado estragado (> 100 %) não conta, o outro sim.
        let lado = |v: u8| (v <= 100).then_some(v);
        if let Some(wing) = lado(wing_left).into_iter().chain(lado(wing_right)).max() {
            if wing < WING_FIXED_PCT {
                self.wing_said = false;
            } else if wing >= WING_PCT && !self.wing_said {
                self.wing_said = true;
                out.push(HealthCall::FrontWing);
            }
        }
        out
    }

    /// Pacote de estado do carro (fora de uma corrida não se fala de combustível).
    pub fn on_status(&mut self, now: &FuelNow) -> Option<HealthCall> {
        let (lap, fuel) = (now.lap, now.fuel_kg);
        if !now.race
            || now.finished
            // A volta 1 tem a grelha e a volta de formação; depois da meta já não conta.
            || lap < 2
            || now.total_laps > 0 && lap > now.total_laps
            || !fuel.is_finite()
            || !(0.0..=FUEL_MAX_KG).contains(&fuel)
        {
            return None;
        }
        self.tank = Some((lap, fuel));
        if let Some(g) = now.grip
            && let Some(old) = self.grip.replace(g).filter(|old| *old != g)
        {
            self.other_pace(lap, old, g);
        }
        if let Some(l) = &mut self.fuel_lap {
            // Também com a mudança de volta: se está assim ao passar a meta, já vinha assim.
            l.odd |= now.odd;
            if l.lap == lap {
                return None;
            }
        }
        // Volta nova: fecha a conta da anterior.
        let start_kg = now.at_start.then_some(fuel);
        let before = self.fuel_lap.replace(FuelLap {
            lap,
            start_kg,
            odd: now.odd,
        });
        if before.is_some_and(|b| lap < b.lap) {
            // A volta andou para trás: só contam as que ficam antes dela.
            self.fuel_used.retain(|u| u.0 < lap);
        }
        if let Some(b) = before.filter(|b| !b.odd && b.lap.checked_add(1) == Some(lap))
            && let (Some(from), Some(to)) = (b.start_kg, start_kg)
            && from > to
        {
            self.fuel_used.push((b.lap, from - to));
            if self.fuel_used.len() > FUEL_KEPT {
                self.fuel_used.remove(0);
            }
        }
        let recent = self.recent();
        if recent.len() < FUEL_MIN_SAMPLES {
            return None;
        }
        let has = fuel_laps(fuel, &recent)?;
        self.fuel_laps = Some((lap, has));
        if now.total_laps == 0 {
            // Uma corrida por tempo: sabe-se quanto dá, não se chega.
            return None;
        }
        // Voltas que faltam, contando com a que começa agora.
        let left = f32::from(now.total_laps - lap) + 1.0;
        let per_lap = recent.iter().sum::<f32>() / recent.len() as f32;
        let state = self.fuel_reaches(fuel, per_lap, left, now.race_rules);
        self.fuel = Some(state);
        if !now.odd
            && state == FuelState::Short
            && self
                .fuel_said_lap
                .is_none_or(|l| lap >= l.saturating_add(FUEL_REPEAT_LAPS))
        {
            self.fuel_said_lap = Some(lap);
            return Some(HealthCall::SaveFuel);
        }
        None
    }

    /// Gasta-se `per_lap` kg por volta e faltam `left`: o depósito chega? A quem está a poupar só se diz que
    /// sim com [`FUEL_SPARE_LAPS`] de sobra.
    fn fuel_reaches(&mut self, tank_kg: f32, per_lap: f32, left: f32, rules: bool) -> FuelState {
        if tank_kg / per_lap + fuel_tolerance(left, rules) < left {
            self.before_kg = Some(self.before_kg.unwrap_or(per_lap).max(per_lap));
            FuelState::Short
        } else if self
            .unsaved()
            .is_some_and(|b| tank_kg / b < left + FUEL_SPARE_LAPS)
        {
            FuelState::Saving
        } else {
            FuelState::Enough
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worn_tyres_once_per_set() {
        let mut h = CarHealth::new();
        assert!(h.on_damage([20.0, 30.0, 25.0, 25.0], 0, 0).is_empty());
        assert_eq!(
            h.on_damage([50.0, 61.0, 40.0, 40.0], 0, 0),
            [HealthCall::TyresWorn]
        );
        assert!(
            h.on_damage([55.0, 70.0, 50.0, 50.0], 0, 0).is_empty(),
            "uma vez"
        );
        // Outro jogo, usado (15 %), e gasto outra vez.
        assert!(h.on_damage([15.0, 15.0, 15.0, 15.0], 0, 0).is_empty());
        assert_eq!(
            h.on_damage([62.0, 0.0, 0.0, 0.0], 0, 0),
            [HealthCall::TyresWorn]
        );
        // Valores estragados não contam.
        let mut h = CarHealth::new();
        assert!(h.on_damage([f32::NAN, 500.0, -3.0, 20.0], 0, 0).is_empty());
    }

    #[test]
    fn front_wing_once_until_repaired() {
        let mut h = CarHealth::new();
        assert!(h.on_damage([0.0; 4], 10, 0).is_empty());
        assert_eq!(h.on_damage([0.0; 4], 10, 25), [HealthCall::FrontWing]);
        assert!(h.on_damage([0.0; 4], 40, 25).is_empty());
        assert!(h.on_damage([0.0; 4], 0, 0).is_empty(), "asa nova nas boxes");
        assert_eq!(h.on_damage([0.0; 4], 30, 0), [HealthCall::FrontWing]);
    }

    /// O início da volta `lap` de uma corrida de 20, com este combustível.
    fn start(lap: u8, fuel_kg: f32) -> FuelNow {
        FuelNow {
            fuel_kg,
            lap,
            total_laps: 20,
            race: true,
            at_start: true,
            odd: false,
            finished: false,
            race_rules: true,
            grip: Some((0, false)),
        }
    }

    /// Voltas de 1 a `ate` a gastar `por_volta` kg, começando com `inicio`.
    fn race(h: &mut CarHealth, inicio: f32, por_volta: f32, ate: u8) -> Vec<(u8, HealthCall)> {
        let mut out = Vec::new();
        for lap in 1..=ate {
            let fuel = inicio - por_volta * f32::from(lap - 1);
            // Vários pacotes por volta.
            for k in 0..3 {
                let mut now = start(lap, fuel - 0.1 * k as f32);
                now.at_start = k == 0;
                if let Some(c) = h.on_status(&now) {
                    out.push((lap, c));
                }
            }
        }
        out
    }

    #[test]
    fn fuel_warning_when_the_tank_does_not_reach_the_end() {
        // 20 voltas a 1,5 kg: precisa de 30 kg; leva 28. A volta 1 não se mede.
        let mut h = CarHealth::new();
        let said = race(&mut h, 28.0, 1.5, 10);
        assert_eq!(
            said,
            [
                (4, HealthCall::SaveFuel),
                (7, HealthCall::SaveFuel),
                (10, HealthCall::SaveFuel)
            ]
        );
        // Com combustível que chega: nada.
        let mut h = CarHealth::new();
        assert!(race(&mut h, 32.0, 1.5, 20).is_empty());
        // Volta de formação a gastar mais na volta 1 e uma volta de folga: nada.
        let mut h = CarHealth::new();
        assert_eq!(h.on_status(&start(1, 32.1)), None);
        for lap in 2..=20u8 {
            let fuel = 32.1 - 0.6 - 1.5 * f32::from(lap - 1);
            assert_eq!(h.on_status(&start(lap, fuel)), None, "volta {lap}");
        }
        // Depois da meta (volta 21 de 20): nada.
        assert_eq!(h.on_status(&start(21, 0.4)), None);
        // Fora da corrida: nada.
        let mut h = CarHealth::new();
        for lap in 1..10 {
            let mut now = start(lap, 5.0 - f32::from(lap));
            now.race = false;
            assert_eq!(h.on_status(&now), None);
        }
    }

    #[test]
    fn it_knows_when_the_fuel_is_enough_again() {
        let mut h = CarHealth::new();
        race(&mut h, 28.0, 1.5, 2);
        assert_eq!(h.short_of_fuel(), None, "ainda sem consumo medido");
        race(&mut h, 28.0, 1.5, 4);
        assert_eq!(h.short_of_fuel(), Some(true));
        // Passou a gastar menos: a média baixa e já chega.
        for lap in 5..=20u8 {
            h.on_status(&start(lap, 22.0 - 0.9 * f32::from(lap - 5)));
        }
        assert_eq!(h.short_of_fuel(), Some(false));
        // Depois de um flashback não se sabe até à meta seguinte.
        h.on_flashback(19);
        assert_eq!(h.short_of_fuel(), None);
    }

    /// Uma corrida de 20 voltas a gastar 1,5 kg por volta; da `desde` em diante gasta `depois`. Começa a
    /// volta 2 com `sobra` voltas a mais (ou a menos). Devolve a conta de cada volta, com as voltas que o
    /// depósito dá, e as que dá se ele deixar de poupar.
    fn poupa(
        sobra: f32,
        desde: u8,
        depois: f32,
    ) -> Vec<(u8, FuelState, f32, f32, Option<HealthCall>)> {
        let mut h = CarHealth::new();
        let mut kg = 1.5 * (19.0 + sobra);
        let mut out = Vec::new();
        for lap in 2..=20u8 {
            let call = h.on_status(&start(lap, kg));
            if let (Some(f), Some(n)) = (h.fuel_state(), h.fuel_laps(lap)) {
                out.push((lap, f, n, h.fuel_laps_now(lap).unwrap(), call));
            }
            kg -= if lap < desde { 1.5 } else { depois };
        }
        out
    }

    #[test]
    fn it_is_only_enough_when_it_is_enough_without_saving() {
        use FuelState::{Enough, Saving, Short};
        // Falta meia volta. O piloto ouve na 4 e passa a gastar menos 6 %.
        let v = poupa(-0.5, 5, 1.41);
        let estados: Vec<FuelState> = v.iter().map(|x| x.1).collect();
        let muda: Vec<FuelState> = estados
            .iter()
            .enumerate()
            .filter(|(i, e)| *i == 0 || estados[i - 1] != **e)
            .map(|(_, e)| *e)
            .collect();
        assert_eq!(muda, [Short, Saving, Enough], "{v:?}");
        // Fecha quando chega para as que faltam e mais um bocado, mesmo que ele deixe de poupar. A poupar dava
        // para mais.
        let (lap, _, a_poupar, tem, _) = *v.iter().find(|x| x.1 == Enough).unwrap();
        let precisa = f32::from(21 - lap) + FUEL_SPARE_LAPS;
        assert!((precisa..precisa + 0.1).contains(&tem), "{v:?}");
        assert!(a_poupar > tem, "{v:?}");
        // Enquanto poupa e chega, não se repete a frase.
        let ditas: Vec<u8> = v.iter().filter(|x| x.4.is_some()).map(|x| x.0).collect();
        assert!(
            ditas
                .iter()
                .all(|n| v.iter().any(|x| x.0 == *n && x.1 == Short))
        );
        assert_eq!(ditas[0], 4);
        // Se deixar de poupar cedo demais, volta a faltar: nunca se disse que chegava.
        let mut h = CarHealth::new();
        let mut kg = 1.5 * 18.5;
        for lap in 2..=14u8 {
            h.on_status(&start(lap, kg));
            assert_ne!(h.fuel_state(), Some(Enough), "volta {lap}");
            kg -= if (5..=8).contains(&lap) { 1.41 } else { 1.5 };
        }
        assert_eq!(h.fuel_state(), Some(Short));
        // Chega desde o princípio: nada a fechar.
        assert!(poupa(0.5, 5, 1.41).iter().all(|x| x.1 == Enough));
    }

    /// Falta meia volta, e na 5 passa a poupar. Dá as voltas até à `ate` e devolve quanto fica.
    fn a_poupar_ate(h: &mut CarHealth, ate: u8) -> f32 {
        let mut kg = 1.5 * 18.5;
        for lap in 2..=ate {
            h.on_status(&start(lap, kg));
            kg -= if lap < 5 { 1.5 } else { 1.41 };
        }
        kg
    }

    /// Enquanto o piloto não souber que já chega, um flashback não faz esquecer o que ele gastava.
    #[test]
    fn a_flashback_does_not_forget_what_was_used_before_saving() {
        let mut h = CarHealth::new();
        let kg = a_poupar_ate(&mut h, 17);
        assert_eq!(h.fuel_state(), Some(FuelState::Enough));
        h.on_flashback(17);
        assert_eq!((h.fuel_state(), h.fuel_laps_now(17)), (None, None));
        h.on_status(&start(18, kg));
        assert_eq!(h.fuel_state(), Some(FuelState::Enough));
        assert!((h.fuel_laps_now(18).unwrap() - kg / 1.5).abs() < 1e-3);
        // Mais para trás ainda não chegava sem poupar.
        h.on_flashback(8);
        h.on_status(&start(9, 1.5 * 11.9));
        assert_eq!(h.fuel_state(), Some(FuelState::Saving));
        // Depois de o saber, conta só o que se gasta.
        let antes = h.enough_told();
        assert_eq!((antes, h.fuel_before()), (Some(1.5), None));
        // (Cortada a meio, afinal não o soube.)
        h.enough_unheard(antes);
        assert_eq!(h.enough_told(), Some(1.5));
        h.on_status(&start(10, 1.5 * 10.9));
        assert_eq!(h.fuel_state(), Some(FuelState::Enough));
    }

    fn com(lap: u8, kg: f32, grip: Option<Grip>) -> FuelNow {
        FuelNow {
            grip,
            ..start(lap, kg)
        }
    }

    /// À chuva, ou com outros pneus, a medida recomeça. Mas quem está a poupar por ordem só pode deixar de o
    /// fazer quando chegar ao que se gastava antes: a pista pode voltar a secar. (Mudou de propósito: a conta
    /// esquecia esse consumo, e dizia que já chegava a quem ainda lhe faltava quase uma volta.)
    #[test]
    fn rain_or_other_tyres_do_not_forget_what_was_used_before_saving() {
        for novo in [(1, false), (0, true)] {
            let mut h = CarHealth::new();
            let mut kg = a_poupar_ate(&mut h, 7);
            assert_eq!(h.fuel_state(), Some(FuelState::Saving));
            // Começa a meio da 7; a 8 e a 9 já são inteiras.
            let mut meio = com(7, kg + 0.5, Some(novo));
            meio.at_start = false;
            h.on_status(&meio);
            assert_eq!((h.fuel_state(), h.fuel_before()), (None, None));
            let mut estados = Vec::new();
            for lap in 8..=20u8 {
                h.on_status(&com(lap, kg, Some(novo)));
                let precisa = f32::from(21 - lap) + FUEL_SPARE_LAPS;
                let chega = kg / 1.5 >= precisa;
                match h.fuel_state() {
                    None => assert!(lap < 10, "volta {lap}"),
                    Some(FuelState::Enough) => assert!(chega, "volta {lap}"),
                    e => assert!(e == Some(FuelState::Saving) && !chega, "volta {lap}"),
                }
                estados.push(h.fuel_state());
                kg -= 1.38;
            }
            assert!(estados.contains(&Some(FuelState::Saving)), "{estados:?}");
            assert_eq!(estados.last(), Some(&Some(FuelState::Enough)));
            // Volta à 6, ainda a seco: vale o que se gastava lá. (Logo a seguir ainda não se sabe que
            // tempo faz.)
            h.on_flashback(6);
            for (lap, grip) in [(6, None), (6, Some((0, false))), (7, Some((0, false)))] {
                h.on_status(&com(lap, 1.5 * f32::from(20 - lap), grip));
            }
            assert_eq!(h.fuel_before(), Some(1.5));
            assert_eq!(h.fuel_state(), Some(FuelState::Short));
        }
        // Sem ordem nenhuma em vigor, vale o que se gasta agora.
        let mut h = CarHealth::new();
        for lap in 2..=20u8 {
            let grip = Some((u8::from(lap >= 6), false));
            h.on_status(&com(lap, 1.5 * f32::from(21 - lap), grip));
            assert!(matches!(h.fuel_state(), None | Some(FuelState::Enough)));
        }
    }

    /// A ordem nasceu à chuva, e a pista secou: gasta-se mais, e quanto só se sabe se já se tinha andado a seco.
    #[test]
    fn a_drying_track_uses_what_was_measured_in_the_dry() {
        const SECO: Option<Grip> = Some((0, false));
        let corre = |a_seco_antes: bool| {
            let mut h = CarHealth::new();
            // A seco gasta 1,5 kg por volta. À chuva 1,4, e falta-lhe uma volta.
            for lap in 2..=5u8 {
                let grip = SECO.filter(|_| a_seco_antes).or(Some((1, true)));
                h.on_status(&com(lap, 1.5 * f32::from(21 - lap), grip));
            }
            for lap in 6..=11u8 {
                h.on_status(&com(lap, 1.4 * f32::from(20 - lap), Some((1, true))));
            }
            assert_eq!(h.fuel_state(), Some(FuelState::Short));
            // Seca, e ele poupa: gasta 1,35.
            let mut out = Vec::new();
            for lap in 12..=15u8 {
                let kg = 14.0 - 1.35 * f32::from(lap - 12);
                h.on_status(&com(lap, kg, SECO));
                out.push((h.fuel_state(), h.fuel_laps_now(lap), kg));
            }
            out
        };
        // Já se mediu a seco: conta-se com isso.
        let v = corre(true);
        let (estado, voltas, kg) = v[3];
        assert_eq!(estado, Some(FuelState::Enough), "{v:?}");
        assert!((voltas.unwrap() - kg / 1.5).abs() < 1e-3, "{v:?}");
        // Nunca se mediu: não se diz que chega, nem quantas voltas dá.
        let v = corre(false);
        assert_eq!((v[3].0, v[3].1), (Some(FuelState::Saving), None));
    }

    /// Partida à chuva com intermédios, e a ordem nasce aí. A pista seca, monta secos, e atrás do Safety Car
    /// poupa-se muito. Nunca se mediu quanto gasta a seco sem poupar: mesmo assim, com voltas de sobra, já chega.
    /// (Antes a conta era com um consumo infinito, e a ordem não acabava nunca.)
    #[test]
    fn with_laps_to_spare_after_the_rain_it_is_enough() {
        const FALTAM: fn(u8) -> f32 = |lap| f32::from(21 - lap);
        let mut h = CarHealth::new();
        let mut kg = 1.4 * 18.0;
        let mut v = Vec::new();
        for lap in 2..=20u8 {
            let seco = lap >= 8;
            let sc = (10..=13).contains(&lap);
            let mut now = com(lap, kg, Some((u8::from(!seco), !seco)));
            now.odd = sc;
            h.on_status(&now);
            v.push((lap, h.fuel_state(), h.fuel_laps_now(lap), kg));
            kg -= match lap {
                _ if sc => 0.5,
                ..5 => 1.4,
                _ => 1.35,
            };
        }
        let na = |lap: u8| v[usize::from(lap) - 2];
        assert_eq!(na(4).1, Some(FuelState::Short));
        for lap in 16..=20 {
            let (_, estado, voltas, kg) = na(lap);
            assert_eq!(estado, Some(FuelState::Enough), "volta {lap}: {v:?}");
            // Conta-se por cima do que gasta agora: diz pelo menos as que faltam, e nunca mais do que há.
            let voltas = voltas.unwrap();
            assert!(voltas >= FALTAM(lap) + FUEL_SPARE_LAPS, "{lap}: {v:?}");
            assert!((voltas - kg / (1.35 * UNSAVED_FACTOR)).abs() < 1e-3);
        }
        // O piloto ouve-o: o número continua a contar com esse consumo, e não com o de quem poupa.
        assert!(h.unsaved_unknown());
        let kg = h.enough_told().unwrap();
        assert!((kg - 1.35 * UNSAVED_FACTOR).abs() < 1e-3, "{kg}");
        assert!(!h.unsaved_unknown());
        // Cortaram-lhe a frase: continua por medir, e o que se contou por cima não passa a medida.
        h.enough_unheard(Some(kg));
        assert!(h.unsaved_unknown());
        assert_eq!(h.enough_told(), Some(kg));
    }

    /// Só a pista, ou só o pneu: o que se mediu com um não serve para o outro, a não ser que gaste pelo menos o
    /// mesmo. E o que nunca se mediu não estraga o que se mediu antes.
    #[test]
    fn the_track_and_the_tyres_count_one_by_one() {
        // A ordem nasce em `antes` a 1,5 kg por volta. Dá quantas voltas o depósito dá depois, em `depois`.
        let corre = |mudancas: &[(u8, Grip)]| {
            let mut h = CarHealth::new();
            let mut kg = 1.5 * 18.5;
            for lap in 2..=16u8 {
                let grip = mudancas.iter().rev().find(|m| m.0 <= lap).map(|m| m.1);
                h.on_status(&com(lap, kg, grip));
                kg -= if lap < 5 { 1.5 } else { 1.4 };
            }
            (h.unsaved_unknown(), h.unsaved())
        };
        // A pista secou, com o mesmo pneu; ou o mesmo tempo, e passou a pneu de seco.
        for (antes, depois) in [((1, false), (0, false)), ((0, true), (0, false))] {
            let (sem_medida, _) = corre(&[(0, antes), (7, depois)]);
            assert!(sem_medida, "{antes:?} {depois:?}");
            // Ao contrário, o que se mediu serve: gastava-se pelo menos o mesmo.
            assert_eq!(corre(&[(0, depois), (7, antes)]), (false, Some(1.5)));
        }
        // Secou, e voltou a chover: vale outra vez o que se mediu à chuva.
        let chuva = (1, true);
        let v = corre(&[(0, chuva), (7, (0, false)), (11, chuva)]);
        assert_eq!(v, (false, Some(1.5)));
    }

    #[test]
    fn outside_the_race_rules_the_margin_is_the_old_one() {
        for (rules, primeira) in [(true, Some(13)), (false, None)] {
            let mut h = CarHealth::new();
            let v = (2..=20u8).find(|&lap| {
                let mut now = start(lap, 1.5 * (20.75 - f32::from(lap)));
                now.race_rules = rules;
                h.on_status(&now).is_some()
            });
            assert_eq!(v, primeira);
        }
    }

    #[test]
    fn a_small_shortage_is_said_before_it_is_too_late() {
        // Faltam 0,25 voltas: com 17 por fazer pode ser o erro da medida, com 8 já não.
        let v = poupa(-0.25, 99, 1.5);
        let primeira = v.iter().find(|x| x.4.is_some()).expect("avisa").0;
        assert_eq!(primeira, 13, "{v:?}");
        assert_eq!(fuel_tolerance(50.0, true), FUEL_MARGIN_LAPS);
        assert_eq!(fuel_tolerance(-1.0, true), 0.0);
        assert_eq!(fuel_tolerance(2.0, false), FUEL_MARGIN_LAPS);
        // À justa, a conta que bate certa não avisa.
        assert!(poupa(0.0, 99, 1.5).iter().all(|x| x.4.is_none()));
    }

    #[test]
    fn without_a_number_of_laps_it_still_knows_how_many_the_tank_gives() {
        let mut h = CarHealth::new();
        for lap in 2..=9u8 {
            let mut now = start(lap, 30.0 - 1.5 * f32::from(lap));
            now.total_laps = 0;
            assert_eq!(h.on_status(&now), None);
        }
        let n = h.fuel_laps(9).unwrap();
        assert!((n - 11.0).abs() < 1e-3, "{n}");
        assert_eq!((h.short_of_fuel(), h.fuel_state()), (None, None));
    }

    #[test]
    fn what_was_left_uses_the_whole_race() {
        let mut h = CarHealth::new();
        let mut kg = 40.0;
        for lap in 2..=20u8 {
            h.on_status(&start(lap, kg));
            kg -= if lap < 12 { 1.6 } else { 1.4 };
            assert_eq!(h.fuel_left(20).is_some(), lap == 20);
        }
        let mut fim = start(20, kg);
        fim.at_start = false;
        h.on_status(&fim);
        // Média das 18 voltas medidas: 10 a 1,6 e 8 a 1,4.
        let media = (10.0 * 1.6 + 8.0 * 1.4) / 18.0;
        let sobrou = h.fuel_left(20).unwrap();
        assert!((sobrou - kg / media).abs() < 1e-3, "{sobrou}");
        // A volta de abrandar já não é da corrida.
        (fim.finished, fim.fuel_kg) = (true, kg - 1.0);
        h.on_status(&fim);
        assert_eq!(h.fuel_left(20), Some(sobrou));
        // Com a app aberta quase no fim não há medidas que cheguem.
        let mut h = CarHealth::new();
        for lap in 18..=20u8 {
            h.on_status(&start(lap, 30.0 - f32::from(lap)));
        }
        assert_eq!(h.fuel_left(20), None);
    }

    /// Dá as voltas `voltas` a 2 kg cada uma com 60 kg na volta 1; `muda` altera o que o jogo
    /// diz a meio de cada volta. Devolve as voltas que o depósito dava ao começar cada uma.
    fn has(
        h: &mut CarHealth,
        voltas: std::ops::Range<u8>,
        muda: impl Fn(&mut FuelNow),
    ) -> Vec<(u8, f32)> {
        let mut out = Vec::new();
        for lap in voltas {
            let mut now = start(lap, 60.0 - 2.0 * f32::from(lap - 1));
            now.total_laps = 28;
            h.on_status(&now);
            out.extend(h.fuel_laps(lap).map(|f| (lap, f)));
            (now.at_start, now.fuel_kg) = (false, now.fuel_kg - 1.0);
            muda(&mut now);
            h.on_status(&now);
        }
        out
    }

    #[test]
    fn only_whole_normal_laps_count_for_the_consumption() {
        // Duas voltas inteiras (a 2 e a 3), e daí em diante sempre.
        let mut h = CarHealth::new();
        let v = has(&mut h, 1..8, |_| {});
        assert_eq!(v, [(4, 27.0), (5, 26.0), (6, 25.0), (7, 24.0)]);
        // Um Safety Car a meio da volta 3, já recolhido ao fechá-la: essa não conta.
        let mut h = CarHealth::new();
        let v = has(&mut h, 1..8, |n| n.odd = n.lap == 3);
        assert_eq!(v[0], (5, 26.0));
        // Bandeira vermelha a meio da 3: igual.
        let mut h = CarHealth::new();
        has(&mut h, 1..4, |_| {});
        h.lap_is_odd();
        assert_eq!(has(&mut h, 4..7, |_| {})[0], (5, 26.0));
        // Um valor estranho numa volta de boxes não entra na média.
        let mut h = CarHealth::new();
        let v = has(&mut h, 1..8, |n| {
            if n.lap == 5 {
                (n.odd, n.fuel_kg) = (true, 3.0);
            }
        });
        assert!(v.iter().all(|&(l, f)| f == 31.0 - f32::from(l)), "{v:?}");
    }

    #[test]
    fn a_lap_that_was_not_seen_to_start_is_not_measured() {
        // A app abre quase no fim da volta 9: só a 10 e a 11 são inteiras.
        let mut h = CarHealth::new();
        let mut now = start(9, 42.3);
        (now.total_laps, now.at_start) = (28, false);
        assert_eq!(h.on_status(&now), None);
        assert_eq!(has(&mut h, 10..14, |_| {})[0], (12, 19.0));
    }

    #[test]
    fn a_flashback_only_spoils_its_own_lap() {
        for (meio, volta) in [(9u8, 9u8), (10, 9)] {
            let mut h = CarHealth::new();
            has(&mut h, 1..meio + 1, |_| {});
            h.on_flashback(volta);
            // O resto da volta 9 outra vez, a partir de perto do fim.
            let mut now = start(9, 42.2);
            (now.total_laps, now.at_start) = (28, false);
            assert_eq!(h.on_status(&now), None);
            let v = has(&mut h, 10..14, |_| {});
            // A média é a das voltas de antes, que aconteceram mesmo.
            assert_eq!(v[0], (10, 21.0), "flashback na volta {meio}");
            assert!(v.iter().all(|&(l, f)| f == 31.0 - f32::from(l)), "{v:?}");
        }
        // Sem voltas de antes, espera por duas inteiras.
        let mut h = CarHealth::new();
        has(&mut h, 1..3, |_| {});
        h.on_flashback(2);
        assert_eq!(has(&mut h, 3..8, |_| {})[0], (5, 26.0));
    }

    #[test]
    fn every_health_phrase_is_in_the_pt_pt_catalog() {
        let cat = include_str!("../../../voice/catalog/pt-PT.yaml");
        for (text, id) in PHRASES {
            let line = format!("{{id: {id}, tipo: fim, texto: \"{text}\"}}");
            assert!(cat.contains(&line), "{line}");
            assert_eq!(crate::speech::pieces(text).unwrap(), [id]);
        }
    }

    #[test]
    fn a_car_only_changes_with_other_tyres_more_wear_or_new_damage() {
        use CarChange::{Broken, Same, Tyres, Worse};
        let then = CarForm {
            compound: 17,
            wear_pct: Some(10.0),
            damage_pct: [0, 0, 0, 5, 0],
            brakes_pct: 5,
            puncture_pct: 0,
        };
        let com = |muda: &dyn Fn(&mut CarForm)| {
            let mut c = then;
            muda(&mut c);
            c.change_since(&then)
        };
        assert_eq!(com(&|_| ()), Same);
        for (composto, muda) in [
            (0, Same),
            (18, Tyres),
            (16, Tyres),
            (7, Broken),
            (8, Broken),
            (15, Broken),
        ] {
            assert_eq!(com(&|c| c.compound = composto), muda, "{composto}");
        }
        for (desgaste, muda) in [
            (Some(29.0), Same),
            (Some(30.0), Tyres),
            (Some(59.0), Tyres),
            (Some(60.0), Broken),
            (Some(2.0), Same),
            (None, Same),
        ] {
            assert_eq!(com(&|c| c.wear_pct = desgaste), muda, "{desgaste:?}");
        }
        // Uma peça chega; o que já estava estragado na volta de referência não conta.
        for (peca, dano, muda) in [
            (3, 14, Same),
            (3, 15, Worse),
            (3, 24, Worse),
            (3, 25, Broken),
            // O que cala o engenheiro começa onde se avisa da asa.
            (1, WING_PCT - 1, Worse),
            (1, WING_PCT, Broken),
            (3, 0, Same),
        ] {
            assert_eq!(com(&|c| c.damage_pct[peca] = dano), muda, "{peca} {dano}");
        }
        assert_eq!(com(&|c| c.brakes_pct = 24), Same);
        assert_eq!(com(&|c| c.brakes_pct = 25), Worse);
        assert_eq!(com(&|c| c.puncture_pct = 19), Same);
        assert_eq!(com(&|c| c.puncture_pct = 40), Broken);
        // Já gastos na volta de referência: são os mesmos.
        let gastos = CarForm {
            wear_pct: Some(62.0),
            ..then
        };
        assert_eq!(gastos.change_since(&gastos), Same);
        // O que não se sabe da volta de referência não esconde o de agora.
        let sem_desgaste = CarForm {
            wear_pct: None,
            ..then
        };
        assert_eq!(gastos.change_since(&sem_desgaste), Broken);
        assert_eq!(then.change_since(&sem_desgaste), Same);
        assert_eq!(gastos.change_since(&CarForm::default()), Broken);
        assert_eq!(then.change_since(&CarForm::default()), Same);
    }

    #[test]
    fn damage_at_the_end_of_a_lap_is_not_the_damage_it_was_driven_with() {
        let wing = |left: u8| CarForm {
            compound: 16,
            wear_pct: Some(4.0),
            damage_pct: [left, 0, 0, 0, 0],
            ..CarForm::default()
        };
        // Bateu na última curva da volta de referência: o resto dela foi com a asa inteira.
        let then = wing(80).over_a_lap(&wing(0));
        assert_eq!(then, wing(0));
        assert_eq!(wing(80).change_since(&then), CarChange::Broken);
        assert_eq!(wing(80).change_since(&wing(80)), CarChange::Same);
    }
}
