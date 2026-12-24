//! Desgaste dos pneus e consumo de combustível medidos nos treinos (passo 3.13, PLANO §4.24):
//! quanto gasta cada composto por volta nesta pista com este carro, e quanto combustível se gasta por volta,
//! para o plano de corrida dizer até onde chegam os pneus e se o combustível chega.
//!
//! Só com o que o jogo publica: o desgaste de cada pneu (pacote de danos, % de 0 a 100), o
//! composto visual, a idade do jogo de pneus e o combustível no depósito (pacote de estado do
//! carro). Quem chama só passa voltas de treinos e qualificação. Guarda-se só em
//! memória, enquanto a app está aberta: um fim de semana (treinos → qualificação → corrida)
//! feito na mesma execução da app. Nada de valores inventados: sem voltas medidas, nada se diz.

use std::collections::HashMap;

/// Voltas medidas precisas para confiar no ritmo de desgaste.
pub const MIN_WEAR_LAPS: usize = 3;

/// Desgaste por volta abaixo do qual não vale a pena falar (pneus quase não gastam, ou o
/// desgaste está desligado nas definições da sessão).
pub const MIN_WEAR_PER_LAP: f32 = 0.1;

/// Consumo por volta (kg) abaixo do qual não se fala (o combustível não está a gastar-se).
pub const MIN_FUEL_PER_LAP: f32 = 0.1;

/// Consumo por volta (kg) acima do qual a medida é de certeza estragada.
const MAX_FUEL_PER_LAP: f32 = 10.0;

/// Desgaste por volta acima do qual a medida é de certeza estragada (um furo, um despiste,
/// um flashback a meio): não entra na conta.
const MAX_WEAR_PER_LAP: f32 = 25.0;

/// Ritmo de desgaste de um composto numa pista.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WearRate {
    /// Composto visual do jogo (16 macio, 17 médio, 18 duro, 7 intermédio, 8 chuva).
    pub compound: u8,
    /// Desgaste por volta do pneu mais gasto (pontos percentuais).
    pub pct_per_lap: f32,
    /// Voltas medidas.
    pub laps: usize,
}

/// Fotografia dos pneus no fim de uma volta (o que a app lê dos pacotes 7 e 10).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TyreSample {
    /// Categoria do carro (`m_formula` do pacote de sessão): os pneus e o depósito da F2 não
    /// são os do F1, nada do que se mede num carro vale para o outro.
    pub formula: u8,
    /// Pista (`m_trackId` do pacote de sessão).
    pub track: i8,
    pub compound: u8,
    /// Voltas do jogo de pneus (`m_tyresAgeLaps`).
    pub age_laps: u8,
    /// Desgaste dos 4 pneus (%, ordem do jogo: TE, TD, FE, FD).
    pub wear: [f32; 4],
    /// Combustível no depósito (kg, `m_fuelInTank`).
    pub fuel_kg: f32,
    /// A volta que acabou foi feita toda em pista (nem entrada nem saída das boxes).
    pub clean_lap: bool,
}

impl TyreSample {
    /// Desgaste do pneu mais gasto; `None` se algum valor não é um número entre 0 e 100.
    pub fn worst(&self) -> Option<f32> {
        if self
            .wear
            .iter()
            .any(|w| !w.is_finite() || !(0.0..=100.0).contains(w))
        {
            return None;
        }
        Some(self.wear.iter().copied().fold(0.0, f32::max))
    }
}

/// Aprende o desgaste por volta de cada composto, em cada pista e com cada categoria de carro.
#[derive(Debug, Default)]
pub struct WearLearner {
    last: Option<TyreSample>,
    /// (categoria, pista, composto).
    deltas: HashMap<(u8, i8, u8), Vec<f32>>,
    /// (categoria, pista).
    fuel: HashMap<(u8, i8), Vec<f32>>,
}

