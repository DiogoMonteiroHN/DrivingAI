//! Voltas indexadas pela distância, tempos por microsetor e volta ideal.

/// Um ponto da volta, guardado pela distância percorrida.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sample {
    /// Distância na volta (m), desde a linha de meta.
    pub distance_m: f32,
    /// Tempo desde o início da volta (ms).
    pub time_ms: u32,
    pub speed_kmh: f32,
    /// 0.0 a 1.0
    pub throttle: f32,
    /// 0.0 a 1.0
    pub brake: f32,
    /// -1.0 a 1.0
    pub steer: f32,
    pub gear: i8,
}

/// Uma volta completa ou parcial.
#[derive(Debug, Clone, PartialEq)]
pub struct Lap {
    pub number: u8,
    /// Tempo oficial da volta (ms), dado pelo jogo no fim da volta.
    pub time_ms: u32,
    /// `false` se o jogo a invalidou (ex.: limites de pista).
    pub valid: bool,
    pub track_length_m: f32,
    /// Amostras por distância crescente (garantido por [`Lap::new`]).
    samples: Vec<Sample>,
}

/// Distância máxima (m) entre o início/fim das amostras e a linha de meta para a volta
/// contar como completa.
const COMPLETE_TOLERANCE_M: f32 = 60.0;

impl Lap {
    /// Cria uma volta. Remove amostras inválidas (NaN, fora da pista) e mantém só as de
    /// distância crescente, para que as interpolações sejam sempre válidas.
    pub fn new(
        number: u8,
        time_ms: u32,
        valid: bool,
        track_length_m: f32,
        samples: Vec<Sample>,
    ) -> Self {
        let mut clean: Vec<Sample> = Vec::with_capacity(samples.len());
        for s in samples {
            let ok =
                s.distance_m.is_finite() && s.distance_m >= 0.0 && s.distance_m <= track_length_m;
            if !ok {
                continue;
            }
            if clean
                .last()
                .is_none_or(|l| s.distance_m > l.distance_m && s.time_ms >= l.time_ms)
            {
                clean.push(s);
            }
        }
        Self {
            number,
            time_ms,
            valid,
            track_length_m,
            samples: clean,
        }
    }

    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    /// `true` se as amostras cobrem a volta de ponta a ponta.
    pub fn is_complete(&self) -> bool {
        match (self.samples.first(), self.samples.last()) {
            (Some(a), Some(b)) => {
                self.track_length_m > 0.0
                    && self.time_ms > 0
                    && a.distance_m <= COMPLETE_TOLERANCE_M
                    && b.distance_m >= self.track_length_m - COMPLETE_TOLERANCE_M
            }
            _ => false,
        }
    }

    /// Tempo (ms, com frações) em que o carro passou na distância `d`.
    /// Usa 0 m → 0 ms e o comprimento da pista → tempo oficial da volta como extremos.
    pub fn time_at(&self, d: f32) -> Option<f32> {
        if !self.is_complete() || !d.is_finite() {
            return None;
        }
        let d = d.clamp(0.0, self.track_length_m);
        let first = Sample {
            distance_m: 0.0,
            time_ms: 0,
            ..Default::default()
        };
        let last = Sample {
            distance_m: self.track_length_m,
            time_ms: self.time_ms,
            ..Default::default()
        };
        let idx = self.samples.partition_point(|s| s.distance_m < d);
        let before = if idx == 0 {
            first
        } else {
            self.samples[idx - 1]
        };
        let after = self.samples.get(idx).copied().unwrap_or(last);
        let span = after.distance_m - before.distance_m;
        if span <= 0.0 {
            return Some(after.time_ms as f32);
        }
        let k = (d - before.distance_m) / span;
        Some(before.time_ms as f32 + k * (after.time_ms as f32 - before.time_ms as f32))
    }

    /// Tempo de cada um dos `count` microsetores iguais (ms). A soma é o tempo da volta.
    pub fn microsector_times(&self, count: usize) -> Option<Vec<f32>> {
        if count == 0 || !self.is_complete() {
            return None;
        }
        let step = self.track_length_m / count as f32;
        let mut out = Vec::with_capacity(count);
        let mut prev = 0.0f32;
        for k in 1..=count {
            let t = if k == count {
                self.time_ms as f32
            } else {
                self.time_at(step * k as f32)?
            };
            out.push((t - prev).max(0.0));
            prev = t;
        }
        Some(out)
    }

