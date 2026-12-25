//! Orçamento do agente (PLANO: "CPU médio < 1 %"; bloqueia releases).
//!
//! Passa uma gravação (`.dai`) pelo agente inteiro (telemetria → voltas → engenheiro →
//! árbitro → ecrã ao vivo) à velocidade máxima e compara o tempo de processador gasto com
//! o tempo de jogo da gravação. Como o jogo verdadeiro manda mais pacotes por segundo do
//! que a sessão simulada, também se projeta o custo para [`REAL_PACKETS_PER_S`] pacotes/s.
//!
//! Mede **só o agente** (telemetria → engenheiro → ecrã ao vivo): ficam de fora a
//! receção UDP, o envio do ecrã ao vivo pela rede, a voz e a janela (WebView2). O custo
//! por pacote projetado a 600 pacotes/s é pessimista (o ecrã ao vivo corre a 25 Hz, não
//! por pacote). O custo que cresceria com o número de voltas tem um teste à parte
//! (`live_snapshot_cost_does_not_grow_with_the_number_of_laps`, `--ignored`).
//!
//! `cargo run --release -p drivingai-pipeline --example orcamento -- sessao.dai`
//! Sai com erro (código 1) se passar do orçamento.

use std::time::Instant;

use drivingai_engineer::DriverPrefs;
use drivingai_live::LiveHub;
use drivingai_pipeline::Pipeline;
use drivingai_recording::Reader;

/// Pacotes por segundo que o F1 25 pode mandar com tudo a 60 Hz (⚠️ estimativa: medir
/// no PC do Diogo com o jogo; vários tipos de pacote a 60 Hz mais os de 2 Hz).
const REAL_PACKETS_PER_S: f64 = 600.0;
/// Orçamento de CPU médio (% de um núcleo).
const BUDGET_CPU_PCT: f64 = 1.0;
/// Repetições da gravação (para medir com mais precisão).
const ROUNDS: usize = 5;

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("uso: orcamento <sessao.dai>");
    let file = std::fs::File::open(&path).expect("abrir a gravação");
    let records: Vec<_> = Reader::new(std::io::BufReader::new(file))
        .expect("gravação válida")
        .collect::<Result<_, _>>()
        .expect("ler a gravação");
    let game_s = records.last().map_or(0.0, |r| r.offset_us as f64 / 1e6);
    assert!(game_s > 1.0 && !records.is_empty(), "gravação curta demais");

    let mut said = 0;
    let t = Instant::now();
    for _ in 0..ROUNDS {
        let mut p = Pipeline::new(LiveHub::new(), DriverPrefs::default(), 25);
        // O pior caso: com os dados dos outros carros ligados.
        p.set_rivals(true);
        for r in &records {
            said += p.on_datagram(&r.data, r.offset_us / 1000).len();
        }
    }
    let cpu_s = t.elapsed().as_secs_f64() / ROUNDS as f64;
    let packets = records.len() as f64;
    let per_packet_us = cpu_s / packets * 1e6;
    let cpu_pct = cpu_s / game_s * 100.0;
    let projected_pct = per_packet_us * REAL_PACKETS_PER_S / 1e6 * 100.0;
    println!(
        "{packets} pacotes, {game_s:.0} s de jogo, {} mensagens do engenheiro",
        said / ROUNDS
    );
    println!("{per_packet_us:.2} µs por pacote");
    println!("CPU nesta gravação: {cpu_pct:.3} % de um núcleo");
    println!(
        "CPU do agente (só o pipeline) projetada a {REAL_PACKETS_PER_S:.0} pacotes/s: {projected_pct:.3} % de um núcleo (orçamento {BUDGET_CPU_PCT} %)"
    );
    if projected_pct >= BUDGET_CPU_PCT {
        eprintln!("FORA DO ORÇAMENTO");
        std::process::exit(1);
    }
}
