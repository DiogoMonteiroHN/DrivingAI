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
//!   ecrã ao vivo mostra-o conforme a sessão, ver `painel.rs` no `pipeline`).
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
/// Voltas medidas para o consumo (as mais recentes).
const FUEL_SAMPLES: usize = 3;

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
    pub fn text(self) -> &'static str {
        match self {
            HealthCall::TyresWorn => WORN,
            HealthCall::FrontWing => FRONT_WING,
            HealthCall::SaveFuel => SAVE_FUEL,
        }
    }
}

#[derive(Debug, Default)]
pub struct CarHealth {
    worn_said: bool,
    /// Desgaste do pneu mais gasto no último pacote.
    last_wear: Option<f32>,
    wing_said: bool,
    /// (volta, combustível no início dessa volta).
    fuel_at_lap: Vec<(u8, f32)>,
    fuel_said_lap: Option<u8>,
    /// (volta, voltas que o depósito dá ao começá-la).
    fuel_laps: Option<(u8, f32)>,
}

impl CarHealth {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Flashback: as medidas de consumo podem ser de voltas apagadas. Os avisos ditos
    /// continuam ditos (o desgaste e o dano voltam a valer pelo pacote seguinte).
    pub fn on_flashback(&mut self) {
        self.fuel_at_lap.clear();
        self.fuel_laps = None;
    }

    /// Voltas que o combustível dava ao começar a volta `lap`, ao consumo medido na corrida.
    pub fn fuel_laps(&self, lap: u8) -> Option<f32> {
        self.fuel_laps.filter(|f| f.0 == lap).map(|f| f.1)
    }

    /// "Pneus gastos" vai ser dito já, antes do limite. `false` se já se disse para este jogo.
    pub fn claim_worn(&mut self) -> bool {
        !std::mem::replace(&mut self.worn_said, true)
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

    /// Pacote de estado do carro, com a volta em que o piloto vai e as voltas da corrida
    /// (`total_laps` 0 = não é corrida ou não se sabe: não se fala de combustível).
    /// `in_pits`: nas boxes ou na garagem (essa volta não conta para o consumo).
    pub fn on_status(
        &mut self,
        fuel_in_tank: f32,
        lap: u8,
        total_laps: u8,
        is_race: bool,
        in_pits: bool,
    ) -> Option<HealthCall> {
        if !is_race
            || total_laps == 0
            // A volta 1 tem a grelha e a volta de formação; depois da meta já não conta.
            || lap < 2
            || lap > total_laps
            || !fuel_in_tank.is_finite()
            || fuel_in_tank < 0.0
        {
            return None;
        }
        if in_pits {
            // Volta das boxes: o consumo dela não é o normal.
            self.fuel_at_lap.retain(|&(l, _)| l != lap);
            self.fuel_at_lap.push((lap, f32::NAN));
            return None;
        }
        if self.fuel_at_lap.last().is_some_and(|&(l, _)| l == lap) {
            return None;
        }
        // Volta nova: guarda o combustível com que começa.
        if self.fuel_at_lap.last().is_some_and(|&(l, _)| lap < l) {
            // A volta andou para trás (sessão reposta): começa de novo.
            self.fuel_at_lap.clear();
        }
        self.fuel_at_lap.push((lap, fuel_in_tank));
        if self.fuel_at_lap.len() > FUEL_SAMPLES + 1 {
            self.fuel_at_lap.remove(0);
        }
        // Consumo das voltas completas medidas (voltas seguidas, sem boxes).
        let usos: Vec<f32> = self
            .fuel_at_lap
            .windows(2)
            .filter(|w| w[1].0 == w[0].0.wrapping_add(1))
            .map(|w| w[0].1 - w[1].1)
            .filter(|u| u.is_finite() && *u > 0.0)
            .collect();
        if usos.len() < 2 {
            return None;
        }
        let por_volta = usos.iter().sum::<f32>() / usos.len() as f32;
        // Voltas que faltam, contando com a que começa agora.
        let faltam = f32::from(total_laps.saturating_sub(lap).saturating_add(1));
        let chega_para = fuel_in_tank / por_volta;
        self.fuel_laps = Some((lap, chega_para));
        if chega_para + FUEL_MARGIN_LAPS < faltam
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

    /// Corrida de 20 voltas a gastar `por_volta` kg, começando com `inicio`.
    fn race(h: &mut CarHealth, inicio: f32, por_volta: f32, ate: u8) -> Vec<(u8, HealthCall)> {
        let mut out = Vec::new();
        for lap in 1..=ate {
            let fuel = inicio - por_volta * f32::from(lap - 1);
            // Vários pacotes por volta.
            for k in 0..3 {
                if let Some(c) = h.on_status(fuel - 0.1 * k as f32, lap, 20, true, false) {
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
        assert_eq!(h.on_status(32.1, 1, 20, true, false), None);
        for lap in 2..=20u8 {
            let fuel = 32.1 - 0.6 - 1.5 * f32::from(lap - 1);
            assert_eq!(h.on_status(fuel, lap, 20, true, false), None, "volta {lap}");
        }
        // Depois da meta (volta 21 de 20): nada.
        assert_eq!(h.on_status(0.4, 21, 20, true, false), None);
        // Fora da corrida: nada.
        let mut h = CarHealth::new();
        for lap in 1..10 {
            assert_eq!(
                h.on_status(5.0 - f32::from(lap), lap, 20, false, false),
                None
            );
        }
    }

    #[test]
    fn pit_laps_and_flashbacks_do_not_count_as_consumption() {
        // 20 voltas a 1 kg com 21 kg: chega. Na volta 3, nas boxes, o pacote traz um valor
        // estranho (10 kg); se essa volta contasse, o consumo médio dava para avisar.
        let mut h = CarHealth::new();
        assert_eq!(h.on_status(20.0, 2, 20, true, false), None);
        assert_eq!(h.on_status(10.0, 3, 20, true, true), None);
        assert_eq!(h.on_status(18.0, 4, 20, true, false), None);
        assert_eq!(h.on_status(17.0, 5, 20, true, false), None);
        assert_eq!(
            h.on_status(16.0, 6, 20, true, false),
            None,
            "a volta das boxes não conta"
        );
        // Flashback: recomeça a medir (uma medida só não chega).
        h.on_flashback();
        assert_eq!(h.on_status(7.0, 7, 20, true, false), None);
        assert_eq!(h.on_status(f32::NAN, 8, 20, true, false), None);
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
}
