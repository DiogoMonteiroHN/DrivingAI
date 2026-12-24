use super::*;

fn lap(n: usize) -> Lap {
    let len = 4000.0;
    let samples = (0..n)
        .map(|i| {
            let d = len * i as f32 / n as f32;
            Sample {
                distance_m: d,
                time_ms: (i as u32) * 16,
                speed_kmh: 160.0 + (d * 0.01).sin() * 150.0,
                throttle: ((d * 0.003).cos() * 0.5 + 0.5).clamp(0.0, 1.0),
                brake: if (i / 300) % 4 == 0 { 0.8 } else { 0.0 },
                steer: (d * 0.002).sin() * 0.7,
                gear: (2 + (i / 500) % 6) as i8,
            }
        })
        .collect();
    let mut l = Lap::new(7, 92_345, true, len, samples);
    l.pit = true;
    l.flashbacks = 2;
    l
}

#[test]
fn round_trip_keeps_the_lap_within_quantization() {
    let a = lap(5_000);
    let f = encode(&a).unwrap();
    let b = decode(&f).unwrap();
    assert_eq!(
        (b.number, b.time_ms, b.valid, b.pit, b.flashbacks),
        (7, 92_345, true, true, 2)
    );
    assert_eq!(b.track_length_m, 4000.0);
    assert_eq!(a.samples().len(), b.samples().len());
    for (x, y) in a.samples().iter().zip(b.samples()) {
        assert_eq!(x.distance_m, y.distance_m);
        assert_eq!(x.time_ms, y.time_ms);
        assert_eq!(x.gear, y.gear);
        assert!((x.speed_kmh - y.speed_kmh).abs() <= 0.006);
        assert!((x.throttle - y.throttle).abs() <= 0.5 / 255.0 + 1e-6);
        assert!((x.brake - y.brake).abs() <= 0.5 / 255.0 + 1e-6);
        assert!((x.steer - y.steer).abs() <= 0.5 / 127.0 + 1e-6);
    }
    // Pequeno: 5 000 amostras (uma volta a 60 Hz ≈ 5 500) em poucas dezenas de KB.
    assert!(f.len() < 5_000 * 14 / 2, "{} bytes", f.len());
}

#[test]
fn hostile_files_are_errors_not_crashes() {
    assert!(decode(b"").is_err());
    assert!(decode(b"LMLAP").is_err(), "não comprimido");
    assert_eq!(
        decode(&zstd::bulk::compress(b"XXXXX\x01", 3).unwrap()),
        Err(LapFileError::NotALapFile)
    );
    let mut bad_version = b"LMLAP\x09".to_vec();
    bad_version.resize(HEADER_BYTES, 0);
    assert_eq!(
        decode(&zstd::bulk::compress(&bad_version, 3).unwrap()),
        Err(LapFileError::Version(9))
    );
    // Diz que tem um milhão de amostras.
    let mut huge = b"LMLAP\x01".to_vec();
    huge.resize(HEADER_BYTES - 4, 0);
    huge[14..18].copy_from_slice(&4000f32.to_le_bytes());
    huge.extend(1_000_000u32.to_le_bytes());
    assert_eq!(
        decode(&zstd::bulk::compress(&huge, 3).unwrap()),
        Err(LapFileError::TooManySamples(1_000_000))
    );
    // Diz que tem 10 amostras mas não as tem.
    let mut short = b"LMLAP\x01".to_vec();
    short.resize(HEADER_BYTES - 4, 0);
    short[14..18].copy_from_slice(&4000f32.to_le_bytes());
    short.extend(10u32.to_le_bytes());
    assert_eq!(
        decode(&zstd::bulk::compress(&short, 3).unwrap()),
        Err(LapFileError::Truncated)
    );
    // Bomba de descompressão: 100 MB de zeros comprimidos.
    let bomb = zstd::bulk::compress(&vec![0u8; 100 * 1024 * 1024], 19).unwrap();
    assert!(matches!(decode(&bomb), Err(LapFileError::Compression(_))));
    // Bytes trocados num ficheiro bom: erro ou volta limpa, nunca pânico.
    let good = encode(&lap(2_000)).unwrap();
    for i in (0..good.len()).step_by(7) {
        let mut f = good.clone();
        f[i] ^= 0x5a;
        let _ = decode(&f);
        let _ = decode(&f[..i]);
    }
    assert_eq!(
        decode(&vec![0; MAX_FILE_BYTES + 1]),
        Err(LapFileError::TooBig)
    );
}

