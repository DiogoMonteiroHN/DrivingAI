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
//!   Se o que está no depósito não chega às voltas que faltam (com [`FUEL_MARGIN_LAPS`] de
//!   folga), diz para poupar; no máximo de [`FUEL_REPEAT_LAPS`] em [`FUEL_REPEAT_LAPS`] voltas.
//!   As voltas que restam ([`CarHealth::fuel_laps`]) diz-as o [`crate::stint`], que também
//!   adianta "Pneus gastos" quando mede o ritmo de desgaste ([`CarHealth::claim_worn`]).
//!
//! ⚠️ POR CONFIRMAR no PC do Diogo com o F1 25: os limites [`WORN_PCT`] e [`WING_PCT`] são
//! uma primeira estimativa. A bateria (`m_ersStoreEnergy`) não se usa: a especificação não
//! diz a capacidade, e sem ela "bateria baixa/cheia" seria inventado. Também não há campo de
//! furo (só a percentagem de dano de cada pneu): "Furo." não se diz.

/// Desgaste (%) do pneu mais gasto a partir do qual se diz "pneus gastos".
pub const WORN_PCT: f32 = 60.0;
/// Descida do desgaste (pontos %) de um pacote para o outro que quer dizer outro jogo de pneus.
pub const NEW_SET_DROP_PCT: f32 = 20.0;
/// Dano (%) da asa da frente (lado pior) a partir do qual se avisa.
pub const WING_PCT: u8 = 20;
/// Dano (%) abaixo do qual a asa conta como reparada.
pub const WING_FIXED_PCT: u8 = 5;
/// Voltas de folga no combustível.
pub const FUEL_MARGIN_LAPS: f32 = 0.3;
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

pub const WORN: &str = "Pneus gastos, estamos a perder aderência.";
pub const FRONT_WING: &str = "Dano na asa da frente.";
pub const SAVE_FUEL: &str = "Poupa combustível, levanta o pé antes das travagens.";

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
        [Self::TyresWorn, Self::FrontWing, Self::SaveFuel]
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
    /// (volta, consumo) das últimas voltas normais.
    fuel_used: Vec<(u8, f32)>,
    fuel_said_lap: Option<u8>,
    /// (volta, voltas que o depósito dá ao começá-la).
    fuel_laps: Option<(u8, f32)>,
    /// Na última conta, o combustível não chegava ao fim ([`Self::short_of_fuel`]).
    short: Option<bool>,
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
        (self.fuel_laps, self.short) = (None, None);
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

    /// O combustível não chega às voltas que faltam (com [`FUEL_MARGIN_LAPS`] de folga)? É a conta
    /// da última passagem pela meta; `None` enquanto não se souber.
    pub fn short_of_fuel(&self) -> Option<bool> {
        self.short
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
            || now.total_laps == 0
            // A volta 1 tem a grelha e a volta de formação; depois da meta já não conta.
            || lap < 2
            || lap > now.total_laps
            || !fuel.is_finite()
            || fuel < 0.0
        {
            return None;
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
            if self.fuel_used.len() > FUEL_SAMPLES {
                self.fuel_used.remove(0);
            }
        }
        if self.fuel_used.len() < FUEL_MIN_SAMPLES {
            return None;
        }
        let per_lap = self.fuel_used.iter().map(|u| u.1).sum::<f32>() / self.fuel_used.len() as f32;
        // Voltas que faltam, contando com a que começa agora.
        let left = f32::from(now.total_laps - lap) + 1.0;
        let has = fuel / per_lap;
        self.fuel_laps = Some((lap, has));
        let short = has + FUEL_MARGIN_LAPS < left;
        self.short = Some(short);
        if !now.odd
            && short
            && self
                .fuel_said_lap
                .is_none_or(|l| lap >= l.saturating_add(FUEL_REPEAT_LAPS))
        {
            self.fuel_said_lap = Some(lap);
            return Some(HealthCall::SaveFuel);
        }
        None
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
