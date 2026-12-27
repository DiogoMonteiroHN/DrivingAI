//! Conta as frases que o piloto ouve numa corrida **inventada** de 24 carros: por tema e por volta.
//! Serve para comparar regras da voz (o orçamento por volta, a espera pela travagem), não para
//! prometer resultados: o piloto, os vícios, as distâncias e o consumo são todos a fingir.

use std::collections::BTreeMap;
use std::time::Duration;

use drivingai_engineer::{Decision, Detail, DriverPrefs, Message, Priority, Theme};
use drivingai_live::LiveHub;
use drivingai_pipeline::Pipeline;

use super::simulador::{Corrida, Opcoes};

/// O que o piloto faz mal numa curva.
#[derive(Clone, Copy)]
enum Erro {
    /// Trava 25 m mais cedo.
    TravaCedo,
    /// Fica 35 m a meio gás depois do ponto mais lento.
    AceleraTarde,
    /// Passa 10 % mais devagar.
    Devagar,
}

impl Erro {
    /// O ritmo a `d` metros do ponto mais lento de uma curva que se faz a `v` m/s, chegando a
    /// `CHEGADA`.
    fn ritmo(self, d: f64, v: f64) -> Option<f64> {
        let trava = (CHEGADA * CHEGADA - v * v) / 90.0;
        match self {
            Erro::TravaCedo => (-trava - 25.0..-trava).contains(&d).then_some(0.75),
            Erro::AceleraTarde => (0.0..35.0)
                .contains(&d)
                .then(|| v / (v * v + 22.0 * d).sqrt()),
            Erro::Devagar => (-250.0..150.0).contains(&d).then_some(0.9),
        }
    }
}

/// Velocidade (m/s) no fim das retas desta pista a fingir.
const CHEGADA: f64 = 88.8;

/// Uma corrida inventada.
struct Cena {
    nome: &'static str,
    /// Onde o piloto erra: (fração da volta do ponto mais lento, km/h lá, o erro, em quantas de cada
    /// 4 voltas).
    vicios: &'static [(f64, f64, Erro, u8)],
    /// Voltas de combustível a mais (ou a menos) à partida.
    folga: f32,
    /// Desgaste por volta (%) nos pneus de trás e nos da frente.
    desgaste: (f32, f32),
    /// Distância (ms) para o carro da frente e do de trás ao fim de `n` voltas.
    distancias: fn(u8) -> (u16, u16),
    janela: (u8, u8),
    para: u8,
}

const VOLTAS: u8 = 22;

const CENAS: [Cena; 3] = [
    Cena {
        nome: "cheia (5 vícios, falta combustível, distâncias a encurtar, traseira gasta)",
        vicios: &[
            (0.08, 95.0, Erro::TravaCedo, 3),
            (0.29, 130.0, Erro::AceleraTarde, 3),
            (0.52, 80.0, Erro::AceleraTarde, 3),
            (0.79, 110.0, Erro::Devagar, 2),
            (0.93, 150.0, Erro::TravaCedo, 2),
        ],
        folga: -0.5,
        desgaste: (4.0, 2.6),
        distancias: |n| (2_900 - 120 * u16::from(n % 12), 3_000),
        janela: (12, 15),
        para: 13,
    },
    Cena {
        nome: "limpa (sem vícios, tudo chega)",
        vicios: &[],
        folga: 2.4,
        desgaste: (2.0, 1.9),
        distancias: |_| (4_000, 4_500),
        janela: (12, 15),
        para: 12,
    },
    Cena {
        nome: "à justa (2 vícios, combustível à justa, carro de trás a chegar)",
        vicios: &[
            (0.29, 130.0, Erro::AceleraTarde, 3),
            (0.79, 110.0, Erro::Devagar, 3),
        ],
        folga: 0.6,
        desgaste: (3.0, 2.8),
        distancias: |n| (6_000, 1_490 - 25 * u16::from(n)),
        janela: (12, 15),
        para: 13,
    },
];

/// Onde estão os campos nos datagramas do formato 2026 (ver `simulador`).
const CABECALHO: usize = 29;

fn por(b: &mut [u8], onde: usize, bytes: &[u8]) {
    b[onde..onde + bytes.len()].copy_from_slice(bytes);
}