#[test]
fn nan_and_out_of_range_values_are_clamped() {
    let mut l = Lap::new(
        1,
        1,
        false,
        100.0,
        vec![
            Sample {
                distance_m: 10.0,
                time_ms: 1,
                speed_kmh: f32::NAN,
                throttle: 7.0,
                brake: -1.0,
                steer: f32::INFINITY,
                gear: -1,
            },
            Sample {
                distance_m: 20.0,
                time_ms: 2,
                speed_kmh: 10_000.0,
                ..Default::default()
            },
        ],
    );
    l.flashbacks = u16::MAX;
    let b = decode(&encode(&l).unwrap()).unwrap();
    let s = b.samples();
    assert_eq!(
        (s[0].speed_kmh, s[0].throttle, s[0].brake, s[0].steer),
        (0.0, 1.0, 0.0, 0.0)
    );
    assert_eq!(s[1].speed_kmh, 655.0);
    assert_eq!((b.valid, b.flashbacks), (false, u16::MAX));
}

#[test]
fn hostile_steer_byte_stays_within_minus_one_to_one() {
    // -128 (0x80) é um i8 válido mas não sai do encode: tem de ficar em [-1, 1].
    let mut raw = b"LMLAP\x01".to_vec();
    raw.push(1);
    raw.extend(1000u32.to_le_bytes());
    raw.push(1);
    raw.extend(0u16.to_le_bytes());
    raw.extend(100.0f32.to_le_bytes());
    raw.extend(1u32.to_le_bytes());
    raw.extend(10.0f32.to_le_bytes());
    raw.extend(5u32.to_le_bytes());
    raw.extend(1000u16.to_le_bytes());
    raw.extend([0, 0, 0x80, 3]);
    let l = decode(&zstd::bulk::compress(&raw, 3).unwrap()).unwrap();
    let s = l.samples()[0].steer;
    assert!((-1.0..=1.0).contains(&s), "steer {s}");
}

#[test]
fn long_lap_is_not_silently_cut_at_the_end() {
    // Volta longa (ex.: 15 min a 120 Hz): cortar as últimas amostras deixa a volta
    // incompleta depois de ler.
    let n = MAX_SAMPLES + 20_000;
    let len = 20_000.0;
    let samples = (0..n)
        .map(|i| Sample {
            distance_m: len * i as f32 / (n - 1) as f32,
            time_ms: i as u32 * 8,
            speed_kmh: 100.0,
            ..Default::default()
        })
        .collect();
    let a = Lap::new(1, n as u32 * 8, true, len, samples);
    assert!(a.is_complete());
    let b = decode(&encode(&a).unwrap()).unwrap();
    assert!(b.is_complete(), "a volta lida ficou incompleta");
}

#[test]
fn trailing_data_after_the_samples_is_rejected() {
    let mut f = encode(&lap(100)).unwrap();
    f.extend(zstd::bulk::compress(b"lixo no fim", 3).unwrap());
    assert!(decode(&f).is_err());
}

#[test]
fn impossible_track_length_is_rejected() {
    for len in [0.0f32, -5.0, f32::NAN, 1e30] {
        let mut h = b"LMLAP\x01".to_vec();
        h.resize(HEADER_BYTES - 4, 0);
        h[14..18].copy_from_slice(&len.to_le_bytes());
        h.extend(0u32.to_le_bytes());
        assert_eq!(
            decode(&zstd::bulk::compress(&h, 3).unwrap()),
            Err(LapFileError::BadHeader),
            "{len}"
        );
    }
}

/// Uma volta escrita por [`encode`], guardada no repositório: a função `volta-aberta` do
/// Supabase e o site leem o mesmo ficheiro nos testes deles. Se o formato mudar sem eles
/// mudarem, algum destes testes falha.
const EXEMPLO: &[u8] = include_bytes!("../exemplo.zst");

#[test]
fn the_example_file_is_what_encode_writes() {
    // Compara-se descomprimido: outra versão do zstd pode comprimir de outra maneira.
    let raw = |f: &[u8]| zstd::bulk::decompress(f, 10_000).unwrap();
    assert_eq!(
        raw(EXEMPLO),
        raw(&encode(&lap(40)).unwrap()),
        "o formato mudou: cargo test -p drivingai-lapfile -- --ignored grava-o de novo"
    );
    assert_eq!(raw(EXEMPLO).len(), HEADER_BYTES + 40 * SAMPLE_BYTES);
}

#[test]
#[ignore = "grava o exemplo.zst de novo (só quando o formato muda)"]
fn write_the_example_file() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/exemplo.zst");
    std::fs::write(path, encode(&lap(40)).unwrap()).unwrap();
}
