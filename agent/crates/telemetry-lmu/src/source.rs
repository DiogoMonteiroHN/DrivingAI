//! A fonte LMU para a app: liga-se à memória `LMU_Data` quando o jogo está aberto e entrega
//! os pacotes traduzidos. Fora do Windows nunca há LMU.

use std::time::{Duration, Instant};

use drivingai_shm::{Mapping, SourceState};
use drivingai_telemetry_f1::Packet;

use crate::layout::{
    GENERIC, LAYOUT_SIZE, MAP_NAME, NoSample, SCORING_END, SCORING_INFO, Sample, TELEM_INFO_SIZE,
    TELEMETRY, TelemetryHeader,
};
use crate::translate::{Identity, Translator};

/// O que saiu de uma leitura.
#[derive(Debug, Default)]
pub struct Poll {
    pub packets: Vec<Packet>,
    pub identity: Identity,
}

/// Sem amostra nova há este tempo: larga-se a memória e volta-se a procurar o jogo.
const STALE_LIMIT: Duration = Duration::from_secs(2);
/// A pontuação e a telemetria em desacordo durante este tempo seguido: não é uma transição,
/// é um formato que não conhecemos.
const MISMATCH_LIMIT: Duration = Duration::from_secs(2);
/// No máximo 50 amostras por segundo para o pipeline (o LMU escreve a telemetria mais
/// depressa, ~100 Hz segundo quem já a lê; ⚠️ a confirmar). Uma volta a Le Mans (13,6 km,
/// ~3 min 30 s) a 100 Hz passaria o limite de amostras por volta do `session`
/// (`MAX_SAMPLES_PER_LAP`); a 50 Hz fica em ~10 500. Também gasta menos CPU.
const MIN_STEP_S: f64 = 0.019;
/// Tentativas de cópia por leitura (o jogo pode estar a escrever durante a cópia).
const COPY_TRIES: usize = 3;

pub struct LmuSource {
    map: Option<Mapping>,
    /// Cópia com os mesmos deslocamentos da memória; só as partes lidas são preenchidas.
    buf: Vec<u8>,
    /// Tempo da sessão (telemetria, pontuação) da última amostra entregue.
    last_times: Option<(u64, u64)>,
    /// Tempo da telemetria da última amostra traduzida.
    last_emitted: Option<f64>,
    /// Desde quando a pontuação e a telemetria estão em desacordo.
    mismatch_since: Option<Instant>,
    translator: Translator,
    state: SourceState,
    last_fresh: Instant,
}

impl Default for LmuSource {
    fn default() -> Self {
        Self::new()
    }
}

/// As partes da memória que o agente lê: o início do `generic` (versão do jogo), a pontuação
/// (sessão e carros) e a telemetria do piloto.
fn ranges(src: &[u8]) -> Option<[std::ops::Range<usize>; 4]> {
    let header = TelemetryHeader::parse(src)?;
    let slot = header.player_slot().unwrap_or(TELEMETRY + 4);
    Some([
        GENERIC..GENERIC + 72,
        SCORING_INFO..SCORING_END,
        TELEMETRY..TELEMETRY + 4,
        slot..slot + TELEM_INFO_SIZE,
    ])
}

/// Copia as partes lidas e confirma que o jogo não as reescreveu durante a cópia (comparando
/// com uma segunda leitura). Não há na memória do LMU um contador de versão confirmado para
/// isto. É o melhor que se consegue sem `unsafe`: o `black_box` só dificulta que o compilador
/// reaproveite a primeira leitura (ver `drivingai_shm::Mapping`); o pior caso é uma amostra
/// com valores de dois instantes, que a validação da amostra ainda pode recusar.
fn copy_consistent(src: &[u8], dst: &mut [u8]) -> bool {
    if src.len() < LAYOUT_SIZE || dst.len() < LAYOUT_SIZE {
        return false;
    }
    for _ in 0..COPY_TRIES {
        let Some(rs) = ranges(src) else {
            return false;
        };
        for r in rs.clone() {
            dst[r.clone()].copy_from_slice(&src[r]);
        }
        let again = std::hint::black_box(src);
        if ranges(again).is_some_and(|r2| r2 == rs)
            && rs.iter().all(|r| again[r.clone()] == dst[r.clone()])
        {
            return true;
        }
    }
    false
}

