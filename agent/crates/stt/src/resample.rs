//! Do som do microfone (qualquer taxa, 1 ou mais canais) para mono a 16 kHz.

use crate::SAMPLE_RATE;

/// Junta os canais de cada amostra (média). `channels == 0` devolve vazio.
pub fn to_mono(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels == 0 {
        return Vec::new();
    }
    if channels == 1 {
        return interleaved.to_vec();
    }
    interleaved
        .chunks_exact(channels)
        .map(|f| f.iter().sum::<f32>() / channels as f32)
        .collect()
}

/// Mono a `rate` → mono a 16 kHz. Ao descer de taxa, faz primeiro a média de cada janela
/// (filtro simples contra o aliasing) e depois interpola. Valores fora de `[-1, 1]` ou não
/// finitos são cortados.
pub fn to_16k(mono: &[f32], rate: u32) -> Vec<f32> {
    if rate == 0 || mono.is_empty() {
        return Vec::new();
    }
    let clean = |x: f32| {
        if x.is_finite() {
            x.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    };
    if rate == SAMPLE_RATE {
        return mono.iter().copied().map(clean).collect();
    }
    let ratio = f64::from(rate) / f64::from(SAMPLE_RATE);
    // Média móvel com a largura da razão (só ao descer).
    let width = if ratio > 1.0 {
        ratio.round() as usize
    } else {
        1
    };
    let smooth: Vec<f32> = if width > 1 {
        let mut out = Vec::with_capacity(mono.len());
        let mut sum = 0.0f64;
        for (i, &x) in mono.iter().enumerate() {
            sum += f64::from(clean(x));
            if i >= width {
                sum -= f64::from(clean(mono[i - width]));
            }
            out.push((sum / (i + 1).min(width) as f64) as f32);
        }
        out
    } else {
        mono.iter().copied().map(clean).collect()
    };
    let n = ((smooth.len() as f64) / ratio).floor() as usize;
    (0..n)
        .map(|i| {
            let pos = i as f64 * ratio;
            let j = pos.floor() as usize;
            let frac = (pos - j as f64) as f32;
            let a = smooth[j.min(smooth.len() - 1)];
            let b = smooth[(j + 1).min(smooth.len() - 1)];
            a + (b - a) * frac
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_becomes_mono() {
        assert_eq!(to_mono(&[1.0, 0.0, 0.5, 0.5], 2), vec![0.5, 0.5]);
        assert!(to_mono(&[1.0], 0).is_empty());
        // Um último bocado incompleto não conta.
        assert_eq!(to_mono(&[1.0, 1.0, 1.0], 2), vec![1.0]);
    }

    #[test]
    fn rates_become_16k() {
        let one_sec_48k = vec![0.25f32; 48_000];
        let out = to_16k(&one_sec_48k, 48_000);
        assert_eq!(out.len(), 16_000);
        assert!(out[100..].iter().all(|x| (x - 0.25).abs() < 1e-4));
        let one_sec_8k = vec![0.1f32; 8_000];
        assert_eq!(to_16k(&one_sec_8k, 8_000).len(), 16_000);
        assert_eq!(to_16k(&[0.0; 44_100], 44_100).len(), 16_000);
        assert!(to_16k(&[1.0], 0).is_empty());
    }

    #[test]
    fn bad_values_are_clipped() {
        let out = to_16k(&[f32::NAN, 3.0, -3.0, f32::INFINITY], 16_000);
        assert_eq!(out, vec![0.0, 1.0, -1.0, 0.0]);
    }

    #[test]
    fn a_tone_keeps_its_frequency() {
        // 440 Hz a 48 kHz → a 16 kHz continua a cruzar o zero 880 vezes por segundo.
        let s: Vec<f32> = (0..48_000)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin() * 0.5)
            .collect();
        let out = to_16k(&s, 48_000);
        let crossings = out
            .windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
            .count();
        assert!((870..=890).contains(&crossings), "{crossings}");
    }
}
