//! A partida: um carro que reage tarde não está parado; um que não arranca está. **Tudo sintético**:
//! tempos de reação e acelerações inventados, com um gerador de números fixo.

use super::pelotao::Sorte;
use super::*;

/// Um carro da grelha, à frente do piloto.
#[derive(Clone, Copy)]
struct Outro {
    /// Metros à frente do piloto.
    frente: f32,
    /// Quanto demora a reagir às luzes (s), e quanto acelera (m/s²).
    reage: f32,
    acelera: f32,
    /// Não passa desta velocidade (m/s)…
    maximo: f32,
    /// … e pára de repente a este tempo (s).
    para: f32,
}

const NORMAL: Outro = Outro {
    frente: 60.0,
    reage: 0.25,
    acelera: 10.0,
    maximo: 80.0,
    para: 1e9,
};

impl Outro {
    fn velocidade(&self, t: f32) -> f32 {
        if t >= self.para {
            return 0.0;
        }
        (self.acelera * (t - self.reage)).clamp(0.0, self.maximo)
    }
}

/// O que se disse nos 6 s depois de as luzes se apagarem: quando (s), a frase e a quantos metros
/// estava o primeiro dos outros.
fn arranca(outros: &[Outro]) -> Vec<(f32, &'static str, f32)> {
    let mut s = Spotter::new();
    s.set_quiet_cars(true);
    let carros: Vec<Outro> = std::iter::once(Outro {
        frente: 0.0,
        ..NORMAL
    })
    .chain(outros.iter().copied())
    .collect();
    let mut x: Vec<f32> = carros.iter().map(|c| 1_000.0 + c.frente).collect();
    let mut ditas = Vec::new();
    // As luzes apagam-se aos 2 s.
    for ms in (0..8 * 60u64).map(|q| q * 1_000 / 60) {
        let t = ms as f32 / 1_000.0 - 2.0;
        let v: Vec<f32> = carros.iter().map(|c| c.velocidade(t)).collect();
        for (x, v) in x.iter_mut().zip(&v) {
            *x += v / 60.0;
        }
        let poses: Vec<CarPose> = x
            .iter()
            .zip(&v)
            .map(|(&x1, &v)| car(x1 - x[0], 0.0, v))
            .collect();
        let voltas: Vec<CarLap> = x.iter().map(|&d| lap(d, 0)).collect();
        let mut c = s.on_motion(0, &poses, &voltas, Radio::default(), ms);
        c.extend(s.on_lap_data(0, &voltas, 5_000.0, &|_| None, ms));
        for c in c {
            s.on_air(&c.message(ms), false, ms);
            ditas.push((t, c.text, x[1] - x[0]));
        }
        // No agente, só depois do primeiro pacote com as luzes apagadas.
        s.set_quiet_cars(t < 0.0);
    }
    ditas
}

/// Por mais tarde que os da frente reajam (até 0,9 s) e por pouco que acelerem, nenhum está parado.
#[test]
fn a_late_start_is_not_a_stopped_car() {
    let falsos = [
        ((0.15, 0.35), (8.0, 11.0)),
        ((0.15, 0.6), (8.0, 11.0)),
        ((0.15, 0.9), (6.0, 11.0)),
    ]
    .map(|(reage, acelera)| {
        (0..200u32)
            .filter(|semente| {
                let mut r = Sorte(semente * 7_919 + 1);
                let outros: Vec<Outro> = (1..=12)
                    .map(|k| Outro {
                        frente: 8.0 * k as f32,
                        reage: r.entre(reage.0, reage.1),
                        acelera: r.entre(acelera.0, acelera.1),
                        ..NORMAL
                    })
                    .collect();
                !arranca(&outros).is_empty()
            })
            .count()
    });
    assert_eq!(falsos, [0; 3], "em 200 partidas de cada");
}

/// Um que fica mesmo na grelha avisa-se sempre, com ele ainda à frente; e um que vai a passo também,
/// mal se vê que não arranca.
#[test]
fn a_car_stuck_on_the_grid_is_always_called() {
    for lugar in 4..=20 {
        let frente = 8.0 * lugar as f32;
        for (acelera, maximo, ate) in [(0.0, 0.0, 1.3), (1.0, 2.0, 2.1)] {
            let preso = Outro {
                frente,
                acelera,
                maximo,
                ..NORMAL
            };
            let falas = arranca(&[preso]);
            assert_eq!(falas.len(), 1, "{frente} m: {falas:?}");
            let (t, texto, metros) = falas[0];
            assert_eq!(texto, CAR_STOPPED);
            assert!(t <= ate && metros >= 10.0, "{frente} m: {falas:?}");
        }
    }
}

/// Um que arrancou e parou (um toque logo a seguir, ou na primeira curva) avisa-se logo.
#[test]
fn a_car_that_stops_after_the_start_is_called_at_once() {
    for para in [1.3, 3.0] {
        let falas = arranca(&[Outro { para, ..NORMAL }]);
        assert_eq!(falas.len(), 1, "{falas:?}");
        assert_eq!(falas[0].1, CAR_STOPPED);
        assert!((para..para + 0.1).contains(&falas[0].0), "{falas:?}");
    }
}