impl WearLearner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fim de uma volta. Conta a diferença face à volta anterior só se é o mesmo jogo de
    /// pneus (mesmo carro, pista e composto, idade +1), a volta foi toda em pista e o desgaste subiu
    /// um valor plausível. Pneus novos, flashbacks e voltas das boxes recomeçam a medida.
    /// O combustível conta nas mesmas condições (a idade +1 garante que é a volta seguinte,
    /// e não a mesma volta refeita depois de um flashback) e se baixou um valor plausível.
    pub fn on_lap(&mut self, s: TyreSample) {
        let Some(p) = self.last.replace(s) else {
            return;
        };
        let mesmo_jogo = p.formula == s.formula
            && p.track == s.track
            && p.compound == s.compound
            && s.age_laps == p.age_laps.saturating_add(1);
        if !mesmo_jogo || !s.clean_lap {
            return;
        }
        let gasto = p.fuel_kg - s.fuel_kg;
        if gasto.is_finite() && gasto > 0.0 && gasto <= MAX_FUEL_PER_LAP {
            self.fuel
                .entry((s.formula, s.track))
                .or_default()
                .push(gasto);
        }
        let (Some(antes), Some(agora)) = (p.worst(), s.worst()) else {
            return;
        };
        let delta = agora - antes;
        if (0.0..=MAX_WEAR_PER_LAP).contains(&delta) {
            self.deltas
                .entry((s.formula, s.track, s.compound))
                .or_default()
                .push(delta);
        }
    }

    /// Esquece a última volta (sessão nova, outro carro): a próxima não se compara com ela.
    pub fn break_stint(&mut self) {
        self.last = None;
    }

    /// Ritmo medido (mediana das voltas, para um despiste não estragar a conta), se houver
    /// voltas suficientes e o pneu gastar de facto.
    pub fn rate(&self, formula: u8, track: i8, compound: u8) -> Option<WearRate> {
        let d = self.deltas.get(&(formula, track, compound))?;
        let med = median(d)?;
        (med >= MIN_WEAR_PER_LAP).then_some(WearRate {
            compound,
            pct_per_lap: med,
            laps: d.len(),
        })
    }

    /// Combustível gasto por volta nesta pista com este carro (kg, mediana), com voltas
    /// suficientes.
    pub fn fuel_rate(&self, formula: u8, track: i8) -> Option<f32> {
        median(self.fuel.get(&(formula, track))?).filter(|&m| m >= MIN_FUEL_PER_LAP)
    }
}

