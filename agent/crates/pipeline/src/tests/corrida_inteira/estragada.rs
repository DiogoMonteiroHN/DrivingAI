//! A corrida inteira com o que uma rede (ou um jogo) pode estragar: datagramas trocados, repetidos, cortados, em
//! falta e com valores absurdos. **Tudo inventado.** Os testes não apanham os erros dos conselheiros: um que
//! rebentasse deitava-os abaixo.

use super::*;

/// Números à sorte, sempre os mesmos para a mesma semente (xorshift).
struct Sorte(u64);

impl Sorte {
    fn ate(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }

    /// Calha uma vez em cada `n`?
    fn calha(&mut self, n: usize) -> bool {
        self.ate(n) == 0
    }
}

/// O cabeçalho de um pacote do F1 25: daí para a frente é o conteúdo.
const CABECALHO: usize = 29;

/// Valores que o jogo nunca devia mandar, em 1 e em 4 bytes.
const ABSURDOS: [[u8; 4]; 7] = [
    [0; 4],
    [0xff; 4],
    f32::NAN.to_le_bytes(),
    f32::INFINITY.to_le_bytes(),
    f32::NEG_INFINITY.to_le_bytes(),
    f32::MAX.to_le_bytes(),
    (-1.0e9_f32).to_le_bytes(),
];

/// Estraga o conteúdo: uns valores à sorte, o pacote todo com o mesmo, ou só até onde chegou.
fn estraga(b: &mut Vec<u8>, s: &mut Sorte) {
    match s.ate(5) {
        0 => b.truncate(s.ate(b.len())),
        1 => {
            let v = ABSURDOS[s.ate(ABSURDOS.len())];
            for (k, x) in b.iter_mut().skip(CABECALHO).enumerate() {
                *x = v[k % 4];
            }
        }
        // O cabeçalho também: outra sessão, outro carro, outro relógio.
        2 => {
            let k = s.ate(CABECALHO);
            b[k] = s.ate(256) as u8;
        }
        _ => {
            for _ in 0..=s.ate(12) {
                let k = CABECALHO + s.ate(b.len().saturating_sub(CABECALHO + 4));
                let v = ABSURDOS[s.ate(ABSURDOS.len())];
                let n = [1, 4][s.ate(2)];
                if let Some(onde) = b.get_mut(k..k + n) {
                    onde.copy_from_slice(&v[..n]);
                }
            }
        }
    }
}

/// O que ele vai dizendo, sem nexo nenhum com a corrida.
const FALAS: [&str; 10] = [
    "Box!",
    "Fico em pista.",
    "Quando paramos?",
    "Vou parar na volta doze.",
    "Fico mais uma volta.",
    "Cancela.",
    "Repete.",
    "Como estão os pneus?",
    "Onde é que estou a perder tempo?",
    "uma coisa qualquer",
];

/// Uma corrida em que um datagrama em cada `um_em` vem estragado, com esta semente. Devolve o que se ouviu.
fn corre_estragada(semente: u64, um_em: usize) -> (Pipeline, usize) {
    let mut sim = Corrida::nova(Opcoes {
        janela: (7, 9),
        paragens: vec![(0, 7), (1, 12)],
        vicios: com_vicios(),
        overtake_nas_voltas: vec![4, 9, 14, 18],
        combustivel_kg: 1.6 * 21.0,
        desgaste: [4.0, 4.0, 2.6, 2.6],
        ..corrida()
    });
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 5);
    p.set_recorded(voz("pt-PT"));
    let mut s = Sorte(semente | 1);
    let (mut k, mut luzes, mut ditas) = (0u32, false, 0);
    // Os que chegam mais tarde do que os seguintes.
    let mut atrasados: Vec<Vec<u8>> = Vec::new();
    while !sim.acabou() {
        sim.avancar(1.0 / f64::from(HZ));
        k += 1;
        let now = (sim.t * 1_000.0) as u64;
        if sim.onde(0).0 == 8 {
            sim.o.janela = (15, 17);
        }
        let mut frame = Vec::new();
        if !luzes && sim.t >= 5.0 {
            luzes = true;
            frame.push(sim.evento(b"LGOT"));
        }
        if s.calha(2_000) {
            let codigos = [
                b"RDFL", b"CHQF", b"SCAR", b"FLBK", b"SEND", b"SSTA", b"RTMT",
            ];
            frame.push(sim.evento(codigos[s.ate(codigos.len())]));
        }
        frame.push(sim.voltas());
        frame.push(sim.telemetria());
        if k.is_multiple_of(2) {
            frame.push(sim.movimento());
        }
        if k % 8 == 1 {
            frame.push(sim.sessao());
        }
        if k % 3 == 1 {
            frame.push(sim.estado());
            frame.push(sim.telemetria_2());
        }
        if k % 10 == 1 {
            frame.push(sim.danos());
            frame.push(sim.historia(0));
        }
        if k % 100 == 1 {
            frame.push(sim.participantes());
        }
        frame.append(&mut atrasados);
        for mut b in frame {
            match s.ate(5 * um_em) {
                // Perde-se, chega depois dos seguintes, ou chega duas vezes.
                0 => continue,
                1 => {
                    atrasados.push(b);
                    continue;
                }
                2 => ditas += p.on_datagram(&b, now).len(),
                3 | 4 => estraga(&mut b, &mut s),
                _ => {}
            }
            ditas += p.on_datagram(&b, now).len();
        }
        if s.calha(400) {
            p.on_driver_said(FALAS[s.ate(FALAS.len())], now);
        }
        if s.calha(400) {
            let _ = (
                p.paragem(),
                p.carro_na_janela(),
                p.take_shadow(),
                p.snapshot(),
            );
        }
    }
    p.on_datagram(&sim.evento(b"SEND"), (sim.t * 1_000.0) as u64);
    (p, ditas)
}

/// Poucos estragos, e o engenheiro continua a falar; muitos, e nada rebenta.
#[test]
fn a_whole_race_with_broken_datagrams() {
    for (semente, um_em) in [(1, 200), (2, 200), (3, 40), (4, 40), (5, 8), (6, 8), (7, 2)] {
        let (mut p, ditas) =
            corre_estragada(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(semente), um_em);
        assert!(ditas > 0, "semente {semente}: não disse nada");
        assert!(p.take_advisor_errors().is_empty());
    }
}
