//! Liga a telemetria do F1 25 ao modelo de voltas.
//!
//! O tracker segue o carro do jogador: junta a última telemetria (velocidade, pedais,
//! mudança) à distância e ao tempo de volta de cada pacote Lap Data, e fecha a volta quando
//! o número de volta aumenta. Lida com flashbacks (distância que volta atrás), valores
//! inválidos e limites de memória.

use drivingai_core::{DEFAULT_MICROSECTORS, Lap, Sample, SessionLaps};
use drivingai_telemetry_f1::{CarTelemetry, Event, LapData, Packet, parse};

/// Máximo de amostras por volta. Só se guarda uma amostra quando o carro avança pelo menos
/// [`MIN_STEP_M`], por isso uma volta normal fica muito abaixo disto.
pub const MAX_SAMPLES_PER_LAP: usize = 20_000;
/// Avanço mínimo (m) entre amostras: parado nas boxes não gasta memória.
pub const MIN_STEP_M: f32 = 0.1;
/// Até esta distância (m) da meta, uma volta anulada conta como "já começou anulada": a falta
/// foi no fim da volta anterior ou à saída da última curva, e alguns jogos só o dizem até 1 s
/// depois da meta (no LMU, contado desde a pontuação, que chega até 0,2 s depois: 107 m a
/// 320 km/h).
pub const INVALID_START_M: f32 = 120.0;
/// Distância máxima (m) entre dois pacotes para se saber onde a volta foi anulada: com mais do
/// que isto (pacotes perdidos) não se diz um sítio.
pub const INVALID_MAX_GAP_M: f32 = 50.0;
/// Pacotes Lap Data a esperar pelo tempo oficial da volta antes de o estimar.
pub const LAP_TIME_WAIT_PACKETS: u32 = 60;
/// Diferença máxima (ms) entre a estimativa e a "última volta" do jogo para, acabada a espera, se
/// aceitar que a volta fez exatamente o tempo da anterior.
pub const SAME_TIME_MAX_DIFF_MS: u32 = 100;

/// O jogo voltou atrás (flashback). Tudo o que aconteceu depois deste ponto deixa de
/// existir: as outras partes (rádio, transcrição, clips, ecrã ao vivo) devem apagá-lo, para
/// a sessão ficar como se tivesse sido feita sem flashback.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flashback {
    /// Volta para onde o jogo voltou.
    pub lap: u8,
    /// Distância na volta (m) para onde voltou.
    pub distance_m: f32,
    /// Tempo de volta (ms) nesse ponto.
    pub lap_time_ms: u32,
}

/// A volta em curso foi anulada pelo jogo? E onde?
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Invalidation {
    /// Válida no último pacote.
    #[default]
    No,
    /// Passou a anulada aqui (m desde a meta); 0 = já começou anulada.
    At(f32),
    /// Anulada, mas não se viu onde.
    Unknown,
}

impl Invalidation {
    /// Depois de um flashback para `to` metros: um sítio que ficou "no futuro" já não vale. O
    /// pacote seguinte diz se a volta continua anulada.
    fn rewound_to(self, to: f32) -> Self {
        match self {
            Self::At(m) if m <= to => self,
            _ => Self::Unknown,
        }
    }

    /// O sítio, se se sabe. Numa volta de saída das boxes, "já começou anulada" não é uma
    /// falta: não se diz.
    fn place(self, pit: bool) -> Option<f32> {
        match self {
            Self::At(m) if !(pit && m == 0.0) => Some(m),
            _ => None,
        }
    }
}

/// Volta já terminada à espera de que o jogo mande o tempo oficial.
#[derive(Debug)]
struct Pending {
    number: u8,
    invalidation: Invalidation,
    pit: bool,
    samples: Vec<Sample>,
    /// Valor de "última volta" que o jogo mandava durante esta volta (desatualizado).
    stale_last_ms: u32,
    waited: u32,
    flashbacks: u16,
}

#[derive(Debug, Default)]
pub struct F1SessionTracker {
    session_uid: Option<u64>,
    track_length_m: Option<f32>,
    current_lap: Option<u8>,
    invalidation: Invalidation,
    /// Distância (m) do pacote anterior desta volta (`None` no primeiro).
    seen_m: Option<f32>,
    current_pit: bool,
    /// "Última volta" que o jogo manda durante a volta atual (é a volta anterior).
    stale_last_ms: u32,
    samples: Vec<Sample>,
    pending: Option<Pending>,
    last_telemetry: Option<CarTelemetry>,
    laps: SessionLaps,
    ignored: u64,
    /// Flashbacks na volta atual (só para regras de competição; nunca se mostra).
    current_flashbacks: u16,
    /// Último flashback ainda não lido pelas outras partes.
    flashback: Option<Flashback>,
    /// Muda a cada sessão nova (outra pista, reinício): quem usa o tracker esquece tudo.
    generation: u32,
    /// As voltas da sessão que acabou de ser esquecida, até alguém as ler.
    previous: Option<SessionLaps>,
    /// Categoria do carro (`m_formula` do pacote Session), quando o jogo já a disse.
    formula: Option<u8>,
    /// Ver [`Self::set_prompt_lap_times`].
    prompt_lap_times: bool,
}

