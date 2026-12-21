#[test]
#[ignore]
fn sondar() {
    let Ok(m) = std::env::var("DRIVINGAI_STT_MODEL") else { return };
    let path = std::path::PathBuf::from(&m);
    let model = if m.contains("base") {
        drivingai_stt::ModelFile { file_name: "ggml-base-q5_1.bin", url: "", sha256: "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898", bytes: 59707625 }
    } else { drivingai_stt::MODEL };
    let r = drivingai_stt::Recognizer::load(&path, &model).unwrap();
    let voice = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../voice");
    for lang in ["pt-PT", "pt-BR", "es-ES", "en-GB"] {
        for id in ["prefs.mode.corrida", "prefs.mode.poupar_pneus", "prefs.mode.qualificacao", "prefs.essential", "prefs.slower", "prefs.louder", "prefs.mode.atacar", "prefs.not_understood"] {
            let pcm = drivingai_audio::decode(&voice.join(lang).join(format!("{id}.ogg"))).unwrap();
            let s = drivingai_stt::resample::to_16k(&pcm.samples, drivingai_audio::RATE);
            let t = std::time::Instant::now();
            let txt = r.transcribe(&s, lang).unwrap();
            println!("{lang} {id} [{:.2}s audio, {} ms] => {txt}", s.len() as f32 / 16000.0, t.elapsed().as_millis());
        }
    }
    let silence = vec![0.0f32; 32000];
    println!("silencio => {:?}", r.transcribe(&silence, "pt-PT").unwrap());
    let mut x: u32 = 12345;
    let noise: Vec<f32> = (0..32000).map(|_| { x = x.wrapping_mul(1103515245).wrapping_add(12345); ((x >> 16) as f32 / 32768.0 - 1.0) * 0.1 }).collect();
    println!("ruido => {:?}", r.transcribe(&noise, "pt-PT").unwrap());
}