/// Mediana, com pelo menos [`MIN_WEAR_LAPS`] valores.
fn median(d: &[f32]) -> Option<f32> {
    if d.len() < MIN_WEAR_LAPS {
        return None;
    }
    let mut v = d.to_vec();
    v.sort_unstable_by(f32::total_cmp);
    let m = v.len() / 2;
    Some(if v.len().is_multiple_of(2) {
        (v[m - 1] + v[m]) / 2.0
    } else {
        v[m]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(age: u8, w: f32) -> TyreSample {
        TyreSample {
            formula: 13,
            track: 10,
            compound: 17,
            age_laps: age,
            wear: [w, w - 0.5, w - 1.0, w - 0.2],
            // 1,6 kg por volta.
            fuel_kg: 100.0 - 1.6 * f32::from(age),
            clean_lap: true,
        }
    }

    #[test]
    fn fuel_per_lap_on_the_same_track() {
        let mut l = WearLearner::new();
        for age in 1..=3 {
            l.on_lap(s(age, 2.0 * f32::from(age)));
        }
        assert_eq!(l.fuel_rate(13, 10), None, "só 2 voltas");
        l.on_lap(s(4, 8.0));
        assert!((l.fuel_rate(13, 10).unwrap() - 1.6).abs() < 1e-4);
        assert_eq!(l.fuel_rate(13, 11), None);
        // Flashback (a mesma volta refeita): não conta, nem com o combustível a subir.
        let mut l = WearLearner::new();
        for age in [1, 1, 2, 2, 3, 3] {
            l.on_lap(s(age, 1.0));
        }
        assert!(
            l.fuel.get(&(13, 10)).is_none_or(|v| v.len() == 2),
            "{:?}",
            l.fuel
        );
        // Sem consumo (contrarrelógio): nada.
        let mut l = WearLearner::new();
        for age in 1..=6 {
            let mut x = s(age, 1.0);
            x.fuel_kg = 50.0;
            l.on_lap(x);
        }
        assert_eq!(l.fuel_rate(13, 10), None);
    }

    #[test]
    fn needs_three_clean_laps_on_the_same_set() {
        let mut l = WearLearner::new();
        l.on_lap(s(1, 2.0));
        l.on_lap(s(2, 4.0));
        l.on_lap(s(3, 6.1));
        assert_eq!(l.rate(13, 10, 17), None);
        l.on_lap(s(4, 8.0));
        let r = l.rate(13, 10, 17).unwrap();
        assert_eq!(r.laps, 3);
        assert!((r.pct_per_lap - 2.0).abs() < 1e-4, "{r:?}");
        assert_eq!(l.rate(13, 10, 16), None);
        assert_eq!(l.rate(13, 11, 17), None);
    }

    #[test]
    fn median_ignores_one_bad_lap() {
        let mut l = WearLearner::new();
        for (age, w) in [(1, 2.0), (2, 4.0), (3, 14.0), (4, 16.0), (5, 18.0)] {
            l.on_lap(s(age, w));
        }
        // diferenças 2, 10, 2, 2 → mediana 2
        assert!((l.rate(13, 10, 17).unwrap().pct_per_lap - 2.0).abs() < 1e-4);
    }

    #[test]
    fn new_tyres_pit_laps_flashbacks_and_bad_values_restart() {
        let mut l = WearLearner::new();
        l.on_lap(s(5, 10.0));
        l.on_lap(s(0, 0.5)); // pneus novos: idade baixou
        let mut box_lap = s(1, 1.5);
        box_lap.clean_lap = false;
        l.on_lap(box_lap); // volta de saída das boxes
        l.on_lap(s(2, 1.0)); // flashback: o desgaste desceu
        let mut nan = s(3, 3.0);
        nan.wear[0] = f32::NAN;
        l.on_lap(nan);
        l.on_lap(s(4, 5.0)); // anterior inválida: não compara
        l.on_lap(s(6, 7.0)); // saltou uma volta
        let mut outra = s(7, 9.0);
        outra.compound = 16;
        l.on_lap(outra);
        assert!(l.deltas.is_empty(), "{:?}", l.deltas);
    }

    #[test]
    fn no_wear_means_nothing_to_say() {
        let mut l = WearLearner::new();
        for age in 1..=6 {
            l.on_lap(s(age, 3.0));
        }
        assert_eq!(l.rate(13, 10, 17), None);
    }

    #[test]
    fn each_car_category_learns_its_own_wear_and_fuel() {
        let mut l = WearLearner::new();
        for age in 1..=4 {
            l.on_lap(s(age, 2.0 * f32::from(age)));
        }
        assert!(l.rate(13, 10, 17).is_some() && l.fuel_rate(13, 10).is_some());
        // A F2 na mesma pista e com o mesmo número de composto: nada do F1.
        assert_eq!(l.rate(2, 10, 17), None);
        assert_eq!(l.fuel_rate(2, 10), None);
        // De um carro para o outro sem parar: a volta não se compara com a anterior.
        let mut outro = s(5, 11.0);
        outro.formula = 2;
        l.on_lap(outro);
        assert_eq!(l.rate(13, 10, 17).unwrap().laps, 3);
        assert!(!l.fuel.contains_key(&(2, 10)), "{:?}", l.fuel);
    }

    #[test]
    fn break_stint_forgets_the_last_lap() {
        let mut l = WearLearner::new();
        l.on_lap(s(1, 2.0));
        l.break_stint();
        l.on_lap(s(2, 4.0));
        assert!(l.deltas.is_empty());
    }
}
