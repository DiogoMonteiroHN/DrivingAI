//! Mede o agente numa corrida **sintética** de 24 carros a 60 Hz (ver `simulador`): tempo por
//! pacote, memória e tamanho dos extras por volta. O custo compara-se correndo o mesmo programa
//! nas duas versões do código.
//!
//! `cargo run --release -p drivingai-pipeline --example corrida_24 -- [voltas] [pista em m]`

mod simulador;

use std::time::Instant;

use drivingai_engineer::DriverPrefs;
use drivingai_live::LiveHub;
use drivingai_pipeline::Pipeline;
use simulador::{Corrida, Opcoes};

fn main() {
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
    let mut frame = Vec::new();
    let (mut pacotes, mut gasto, mut fechadas) = (0u64, 0u128, 0usize);
    let mut pior = 0u128;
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
        fechadas += p.take_closed_laps().len();
    }
    p.flush_closed_laps();
    fechadas += p.take_closed_laps().len();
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
}
