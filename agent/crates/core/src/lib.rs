//! Modelo canónico partilhado por todos os jogos.
//!
//! Tudo é indexado pela distância na volta (metros), nunca pelo tempo.

pub mod lap;

pub use lap::{Lap, Sample, SessionLaps};

/// Número de microsetores por volta por defeito (8 por setor).
pub const DEFAULT_MICROSECTORS: usize = 24;

/// Índice do microsetor (0-based) para uma distância na volta.
///
/// Devolve `None` se o comprimento da volta não for positivo ou se `micro_count` for 0.
/// Distâncias negativas contam como 0 e distâncias além do fim contam como o último microsetor.
pub fn microsector_index(
    lap_distance_m: f32,
    track_length_m: f32,
    micro_count: usize,
) -> Option<usize> {
    let valid_length = track_length_m.is_finite() && track_length_m > 0.0;
    if micro_count == 0 || !valid_length || !lap_distance_m.is_finite() {
        return None;
    }
    // Em f64 para não perder precisão nos limites exatos entre microsetores.
    let scaled = f64::from(lap_distance_m) * micro_count as f64 / f64::from(track_length_m);
    let idx = scaled.clamp(0.0, micro_count as f64).floor() as usize;
    Some(idx.min(micro_count - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_of_lap_is_first_microsector() {
        assert_eq!(microsector_index(0.0, 5000.0, 24), Some(0));
    }

    #[test]
    fn end_of_lap_is_last_microsector() {
        assert_eq!(microsector_index(5000.0, 5000.0, 24), Some(23));
        assert_eq!(microsector_index(5200.0, 5000.0, 24), Some(23));
    }

    #[test]
    fn middle_of_lap() {
        assert_eq!(microsector_index(2500.0, 5000.0, 24), Some(12));
    }

    #[test]
    fn negative_distance_counts_as_start() {
        // O F1 envia distância negativa antes de cruzar a linha na volta de saída.
        assert_eq!(microsector_index(-30.0, 5000.0, 24), Some(0));
    }

    #[test]
    fn invalid_inputs() {
        assert_eq!(microsector_index(10.0, 0.0, 24), None);
        assert_eq!(microsector_index(10.0, 5000.0, 0), None);
        assert_eq!(microsector_index(f32::NAN, 5000.0, 24), None);
        assert_eq!(microsector_index(10.0, f32::NAN, 24), None);
        assert_eq!(microsector_index(f32::INFINITY, 5000.0, 24), None);
        assert_eq!(microsector_index(10.0, f32::INFINITY, 24), None);
        assert_eq!(microsector_index(10.0, -5000.0, 24), None);
    }

    #[test]
    fn exact_boundaries_are_not_lost_to_rounding() {
        assert_eq!(microsector_index(2650.0, 5000.0, 100), Some(53));
        // 4800 m / 24 = 200 m por microsetor: fronteiras exatas em f32.
        for k in 0..24 {
            let d = 200.0 * k as f32;
            assert_eq!(microsector_index(d, 4800.0, 24), Some(k), "fronteira {k}");
            assert_eq!(
                microsector_index(d + 199.9, 4800.0, 24),
                Some(k),
                "fim do {k}"
            );
        }
    }
}
