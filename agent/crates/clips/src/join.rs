//! Juntar pedaços MP4 (H.264) num só MP4, em Rust puro.
//!
//! Cada pedaço é um MP4 completo feito pelo Windows, a começar numa imagem-chave. Copiam-se
//! as amostras de vídeo (sem voltar a codificar) para um MP4 novo, com o tempo seguido.
//! Só se juntam pedaços com a mesma configuração do codificador (SPS/PPS e tamanho); se
//! mudou a meio (ex.: o jogo mudou de resolução), fica só a parte final, a do momento.

use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};

use mp4::{
    AvcConfig, FourCC, MediaConfig, Mp4Config, Mp4Reader, Mp4Sample, Mp4Writer, TrackConfig,
    TrackType,
};

/// Margem para as caixas do MP4 (índices) além das amostras, ao aplicar o limite.
const MARGEM_CAIXAS: u64 = 256 * 1024;

/// Imagens num só ficheiro, no máximo (mais de 5 minutos a 30 por segundo): um pedaço tem até
/// ~450 e um clip até 900. Um número maior é um ficheiro estragado, e lê-lo até ao fim podia
/// demorar horas.
const MAX_IMAGENS: u32 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinError {
    /// Nenhum pedaço para juntar.
    Vazio,
    /// Um pedaço não se percebe como MP4 com vídeo H.264.
    PedacoInvalido(String),
    /// Nem um só pedaço cabe no limite de tamanho.
    DemasiadoGrande,
    /// Erro ao escrever o MP4 final.
    Escrita(String),
}

impl std::fmt::Display for JoinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Vazio => write!(f, "sem vídeo para o clip"),
            Self::PedacoInvalido(e) => write!(f, "pedaço de vídeo inválido: {e}"),
            Self::DemasiadoGrande => write!(f, "o vídeo não cabe no tamanho máximo do clip"),
            Self::Escrita(e) => write!(f, "erro ao escrever o clip: {e}"),
        }
    }
}

impl std::error::Error for JoinError {}

/// Um pedaço lido: a configuração do vídeo e as amostras.
#[derive(Debug)]
struct Pedaco {
    cfg: AvcConfig,
    timescale: u32,
    samples: Vec<Mp4Sample>,
    bytes: u64,
}

fn ler(mp4: &[u8]) -> Result<Pedaco, JoinError> {
    // O leitor do crate `mp4` pode entrar em pânico com ficheiros estragados (há um
    // `unwrap` lá dentro): um pedaço mau não pode derrubar a app.
    catch_unwind(AssertUnwindSafe(|| ler_sem_panico(mp4)))
        .unwrap_or_else(|_| Err(JoinError::PedacoInvalido("MP4 ilegível".into())))
}

/// Uma caixa de um MP4: tipo, onde começa, onde começa o conteúdo e onde acaba.
struct Caixa {
    tipo: [u8; 4],
    inicio: usize,
    corpo: usize,
    fim: usize,
}

/// As caixas seguidas entre `de` e `ate` (pára na primeira que não faça sentido, ou com
/// tamanho 0: "até ao fim do ficheiro", que só pode ser a última de todas).
fn caixas(b: &[u8], mut de: usize, ate: usize) -> Vec<Caixa> {
    let mut v = Vec::new();
    while de + 8 <= ate {
        let (Some(t), Some(tipo)) = (
            b.get(de..de + 4).and_then(|x| x.try_into().ok()),
            b.get(de + 4..de + 8).and_then(|x| x.try_into().ok()),
        ) else {
            break;
        };
        let (tamanho, corpo) = match u32::from_be_bytes(t) {
            0 => break,
            // Tamanho de 64 bits a seguir ao tipo.
            1 => {
                let Some(g) = b.get(de + 8..de + 16).and_then(|x| x.try_into().ok()) else {
                    break;
                };
                (
                    usize::try_from(u64::from_be_bytes(g)).unwrap_or(usize::MAX),
                    de + 16,
                )
            }
            n => (n as usize, de + 8),
        };
        let Some(fim) = de.checked_add(tamanho).filter(|f| *f <= ate && *f >= corpo) else {
            break;
        };
        v.push(Caixa {
            tipo,
            inicio: de,
            corpo,
            fim,
        });
        de = fim;
    }
    v
}

