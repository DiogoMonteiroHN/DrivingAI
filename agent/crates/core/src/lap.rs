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
    /// Onde o jogo a anulou (m desde a meta), se se viu: `Some(0.0)` = já começou anulada (a
    /// falta foi antes da meta ou logo a seguir). `None` numa volta válida ou quando não se
    /// sabe onde foi (app ligada a meio da volta, pacotes perdidos).
    pub invalidated_m: Option<f32>,
    pub track_length_m: f32,
    /// `true` se o carro passou pelas boxes nesta volta (volta de entrada ou saída).
    /// Estas voltas não contam para a melhor volta nem para a volta ideal: o pit lane pode
    /// cortar parte da pista.
    pub pit: bool,
    /// Quantos flashbacks houve nesta volta. **Nunca se mostra ao piloto** (a volta aparece
    /// como se tivesse sido feita sem flashback); só serve para regras de competição
    /// (ex.: classificações e campeonatos que não aceitam voltas com flashback).
    pub flashbacks: u16,
    /// `true` se o jogo não deu o tempo oficial e `time_ms` é uma estimativa (nunca se
    /// envia para a cloud como tempo da volta).
    pub time_estimated: bool,
    /// Amostras por distância crescente (garantido por [`Lap::new`]).
    samples: Vec<Sample>,
}

/// Distância máxima (m) entre o início/fim das amostras e a linha de meta para a volta
/// contar como completa.
const COMPLETE_TOLERANCE_M: f32 = 60.0;

/// Maior troço sem amostras (m) para os microsetores contarem como medidos (o resto da
/// fronteira entre dois microsetores é interpolado). A 300 km/h e 10 Hz são ~8 m entre
/// amostras; as voltas antigas ficam com uma a cada [`THIN_STEP_M`]. Mais é pacotes perdidos.
pub const MAX_GAP_M: f32 = 20.0;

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
        let length_ok = track_length_m.is_finite() && track_length_m > 0.0;
        for s in samples.into_iter().filter(|_| length_ok) {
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
            invalidated_m: None,
            track_length_m,
            pit: false,
            flashbacks: 0,
            time_estimated: false,
            samples: clean,
        }
    }

    /// Volta que serve para comparar: válida, completa e sem boxes. O tempo pode ser estimado:
    /// para a melhor volta e para a volta ideal, ver [`Self::counts`].
    pub fn usable(&self) -> bool {
        self.valid && !self.pit && self.is_complete()
    }

    /// Conta para a melhor volta e para a volta ideal: [`Self::usable`] e com o tempo oficial.
    pub fn counts(&self) -> bool {
        self.usable() && !self.time_estimated
    }

    /// O jogo disse o tempo oficial desta volta. As últimas amostras com o relógio para lá dele
    /// (lidas já depois da meta) saem: não são desta volta.
    pub fn set_official_time(&mut self, time_ms: u32) {
        while self.samples.last().is_some_and(|s| s.time_ms > time_ms) {
            self.samples.pop();
        }
        self.time_ms = time_ms;
        self.time_estimated = false;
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
                    && self.time_ms >= b.time_ms
                    && a.distance_m <= COMPLETE_TOLERANCE_M
                    && b.distance_m >= self.track_length_m - COMPLETE_TOLERANCE_M
            }
            _ => false,
        }
    }

    /// Reduz as amostras para uma a cada `step_m` metros (mantém a primeira e a última).
    /// Usado nas voltas antigas, para a memória não crescer sem limite.
    pub fn thin(&mut self, step_m: f32) {
        if step_m.is_nan() || step_m <= 0.0 || self.samples.len() < 3 {
            return;
        }
        let last = self.samples[self.samples.len() - 1];
        let mut next = f32::MIN;
        self.samples.retain(|s| {
            if s.distance_m >= next || s.distance_m == last.distance_m {
                next = s.distance_m + step_m;
                true
            } else {
                false
            }
        });
    }

    /// Tempo (ms, com frações) em que o carro passou na distância `d`.
    ///
    /// Nota: na volta 1 de uma corrida o carro passa a linha já com alguns segundos (desde
    /// as luzes); o primeiro microsetor dessa volta fica mais lento. Não afeta a melhor volta.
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

    /// Os microsetores medidos a sério, em ms inteiros, para guardar na cloud. A soma é
    /// exatamente o tempo oficial da volta (arredonda-se o tempo acumulado, não cada um).
    ///
    /// `None` se o tempo é estimado, se o carro passou pelas boxes (o pit lane pode cortar
    /// a pista) ou se faltam amostras num troço maior que [`MAX_GAP_M`] (aí o tempo do
    /// microsetor seria inventado pela interpolação).
    pub fn measured_microsectors_ms(&self, count: usize) -> Option<Vec<u32>> {
        if self.time_estimated || self.pit || count == 0 || count > MAX_MICROSECTORS {
            return None;
        }
        if self.max_gap_m()? > MAX_GAP_M {
            return None;
        }
        let times = self.microsector_times(count)?;
        let mut out = Vec::with_capacity(count);
        let (mut acc, mut prev) = (0.0f64, 0u32);
        for (k, t) in times.iter().enumerate() {
            acc += f64::from(*t);
            let now = if k + 1 == count {
                self.time_ms
            } else {
                (acc.round() as u32).min(self.time_ms)
            };
            out.push(now.checked_sub(prev)?);
            prev = now;
        }
        Some(out)
    }

    /// Maior troço (m) sem amostras, contando a linha de meta nas duas pontas.
    fn max_gap_m(&self) -> Option<f32> {
        if !self.is_complete() {
            return None;
        }
        let mut prev = 0.0f32;
        let mut gap = 0.0f32;
        for s in &self.samples {
            gap = gap.max(s.distance_m - prev);
            prev = s.distance_m;
        }
        Some(gap.max(self.track_length_m - prev))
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
    microsectors: usize,
    laps: Vec<Lap>,
    /// Melhores microsetores (calculados uma vez; o ecrã ao vivo pede-os 25 vezes por
    /// segundo e o custo cresceria com o número de voltas). Apagados quando as voltas mudam.
    best_cache: std::cell::OnceCell<Option<Vec<(f32, u8)>>>,
}

