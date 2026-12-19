//! Liga a telemetria do F1 25 ao modelo de voltas.
//!
//! O tracker segue o carro do jogador: junta a última telemetria (velocidade, pedais,
//! mudança) à distância e ao tempo de volta de cada pacote Lap Data, e fecha a volta quando
//! o número de volta aumenta. Lida com flashbacks (distância que volta atrás), valores
//! inválidos e limites de memória.

use drivingai_core::{DEFAULT_MICROSECTORS, Lap, Sample, SessionLaps};
use drivingai_telemetry_f1::{CarTelemetry, Event, Packet, parse};

/// Máximo de amostras por volta (60 Hz × ~5 min).
pub const MAX_SAMPLES_PER_LAP: usize = 20_000;

#[derive(Debug, Default)]
pub struct F1SessionTracker {
    session_uid: Option<u64>,
    track_length_m: Option<f32>,
    current_lap: Option<u8>,
    current_invalid: bool,
    samples: Vec<Sample>,
    last_telemetry: Option<CarTelemetry>,
    laps: SessionLaps,
    ignored: u64,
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
                if let Event::SessionStarted = e.event {
                    self.reset();
                }
                None
            }
            Packet::LapData(l) => {
                self.check_session(l.header.session_uid);
                let i = l.header.player_index()?;
                let car = l.cars[i];
                self.on_lap_data(
                    car.current_lap_num,
                    car.lap_distance_m,
                    car.current_lap_time_ms,
                    car.current_lap_invalid,
                    car.last_lap_time_ms,
                )
            }
            _ => None,
        }
    }

    fn check_session(&mut self, uid: u64) {
        if self.session_uid != Some(uid) {
            if self.session_uid.is_some() {
                self.reset();
            }
            self.session_uid = Some(uid);
        }
    }

    fn reset(&mut self) {
        self.current_lap = None;
        self.current_invalid = false;
        self.samples.clear();
        self.laps = SessionLaps::new(DEFAULT_MICROSECTORS);
    }

    fn on_lap_data(
        &mut self,
        lap_num: u8,
        distance: f32,
        lap_time_ms: u32,
        invalid: bool,
        last_lap_ms: u32,
    ) -> Option<&Lap> {
        let mut closed = false;
        match self.current_lap {
            Some(cur) if lap_num == cur.wrapping_add(1) => {
                if let Some(len) = self.track_length_m {
                    let lap = Lap::new(
                        cur,
                        last_lap_ms,
                        !self.current_invalid,
                        len,
                        std::mem::take(&mut self.samples),
                    );
                    self.laps.push(lap);
                    closed = true;
                }
                self.samples.clear();
                self.current_invalid = false;
            }
            Some(cur) if lap_num != cur => {
                // Salto inesperado (reinício, flashback entre voltas): começa de novo.
                self.samples.clear();
                self.current_invalid = false;
            }
            _ => {}
        }
        self.current_lap = Some(lap_num);
        self.current_invalid |= invalid;

        if distance.is_finite() && distance >= 0.0 {
            // Flashback dentro da volta: descarta o que ficou "no futuro".
            if let Some(last) = self.samples.last()
                && distance + 1.0 < last.distance_m
            {
                let keep = self.samples.partition_point(|s| s.distance_m < distance);
                self.samples.truncate(keep);
            }
            if self.samples.len() < MAX_SAMPLES_PER_LAP {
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
        }
        if closed {
            self.laps.laps().last()
        } else {
            None
        }
    }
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
