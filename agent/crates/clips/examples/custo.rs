//! Custo da parte dos clips que corre no processador (passo 1.11, orçamento): juntar os
//! pedaços de um clip e a memória do anel, com pedaços do tamanho real (modo normal,
//! 3,5 Mbit/s, 5 s). A captura e a codificação são da placa gráfica: medem-se no PC.
//!
//!     cargo run --release -p drivingai-clips --example custo

use std::io::Cursor;
use std::time::Instant;

use drivingai_clips::clipper::{Clipper, Resultado};
use drivingai_clips::ring::Segment;
use drivingai_clips::{Momento, Perfil, TipoMomento};
use mp4::{
    AvcConfig, Bytes, FourCC, MediaConfig, Mp4Config, Mp4Sample, Mp4Writer, TrackConfig, TrackType,
};

fn pedaco(bytes_por_imagem: usize) -> Vec<u8> {
    let config = Mp4Config {
        major_brand: FourCC::from(*b"isom"),
        minor_version: 512,
        compatible_brands: vec![FourCC::from(*b"isom")],
        timescale: 1000,
    };
    let mut w = Mp4Writer::write_start(Cursor::new(Vec::new()), &config).unwrap();
    w.add_track(&TrackConfig {
        track_type: TrackType::Video,
        timescale: 90_000,
        language: "und".into(),
        media_conf: MediaConfig::AvcConfig(AvcConfig {
            width: 1280,
            height: 720,
            seq_param_set: vec![0x67, 0x64, 0x00, 0x1f],
            pic_param_set: vec![0x68, 0xeb, 0xe3, 0xcb],
        }),
    })
    .unwrap();
    for i in 0..150u32 {
        let s = Mp4Sample {
            start_time: u64::from(i) * 3000,
            duration: 3000,
            rendering_offset: 0,
            is_sync: i % 60 == 0,
            bytes: Bytes::from(vec![(i % 251) as u8; bytes_por_imagem]),
        };
        w.write_sample(1, &s).unwrap();
    }
    w.write_end().unwrap();
    w.into_writer().into_inner()
}

fn main() {
    let perfil = Perfil::normal();
    // 3,5 Mbit/s a 30 imagens/s ≈ 14,6 KB por imagem.
    let por_imagem = (perfil.bitrate / 8 / 30) as usize;
    let mp4 = pedaco(por_imagem);
    let mut c = Clipper::new(perfil);
    let mut max_anel = 0u64;
    let mut juntar_ms = Vec::new();
    let mut tamanhos = Vec::new();
    // 10 minutos de vídeo, com um momento a cada 90 s.
    for i in 0..120u64 {
        if i % 18 == 5 {
            c.pedir(Momento {
                tipo: TipoMomento::VoltaRecorde,
                quando_ms: i * 5_000 + 2_000,
            });
        }
        let t = Instant::now();
        let r = c.push(Segment {
            start_ms: i * 5_000,
            end_ms: (i + 1) * 5_000,
            mp4: mp4.clone(),
        });
        if !r.is_empty() {
            juntar_ms.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        for x in r {
            if let Resultado::Pronto(clip) = x {
                tamanhos.push(clip.mp4.len());
            }
        }
        max_anel = max_anel.max(c.ring().bytes());
    }
    let media = juntar_ms.iter().sum::<f64>() / juntar_ms.len().max(1) as f64;
    let pior = juntar_ms.iter().copied().fold(0.0, f64::max);
    println!("pedaço de 5 s: {:.2} MB", mp4.len() as f64 / 1e6);
    println!(
        "anel (máximo): {:.1} MB (teto {:.1} MB)",
        max_anel as f64 / 1e6,
        perfil.anel_max_bytes as f64 / 1e6
    );
    println!(
        "clips: {} · tamanho {:.1}–{:.1} MB · juntar: média {media:.1} ms, pior {pior:.1} ms",
        tamanhos.len(),
        tamanhos.iter().min().copied().unwrap_or(0) as f64 / 1e6,
        tamanhos.iter().max().copied().unwrap_or(0) as f64 / 1e6,
    );
    // CPU média num núcleo: o tempo de juntar a dividir pelos 10 minutos.
    let cpu = juntar_ms.iter().sum::<f64>() / (120.0 * 5_000.0) * 100.0;
    println!("CPU a juntar clips: {cpu:.4} % de um núcleo (10 min, um clip a cada 90 s)");
}