/// O leitor do crate `mp4` recusa o ficheiro inteiro por coisas que não interessam ao vídeo:
/// metadados (`udta`/`meta`) escritos de outra forma, e uma descrição do vídeo (`avc1`) em
/// que a configuração (`avcC`) não vem em primeiro. O MP4 é escrito pelo Windows, não por
/// nós, e um clip não se pode perder por isso: os metadados passam a espaço livre e a `avcC`
/// passa para a frente. Nada muda de tamanho nem de sítio no resto do ficheiro.
///
/// `None` se o índice estiver estragado (as caixas de dentro não enchem a de fora): o leitor
/// ficaria preso para sempre numa caixa de tamanho 0.
fn arrumar(mp4: &[u8]) -> Option<Vec<u8>> {
    let mut b = mp4.to_vec();
    // Onde ver, e se as caixas têm de encher o espaço todo.
    let mut ver = vec![(0, b.len(), false)];
    while let Some((de, ate, cheio)) = ver.pop() {
        let dentro = caixas(&b, de, ate);
        if cheio && dentro.last().map_or(de, |c| c.fim) != ate {
            return None;
        }
        for c in dentro {
            match &c.tipo {
                b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"dinf" | b"edts" | b"mvex" => {
                    ver.push((c.corpo, c.fim, true));
                }
                b"udta" | b"meta" => b[c.inicio + 4..c.inicio + 8].copy_from_slice(b"free"),
                // Versão e número de entradas (8 bytes) e depois as descrições.
                b"stsd" => ver.push((c.corpo + 8, c.fim, false)),
                // Campos fixos (78 bytes) e depois as caixas da descrição.
                b"avc1" => {
                    let dentro = caixas(&b, c.corpo + 78, c.fim);
                    if let (Some(primeira), Some(cfg)) =
                        (dentro.first(), dentro.iter().find(|d| &d.tipo == b"avcC"))
                    {
                        let (inicio, meio, fim) = (primeira.inicio, cfg.inicio, cfg.fim);
                        b[inicio..fim].rotate_left(meio - inicio);
                    }
                }
                _ => {}
            }
        }
    }
    Some(b)
}

fn ler_sem_panico(mp4: &[u8]) -> Result<Pedaco, JoinError> {
    let inv = |e: mp4::Error| JoinError::PedacoInvalido(e.to_string());
    let mp4 = arrumar(mp4).ok_or_else(|| JoinError::PedacoInvalido("índice estragado".into()))?;
    let mut r = Mp4Reader::read_header(Cursor::new(&mp4), mp4.len() as u64).map_err(inv)?;
    let track = r
        .tracks()
        .values()
        .filter(|t| t.track_type().ok() == Some(TrackType::Video))
        .min_by_key(|t| t.track_id())
        .ok_or_else(|| JoinError::PedacoInvalido("sem faixa de vídeo".into()))?;
    let id = track.track_id();
    let cfg = AvcConfig {
        width: track.width(),
        height: track.height(),
        seq_param_set: track.sequence_parameter_set().map_err(inv)?.to_vec(),
        pic_param_set: track.picture_parameter_set().map_err(inv)?.to_vec(),
    };
    let timescale = track.timescale();
    if timescale == 0 {
        return Err(JoinError::PedacoInvalido("escala de tempo 0".into()));
    }
    let n = r.sample_count(id).map_err(inv)?;
    if n > MAX_IMAGENS {
        return Err(JoinError::PedacoInvalido(format!("{n} imagens")));
    }
    let mut samples = Vec::with_capacity(n as usize);
    let mut bytes = 0u64;
    for i in 1..=n {
        if let Some(s) = r.read_sample(id, i).map_err(inv)? {
            bytes += s.bytes.len() as u64;
            samples.push(s);
        }
    }
    // Começa sempre numa imagem-chave (o resto antes dela não se consegue mostrar).
    let primeira_chave = samples
        .iter()
        .position(|s| s.is_sync)
        .unwrap_or(samples.len());
    if primeira_chave > 0 {
        bytes -= samples[..primeira_chave]
            .iter()
            .map(|s| s.bytes.len() as u64)
            .sum::<u64>();
        samples.drain(..primeira_chave);
    }
    if samples.is_empty() {
        return Err(JoinError::PedacoInvalido("sem imagens-chave".into()));
    }
    Ok(Pedaco {
        cfg,
        timescale,
        samples,
        bytes,
    })
}

