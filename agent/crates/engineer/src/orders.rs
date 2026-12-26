//! O que já se mandou o piloto fazer e ainda vale: poupar combustível, poupar pneus e as curvas onde
//! levantar o pé. Os conselhos de ritmo não o podem contrariar. Ganha por esta ordem: combustível
//! que não chega, pneus, ritmo.

use crate::corners::Finding;
use crate::prefs::DrivingMode;

/// As ordens em vigor. Cada uma começa quando a frase se ouve.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Orders {
    /// O combustível não chega: até chegar.
    pub fuel: bool,
    /// Poupar pneus: até à paragem.
    pub tyres: bool,
    /// Números das curvas onde se pediu para levantar o pé: valem com a ordem do combustível.
    pub lift: Vec<u8>,
}

impl Orders {
    /// Este problema vale um conselho, com o modo que o piloto escolheu e as ordens em vigor?
    pub fn wants(&self, mode: DrivingMode, f: &Finding) -> bool {
        mode.wants(f)
            && (!self.fuel || DrivingMode::SaveFuel.wants(f))
            && (!self.tyres || DrivingMode::SaveTyres.wants(f))
    }

    /// Nesta curva manda o combustível: não se fala de ritmo lá, e a passagem não conta.
    pub fn corner_taken(&self, corner: u8) -> bool {
        self.fuel && self.lift.contains(&corner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn todos() -> [Finding; 5] {
        [
            Finding::BrakesEarly { by_m: 12.0 },
            Finding::BrakesLate { by_m: 12.0 },
            Finding::SlowApex { by_kmh: 6.0 },
            Finding::LateThrottle { by_m: 12.0 },
            Finding::Gear {
                yours: 4,
                target: 3,
            },
        ]
    }

    /// O que passa, pela ordem de [`todos`].
    fn passa(o: &Orders, mode: DrivingMode) -> [bool; 5] {
        todos().map(|f| o.wants(mode, &f))
    }

    #[test]
    fn an_order_takes_away_the_advice_that_goes_against_it() {
        let nada = Orders::default();
        let fuel = Orders {
            fuel: true,
            ..Default::default()
        };
        let tyres = Orders {
            tyres: true,
            ..Default::default()
        };
        let ambas = Orders {
            fuel: true,
            ..tyres.clone()
        };
        use DrivingMode::Race;
        assert_eq!(passa(&nada, Race), [true; 5]);
        // Combustível: nem "trava mais tarde", nem mudança.
        assert_eq!(passa(&fuel, Race), [false, true, true, true, false]);
        // Pneus: nem "trava mais tarde", nem "acelera mais cedo".
        assert_eq!(passa(&tyres, Race), [false, true, true, false, true]);
        assert_eq!(passa(&ambas, Race), [false, true, true, false, false]);
    }

    #[test]
    fn the_mode_the_driver_chose_still_counts() {
        for mode in DrivingMode::ALL {
            let so_o_modo = todos().map(|f| mode.wants(&f));
            assert_eq!(passa(&Orders::default(), mode), so_o_modo, "{mode:?}");
        }
        let fuel = Orders {
            fuel: true,
            ..Default::default()
        };
        let p = passa(&fuel, DrivingMode::SaveTyres);
        assert_eq!(p, [false, true, true, false, false]);
    }

    #[test]
    fn the_corners_to_lift_last_as_long_as_the_fuel_order() {
        let mut o = Orders {
            fuel: true,
            tyres: false,
            lift: vec![3, 8],
        };
        assert!(o.corner_taken(3) && o.corner_taken(8) && !o.corner_taken(4));
        o.fuel = false;
        assert!(!o.corner_taken(3), "o combustível já chega");
    }
}
