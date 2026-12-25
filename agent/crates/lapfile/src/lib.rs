//! Ficheiro de uma volta para a cloud (passo 2.2; skill supabase-dados):
//! `laps/<user_id>/<session_id>/<n>.zst`.
//!
//! A telemetria bruta nunca vai para tabelas: cada volta é um ficheiro pequeno.
//! - Cabeçalho fixo (`LMLAP`, versão, número, tempo oficial, válida, boxes, flashbacks,
//!   comprimento da pista).
//! - Amostras em colunas (todas as distâncias, depois todos os tempos…), quantizadas
//!   (velocidade a 0,01 km/h, pedais a 1/255) e o tempo em diferenças sucessivas:
//!   comprime muito melhor.
//! - Tudo comprimido com zstd.
//!
//! Ler é ler dados de fora: tamanho comprimido e descomprimido limitados, número de
//! amostras limitado, e a volta passa por [`Lap::new`] (que deita fora o que não faz
//! sentido). Um ficheiro estragado dá erro, nunca rebenta.

use drivingai_core::{Lap, Sample};

const MAGIC: &[u8; 5] = b"LMLAP";
const VERSION: u8 = 1;
/// Amostras no máximo (uma volta de 10 min a 120 Hz tem 72 000).
pub const MAX_SAMPLES: usize = 100_000;
/// Bytes por amostra no formato descomprimido.
const SAMPLE_BYTES: usize = 4 + 4 + 2 + 1 + 1 + 1 + 1;
const HEADER_BYTES: usize = 5 + 1 + 1 + 4 + 1 + 2 + 4 + 4;
/// Ficheiro comprimido maior do que isto não é lido.
pub const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
/// Nível de compressão: um ficheiro por volta, numa thread à parte. Mais pequeno chega mais
/// depressa e gasta menos do limite diário de envio.
const LEVEL: i32 = 9;

/// Comprimento de pista plausível (m): nenhuma pista real passa de 30 km.
const MAX_TRACK_M: f32 = 30_000.0;

#[derive(Debug, PartialEq, Eq)]
pub enum LapFileError {
    TrailingData,
    BadHeader,
    TooBig,
    Compression(String),
    NotALapFile,
    Version(u8),
    Truncated,
    TooManySamples(usize),
}

impl std::fmt::Display for LapFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooBig => write!(f, "ficheiro de volta grande demais"),
            Self::TrailingData => write!(f, "dados a mais no fim do ficheiro de volta"),
            Self::BadHeader => write!(f, "cabeçalho do ficheiro de volta impossível"),
            Self::Compression(e) => write!(f, "ficheiro de volta ilegível: {e}"),
            Self::NotALapFile => write!(f, "não é um ficheiro de volta"),
            Self::Version(v) => write!(f, "versão {v} do ficheiro de volta desconhecida"),
            Self::Truncated => write!(f, "ficheiro de volta cortado"),
            Self::TooManySamples(n) => write!(f, "{n} amostras é demais"),
        }
    }
}

impl std::error::Error for LapFileError {}

fn q_unit(v: f32) -> u8 {
    if v.is_finite() {
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    } else {
        0
    }
}

fn q_steer(v: f32) -> i8 {
    if v.is_finite() {
        (v.clamp(-1.0, 1.0) * 127.0).round() as i8
    } else {
        0
    }
}

fn q_speed(v: f32) -> u16 {
    if v.is_finite() {
        (v.clamp(0.0, 655.0) * 100.0).round() as u16
    } else {
        0
    }
}

/// Escreve a volta. Com mais de [`MAX_SAMPLES`] amostras, guarda-se uma em cada k (sempre
/// com a primeira e a última): a volta fica completa, só com menos detalhe.
pub fn encode(lap: &Lap) -> Result<Vec<u8>, LapFileError> {
    let all = lap.samples();
    let thinned: Vec<Sample>;
    let s: &[Sample] = if all.len() > MAX_SAMPLES {
        let k = all.len().div_ceil(MAX_SAMPLES - 1);
        let mut v: Vec<Sample> = all.iter().step_by(k).copied().collect();
        if let (Some(last), Some(kept)) = (all.last(), v.last())
            && kept.distance_m != last.distance_m
        {
            v.push(*last);
        }
        thinned = v;
        &thinned
    } else {
        all
    };
    let mut raw = Vec::with_capacity(HEADER_BYTES + s.len() * SAMPLE_BYTES);
    raw.extend_from_slice(MAGIC);
    raw.push(VERSION);
    raw.push(lap.number);
    raw.extend(lap.time_ms.to_le_bytes());
    raw.push(u8::from(lap.valid) | (u8::from(lap.pit) << 1));
    raw.extend(lap.flashbacks.to_le_bytes());
    raw.extend(lap.track_length_m.to_le_bytes());
    raw.extend((s.len() as u32).to_le_bytes());
    // Colunas. Distância exata; tempo como diferenças (inteiros pequenos e repetidos).
    s.iter()
        .for_each(|x| raw.extend(x.distance_m.to_le_bytes()));
    let mut prev_t = 0u32;
    for x in s {
        raw.extend(x.time_ms.wrapping_sub(prev_t).to_le_bytes());
        prev_t = x.time_ms;
    }
    s.iter()
        .for_each(|x| raw.extend(q_speed(x.speed_kmh).to_le_bytes()));
    s.iter().for_each(|x| raw.push(q_unit(x.throttle)));
    s.iter().for_each(|x| raw.push(q_unit(x.brake)));
    s.iter().for_each(|x| raw.push(q_steer(x.steer) as u8));
    s.iter().for_each(|x| raw.push(x.gear as u8));
    zstd::bulk::compress(&raw, LEVEL).map_err(|e| LapFileError::Compression(e.to_string()))
}

