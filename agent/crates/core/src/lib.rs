//! Modelo canónico partilhado por todos os jogos.
//!
//! Tudo é indexado pela distância na volta (metros), nunca pelo tempo.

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
    let fraction = (lap_distance_m / track_length_m).clamp(0.0, 1.0);
    let idx = (fraction * micro_count as f32) as usize;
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
    }
}