    /// Amostra mais próxima de uma distância (para mostrar velocidade, mudança…).
    pub fn sample_near(&self, d: f32) -> Option<&Sample> {
        if self.samples.is_empty() || !d.is_finite() {
            return None;
        }
        let idx = self.samples.partition_point(|s| s.distance_m < d);
        let candidates = [idx.checked_sub(1), Some(idx)];
        candidates
            .into_iter()
            .flatten()
            .filter_map(|i| self.samples.get(i))
            .min_by(|a, b| {
                (a.distance_m - d)
                    .abs()
                    .total_cmp(&(b.distance_m - d).abs())
            })
    }
}

/// As voltas de uma sessão numa pista.
#[derive(Debug, Clone, Default)]
pub struct SessionLaps {
    pub microsectors: usize,
    laps: Vec<Lap>,
}

/// Limite de voltas guardadas por sessão (memória limitada).
pub const MAX_LAPS: usize = 500;

impl SessionLaps {
    pub fn new(microsectors: usize) -> Self {
        Self {
            microsectors,
            laps: Vec::new(),
        }
    }

    pub fn push(&mut self, lap: Lap) {
        if self.laps.len() < MAX_LAPS {
            self.laps.push(lap);
        }
    }

    pub fn laps(&self) -> &[Lap] {
        &self.laps
    }

    fn usable(&self) -> impl Iterator<Item = &Lap> {
        self.laps.iter().filter(|l| l.valid && l.is_complete())
    }

    /// Melhor volta válida e completa.
    pub fn best_lap(&self) -> Option<&Lap> {
        self.usable().min_by_key(|l| l.time_ms)
    }

    /// Melhor tempo de cada microsetor entre todas as voltas válidas, e a volta de onde veio.
    pub fn best_microsectors(&self) -> Option<Vec<(f32, u8)>> {
        let mut best: Option<Vec<(f32, u8)>> = None;
        for lap in self.usable() {
            let Some(times) = lap.microsector_times(self.microsectors) else {
                continue;
            };
            match &mut best {
                None => best = Some(times.iter().map(|&t| (t, lap.number)).collect()),
                Some(b) => {
                    for (slot, &t) in b.iter_mut().zip(&times) {
                        if t < slot.0 {
                            *slot = (t, lap.number);
                        }
                    }
                }
            }
        }
        best
    }

    /// Volta ideal: soma dos melhores microsetores (ms).
    pub fn ideal_lap_ms(&self) -> Option<f32> {
        Some(self.best_microsectors()?.iter().map(|(t, _)| t).sum())
    }