/// Limite de voltas guardadas por sessão (memória limitada).
pub const MAX_LAPS: usize = 500;
/// Voltas mais recentes guardadas com todas as amostras; as mais antigas (exceto a melhor)
/// ficam com uma amostra a cada [`THIN_STEP_M`] metros.
pub const FULL_DETAIL_LAPS: usize = 10;
pub const THIN_STEP_M: f32 = 5.0;
/// Máximo de microsetores por volta.
pub const MAX_MICROSECTORS: usize = 1000;

impl SessionLaps {
    pub fn new(microsectors: usize) -> Self {
        Self {
            microsectors: microsectors.clamp(1, MAX_MICROSECTORS),
            laps: Vec::new(),
            best_cache: std::cell::OnceCell::new(),
        }
    }

    pub fn microsectors(&self) -> usize {
        self.microsectors
    }

    /// Junta uma volta. No limite de [`MAX_LAPS`] sai a volta mais antiga que não seja a
    /// melhor; as voltas antigas (exceto a melhor) ficam com menos amostras.
    pub fn push(&mut self, lap: Lap) {
        self.best_cache = std::cell::OnceCell::new();
        if self.laps.len() >= MAX_LAPS {
            let best = self.best_index();
            if let Some(i) = (0..self.laps.len()).find(|&i| Some(i) != best) {
                self.laps.remove(i);
            }
        }
        self.laps.push(lap);
        let best = self.best_index();
        let old = self.laps.len().saturating_sub(FULL_DETAIL_LAPS);
        for (i, l) in self.laps[..old].iter_mut().enumerate() {
            if Some(i) != best {
                l.thin(THIN_STEP_M);
            }
        }
    }

    /// Apaga as voltas com número `>= lap_number` (o jogo voltou atrás com um flashback).
    /// Só olha para as voltas recentes, por causa da volta 255 → 0.
    pub fn truncate_from(&mut self, lap_number: u8) {
        self.best_cache = std::cell::OnceCell::new();
        while let Some(last) = self.laps.last() {
            let ahead = last.number.wrapping_sub(lap_number);
            if ahead < 100 {
                self.laps.pop();
            } else {
                break;
            }
        }
    }

    fn best_index(&self) -> Option<usize> {
        self.laps
            .iter()
            .enumerate()
            .filter(|(_, l)| l.counts())
            .min_by_key(|(_, l)| l.time_ms)
            .map(|(i, _)| i)
    }

    pub fn laps(&self) -> &[Lap] {
        &self.laps
    }

    /// O tempo oficial da última volta fechada chegou depois de ela fechar com uma estimativa.
    /// Só mexe na volta `number`, e só se for mesmo a última e estiver sem tempo oficial.
    pub fn complete_last(&mut self, number: u8, time_ms: u32) -> Option<&Lap> {
        let l = self
            .laps
            .last_mut()
            .filter(|l| l.number == number && l.time_estimated)?;
        l.set_official_time(time_ms);
        self.best_cache = std::cell::OnceCell::new();
        self.laps.last()
    }

