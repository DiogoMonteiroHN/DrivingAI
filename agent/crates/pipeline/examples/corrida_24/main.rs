//! Mede o agente numa corrida **sintética** de 24 carros a 60 Hz (ver `simulador`): tempo por
//! pacote, memória e tamanho dos extras por volta. O custo compara-se correndo o mesmo programa
//! nas duas versões do código.
//!
//! `cargo run --release -p drivingai-pipeline --example corrida_24 -- [voltas] [pista em m] [rivais]`
//!
//! Com `rivais`, os dados dos outros carros estão ligados; sem ele estão desligados, como na app
//! até o servidor dizer que os quer.
//!
//! Com `frases` em vez das voltas, conta o que o engenheiro diz por volta e por tema em três corridas
//! inventadas (ver `frases`); com `frases textos`, mostra também cada frase.

mod frases;
mod simulador;

use std::time::Instant;

use drivingai_engineer::DriverPrefs;
use drivingai_extras::formato::comprimir;
use drivingai_live::LiveHub;
use drivingai_pipeline::{ClosedLap, Pipeline};
use simulador::{Corrida, Opcoes};

/// O máximo de memória que o processo já ocupou (KB). Só em Linux.
fn memoria_maxima_kb() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let linha = s.lines().find(|l| l.starts_with("VmHWM:"))?;
    linha.split_whitespace().nth(1)?.parse().ok()
}

/// O que cada volta custa fora do caminho da telemetria: bytes e tempo de compressão.
#[derive(Default)]
struct Tamanhos {
    ficheiros: Vec<usize>,
    linhas: Vec<usize>,
    rivais: usize,
    comprimir_ms: f64,
}

impl Tamanhos {
    fn juntar(&mut self, voltas: Vec<ClosedLap>) -> usize {
        for v in &voltas {
            let Some(x) = &v.extras else { continue };
            if let Some(f) = &x.ficheiro {
                let t = Instant::now();
                let z = comprimir(f).expect("cabe no formato");
                self.comprimir_ms = self.comprimir_ms.max(t.elapsed().as_secs_f64() * 1_000.0);
                self.ficheiros.push(z.len());
                self.rivais += f.rivais.len();
            }
            if let Some(c) = x.carro.json() {
                self.linhas.push(c.to_string().len());
            }
        }
        voltas.len()
    }
}

fn intervalo(v: &[usize]) -> String {
    let (min, max) = (v.iter().min(), v.iter().max());
    match (min, max) {
        (Some(min), Some(max)) => format!(
            "{} por volta em média (de {min} a {max})",
            v.iter().sum::<usize>() / v.len()
        ),
        _ => "nenhum".into(),
    }
}

fn main() {
    // `-- frases` (ou `-- frases textos`): conta o que o piloto ouve, em vez de medir o custo.
    if std::env::args().nth(1).as_deref() == Some("frases") {
        return frases::contar(std::env::args().nth(2).as_deref() == Some("textos"));
    }
    let arg = |i: usize| std::env::args().nth(i).and_then(|a| a.parse().ok());
    let voltas = arg(1).unwrap_or(10u16).clamp(1, 78) as u8;
    let pista_m: u16 = arg(2).unwrap_or(5_000);
    let mut sim = Corrida::nova(Opcoes {
        voltas,
        pista_m,
        em_pista: 24,
        ..Opcoes::default()
    });
    let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
    p.set_rivals(std::env::args().nth(3).is_some_and(|a| a == "rivais"));
    let mut frame = Vec::new();
    let (mut pacotes, mut gasto, mut fechadas) = (0u64, 0u128, 0usize);
    let mut pior = 0u128;
    let (mut t, mut reservada) = (Tamanhos::default(), 0);
    while !sim.acabou() {
        frame.clear();
        sim.passo(&mut frame);
        let ms = (sim.t * 1000.0) as u64;
        for d in &frame {
            let t = Instant::now();
            std::hint::black_box(p.on_datagram(d, ms));
            let ns = t.elapsed().as_nanos();
            gasto += ns;
            pior = pior.max(ns);
            pacotes += 1;
        }
        fechadas += t.juntar(p.take_closed_laps());
        reservada = reservada.max(p.extras_bytes());
    }
    p.flush_closed_laps();
    fechadas += t.juntar(p.take_closed_laps());
    println!(
        "{pacotes} pacotes em {:.1} s de jogo ({:.0}/s), {fechadas} voltas",
        sim.t,
        pacotes as f64 / sim.t
    );
    let us = gasto as f64 / 1000.0 / pacotes as f64;
    println!(
        "{us:.3} µs por pacote (pior: {:.0} µs); {:.3} % de um núcleo",
        pior as f64 / 1000.0,
        gasto as f64 / 1e9 / sim.t * 100.0
    );
    println!("extras: {reservada} bytes reservados na memória, no máximo");
    if let Some(kb) = memoria_maxima_kb() {
        println!("processo inteiro (com o simulador): {kb} KB no máximo");
    }
    println!(
        "ficheiro: {} bytes, com {} rivais ao todo; comprimir: {:.1} ms no máximo",
        intervalo(&t.ficheiros),
        t.rivais,
        t.comprimir_ms
    );
    println!("linha do carro: {} bytes", intervalo(&t.linhas));
    let quadro = p.take_rivals().pop().and_then(|(_, q)| q.json());
    if let Some(q) = quadro {
        println!("quadro no fim: {} bytes de JSON", q.to_string().len());
    }
}
