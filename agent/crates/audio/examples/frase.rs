//! Monta uma frase com os pedaços gravados e grava-a num WAV, para ouvir o resultado
//! (velocidade e pausas) sem placa de som.
//!
//! cargo run -p drivingai-audio --example frase -- PASTA_DA_LINGUA SAIDA.wav VELOCIDADE id1 id2 …
//! Ex.: … -- agent/voice/pt-PT /tmp/f.wav 1.2 corner.1 brake.current.100 brake.target.50

use std::io::Write;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, out, speed, ids @ ..] = args.as_slice() else {
        return Err("uso: PASTA SAIDA.wav VELOCIDADE id…".into());
    };
    let speed_pct = (speed.parse::<f32>()? * 100.0).round() as u16;
    let mut lib = drivingai_voice::Library::load(Path::new(dir))?;
    let ids: Vec<String> = ids.to_vec();
    let speech = lib.plan(Some(&ids), "", speed_pct, 100);
    let pcm = drivingai_audio::render(&speech)?
        .ok_or("faltam pedaços (iria para a voz gerada na hora)")?;
    let data: Vec<u8> = pcm
        .samples
        .iter()
        .flat_map(|s| ((s * 32767.0) as i16).to_le_bytes())
        .collect();
    let rate = drivingai_audio::RATE;
    let mut f = std::fs::File::create(out)?;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data.len() as u32).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * 2).to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&(data.len() as u32).to_le_bytes())?;
    f.write_all(&data)?;
    println!("{out}: {:.2} s", pcm.duration().as_secs_f32());
    Ok(())
}