/// Junta `segments` (por ordem, do mais antigo para o mais recente) num só MP4 até
/// `max_bytes`. Se não cabe tudo, larga os pedaços mais antigos (o momento está no fim).
/// Pedaços que não se leem são ignorados; a configuração que vale é a do último legível. Se
/// nenhum se lê, diz porquê (o erro do mais recente).
///
/// Devolve o MP4 e os índices (em `segments`) do primeiro e do último pedaço que entraram
/// (entram sempre todos os do meio).
pub fn join_segments(
    segments: &[&[u8]],
    max_bytes: u64,
) -> Result<(Vec<u8>, std::ops::RangeInclusive<usize>), JoinError> {
    let mut erro = JoinError::Vazio;
    let mut lidos: Vec<Option<Pedaco>> = segments
        .iter()
        .map(|s| ler(s).map_err(|e| erro = e).ok())
        .collect();
    // A configuração do último pedaço legível manda; os anteriores diferentes saem.
    let Some(ultimo) = lidos.iter().rposition(Option::is_some) else {
        return Err(erro);
    };
    let cfg = lidos[ultimo]
        .as_ref()
        .map(|p| p.cfg.clone())
        .ok_or(JoinError::Vazio)?;
    // Só a sequência contínua de pedaços iguais que acaba no último legível.
    let mut inicio = ultimo;
    while inicio > 0 && lidos[inicio - 1].as_ref().is_some_and(|p| p.cfg == cfg) {
        inicio -= 1;
    }
    let mut usados: Vec<Pedaco> = lidos.drain(inicio..=ultimo).flatten().collect();
    let mut primeiro = inicio;

    // Limite de tamanho: larga os mais antigos até caber (fica pelo menos o último).
    let orcamento = max_bytes.saturating_sub(MARGEM_CAIXAS);
    while usados.iter().map(|p| p.bytes).sum::<u64>() > orcamento {
        if usados.len() == 1 {
            return Err(JoinError::DemasiadoGrande);
        }
        usados.remove(0);
        primeiro += 1;
    }

    let mp4 = escrever(&cfg, &usados)?;
    if mp4.len() as u64 > max_bytes {
        return Err(JoinError::DemasiadoGrande);
    }
    Ok((mp4, primeiro..=ultimo))
}

fn escrever(cfg: &AvcConfig, pedacos: &[Pedaco]) -> Result<Vec<u8>, JoinError> {
    let err = |e: mp4::Error| JoinError::Escrita(e.to_string());
    let fourcc = |s: &[u8; 4]| FourCC::from(*s);
    let timescale = pedacos.first().map_or(1000, |p| p.timescale);
    let config = Mp4Config {
        major_brand: fourcc(b"isom"),
        minor_version: 512,
        compatible_brands: vec![
            fourcc(b"isom"),
            fourcc(b"iso2"),
            fourcc(b"avc1"),
            fourcc(b"mp41"),
        ],
        timescale: 1000,
    };
    let mut w = Mp4Writer::write_start(Cursor::new(Vec::new()), &config).map_err(err)?;
    w.add_track(&TrackConfig {
        track_type: TrackType::Video,
        timescale,
        language: "und".into(),
        media_conf: MediaConfig::AvcConfig(cfg.clone()),
    })
    .map_err(err)?;

    // Duração de uma imagem a 30 imagens/s, para amostras que venham com duração 0.
    let uma_imagem = (u64::from(timescale) / u64::from(crate::FPS)).max(1) as u32;
    let mut t = 0u64;
    for p in pedacos {
        for s in &p.samples {
            // Converte para a escala do clip se o pedaço vier noutra.
            let dur = converter(s.duration, p.timescale, timescale);
            let dur = if dur == 0 { uma_imagem } else { dur };
            let offset = converter_i(s.rendering_offset, p.timescale, timescale);
            let amostra = Mp4Sample {
                start_time: t,
                duration: dur,
                rendering_offset: offset,
                is_sync: s.is_sync,
                bytes: s.bytes.clone(),
            };
            w.write_sample(1, &amostra).map_err(err)?;
            t += u64::from(dur);
        }
    }
    w.write_end().map_err(err)?;
    Ok(w.into_writer().into_inner())
}

fn converter(v: u32, de: u32, para: u32) -> u32 {
    if de == para {
        return v;
    }
    (u64::from(v) * u64::from(para) / u64::from(de.max(1))).min(u64::from(u32::MAX)) as u32
}

fn converter_i(v: i32, de: u32, para: u32) -> i32 {
    if de == para {
        return v;
    }
    (i64::from(v) * i64::from(para) / i64::from(de.max(1)))
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Duração (ms) e número de imagens de um MP4, para verificar um clip.
pub fn probe(mp4: &[u8]) -> Result<(u64, u32), JoinError> {
    let p = ler(mp4)?;
    let ticks: u64 = p.samples.iter().map(|s| u64::from(s.duration)).sum();
    Ok((
        ticks * 1000 / u64::from(p.timescale),
        p.samples.len() as u32,
    ))
}
