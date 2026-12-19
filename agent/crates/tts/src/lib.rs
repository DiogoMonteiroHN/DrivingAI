//! Voz gerada na hora (passo 7, parte 3): diz as frases que não têm pedaços gravados.
//!
//! No Windows usa a voz do sistema (SAPI, `System.Speech`) através de um PowerShell que fica
//! aberto enquanto a app corre: arrancar um por frase demoraria meio segundo.
//! Segurança:
//! - o script é uma constante nossa, passada em `-EncodedCommand`;
//! - o texto vai por stdin, uma linha por frase, e o PowerShell lê-o como dados
//!   (`ReadLine` → `Speak`), nunca como comandos;
//! - o texto é limpo antes (sem quebras de linha nem caracteres de controlo, com tamanho
//!   limitado);
//! - o som volta num WAV temporário, lido com limites de tamanho e formato;
//! - se o PowerShell não responder a tempo, é terminado e a frase fica por dizer.
//!
//! Só se usa uma voz da língua do piloto: um engenheiro português nunca fala com a voz
//! inglesa do Windows. Sem voz dessa língua, a frase fica por dizer e a janela avisa.

use drivingai_audio::{Pcm, RATE, Synth};

/// Frase mais longa que se manda à voz do sistema (as do engenheiro são curtas).
pub const MAX_TEXT_CHARS: usize = 300;
/// WAV maior do que isto não é lido (30 s a 24 kHz, 16 bits, mono, com folga).
pub const MAX_WAV_BYTES: usize = 2 * 1024 * 1024;

/// Texto pronto para uma linha de stdin: sem controlo nem quebras, espaços simples,
/// cortado num limite de caracteres. `None` se não sobrar nada para dizer.
pub fn sanitize(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len().min(MAX_TEXT_CHARS * 4));
    let mut n = 0;
    let mut space = false;
    for c in text.chars() {
        if n >= MAX_TEXT_CHARS {
            break;
        }
        if c.is_whitespace() || c.is_control() {
            space = !out.is_empty();
            continue;
        }
        if space {
            out.push(' ');
            n += 1;
            space = false;
        }
        out.push(c);
        n += 1;
    }
    (!out.is_empty()).then_some(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavError {
    TooBig,
    NotWav,
    Unsupported(String),
}

impl std::fmt::Display for WavError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WavError::TooBig => write!(f, "som da voz do sistema grande demais"),
            WavError::NotWav => write!(f, "som da voz do sistema ilegível"),
            WavError::Unsupported(s) => write!(f, "formato da voz do sistema não suportado: {s}"),
        }
    }
}

impl std::error::Error for WavError {}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// Lê um WAV PCM de 16 bits (mono ou estéreo) e devolve-o mono, com a taxa do ficheiro.
pub fn parse_wav(b: &[u8]) -> Result<(Vec<f32>, u32), WavError> {
    if b.len() > MAX_WAV_BYTES {
        return Err(WavError::TooBig);
    }
    if b.get(0..4) != Some(b"RIFF") || b.get(8..12) != Some(b"WAVE") {
        return Err(WavError::NotWav);
    }
    let mut i = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32_at(b, i + 4).ok_or(WavError::NotWav)? as usize;
        let body = i + 8;
        let end = body.checked_add(len).ok_or(WavError::NotWav)?;
        match id {
            b"fmt " => {
                let f = (
                    u16_at(b, body).ok_or(WavError::NotWav)?,
                    u16_at(b, body + 2).ok_or(WavError::NotWav)?,
                    u32_at(b, body + 4).ok_or(WavError::NotWav)?,
                    u16_at(b, body + 14).ok_or(WavError::NotWav)?,
                );
                fmt = Some(f);
            }
            b"data" => {
                let (format, channels, rate, bits) = fmt.ok_or(WavError::NotWav)?;
                if format != 1 || bits != 16 {
                    return Err(WavError::Unsupported(format!(
                        "formato {format}, {bits} bits"
                    )));
                }
                if !(1..=2).contains(&channels) || !(8_000..=48_000).contains(&rate) {
                    return Err(WavError::Unsupported(format!(
                        "{channels} canais, {rate} Hz"
                    )));
                }
                // O SAPI às vezes deixa o tamanho por acertar: lê o que houver.
                let data = &b[body..end.min(b.len())];
                let ch = usize::from(channels);
                let samples = data
                    .chunks_exact(2 * ch)
                    .map(|frame| {
                        frame
                            .chunks_exact(2)
                            .map(|s| f32::from(i16::from_le_bytes([s[0], s[1]])) / 32768.0)
                            .sum::<f32>()
                            / ch as f32
                    })
                    .collect();
                return Ok((samples, rate));
            }
            _ => {}
        }
        // Os blocos têm tamanho par (byte de enchimento).
        i = end.checked_add(len & 1).ok_or(WavError::NotWav)?;
    }
    Err(WavError::NotWav)
}