    fn counting(&self) -> impl Iterator<Item = &Lap> {
        self.laps.iter().filter(|l| l.counts())
    }

    /// Melhor volta válida e completa, com o tempo oficial.
    pub fn best_lap(&self) -> Option<&Lap> {
        self.counting().min_by_key(|l| l.time_ms)
    }

    /// Melhor tempo de cada microsetor entre todas as voltas válidas, e a volta de onde veio.
    pub fn best_microsectors(&self) -> Option<Vec<(f32, u8)>> {
        self.best_cache
            .get_or_init(|| self.compute_best_microsectors())
            .clone()
    }

    fn compute_best_microsectors(&self) -> Option<Vec<(f32, u8)>> {
        let mut best: Option<Vec<(f32, u8)>> = None;
        for lap in self.counting() {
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
        let mut last_v = 70.0f32;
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
            last_v = v;
        }
        let total = t - (d - len) / last_v * 1000.0;
        Lap::new(number, total as u32, true, len, samples)
    }

    #[test]
    fn measured_microsectors_sum_exactly_to_official_time() {
        let lap = synthetic_lap(1, 5000.0, None, 0.0);
        let ms = lap.measured_microsectors_ms(24).unwrap();
        assert_eq!(ms.len(), 24);
        assert_eq!(ms.iter().sum::<u32>(), lap.time_ms);
        // Perto do tempo com frações.
        let f = lap.microsector_times(24).unwrap();
        for (a, b) in ms.iter().zip(&f) {
            assert!((*a as f32 - b).abs() <= 1.0, "{a} vs {b}");
        }
    }

    #[test]
    fn measured_microsectors_refuse_what_is_not_measured() {
        let base = synthetic_lap(1, 5000.0, None, 0.0);
        let mut l = base.clone();
        l.time_estimated = true;
        assert!(l.measured_microsectors_ms(24).is_none());
        let mut l = base.clone();
        l.pit = true;
        assert!(l.measured_microsectors_ms(24).is_none());
        assert!(base.measured_microsectors_ms(0).is_none());
        assert!(
            base.measured_microsectors_ms(MAX_MICROSECTORS + 1)
                .is_none()
        );
        // Volta incompleta.
        let parcial: Vec<_> = base
            .samples()
            .iter()
            .copied()
            .filter(|s| s.distance_m < 4000.0)
            .collect();
        let l = Lap::new(1, base.time_ms, true, 5000.0, parcial);
        assert!(l.measured_microsectors_ms(24).is_none());
        // Buraco de 200 m a meio (pacotes perdidos).
        let buraco: Vec<_> = base
            .samples()
            .iter()
            .copied()
            .filter(|s| !(2000.0..2200.0).contains(&s.distance_m))
            .collect();
        let l = Lap::new(1, base.time_ms, true, 5000.0, buraco);
        assert!(l.measured_microsectors_ms(24).is_none());
    }