/// O que se ouviu: a volta e a mensagem.
fn corre(cena: &Cena, detalhe: Detail) -> Vec<(u8, Message)> {
    let mut sim = Corrida::nova(Opcoes {
        voltas: VOLTAS,
        em_pista: 24,
        paragens: vec![(0, cena.para), (5, 11), (9, 14)],
        ..Opcoes::default()
    });
    let ritmo = sim.o.ritmo[0];
    let mut prefs = DriverPrefs::default();
    prefs.detail = detalhe;
    let mut p = Pipeline::new(LiveHub::new(), prefs, 25);
    let (mut frame, mut ouvidas) = (Vec::new(), Vec::new());
    let mut luzes = false;
    while !sim.acabou() {
        let (volta, d) = sim.onde(0);
        // Cada vício descansa numa volta diferente das quatro. A volta 2 sai limpa: é a referência.
        let erro = cena.vicios.iter().enumerate().find_map(|(k, v)| {
            let em = d - v.0 * f64::from(sim.o.pista_m);
            v.2.ritmo(em, v.1 / 3.6)
                .filter(|_| volta != 2 && (volta + k as u8) % 4 < v.3)
        });
        sim.o.ritmo[0] = ritmo * erro.unwrap_or(1.0);
        frame.clear();
        sim.passo(&mut frame);
        let ms = (sim.t * 1_000.0) as u64;
        if !luzes && sim.t > 5.0 {
            luzes = true;
            frame.push(sim.evento(b"LGOT"));
        }
        for b in &mut frame {
            ajusta(b, &sim, cena);
            for x in p.on_datagram(b, ms) {
                let (Decision::Say(m) | Decision::Interrupt(m)) = x;
                p.set_speech_duration(ms, Duration::from_millis(m.ms.into()));
                ouvidas.push((sim.onde(0).0, m));
            }
        }
    }
    ouvidas
}

/// Mete na telemetria do piloto (carro 0) o que esta cena tem de diferente.
fn ajusta(b: &mut [u8], sim: &Corrida, cena: &Cena) {
    let (volta, d) = sim.onde(0);
    let feitas = f32::from(volta - 1) + (d / f64::from(sim.o.pista_m)) as f32;
    match b[6] {
        // Movimento: os outros carros noutra altura. O simulador não diz para onde os carros estão
        // virados, e pareciam estar todos ao lado do piloto.
        0 => {
            for i in 1..24usize {
                por(b, CABECALHO + 54 * i + 4, &1e3f32.to_le_bytes());
            }
        }
        // Sessão: a janela de paragem.
        1 => por(b, 682, &[cena.janela.0, cena.janela.1]),
        // Voltas: cada carro traz o tempo para o da frente.
        2 => {
            let (frente, tras) = (cena.distancias)(volta);
            let atras = (0..24).find(|&i| sim.posicao(i) == sim.posicao(0) + 1);
            por(b, CABECALHO + 14, &frente.to_le_bytes());
            if let Some(i) = atras {
                por(b, CABECALHO + 57 * i + 14, &tras.to_le_bytes());
            }
        }
        // Estado: o depósito, a gastar 1,6 kg por volta.
        7 => {
            let kg = 1.6 * (f32::from(VOLTAS) + cena.folga - feitas);
            por(b, CABECALHO + 5, &kg.max(0.1).to_le_bytes());
        }
        // Danos: o desgaste de cada pneu, desde que se montou.
        10 => {
            let idade = if volta > cena.para {
                feitas - f32::from(cena.para)
            } else {
                feitas
            };
            let (tras, frente) = cena.desgaste;
            for (k, por_volta) in [tras, tras, frente, frente].into_iter().enumerate() {
                let w = (por_volta * idade).clamp(0.0, 100.0);
                por(b, CABECALHO + 4 * k, &w.to_le_bytes());
            }
        }
        _ => {}
    }
}

/// O tema para a conta: o que não gasta o orçamento fica à parte.
fn tema(m: &Message) -> &'static str {
    if m.priority <= Priority::High || m.topic.mandatory() {
        return "obrigatórias e importantes";
    }
    match Theme::of(m.topic) {
        Theme::Corner => "curvas",
        Theme::Energy => "bateria",
        Theme::TyresFuel => "pneus e combustível",
        Theme::Gaps => "distâncias",
        Theme::Other => "outros",
    }
}

pub fn contar(com_textos: bool) {
    for cena in &CENAS {
        println!("\n{}", cena.nome);
        for detalhe in [Detail::Minimal, Detail::Normal, Detail::Full] {
            let ouvidas = corre(cena, detalhe);
            let mut temas: BTreeMap<&str, usize> = BTreeMap::new();
            let mut voltas = [0usize; VOLTAS as usize];
            for (n, m) in &ouvidas {
                *temas.entry(tema(m)).or_default() += 1;
                if tema(m) != "obrigatórias e importantes" {
                    voltas[usize::from(*n - 1).min(voltas.len() - 1)] += 1;
                }
                if com_textos {
                    println!("  volta {n:2} [{}] {}", tema(m), m.text);
                }
            }
            println!(
                "  {detalhe:?}: {:.1} por volta sem as obrigatórias (máximo {}); {temas:?}",
                voltas.iter().sum::<usize>() as f32 / f32::from(VOLTAS),
                voltas.iter().max().unwrap_or(&0)
            );
        }
    }
}
