//! Já se falava quando o som começou? Então pode faltar o princípio da frase, e "Não vou às boxes" ter
//! ficado "Vou às boxes".
//!
//! Compara o primeiro bocado do som com a própria gravação, nunca com um volume fixo: o motor do jogo pode
//! estar nas colunas, e cada microfone tem o seu volume. O ruído é o que há de mais baixo no princípio da
//! frase (entre as sílabas fala-se mais baixo), não na frase toda: se o piloto levanta o pé enquanto fala,
//! o motor baixa, e o ruído do princípio parecia fala.
//!
//! Os números foram escolhidos com 532 frases sintéticas nas 4 línguas (`docs/ESTADO.md`).

use crate::SAMPLE_RATE;

/// Quadros de 10 ms.
const FRAME: usize = SAMPLE_RATE as usize / 100;
/// O primeiro bocado: 50 ms.
const START: usize = 5;
/// Onde se mede o ruído: o primeiro 1,2 s.
const NOISE: usize = 120;
/// Há fala se o primeiro bocado passar esta parte do caminho entre o ruído e a voz (em dB)…
const SHARE: f32 = 0.4;
/// …e este mínimo acima do ruído.
const MIN_DB: f32 = 4.0;
/// Um estalo do botão ou uma respiração também são som, mas a seguir há silêncio: 100 ms seguidos (em
/// quadros) nos primeiros 300 ms…
const PAUSE: usize = 10;
const PAUSE_BY: usize = 30;
/// …que não passem esta parte do caminho entre o ruído e a voz, ou este mínimo acima do ruído.
const PAUSE_SHARE: f32 = 0.25;
const PAUSE_DB: f32 = 3.0;
/// Antes desse silêncio, 40 ms seguidos a menos disto da voz são fala na mesma (o fim de um "não").
const SPEECH: usize = 4;
const SPEECH_DB: f32 = 6.0;
/// Um ruído mais baixo do que isto em relação à voz conta como isto (um microfone que corta o silêncio dá
/// zeros, e qualquer respiração parecia fala).
const RANGE_DB: f32 = 40.0;
/// Alguns microfones começam por dar zeros: até 60 ms deles não são silêncio do piloto.
const WARM_UP: usize = 6 * FRAME;

