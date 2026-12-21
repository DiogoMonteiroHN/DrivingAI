//! Diretor desportivo (passo 3.5, parte 3): avisos de limites de pista e penalizações dadas
//! pelo jogo. Lê só os contadores do pacote das voltas do carro do piloto
//! (`m_cornerCuttingWarnings`, `m_penalties`, `m_numUnservedDriveThroughPens`) e diz cada
//! aumento uma vez, com frases já gravadas (`limits.count.N`, `penalty.*`).
//!
//! Só se diz o que está gravado: avisos de 1 a 5 e penalizações de 5 ou 10 segundos ou de
//! passagem pelas boxes. O resto (6.º aviso em diante, outras penalizações) fica calado.

/// Frases (iguais ao catálogo PT-PT, `agent/voice/catalog/pt-PT.yaml`).
pub const LIMITS: [&str; 5] = [
    "Primeiro aviso de limites de pista.",
    "Já tens dois avisos de limites de pista.",
    "Já tens três avisos de limites de pista.",
    "Já tens quatro avisos de limites de pista.",
    "Já tens cinco avisos de limites de pista.",
];
pub const PENALTY_5S: &str = "Penalização de cinco segundos.";
pub const PENALTY_10S: &str = "Penalização de dez segundos.";
pub const DRIVE_THROUGH: &str = "Penalização de passagem pelas boxes.";

/// Todas as frases do diretor desportivo e o pedaço gravado de cada uma.
pub const PHRASES: [(&str, &str); 8] = [
    (LIMITS[0], "limits.count.1"),
    (LIMITS[1], "limits.count.2"),
    (LIMITS[2], "limits.count.3"),
    (LIMITS[3], "limits.count.4"),
    (LIMITS[4], "limits.count.5"),
    (PENALTY_5S, "penalty.5s"),
    (PENALTY_10S, "penalty.10s"),
    (DRIVE_THROUGH, "penalty.drive_through"),
];

/// Os contadores do piloto num pacote das voltas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counters {
    /// Avisos de limites de pista (cortar curvas).
    pub track_limits: u8,
    /// Segundos de penalização acumulados.
    pub penalties_s: u8,
    /// Passagens pelas boxes por cumprir.
    pub drive_throughs: u8,
}

/// O que o diretor desportivo tem a dizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StewardCall {
    TrackLimits(&'static str),
    Penalty(&'static str),
}

#[derive(Debug, Default)]
pub struct Steward {
    last: Option<Counters>,
}

impl Steward {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sessão nova ou flashback: o próximo pacote é a nova base (não se diz nada).
    pub fn reset(&mut self) {
        self.last = None;
    }

    pub fn on_lap_data(&mut self, now: Counters) -> Vec<StewardCall> {
        let mut out = Vec::new();
        let Some(before) = self.last.replace(now) else {
            // Primeiro pacote (app aberta a meio da sessão): não diz o que já vinha de trás.
            return out;
        };
        // Saltos que o jogo não dá num pacote (pacote estragado) não se dizem.
        if now.track_limits > before.track_limits
            && now.track_limits - before.track_limits <= 2
            && let Some(t) = LIMITS.get(usize::from(now.track_limits).wrapping_sub(1))
        {
            out.push(StewardCall::TrackLimits(t));
        }
        if now.penalties_s > before.penalties_s {
            match now.penalties_s - before.penalties_s {
                5 => out.push(StewardCall::Penalty(PENALTY_5S)),
                10 => out.push(StewardCall::Penalty(PENALTY_10S)),
                _ => {}
            }
        }
        if now.drive_throughs == before.drive_throughs.saturating_add(1) {
            out.push(StewardCall::Penalty(DRIVE_THROUGH));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(track_limits: u8, penalties_s: u8, drive_throughs: u8) -> Counters {
        Counters {
            track_limits,
            penalties_s,
            drive_throughs,
        }
    }

    #[test]
    fn each_increase_is_said_once() {
        let mut s = Steward::new();
        assert!(
            s.on_lap_data(c(2, 5, 0)).is_empty(),
            "o que vinha de trás não se diz"
        );
        assert!(s.on_lap_data(c(2, 5, 0)).is_empty());
        assert_eq!(
            s.on_lap_data(c(3, 5, 0)),
            [StewardCall::TrackLimits(LIMITS[2])]
        );
        assert_eq!(
            s.on_lap_data(c(3, 10, 1)),
            [
                StewardCall::Penalty(PENALTY_5S),
                StewardCall::Penalty(DRIVE_THROUGH)
            ]
        );
        assert_eq!(
            s.on_lap_data(c(3, 20, 1)),
            [StewardCall::Penalty(PENALTY_10S)]
        );
        // Sem frase gravada: calado.
        assert!(s.on_lap_data(c(6, 23, 1)).is_empty());
        // Contadores a descer (penalização cumprida, flashback): nada.
        assert!(s.on_lap_data(c(6, 0, 0)).is_empty());
        s.reset();
        assert!(s.on_lap_data(c(0, 0, 0)).is_empty());
        assert_eq!(
            s.on_lap_data(c(1, 0, 0)),
            [StewardCall::TrackLimits(LIMITS[0])]
        );
        // Um salto impossível (pacote estragado) não rebenta nem se diz.
        assert!(s.on_lap_data(c(255, 255, 255)).is_empty());
        assert!(s.on_lap_data(c(1, 0, 0)).is_empty());
        assert!(
            s.on_lap_data(c(4, 0, 0)).is_empty(),
            "de 1 para 4 de uma vez"
        );
    }

    #[test]
    fn every_steward_phrase_is_in_the_pt_pt_catalog() {
        let cat = include_str!("../../../voice/catalog/pt-PT.yaml");
        for (text, id) in PHRASES {
            let line = format!("{{id: {id}, tipo: fim, texto: \"{text}\"}}");
            assert!(cat.contains(&line), "{line}");
            assert_eq!(crate::speech::pieces(text).unwrap(), [id]);
        }
    }
}