struct Cursor<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], LapFileError> {
        let end = self.i.checked_add(n).ok_or(LapFileError::Truncated)?;
        let s = self.b.get(self.i..end).ok_or(LapFileError::Truncated)?;
        self.i = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, LapFileError> {
        Ok(self.take(1)?[0])
    }
    fn arr<const N: usize>(&mut self) -> Result<[u8; N], LapFileError> {
        let mut a = [0u8; N];
        a.copy_from_slice(self.take(N)?);
        Ok(a)
    }
}

/// Lê um ficheiro de volta (dados de fora: tudo limitado e verificado).
pub fn decode(file: &[u8]) -> Result<Lap, LapFileError> {
    if file.len() > MAX_FILE_BYTES {
        return Err(LapFileError::TooBig);
    }
    // Nunca descomprimir mais do que o maior ficheiro válido possível.
    let cap = HEADER_BYTES + MAX_SAMPLES * SAMPLE_BYTES;
    let raw =
        zstd::bulk::decompress(file, cap).map_err(|e| LapFileError::Compression(e.to_string()))?;
    let mut c = Cursor { b: &raw, i: 0 };
    if c.take(5)? != MAGIC {
        return Err(LapFileError::NotALapFile);
    }
    let v = c.u8()?;
    if v != VERSION {
        return Err(LapFileError::Version(v));
    }
    let number = c.u8()?;
    let time_ms = u32::from_le_bytes(c.arr()?);
    let flags = c.u8()?;
    let flashbacks = u16::from_le_bytes(c.arr()?);
    let track_length_m = f32::from_le_bytes(c.arr()?);
    if !(track_length_m.is_finite() && track_length_m > 0.0 && track_length_m <= MAX_TRACK_M) {
        return Err(LapFileError::BadHeader);
    }
    let n = u32::from_le_bytes(c.arr()?) as usize;
    if n > MAX_SAMPLES {
        return Err(LapFileError::TooManySamples(n));
    }
    if raw.len() < HEADER_BYTES + n * SAMPLE_BYTES {
        return Err(LapFileError::Truncated);
    }
    let mut d = Vec::with_capacity(n);
    for _ in 0..n {
        d.push(f32::from_le_bytes(c.arr()?));
    }
    let mut t = Vec::with_capacity(n);
    let mut acc_t = 0u32;
    for _ in 0..n {
        acc_t = acc_t.wrapping_add(u32::from_le_bytes(c.arr()?));
        t.push(acc_t);
    }
    let mut speed = Vec::with_capacity(n);
    for _ in 0..n {
        speed.push(f32::from(u16::from_le_bytes(c.arr()?)) / 100.0);
    }
    let thr = c.take(n)?;
    let brk = c.take(n)?;
    let steer = c.take(n)?;
    let gear = c.take(n)?;
    // Formato canónico: nada depois da última coluna.
    if c.i != raw.len() {
        return Err(LapFileError::TrailingData);
    }
    let samples = (0..n)
        .map(|i| Sample {
            distance_m: d[i],
            time_ms: t[i],
            speed_kmh: speed[i],
            throttle: f32::from(thr[i]) / 255.0,
            brake: f32::from(brk[i]) / 255.0,
            // -128 não é escrito por encode, mas um ficheiro hostil pode trazê-lo.
            steer: (f32::from(steer[i] as i8) / 127.0).max(-1.0),
            gear: gear[i] as i8,
        })
        .collect();
    let mut lap = Lap::new(number, time_ms, flags & 1 != 0, track_length_m, samples);
    lap.pit = flags & 2 != 0;
    lap.flashbacks = flashbacks;
    Ok(lap)
}

#[cfg(test)]
mod tests;
