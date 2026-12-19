//! O agente por dentro: cada pacote do jogo passa por aqui.
//!
//! ```text
//! UDP do F1 25 → leitor → voltas (tracker) → treinador ao vivo → árbitro → rádio
//!                                                    ↘ ecrã ao vivo (20–30 Hz)
//! ```
//! Sem threads nem rede: quem chama (o gravador, a app) decide de onde vêm os pacotes e
//! o relógio, o que deixa testar tudo com sessões gravadas ou simuladas.

use std::sync::Arc;

use drivingai_core::{Lap, Sample};
use drivingai_engineer::{
    Arbiter, Condition, Decision, DriverPrefs, DrivingState, LiveCoach, Message, in_corner,
};
use drivingai_live::{LiveHub, LiveSnapshot, SectorColor};
use drivingai_session::F1SessionTracker;
use drivingai_telemetry_f1::{Packet, parse};

/// Tempo estimado de fala por carácter (ms), até haver a voz verdadeira (passo 7).
const MS_PER_CHAR: u64 = 65;

pub struct Pipeline {
    tracker: F1SessionTracker,
    coach: LiveCoach,
    arbiter: Arbiter,
    prefs: DriverPrefs,
    hub: Arc<LiveHub>,
    radio: String,
    speaking_until_ms: u64,
    publish_every_ms: u64,
    last_publish_ms: Option<u64>,
    said: Vec<String>,
    /// Curvas já comentadas nesta volta (para o resumo do fim da volta não repetir).
    said_corners: Vec<u8>,
}

impl Pipeline {
    pub fn new(hub: Arc<LiveHub>, prefs: DriverPrefs, hz: u32) -> Self {
        Self {
            tracker: F1SessionTracker::new(),
            coach: LiveCoach::new(),
            arbiter: Arbiter::new(),
            prefs,
            hub,
            radio: String::new(),
            speaking_until_ms: 0,
            publish_every_ms: 1000 / u64::from(hz.clamp(5, 60)),
            last_publish_ms: None,
            said: Vec::new(),
            said_corners: Vec::new(),
        }
    }

    pub fn prefs_mut(&mut self) -> &mut DriverPrefs {
        &mut self.prefs
    }

    /// Tudo o que o engenheiro disse (para a transcrição; sem o que um flashback desfez).
    pub fn transcript(&self) -> &[String] {
        &self.said
    }

    pub fn condition(&self) -> Condition {
        self.coach.condition()
    }

    /// Processa um datagrama UDP do jogo. `now_ms` é o relógio de quem chama.
    /// Devolve o que o rádio deve dizer agora (normalmente nada ou uma mensagem).
    pub fn on_datagram(&mut self, data: &[u8], now_ms: u64) -> Vec<Decision> {
        let Ok(packet) = parse(data) else {
            self.tracker.push_datagram(data);
            return Vec::new();
        };
        if let Packet::Session(s) = &packet {
            self.coach
                .set_condition(Condition::from_f1(s.weather, s.track_temperature));
        }
        let closed = self.tracker.push(&packet).cloned();
        if self.tracker.take_flashback().is_some() {
            // O que foi desfeito deixa de existir: nada do que estava para ser dito se diz.
            self.arbiter.clear();
            self.speaking_until_ms = 0;
        }
        if let Some(lap) = closed {
            for call in self.coach.on_lap_closed(&lap, &self.prefs) {
                if !self.said_corners.contains(&call.corner) {
                    self.arbiter
                        .push(Message::from_call(call, now_ms), &self.prefs);
                }
            }
            self.said_corners.clear();
        }
        if matches!(packet, Packet::LapData(_)) {
            let calls = self
                .coach
                .on_progress(self.tracker.current_samples(), &self.prefs);
            for call in calls {
                self.arbiter
                    .push(Message::from_call(call, now_ms), &self.prefs);
            }
        }

        let d = self
            .tracker
            .current_samples()
            .last()
            .map_or(f32::NAN, |s| s.distance_m);
        let speaking = now_ms < self.speaking_until_ms;
        if !speaking && self.speaking_until_ms != 0 {
            self.arbiter.finished_speaking(self.speaking_until_ms);
            self.speaking_until_ms = 0;
        }
        let mut out = Vec::new();
        if let Some(dec) = self.arbiter.poll(
            DrivingState {
                now_ms,
                in_corner: in_corner(self.coach.corners(), d),
                speaking,
            },
            &self.prefs,
        ) {
            let (Decision::Say(m) | Decision::Interrupt(m)) = &dec;
            let text = m.text.clone();
            if let Some(n) = m.key.strip_prefix("corner.").and_then(|n| n.parse().ok()) {
                self.said_corners.push(n);
            }
            self.speaking_until_ms = now_ms + MS_PER_CHAR * text.chars().count() as u64;
            self.said.push(text.clone());
            self.radio = text;
            out.push(dec);
        }
        if self
            .last_publish_ms
            .is_none_or(|t| now_ms >= t + self.publish_every_ms || now_ms < t)
        {
            self.last_publish_ms = Some(now_ms);
            self.hub.publish(&self.snapshot());
        }
        out
    }