    #[test]
    fn measured_microsectors_survive_thinning() {
        let mut lap = synthetic_lap(1, 5000.0, None, 0.0);
        lap.thin(THIN_STEP_M);
        let ms = lap.measured_microsectors_ms(24).unwrap();
        assert_eq!(ms.iter().sum::<u32>(), lap.time_ms);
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

    fn pts(v: &[(f32, u32)]) -> Vec<Sample> {
        v.iter()
            .map(|&(d, t)| Sample {
                distance_m: d,
                time_ms: t,
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn lap_time_shorter_than_its_samples_is_not_complete() {
        // Tempo oficial desatualizado: menor do que o tempo da última amostra.
        let lap = Lap::new(
            1,
            1000,
            true,
            100.0,
            pts(&[(0.0, 0), (50.0, 900), (99.0, 1500)]),
        );
        assert!(!lap.is_complete());
        assert_eq!(lap.microsector_times(4), None);
        let ok = Lap::new(
            1,
            1600,
            true,
            100.0,
            pts(&[(0.0, 0), (50.0, 900), (99.0, 1500)]),
        );
        let ms = ok.microsector_times(4).unwrap();
        assert!((ms.iter().sum::<f32>() - 1600.0).abs() < 1.0);
    }

    #[test]
    fn bad_track_length_gives_empty_lap() {
        for len in [f32::NAN, f32::INFINITY, 0.0, -10.0] {
            let lap = Lap::new(1, 1000, true, len, pts(&[(0.0, 0), (5.0, 10)]));
            assert!(lap.samples().is_empty());
            assert!(!lap.is_complete());
        }
    }

    #[test]
    fn pit_laps_do_not_count() {
        let mut s = SessionLaps::new(24);
        let mut fast = synthetic_lap(1, 5000.0, None, 0.0);
        fast.pit = true;
        fast.time_ms -= 5000;
        s.push(fast);
        s.push(synthetic_lap(2, 5000.0, None, 0.0));
        assert_eq!(s.best_lap().unwrap().number, 2);
        let ideal = s.ideal_lap_ms().unwrap();
        assert!((ideal - s.best_lap().unwrap().time_ms as f32).abs() < 1.0);
    }

    #[test]
    fn an_estimated_time_is_never_the_best_lap_nor_the_ideal() {
        let mut s = SessionLaps::new(24);
        let mut rapida = synthetic_lap(1, 5000.0, None, 0.0);
        rapida.time_estimated = true;
        s.push(rapida);
        assert!(s.best_lap().is_none());
        assert_eq!(s.ideal_lap_ms(), None);
        s.push(synthetic_lap(2, 5000.0, Some((100.0, 900.0)), 500.0));
        assert_eq!(s.best_lap().unwrap().number, 2);
        let ideal = s.ideal_lap_ms().unwrap();
        assert!((ideal - s.best_lap().unwrap().time_ms as f32).abs() < 1.0);
    }

    #[test]
    fn the_official_time_that_comes_late_completes_only_the_last_lap() {
        let mut s = SessionLaps::new(24);
        let base = synthetic_lap(1, 5000.0, None, 0.0);
        for n in [1, 2] {
            let mut l = synthetic_lap(n, 5000.0, None, 0.0);
            l.time_estimated = true;
            l.time_ms += 40;
            s.push(l);
        }
        assert_eq!(s.best_microsectors(), None);
        assert!(s.complete_last(1, base.time_ms).is_none());
        // Um pouco abaixo da última amostra: essa já é da volta seguinte.
        let fim = base.samples().last().unwrap().time_ms;
        let l = s.complete_last(2, fim - 5).unwrap();
        assert_eq!((l.time_ms, l.time_estimated), (fim - 5, false));
        assert!(l.is_complete() && l.samples().len() + 1 == base.samples().len());
        assert!(s.complete_last(2, fim).is_none(), "já tem o tempo oficial");
        assert_eq!(s.best_lap().unwrap().number, 2);
        assert!(s.best_microsectors().is_some());
    }

    #[test]
    fn truncate_from_drops_laps_after_a_flashback() {
        let mut s = SessionLaps::new(24);
        for n in 1..=4 {
            s.push(synthetic_lap(n, 5000.0, None, 0.0));
        }
        s.truncate_from(3);
        assert_eq!(
            s.laps().iter().map(|l| l.number).collect::<Vec<_>>(),
            vec![1, 2]
        );
        // Depois da volta 255 vem a 0: voltar à 0 não apaga as voltas 250–255.
        let mut w = SessionLaps::new(24);
        for n in [254u8, 255, 0, 1] {
            w.push(synthetic_lap(n, 5000.0, None, 0.0));
        }
        w.truncate_from(0);
        assert_eq!(
            w.laps().iter().map(|l| l.number).collect::<Vec<_>>(),
            vec![254, 255]
        );
    }

    #[test]
    fn memory_stays_bounded_and_best_is_kept() {
        let mut s = SessionLaps::new(24);
        let best = synthetic_lap(0, 5000.0, None, 0.0);
        let full = best.samples().len();
        s.push(best);
        for n in 1..=(MAX_LAPS + 20) {
            s.push(synthetic_lap(
                (n % 250) as u8 + 1,
                5000.0,
                Some((100.0, 900.0)),
                500.0,
            ));
        }
        assert_eq!(s.laps().len(), MAX_LAPS);
        assert_eq!(s.best_lap().unwrap().number, 0, "a melhor volta não sai");
        assert_eq!(
            s.best_lap().unwrap().samples().len(),
            full,
            "a melhor fica completa"
        );
        let old = &s.laps()[1];
        assert!(
            old.samples().len() <= 5000 / 5 + 2,
            "voltas antigas com menos amostras"
        );
        assert!(old.is_complete());
        let last = s.laps().last().unwrap();
        assert!(last.samples().len() > 1000, "as recentes ficam completas");
    }

    #[test]
    fn microsector_count_is_clamped() {
        assert_eq!(SessionLaps::new(0).microsectors(), 1);
        assert_eq!(
            SessionLaps::new(usize::MAX).microsectors(),
            MAX_MICROSECTORS
        );
    }
}
