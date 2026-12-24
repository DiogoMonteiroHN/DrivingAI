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
/// Pacotes Lap Data a esperar pelo tempo oficial da volta antes de o estimar.
pub const LAP_TIME_WAIT_PACKETS: u32 = 60;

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

/// Volta já terminada à espera de que o jogo mande o tempo oficial.
#[derive(Debug)]
struct Pending {
    number: u8,
    valid: bool,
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
    current_invalid: bool,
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
    /// Categoria do carro (`m_formula` do pacote Session), quando o jogo já a disse.
    formula: Option<u8>,
}

impl F1SessionTracker {
    pub fn new() -> Self {
        Self {
            laps: SessionLaps::new(DEFAULT_MICROSECTORS),
            ..Default::default()
        }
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
        *self = Self::new();
        self.session_uid = uid;
        self.ignored = ignored;
        self.generation = generation;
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
                    valid: !self.current_invalid,
                    pit: self.current_pit,
                    samples: std::mem::take(&mut self.samples),
                    stale_last_ms: self.stale_last_ms,
                    waited: 0,
                    flashbacks: self.current_flashbacks,
                });
                self.current_flashbacks = 0;
                closed |= self.try_close_pending(car.last_lap_time_ms, false);
                self.current_pit = false;
            }
            Some(cur) if lap_num != cur => {
                // Flashback para uma volta anterior: o jogo deitou fora as voltas seguintes.
                self.samples.clear();
                self.current_pit = false;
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
                            Some((p.samples.as_slice(), p.flashbacks, p.pit))
                        }
                        _ => self
                            .laps
                            .laps()
                            .iter()
                            .rev()
                            .find(|l| l.number == lap_num)
                            .map(|l| (l.samples(), l.flashbacks, l.pit)),
                    };
                    let (kept, flashbacks, pit) =
                        back.map_or((Vec::new(), 0, false), |(s, f, p)| {
                            (
                                s.iter()
                                    .take_while(|x| x.distance_m < to)
                                    .copied()
                                    .collect(),
                                f,
                                p,
                            )
                        });
                    self.samples = kept;
                    self.current_pit = pit;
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
        // O jogo mantém a volta inválida até ao fim; depois de um flashback volta a válida.
        self.current_invalid = car.current_lap_invalid;
        self.current_pit |= in_pit;
        self.stale_last_ms = car.last_lap_time_ms;
        self.add_sample(car.lap_distance_m, car.current_lap_time_ms);

        if closed {
            self.laps.laps().last()
        } else {
            None
        }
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
    /// depois de esperar demasiado, usa uma estimativa a partir das amostras.
    fn try_close_pending(&mut self, last_lap_ms: u32, force: bool) -> bool {
        let Some(p) = self.pending.as_mut() else {
            return false;
        };
        let Some(len) = self.track_length_m else {
            self.pending = None;
            return false;
        };
        let last_sample_ms = p.samples.last().map_or(0, |s| s.time_ms);
        let official = last_lap_ms != p.stale_last_ms && last_lap_ms >= last_sample_ms;
        let time_ms = if official {
            last_lap_ms
        } else {
            p.waited += 1;
            if !force && p.waited < LAP_TIME_WAIT_PACKETS {
                return false;
            }
            estimate_lap_ms(&p.samples, len)
        };
        let p = self.pending.take().expect("pendente existe");
        let mut lap = Lap::new(p.number, time_ms, p.valid, len, p.samples);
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
