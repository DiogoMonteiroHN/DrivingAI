//! Mudar a velocidade da fala sem mudar o tom da voz (WSOLA).
//!
//! Tocar mais depressa à força (reamostrar) põe a voz mais aguda. Aqui o som é cortado em
//! janelas curtas que se sobrepõem; para cada janela procura-se, perto do sítio previsto,
//! o ponto que melhor encaixa no que já saiu (correlação), e junta-se com uma janela de
//! Hann. Para fala entre 0,8× e 1,5× chega e é barato (milissegundos por frase).

/// Janela de análise (amostras) para uma taxa de amostragem.
fn window(rate: u32) -> usize {
    // ~25 ms: cobre pelo menos dois períodos da voz masculina mais grave (~80 Hz).
    ((rate as usize) * 25 / 1000).max(64)
}

/// Devolve o som com duração ≈ `input.len() / speed`, com o mesmo tom.
/// `speed` fora de 0,5–2,0 é limitado; com 1,0 devolve uma cópia.
pub fn stretch(input: &[f32], rate: u32, speed: f32) -> Vec<f32> {
    let speed = if speed.is_finite() {
        speed.clamp(0.5, 2.0)
    } else {
        1.0
    };
    let n = window(rate);
    if (speed - 1.0).abs() < 1e-3 || input.len() < 2 * n {
        return input.to_vec();
    }
    let hop_out = n / 2;
    let hop_in = (hop_out as f32 * speed).max(1.0);
    let search = n / 4;
    let hann: Vec<f32> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
        .collect();
    let out_len = (input.len() as f32 / speed) as usize + n;
    let mut out = vec![0.0f32; out_len];
    let mut norm = vec![0.0f32; out_len];
    // Onde a janela anterior acabou no original (para procurar a continuação natural).
    let mut prev_end: usize = 0;
    let mut k = 0usize;
    loop {
        let out_pos = k * hop_out;
        let nominal = (k as f32 * hop_in) as usize;
        if nominal + n > input.len() || out_pos + n > out_len {
            break;
        }
        let start = if k == 0 {
            0
        } else {
            // A continuação natural da janela anterior é `prev_end - hop_out`… procura-se
            // perto da posição prevista o ponto mais parecido com ela.
            let natural = prev_end.saturating_sub(n - hop_out);
            let lo = nominal.saturating_sub(search);
            let hi = (nominal + search).min(input.len() - n);
            let overlap = n - hop_out;
            let mut best = nominal.min(hi);
            let mut best_score = f32::MIN;
            if natural + overlap <= input.len() {
                for cand in lo..=hi {
                    let mut score = 0.0f32;
                    for i in (0..overlap).step_by(2) {
                        score += input[natural + i] * input[cand + i];
                    }
                    if score > best_score {
                        best_score = score;
                        best = cand;
                    }
                }
            }
            best
        };
        for i in 0..n {
            out[out_pos + i] += input[start + i] * hann[i];
            norm[out_pos + i] += hann[i];
        }
        prev_end = start + n;
        k += 1;
    }
    let used = (k.saturating_sub(1)) * hop_out + n;
    out.truncate(used.min(out_len));
    for (o, w) in out.iter_mut().zip(&norm) {
        if *w > 1e-3 {
            *o /= w;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, rate: u32, secs: f32) -> Vec<f32> {
        (0..(rate as f32 * secs) as usize)
            .map(|i| (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin() * 0.5)
            .collect()
    }

    /// Frequência estimada pelas passagens por zero.
    fn freq(x: &[f32], rate: u32) -> f32 {
        let core = &x[x.len() / 10..x.len() * 9 / 10];
        let crossings = core
            .windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
            .count();
        crossings as f32 / 2.0 / (core.len() as f32 / rate as f32)
    }

    #[test]
    fn faster_is_shorter_with_the_same_pitch() {
        let rate = 24_000;
        let x = tone(140.0, rate, 2.0);
        for speed in [0.8f32, 1.2, 1.5] {
            let y = stretch(&x, rate, speed);
            let want = x.len() as f32 / speed;
            let got = y.len() as f32;
            assert!((got - want).abs() / want < 0.05, "{speed}: {got} vs {want}");
            let f = freq(&y, rate);
            assert!((f - 140.0).abs() < 5.0, "{speed}: tom {f} Hz");
            assert!(y.iter().all(|v| v.is_finite() && v.abs() <= 0.6));
        }
    }

    #[test]
    fn normal_speed_short_input_and_bad_speed_are_safe() {
        let x = tone(140.0, 24_000, 0.5);
        assert_eq!(stretch(&x, 24_000, 1.0), x);
        let short = vec![0.1f32; 10];
        assert_eq!(stretch(&short, 24_000, 1.5), short);
        assert_eq!(stretch(&[], 24_000, 1.3), Vec::<f32>::new());
        assert_eq!(stretch(&x, 24_000, f32::NAN), x);
        let y = stretch(&x, 24_000, 99.0);
        assert!((y.len() as f32 - x.len() as f32 / 2.0).abs() / (x.len() as f32 / 2.0) < 0.1);
    }
}
