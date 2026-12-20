//! Lê todos os pedaços de uma pasta de voz e diz quantos abrem (diagnóstico).
//! `cargo run -p drivingai-audio --example testar_biblioteca -- <pasta>`

fn main() {
    let dir = std::env::args().nth(1).expect("pasta");
    let (mut ok, mut bad, mut secs) = (0, 0, 0.0);
    for e in std::fs::read_dir(&dir).expect("ler pasta").flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("ogg") {
            continue;
        }
        match drivingai_audio::decode(&p) {
            Ok(pcm) => {
                ok += 1;
                secs += pcm.duration().as_secs_f32();
                let peak = pcm.samples.iter().fold(0f32, |m, s| m.max(s.abs()));
                let rms = (pcm.samples.iter().map(|s| s * s).sum::<f32>()
                    / pcm.samples.len().max(1) as f32)
                    .sqrt();
                if !(0.05..0.999).contains(&peak) {
                    eprintln!("{}: pico {peak:.3}, rms {rms:.3}", p.display());
                }
            }
            Err(err) => {
                bad += 1;
                eprintln!("{}: {err}", p.display());
            }
        }
    }
    println!("{ok} pedaços lidos ({secs:.0} s de voz), {bad} com erro");
}