/// Já se falava no primeiro bocado deste som (mono a 16 kHz)?
pub fn speech_at_start(samples: &[f32]) -> bool {
    let zeros = samples.iter().take_while(|x| x.abs() < 1e-5).count();
    let samples = &samples[if zeros <= WARM_UP { zeros } else { 0 }..];
    let power: Vec<f32> = samples
        .chunks_exact(FRAME)
        .map(|f| f.iter().map(|x| x * x).sum::<f32>() / FRAME as f32)
        .collect();
    if power.len() < START {
        return false;
    }
    let db = |p: f32| 10.0 * (p + 1e-10).log10();
    // O nível que `share` dos quadros não passam.
    let level = |frames: &[f32], share: f32| {
        let mut f = frames.to_vec();
        f.sort_by(f32::total_cmp);
        db(f[(f.len() as f32 * share) as usize])
    };
    let start = db(power[..START].iter().sum::<f32>() / START as f32);
    let voice = level(&power, 0.9);
    let noise = level(&power[..power.len().min(NOISE)], 0.1).max(voice - RANGE_DB);
    let above = |share: f32, min: f32| noise + (share * (voice - noise)).max(min);
    let quiet = above(PAUSE_SHARE, PAUSE_DB);
    let pause = power[..power.len().min(PAUSE_BY)]
        .windows(PAUSE)
        .position(|w| w.iter().all(|p| db(*p) < quiet));
    // Um estalo é forte mas curto, e uma respiração é longa mas mais baixa do que a voz.
    let speech = |frames: &[f32]| {
        frames
            .windows(SPEECH)
            .any(|w| w.iter().all(|p| db(*p) > voice - SPEECH_DB))
    };
    start > above(SHARE, MIN_DB) && pause.is_none_or(|i| speech(&power[..i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ms` de ruído com esta amplitude (sempre o mesmo, para o teste não variar).
    fn noise(ms: usize, amp: f32) -> Vec<f32> {
        let mut x = 0x2545_F491_4F6C_DD1D_u64;
        (0..ms * FRAME / 10)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                amp * ((x >> 40) as f32 / (1 << 23) as f32 - 1.0)
            })
            .collect()
    }

    /// Uma "frase": sílabas de 150 ms com 50 ms mais baixos entre elas.
    fn sentence() -> Vec<f32> {
        (0..6).flat_map(|_| syllable()).collect()
    }

    fn syllable() -> Vec<f32> {
        [noise(150, 0.3), noise(50, 0.02)].concat()
    }

    /// Junta os bocados e soma-lhes o motor.
    fn mix(parts: &[Vec<f32>], engine: &[f32]) -> Vec<f32> {
        let mut s = parts.concat();
        for (x, e) in s.iter_mut().zip(engine.iter().cycle()) {
            *x += e;
        }
        s
    }

    #[test]
    fn it_tells_a_cut_sentence_from_a_whole_one() {
        let quiet = noise(200, 0.0);
        // Com silêncio total, com o motor baixo e com ele alto.
        for engine in [0.0, 0.005, 0.05] {
            let engine = noise(990, engine);
            let whole = mix(&[quiet.clone(), sentence(), quiet.clone()], &engine);
            assert!(!speech_at_start(&whole));
            for cut in [0, 20, 100] {
                let s = mix(
                    &[sentence()[cut * FRAME / 10..].to_vec(), quiet.clone()],
                    &engine,
                );
                assert!(speech_at_start(&s), "{cut} ms");
                // Mais baixo é igual.
                let low: Vec<f32> = s.iter().map(|x| x * 0.05).collect();
                assert!(speech_at_start(&low), "{cut} ms");
            }
        }
    }

    /// Ele levanta o pé enquanto fala: o motor do princípio não é fala.
    #[test]
    fn an_engine_that_quiets_down_is_not_speech() {
        let engine = [noise(1_000, 0.06), noise(3_000, 0.015)].concat();
        let quiet = noise(300, 0.0);
        let s = mix(&[quiet.clone(), sentence(), sentence(), quiet], &engine);
        assert!(!speech_at_start(&s));
    }

    /// O estalo do botão, ou uma respiração, e só depois a frase: está inteira.
    #[test]
    fn a_click_or_a_breath_before_the_words_is_not_speech() {
        for engine in [0.0, 0.005] {
            let engine = noise(990, engine);
            let start = |ms, amp| {
                let first = [noise(10, 0.0), noise(ms, amp), noise(150, 0.0)];
                mix(&[first.concat(), sentence()], &engine)
            };
            for (ms, amp) in [(10, 0.3), (20, 0.6), (120, 0.1), (120, 0.05)] {
                assert!(!speech_at_start(&start(ms, amp)), "{ms} ms a {amp}");
            }
            // O fim de um "não" e uma pausa: continua a faltar o princípio.
            assert!(speech_at_start(&start(80, 0.3)));
        }
    }

    #[test]
    fn a_microphone_that_starts_with_zeros_does_not_hide_the_cut() {
        let zeros = |ms| noise(ms, 0.0);
        let quiet = noise(200, 0.002);
        let s = |ms| [zeros(ms), sentence(), quiet.clone()].concat();
        assert!(speech_at_start(&s(40)));
        // Tanto tempo a zeros já é um microfone que corta o silêncio: ele é que ainda não falava.
        assert!(!speech_at_start(&s(150)));
        // Nesses, respirar não é falar.
        let breath = [zeros(100), noise(100, 0.001), sentence(), zeros(200)].concat();
        assert!(!speech_at_start(&breath));
    }

    #[test]
    fn without_sound_there_is_no_speech() {
        for s in [vec![], noise(40, 0.1), noise(2_000, 0.0), noise(2_000, 0.1)] {
            assert!(!speech_at_start(&s));
        }
    }
}