impl F1SessionTracker {
    pub fn new() -> Self {
        Self {
            laps: SessionLaps::new(DEFAULT_MICROSECTORS),
            ..Default::default()
        }
    }

    /// O jogo manda o tempo oficial logo depois da meta (o F1 25). Se ao fim da espera o valor
    /// ainda for o da volta anterior, e a estimativa o confirmar, a volta fez o mesmo tempo ao
    /// milésimo. Nos outros jogos não se sabe quanto demora: podia ser só o tempo antigo.
    pub fn set_prompt_lap_times(&mut self, prompt: bool) {
        self.prompt_lap_times = prompt;
    }

    pub fn laps(&self) -> &SessionLaps {
        &self.laps
    }

    pub fn track_length_m(&self) -> Option<f32> {
        self.track_length_m
    }

    /// Volta em curso, como o jogo a numera (também quando o agente arranca a meio).
    pub fn current_lap(&self) -> Option<u8> {
        self.current_lap
    }

    /// Número da sessão desde o arranque: muda quando começa uma sessão nova (outra pista,
    /// "reiniciar sessão"), para as outras partes esquecerem o que era da anterior.
    pub fn session_generation(&self) -> u32 {
        self.generation
    }

    /// As voltas da sessão anterior, uma vez: quem ainda tinha contas a fazer com elas (as
    /// medidas por curva) lê-as quando vê a geração mudar.
    pub fn take_previous_laps(&mut self) -> Option<SessionLaps> {
        self.previous.take()
    }

    /// Categoria do carro nesta sessão (`m_formula`: F1 2026, F2…). `None` enquanto o jogo não
    /// a disser. Se mudar, é outra sessão: os tempos de dois carros nunca se comparam.
    pub fn formula(&self) -> Option<u8> {
        self.formula
    }

    /// Devolve (e esquece) o último flashback, para o rádio, a transcrição, os clips e o ecrã
    /// ao vivo apagarem o que ficou "no futuro".
    pub fn take_flashback(&mut self) -> Option<Flashback> {
        self.flashback.take()
    }

    /// Amostras da volta em curso (para o treinador ao vivo e o ecrã).
    pub fn current_samples(&self) -> &[Sample] {
        &self.samples
    }

    /// Pacotes ignorados (malformados ou de outro formato).
    pub fn ignored(&self) -> u64 {
        self.ignored
    }

    /// Lê um datagrama UDP. Devolve a volta acabada de fechar, se houver.
    pub fn push_datagram(&mut self, datagram: &[u8]) -> Option<&Lap> {
        match parse(datagram) {
            Ok(p) => self.push(&p),
            Err(_) => {
                self.ignored += 1;
                None
            }
        }
    }

    /// Processa um pacote já lido. Devolve a volta acabada de fechar, se houver.
    pub fn push(&mut self, packet: &Packet) -> Option<&Lap> {
        match packet {
            Packet::Session(s) => {
                self.check_session(s.header.session_uid);
                self.check_formula(s.header.session_uid, s.formula);
                if s.track_length_m > 0 {
                    self.track_length_m = Some(f32::from(s.track_length_m));
                }
                None
            }
            Packet::CarTelemetry(t) => {
                self.check_session(t.header.session_uid);
                if let Some(i) = t.header.player_index() {
                    self.last_telemetry = Some(t.cars[i]);
                }
                None
            }
            Packet::Event(e) => {
                self.check_session(e.header.session_uid);
                if let Event::SessionStarted = e.event {
                    self.reset();
                }
                None
            }
            Packet::LapData(l) => {
                self.check_session(l.header.session_uid);
                let i = l.header.player_index()?;
                let car = l.cars[i];
                self.on_lap_data(&car)
            }
            _ => None,
        }
    }

    fn check_session(&mut self, uid: u64) {
        // UID 0 não é uma sessão: alguns pacotes (ex.: botões antes da corrida, bug do F1
        // 25) vêm com campos do cabeçalho a 0. Não podem apagar a sessão em curso.
        if uid == 0 {
            return;
        }
        if self.session_uid != Some(uid) {
            if self.session_uid.is_some() {
                self.reset();
            }
            self.session_uid = Some(uid);
        }
    }