    /// Diferença (ms) de cada microsetor de `lap` para o melhor microsetor da sessão.
    /// Positivo = mais lento.
    pub fn microsector_deltas(&self, lap: &Lap) -> Option<Vec<f32>> {
        let best = self.best_microsectors()?;
        let mine = lap.microsector_times(self.microsectors)?;
        Some(mine.iter().zip(best).map(|(m, (b, _))| m - b).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gera uma volta sintética: pista de `len` m, velocidade que cai nas "curvas",
    /// `slow_at` atrasa o carro num troço (perde `loss_ms`).
    pub(crate) fn synthetic_lap(
        number: u8,
        len: f32,
        slow_at: Option<(f32, f32)>,
        loss_ms: f32,
    ) -> Lap {
        let mut samples = Vec::new();
        let mut t = 0.0f32;
        let mut d = 0.0f32;
        let dt = 1000.0 / 60.0;
        while d < len {
            let base = 70.0 + 20.0 * (d / len * std::f32::consts::TAU * 3.0).cos(); // m/s
            let mut v = base;
            if let Some((a, b)) = slow_at
                && d >= a
                && d < b
            {
                v = base * (1.0 - loss_ms / ((b - a) / base * 1000.0 + loss_ms));
            }
            samples.push(Sample {
                distance_m: d,
                time_ms: t as u32,
                speed_kmh: v * 3.6,
                throttle: 1.0,
                gear: 7,
                ..Default::default()
            });
            d += v * dt / 1000.0;
            t += dt;
        }
        let total = t - (d - len) / 70.0 * 1000.0;
        Lap::new(number, total as u32, true, len, samples)
    }

    #[test]
    fn microsectors_sum_to_lap_time() {
        let lap = synthetic_lap(1, 5000.0, None, 0.0);
        assert!(lap.is_complete());
        let ms = lap.microsector_times(24).unwrap();
        assert_eq!(ms.len(), 24);
        let sum: f32 = ms.iter().sum();
        assert!(
            (sum - lap.time_ms as f32).abs() < 1.0,
            "{sum} vs {}",
            lap.time_ms
        );
        assert!(ms.iter().all(|&t| t > 0.0));
    }

    #[test]
    fn time_at_is_monotonic_and_bounded() {
        let lap = synthetic_lap(1, 5000.0, None, 0.0);
        let mut prev = -1.0;
        for i in 0..=100 {
            let t = lap.time_at(50.0 * i as f32).unwrap();
            assert!(t >= prev);
            prev = t;
        }
        assert_eq!(lap.time_at(0.0), Some(0.0));
        assert_eq!(lap.time_at(9999.0), Some(lap.time_ms as f32));
        assert_eq!(lap.time_at(f32::NAN), None);
    }

    #[test]
    fn ideal_lap_combines_best_microsectors() {
        let mut s = SessionLaps::new(24);
        // Volta 1 perde tempo no início, volta 2 no fim: a ideal é melhor do que ambas.
        s.push(synthetic_lap(1, 4800.0, Some((200.0, 600.0)), 400.0));
        s.push(synthetic_lap(2, 4800.0, Some((4000.0, 4400.0)), 300.0));
        let best = s.best_lap().unwrap();
        assert_eq!(best.number, 2);
        let ideal = s.ideal_lap_ms().unwrap();
        assert!(
            ideal < best.time_ms as f32 - 200.0,
            "ideal {ideal} best {}",
            best.time_ms
        );
        let bm = s.best_microsectors().unwrap();
        assert_eq!(bm[2].1, 2, "MS 3 vem da volta 2");
        assert_eq!(bm[22].1, 1, "MS 23 vem da volta 1");
        let deltas = s.microsector_deltas(&s.laps()[0]).unwrap();
        assert!(deltas[2] > 100.0);
        assert!(deltas[22].abs() < 1.0);
    }

    #[test]
    fn invalid_and_partial_laps_are_ignored() {
        let mut s = SessionLaps::new(24);
        let mut invalid = synthetic_lap(1, 5000.0, None, 0.0);
        invalid.valid = false;
        invalid.time_ms -= 5000;
        s.push(invalid);
        let full = synthetic_lap(2, 5000.0, None, 0.0);
        let partial = Lap::new(3, 30_000, true, 5000.0, full.samples()[200..].to_vec());
        assert!(!partial.is_complete());
        s.push(partial);
        s.push(full);
        assert_eq!(s.best_lap().unwrap().number, 2);
        assert!(s.ideal_lap_ms().is_some());
    }

    #[test]
    fn bad_samples_are_dropped() {
        let samples = vec![
            Sample {
                distance_m: -5.0,
                time_ms: 0,
                ..Default::default()
            },
            Sample {
                distance_m: 10.0,
                time_ms: 100,
                ..Default::default()
            },
            Sample {
                distance_m: f32::NAN,
                time_ms: 150,
                ..Default::default()
            },
            Sample {
                distance_m: 8.0,
                time_ms: 200,
                ..Default::default()
            },
            Sample {
                distance_m: 20.0,
                time_ms: 300,
                ..Default::default()
            },
            Sample {
                distance_m: 9e9,
                time_ms: 400,
                ..Default::default()
            },
        ];
        let lap = Lap::new(1, 1000, true, 100.0, samples);
        let d: Vec<f32> = lap.samples().iter().map(|s| s.distance_m).collect();
        assert_eq!(d, vec![10.0, 20.0]);
        assert!(!lap.is_complete());
        assert_eq!(lap.microsector_times(4), None);
    }

    #[test]
    fn sample_near_finds_closest() {
        let lap = synthetic_lap(1, 5000.0, None, 0.0);
        let s = lap.sample_near(2500.0).unwrap();
        assert!((s.distance_m - 2500.0).abs() < 2.0);
        assert!(
            Lap::new(1, 1, true, 10.0, vec![])
                .sample_near(1.0)
                .is_none()
        );
    }
}