    /// O instante atual para o ecrã ao vivo.
    pub fn snapshot(&self) -> LiveSnapshot {
        let samples = self.tracker.current_samples();
        let last = samples.last().copied().unwrap_or_default();
        let laps = self.tracker.laps();
        let reference = self.coach.reference();
        let delta_ms = reference
            .and_then(|r| r.time_at(last.distance_m))
            .map_or(0, |t| (last.time_ms as f32 - t).round() as i32);
        LiveSnapshot {
            lap: laps.laps().last().map_or(1, |l| l.number.wrapping_add(1)),
            lap_time_ms: last.time_ms,
            delta_ms,
            target_ms: reference.map(|r| r.time_ms),
            ideal_ms: laps.ideal_lap_ms().map(|t| t.round() as u32),
            distance_m: last.distance_m,
            track_length_m: self.tracker.track_length_m().unwrap_or(0.0),
            speed_kmh: last.speed_kmh,
            gear: last.gear,
            throttle: last.throttle,
            brake: last.brake,
            microsectors: self.microsector_colors(samples, reference),
            radio: self.radio.clone(),
        }
    }

    /// Cores dos microsetores já completos na volta em curso.
    fn microsector_colors(&self, samples: &[Sample], reference: Option<&Lap>) -> Vec<SectorColor> {
        let laps = self.tracker.laps();
        let n = laps.microsectors();
        let (Some(len), Some(first), Some(last)) = (
            self.tracker.track_length_m(),
            samples.first(),
            samples.last(),
        ) else {
            return Vec::new();
        };
        let best = laps.best_microsectors();
        let mine_ref = reference.and_then(|r| r.microsector_times(n));
        let step = len / n as f32;
        let time_at = |d: f32| -> Option<f32> {
            let i = samples.partition_point(|s| s.distance_m < d);
            let s = samples.get(i)?;
            Some(s.time_ms as f32)
        };
        let mut out = vec![SectorColor::None; n];
        for (k, slot) in out.iter_mut().enumerate() {
            let (a, b) = (step * k as f32, step * (k + 1) as f32);
            if b > last.distance_m || a < first.distance_m - 1.0 {
                continue;
            }
            let t0 = if k == 0 { Some(0.0) } else { time_at(a) };
            let (Some(t0), Some(t1)) = (t0, time_at(b.min(last.distance_m))) else {
                continue;
            };
            let t = t1 - t0;
            *slot = match (&best, &mine_ref) {
                (Some(bm), _) if t <= bm[k].0 => SectorColor::Purple,
                (_, Some(mr)) if t <= mr[k] => SectorColor::Green,
                (None, None) => SectorColor::None,
                _ => SectorColor::Yellow,
            };
        }
        out
    }
}

#[cfg(test)]
mod tests;