/// Do som da voz do sistema ao que se toca: velocidade (sem mudar o tom) e volume.
pub fn finish(samples: &[f32], rate: u32, speed: f32, volume: f32) -> Result<Pcm, String> {
    if rate != RATE {
        return Err(format!("voz do sistema a {rate} Hz (pedido {RATE} Hz)"));
    }
    if samples.is_empty() {
        return Err("voz do sistema sem som".into());
    }
    let v = if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        0.8
    };
    let mut out = drivingai_voice::stretch::stretch(samples, RATE, speed);
    for s in &mut out {
        *s = (*s * v).clamp(-1.0, 1.0);
    }
    Ok(Pcm { samples: out })
}

/// Script do PowerShell (constante: nunca leva texto do piloto nem do jogo).
/// Lê frases de stdin, uma por linha, e para cada uma escreve o WAV e responde `ok`.
pub const SAPI_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding $false
try { [Console]::InputEncoding = $utf8 } catch { }
try { [Console]::OutputEncoding = $utf8 } catch { }
Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
$lang = $env:LAPSMATE_TTS_LANG
$base = $lang.Split('-')[0]
$voices = $s.GetInstalledVoices() | Where-Object { $_.Enabled }
$v = $voices | Where-Object { $_.VoiceInfo.Culture.Name -eq $lang } | Select-Object -First 1
if (-not $v) { $v = $voices | Where-Object { $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq $base } | Select-Object -First 1 }
if (-not $v) { [Console]::Out.WriteLine('sem-voz'); exit 0 }
$s.SelectVoice($v.VoiceInfo.Name)
[Console]::Out.WriteLine('voz ' + $v.VoiceInfo.Culture.Name + ' ' + $v.VoiceInfo.Name)
$fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(24000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
$out = $env:LAPSMATE_TTS_WAV
while ($null -ne ($line = [Console]::In.ReadLine())) {
  try {
    $s.SetOutputToWaveFile($out, $fmt)
    $s.Speak($line)
    $s.SetOutputToNull()
    [Console]::Out.WriteLine('ok')
  } catch {
    $s.SetOutputToNull()
    [Console]::Out.WriteLine('erro')
  }
}
"#;

/// Língua no formato `pt-PT` (só letras e um hífen; vai para uma variável de ambiente).
pub fn valid_lang(lang: &str) -> bool {
    let mut parts = lang.split('-');
    let ok = |p: Option<&str>| {
        p.is_some_and(|p| (2..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphabetic()))
    };
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

/// `-EncodedCommand` do PowerShell: o script em UTF-16LE e Base64.
pub fn encoded_command(script: &str) -> String {
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= c.len() {
                out.push(char::from(B64[(n >> (18 - 6 * k)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(windows)]
mod sapi;
#[cfg(windows)]
pub use sapi::Sapi;

/// A voz do sistema da língua pedida (`pt-PT`, `es-ES`…). Fora do Windows não há.
pub fn system_voice(lang: &str) -> Result<Box<dyn Synth>, String> {
    #[cfg(windows)]
    {
        sapi::Sapi::start(lang).map(|s| Box::new(s) as Box<dyn Synth>)
    }
    #[cfg(not(windows))]
    {
        let _ = lang;
        Err("voz do sistema só no Windows".into())
    }
}

#[cfg(test)]
mod tests;