    /// Outra categoria com o mesmo id de sessão: começa uma sessão nova. Com o id a 0 os
    /// campos do pacote podem vir a 0 (bug do F1 25): não dizem a categoria.
    fn check_formula(&mut self, uid: u64, formula: u8) {
        if uid == 0 {
            return;
        }
        if self.formula.is_some_and(|f| f != formula) {
            self.reset();
        }
        self.formula = Some(formula);
    }

    /// Nova sessão: esquece tudo, incluindo a pista e a última telemetria.
    fn reset(&mut self) {
        let uid = self.session_uid;
        let ignored = self.ignored;
        let generation = self.generation.wrapping_add(1);
        let prompt_lap_times = self.prompt_lap_times;
        // Dois reinícios seguidos: ficam as da última sessão que teve voltas.
        let previous = if self.laps.laps().is_empty() {
            self.previous.take()
        } else {
            Some(std::mem::take(&mut self.laps))
        };
        *self = Self::new();
        self.previous = previous;
        self.session_uid = uid;
        self.ignored = ignored;
        self.generation = generation;
        self.prompt_lap_times = prompt_lap_times;
    }

    fn on_lap_data(&mut self, car: &LapData) -> Option<&Lap> {
        let lap_num = car.current_lap_num;
        let in_pit = car.pit_status != 0
            || car.pit_lane_timer_active
            || matches!(car.driver_status, 0 | 2 | 3);
        let mut closed = self.try_close_pending(car.last_lap_time_ms, false);

        match self.current_lap {
            Some(cur) if lap_num == cur.wrapping_add(1) => {
                // Se ainda havia uma volta à espera, fecha-a já com uma estimativa.
                closed |= self.try_close_pending(car.last_lap_time_ms, true);
                self.pending = Some(Pending {
                    number: cur,
                    invalidation: std::mem::take(&mut self.invalidation),
                    pit: self.current_pit,
                    samples: std::mem::take(&mut self.samples),
                    stale_last_ms: self.stale_last_ms,
                    waited: 0,
                    flashbacks: self.current_flashbacks,
                });
                self.current_flashbacks = 0;
                closed |= self.try_close_pending(car.last_lap_time_ms, false);
                self.current_pit = false;
                self.seen_m = None;
            }
            Some(cur) if lap_num != cur => {
                // Flashback para uma volta anterior: o jogo deitou fora as voltas seguintes.
                self.samples.clear();
                self.current_pit = false;
                // Um salto (pacotes perdidos, ou o contador do jogo voltou atrás): não se viu
                // esta volta começar. Se já vier anulada, não se sabe onde foi.
                self.invalidation = Invalidation::Unknown;
                self.seen_m = None;
                if lap_num.wrapping_sub(cur) > 128 {
                    let to = car.lap_distance_m.max(0.0);
                    self.flashback = Some(Flashback {
                        lap: lap_num,
                        distance_m: to,
                        lap_time_ms: car.current_lap_time_ms,
                    });
                    // A volta para onde se voltou continua: recupera o que já tinha até ao
                    // ponto do flashback (e os flashbacks dela), em vez de começar do nada.
                    let back = match &self.pending {
                        Some(p) if p.number == lap_num => {
                            Some((p.samples.as_slice(), p.flashbacks, p.pit, p.invalidation))
                        }
                        _ => self
                            .laps
                            .laps()
                            .iter()
                            .rev()
                            .find(|l| l.number == lap_num)
                            .map(|l| {
                                let inv = l
                                    .invalidated_m
                                    .map_or(Invalidation::Unknown, Invalidation::At);
                                (l.samples(), l.flashbacks, l.pit, inv)
                            }),
                    };
                    let (kept, flashbacks, pit, invalidation) = back.map_or(
                        (Vec::new(), 0, false, Invalidation::Unknown),
                        |(s, f, p, inv)| {
                            (
                                s.iter()
                                    .take_while(|x| x.distance_m < to)
                                    .copied()
                                    .collect(),
                                f,
                                p,
                                inv.rewound_to(to),
                            )
                        },
                    );
                    self.samples = kept;
                    self.current_pit = pit;
                    self.invalidation = invalidation;
                    self.current_flashbacks = flashbacks.saturating_add(1);
                    self.laps.truncate_from(lap_num);
                    if self
                        .pending
                        .as_ref()
                        .is_some_and(|p| p.number.wrapping_sub(lap_num) < 100)
                    {
                        self.pending = None;
                    }
                }
            }
            _ => {}
        }
        self.current_lap = Some(lap_num);
        self.current_pit |= in_pit;
        self.stale_last_ms = car.last_lap_time_ms;
        self.add_sample(car.lap_distance_m, car.current_lap_time_ms);
        self.track_invalidation(car.current_lap_invalid, car.lap_distance_m);

        if closed {
            self.laps.laps().last()
        } else {
            None
        }
    }

