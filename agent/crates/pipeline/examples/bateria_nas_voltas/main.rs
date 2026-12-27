//! Lê uma pasta de voltas guardadas com os extras e diz, reta a reta, onde o piloto ficou sem bateria, quanto
//! recupera por volta e se a regra "ficou sem bateria numa reta" falaria. É a análise que decide se ela passa a
//! falar (`docs/ENGENHEIRO-EM-CORRIDA.md`, secção 7).
//!
//! **Só lê, e só o que está no disco:** não escreve nada e não usa a rede. As voltas são dados pessoais do piloto:
//! correr fora do repositório, e o que sai daqui não se junta a ele.
//!
//! `cargo run --release -p drivingai-pipeline --example bateria_nas_voltas -- <pasta> [sessões]`
//!
//! A regra só vale em corrida e com os carros de 2026: só essas sessões contam para o total. Na fila da app é o
//! `sessao.json` que o diz. As cópias do servidor não o trazem: mostram-se à parte, e só contam as que o piloto
//! confirmar, com os números delas depois da pasta.
//!
//! O que estes ficheiros não dizem: os pneus de cada volta, onde iam os outros carros, se havia Safety Car ou
//! bandeira amarela e se a asa ativa estava disponível. Uma volta "parecida" é aqui só a que saiu da curva à mesma
//! velocidade. Também não têm soma de controlo: recusam-se os pares com tempos diferentes e as voltas em que a carga
//! salta mais do que é possível, mas um valor trocado pode não se notar.
//! As curvas têm aqui o número da ordem das travagens, que pode não ser o oficial: valem os metros.

mod analise;
mod leitura;
mod relatorio;

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let pasta = args.next().map(PathBuf::from);
    let confirmadas: Option<Vec<usize>> = args.map(|a| a.to_str()?.parse().ok()).collect();
    let (Some(pasta), Some(confirmadas)) = (pasta, confirmadas) else {
        eprintln!(
            "uso: bateria_nas_voltas <pasta> [números das sessões que foram corridas com carro de 2026]"
        );
        std::process::exit(2);
    };
    if !pasta.is_dir() {
        eprintln!("não é uma pasta: {}", pasta.display());
        std::process::exit(2);
    }
    print!(
        "{}",
        relatorio::relatorio(&leitura::le(&pasta), &confirmadas)
    );
}