impl LmuSource {
    pub fn new() -> Self {
        Self {
            map: None,
            buf: Vec::new(),
            last_times: None,
            last_emitted: None,
            mismatch_since: None,
            translator: Translator::new(),
            state: SourceState::Closed,
            last_fresh: Instant::now(),
        }
    }

    pub fn state(&self) -> SourceState {
        self.state
    }

    /// Uma leitura: no Windows, abre a memória se o LMU estiver aberto e traduz a amostra
    /// nova, se houver. Fora do Windows não há LMU: nunca devolve pacotes.
    pub fn poll(&mut self) -> Poll {
        if self.map.is_none() {
            // Se a memória não existe (ou é mais pequena do que o formato que conhecemos), o
            // `shm` não a deixa criada e o LMU está fechado para nós.
            let Some(map) = Mapping::open(MAP_NAME, LAYOUT_SIZE) else {
                self.state = SourceState::Closed;
                return Poll::default();
            };
            self.map = Some(map);
            // `last_times` fica: se outra app mantiver a memória viva com o LMU fechado (ex.:
            // overlays), a mesma amostra congelada não volta a contar como nova.
            self.last_fresh = Instant::now();
            if self.state == SourceState::Closed {
                self.state = SourceState::Waiting;
            }
        }
        let Some(map) = self.map.as_ref() else {
            return Poll::default();
        };
        let mut buf = std::mem::take(&mut self.buf);
        buf.resize(LAYOUT_SIZE, 0);
        let whole = copy_consistent(map.bytes(), &mut buf);
        let out = if whole {
            self.read(&buf)
        } else {
            self.stale();
            Poll::default()
        };
        self.buf = buf;
        out
    }

    /// Processa uma cópia da memória inteira (testes, e o caminho comum ao Windows).
    pub fn poll_bytes(&mut self, bytes: &[u8]) -> Poll {
        self.read(bytes)
    }

    fn read(&mut self, bytes: &[u8]) -> Poll {
        let sample = match Sample::parse(bytes) {
            Ok(s) => s,
            Err(why) => {
                let mut out = Poll::default();
                match why {
                    NoSample::Unsupported => self.state = SourceState::Unsupported,
                    NoSample::Waiting => {
                        self.mismatch_since = None;
                        self.state = SourceState::Waiting;
                        // Saiu da pista sem carro (monitor, garagem, menu): o resumo do fim da
                        // sessão sai na mesma.
                        out.packets = self.translator.left_track();
                    }
                    NoSample::Mismatch => {
                        let since = *self.mismatch_since.get_or_insert_with(Instant::now);
                        if since.elapsed() >= MISMATCH_LIMIT {
                            self.state = SourceState::Unsupported;
                        } else if self.state == SourceState::Closed {
                            self.state = SourceState::Waiting;
                        }
                    }
                }
                self.stale();
                return out;
            }
        };
        self.mismatch_since = None;
        let times = (
            sample.telem.elapsed_time.to_bits(),
            sample.scoring.current_et.to_bits(),
        );
        if self.last_times == Some(times) {
            // Nada de novo (pausa, ou o jogo ainda não escreveu outra amostra).
            if self.state == SourceState::Closed {
                self.state = SourceState::Waiting;
            }
            self.stale();
            return Poll::default();
        }
        self.last_times = Some(times);
        self.last_fresh = Instant::now();
        let t = sample.telem.elapsed_time;
        let in_realtime_changed = self.translator.in_realtime() != Some(sample.scoring.in_realtime);
        if let Some(prev) = self.last_emitted
            && t >= prev
            && t - prev < MIN_STEP_S
            && !in_realtime_changed
        {
            // Amostra nova, mas cedo demais: fica para a próxima.
            return Poll::default();
        }
        self.last_emitted = Some(t);
        self.state = if sample.scoring.in_realtime {
            SourceState::Live
        } else {
            SourceState::Waiting
        };
        Poll {
            packets: self.translator.frame(&sample),
            identity: Identity::of(&sample),
        }
    }

    fn stale(&mut self) {
        if self.last_fresh.elapsed() >= STALE_LIMIT {
            if self.state == SourceState::Live {
                self.state = SourceState::Waiting;
            }
            // Larga a memória: se o LMU fechou, a próxima leitura vê-o fechado.
            self.map = None;
            self.last_fresh = Instant::now();
        }
    }
}