    /// Guarda onde a volta passou de válida a anulada. O jogo mantém-na anulada até ao fim;
    /// depois de um flashback volta a válida. Corre depois de [`Self::add_sample`].
    fn track_invalidation(&mut self, invalid: bool, distance: f32) {
        // Nunca antes da última amostra: no fim da volta a distância pode já ser a da volta
        // seguinte (ou -1, "não se sabe"). Antes da meta conta como 0.
        let last = self.samples.last().map_or(0.0, |s| s.distance_m);
        let d = if distance.is_finite() {
            last.max(distance)
        } else {
            last
        };
        self.invalidation = match (invalid, self.invalidation) {
            (false, _) => Invalidation::No,
            (true, Invalidation::No) if d <= INVALID_START_M => Invalidation::At(0.0),
            (true, Invalidation::No) if self.seen_m.is_some_and(|p| d - p <= INVALID_MAX_GAP_M) => {
                Invalidation::At(d)
            }
            (true, Invalidation::No) => Invalidation::Unknown,
            (true, known) => known,
        };
        self.seen_m = Some(d);
    }

    fn add_sample(&mut self, distance: f32, lap_time_ms: u32) {
        if !distance.is_finite() || distance < 0.0 {
            return;
        }
        if let Some(last) = self.samples.last() {
            if distance < last.distance_m {
                // Distância para trás com o relógio também para trás = flashback: descarta o
                // que ficou "no futuro". Sem o relógio para trás é ruído ou a passagem da
                // linha antes de mudar o número da volta: ignora.
                if lap_time_ms < last.time_ms {
                    let keep = self.samples.partition_point(|s| s.distance_m < distance);
                    self.samples.truncate(keep);
                    self.invalidation = self.invalidation.rewound_to(distance);
                    self.seen_m = None;
                    self.current_flashbacks = self.current_flashbacks.saturating_add(1);
                    self.flashback = Some(Flashback {
                        lap: self.current_lap.unwrap_or(0),
                        distance_m: distance,
                        lap_time_ms,
                    });
                } else {
                    return;
                }
            } else if distance < last.distance_m + MIN_STEP_M {
                return;
            }
        }
        if self.samples.len() >= MAX_SAMPLES_PER_LAP {
            return;
        }
        let t = self.last_telemetry.unwrap_or_default();
        self.samples.push(Sample {
            distance_m: distance,
            time_ms: lap_time_ms,
            speed_kmh: f32::from(t.speed_kmh),
            throttle: finite01(t.throttle),
            brake: finite01(t.brake),
            steer: if t.steer.is_finite() {
                t.steer.clamp(-1.0, 1.0)
            } else {
                0.0
            },
            gear: t.gear,
        });
    }

    /// Fecha a volta pendente quando o jogo já mandou o tempo oficial dela. Com `force`, ou
    /// depois de esperar demasiado, usa uma estimativa a partir das amostras (ou o tempo da volta
    /// anterior, se foi o mesmo: ver [`Self::set_prompt_lap_times`]).
    fn try_close_pending(&mut self, last_lap_ms: u32, force: bool) -> bool {
        let Some(p) = self.pending.as_mut() else {
            return false;
        };
        let Some(len) = self.track_length_m else {
            self.pending = None;
            return false;
        };
        let last_sample_ms = p.samples.last().map_or(0, |s| s.time_ms);
        let possible = last_lap_ms >= last_sample_ms;
        let (time_ms, official) = if possible && last_lap_ms != p.stale_last_ms {
            (last_lap_ms, true)
        } else {
            p.waited += 1;
            let waited_enough = p.waited >= LAP_TIME_WAIT_PACKETS;
            if !force && !waited_enough {
                return false;
            }
            let estimate = estimate_lap_ms(&p.samples, len);
            if self.prompt_lap_times
                && waited_enough
                && possible
                && last_lap_ms.abs_diff(estimate) <= SAME_TIME_MAX_DIFF_MS
            {
                (last_lap_ms, true)
            } else {
                (estimate, false)
            }
        };
        let p = self.pending.take().expect("pendente existe");
        let valid = p.invalidation == Invalidation::No;
        let mut lap = Lap::new(p.number, time_ms, valid, len, p.samples);
        lap.invalidated_m = p.invalidation.place(p.pit);
        lap.pit = p.pit;
        lap.flashbacks = p.flashbacks;
        lap.time_estimated = !official;
        self.laps.push(lap);
        true
    }
}

/// Tempo da volta estimado: última amostra + o que falta até à meta à última velocidade.
fn estimate_lap_ms(samples: &[Sample], len: f32) -> u32 {
    let Some(last) = samples.last() else {
        return 0;
    };
    let v = (last.speed_kmh / 3.6).max(1.0);
    let rest_ms = ((len - last.distance_m).max(0.0) / v * 1000.0).min(60_000.0);
    last.time_ms.saturating_add(rest_ms as u32)
}

fn finite01(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
