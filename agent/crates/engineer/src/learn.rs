//! Aprender com o uso (passo 3.7, PLANO §4.15): o engenheiro repara no que o piloto corta
//! (carrega no botão para falar enquanto ele fala) e no que pede para repetir, por tema, e
//! **propõe** mudanças em vez de mudar às escondidas: "Cortaste muitas vezes os conselhos de
//! travagem. Queres que deixe de falar disso?", "Pedes muitas vezes para repetir. Queres que
//! fale mais devagar?". O piloto aceita, recusa (não volta a propor) ou esquece tudo.
//!
//! Nunca propõe calar segurança nem limites de pista (temas obrigatórios). Guarda-se no PC,
//! num ficheiro de texto pequeno; as contagens antigas vão perdendo peso (metade a cada
//! [`DECAY_AT`] frases ditas), para valer o uso recente.

use std::collections::BTreeSet;

use crate::prefs::{DriverPrefs, Topic};

/// Frases ditas de um tema antes de se poder propor calá-lo.
pub const MIN_SAID: u32 = 10;
/// Cortes de um tema antes de se poder propor calá-lo…
pub const MIN_CUTS: u32 = 5;
/// … e em pelo menos esta percentagem das frases desse tema.
pub const CUT_PCT: u32 = 30;
/// Pedidos de repetição antes de se poder propor falar mais devagar…
pub const MIN_REPEATS: u32 = 5;
/// … e em pelo menos esta percentagem de todas as frases ditas.
pub const REPEAT_PCT: u32 = 10;
/// Velocidade mínima da voz (%), como em [`DriverPrefs`].
const MIN_RATE: u8 = 80;
/// Quando o total de frases ditas chega aqui, todas as contagens passam a metade.
pub const DECAY_AT: u32 = 2_000;

/// Uma proposta ao piloto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Suggestion {
    /// Deixar de falar deste tema.
    Mute(Topic),
    /// Falar mais devagar (menos 10 %).
    Slower,
}

impl Suggestion {
    /// Identificador estável (janela da app, ficheiro).
    pub fn id(self) -> String {
        match self {
            Suggestion::Mute(t) => format!("calar:{}", t.id()),
            Suggestion::Slower => "devagar".to_string(),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        if id == "devagar" {
            return Some(Suggestion::Slower);
        }
        let t = Topic::from_id(id.strip_prefix("calar:")?)?;
        (!t.mandatory()).then_some(Suggestion::Mute(t))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Counts {
    said: u32,
    cut: u32,
    repeated: u32,
}

/// O que o engenheiro aprendeu com o uso.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsageLog {
    counts: [Counts; Topic::ALL.len()],
    /// Propostas recusadas: não voltam.
    declined: BTreeSet<Suggestion>,
}

fn idx(t: Topic) -> usize {
    Topic::ALL.iter().position(|&x| x == t).unwrap_or(0)
}

impl UsageLog {
    pub fn new() -> Self {
        Self::default()
    }

    fn total_said(&self) -> u32 {
        self.counts
            .iter()
            .map(|c| c.said)
            .fold(0, u32::saturating_add)
    }

    /// Quantas frases deste tema já se disseram.
    pub fn said_count(&self, t: Topic) -> u32 {
        self.counts[idx(t)].said
    }

    /// O engenheiro disse uma frase deste tema.
    pub fn said(&mut self, t: Topic) {
        let c = &mut self.counts[idx(t)];
        c.said = c.said.saturating_add(1);
        if self.total_said() >= DECAY_AT {
            for c in &mut self.counts {
                c.said /= 2;
                c.cut /= 2;
                c.repeated /= 2;
            }
        }
    }

    /// O piloto cortou uma frase deste tema (carregou no botão enquanto ela era dita).
    pub fn cut(&mut self, t: Topic) {
        let c = &mut self.counts[idx(t)];
        // Nunca mais cortes do que frases ditas.
        c.cut = c.cut.saturating_add(1).min(c.said);
    }

    /// O piloto pediu para repetir uma frase deste tema.
    pub fn repeated(&mut self, t: Topic) {
        let c = &mut self.counts[idx(t)];
        c.repeated = c.repeated.saturating_add(1).min(c.said);
    }

    /// O que há a propor agora (nunca temas obrigatórios, nem o que já está feito ou foi
    /// recusado).
    pub fn suggestions(&self, prefs: &DriverPrefs) -> Vec<Suggestion> {
        let mut out = Vec::new();
        for t in Topic::ALL {
            let c = self.counts[idx(t)];
            let s = Suggestion::Mute(t);
            if !t.mandatory()
                && !prefs.is_muted(t)
                && !self.declined.contains(&s)
                && c.said >= MIN_SAID
                && c.cut >= MIN_CUTS
                && c.cut * 100 >= c.said * CUT_PCT
            {
                out.push(s);
            }
        }
        let total = self.total_said();
        let repeats = self
            .counts
            .iter()
            .map(|c| c.repeated)
            .fold(0, u32::saturating_add);
        if prefs.voice_rate_pct > MIN_RATE
            && !self.declined.contains(&Suggestion::Slower)
            && repeats >= MIN_REPEATS
            && u64::from(repeats) * 100 >= u64::from(total) * u64::from(REPEAT_PCT)
        {
            out.push(Suggestion::Slower);
        }
        out
    }

    /// O piloto aceitou: muda as preferências e esquece as contagens desse tema (começa de
    /// novo, se um dia voltar a ligá-lo).
    pub fn accept(&mut self, s: Suggestion, prefs: &mut DriverPrefs) -> bool {
        if !self.suggestions(prefs).contains(&s) {
            return false;
        }
        match s {
            Suggestion::Mute(t) => {
                if !prefs.mute(t) {
                    return false;
                }
                self.counts[idx(t)] = Counts::default();
            }
            Suggestion::Slower => {
                prefs.voice_rate_pct = prefs.voice_rate_pct.saturating_sub(10).max(MIN_RATE);
                for c in &mut self.counts {
                    c.repeated = 0;
                }
            }
        }
        true
    }

    /// O piloto recusou: não volta a propor.
    pub fn decline(&mut self, s: Suggestion) {
        self.declined.insert(s);
    }

    /// Esquecer tudo o que aprendeu (contagens e recusas).
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Texto para o ficheiro no PC: uma linha por tema com contagens, uma por recusa.
    pub fn to_text(&self) -> String {
        let mut o = String::from("v1\n");
        for t in Topic::ALL {
            let c = self.counts[idx(t)];
            if c != Counts::default() {
                o.push_str(&format!("{} {} {} {}\n", t.id(), c.said, c.cut, c.repeated));
            }
        }
        for s in &self.declined {
            o.push_str(&format!("recusada {}\n", s.id()));
        }
        o
    }

    /// Lê o ficheiro; linhas estranhas ficam de fora (um ficheiro estragado nunca parte a
    /// app: no pior caso começa do zero).
    pub fn from_text(text: &str) -> Self {
        let mut log = Self::default();
        if text.len() > 16_384 || text.lines().next() != Some("v1") {
            return log;
        }
        for line in text.lines().skip(1).take(64) {
            let p: Vec<&str> = line.split_whitespace().collect();
            match p.as_slice() {
                ["recusada", id] => {
                    if let Some(s) = Suggestion::from_id(id) {
                        log.declined.insert(s);
                    }
                }
                [id, said, cut, rep] => {
                    let (Some(t), Ok(said), Ok(cut), Ok(rep)) = (
                        Topic::from_id(id),
                        said.parse::<u32>(),
                        cut.parse::<u32>(),
                        rep.parse::<u32>(),
                    ) else {
                        continue;
                    };
                    let said = said.min(DECAY_AT);
                    log.counts[idx(t)] = Counts {
                        said,
                        cut: cut.min(said),
                        repeated: rep.min(said),
                    };
                }
                _ => {}
            }
        }
        log
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn many(log: &mut UsageLog, t: Topic, said: u32, cut: u32) {
        for _ in 0..said {
            log.said(t);
        }
        for _ in 0..cut {
            log.cut(t);
        }
    }

    #[test]
    fn proposes_to_mute_a_topic_the_driver_keeps_cutting() {
        let prefs = DriverPrefs::default();
        let mut log = UsageLog::new();
        many(&mut log, Topic::Braking, 12, 4);
        assert!(
            log.suggestions(&prefs).is_empty(),
            "4 cortes ainda não chegam"
        );
        log.cut(Topic::Braking);
        assert_eq!(log.suggestions(&prefs), [Suggestion::Mute(Topic::Braking)]);
        // Muitas frases e poucos cortes (menos de 30 %): não.
        let mut log = UsageLog::new();
        many(&mut log, Topic::Tyres, 40, 6);
        assert!(log.suggestions(&prefs).is_empty());
    }

    #[test]
    fn never_proposes_to_mute_safety_or_track_limits() {
        let prefs = DriverPrefs::default();
        let mut log = UsageLog::new();
        many(&mut log, Topic::Safety, 20, 20);
        many(&mut log, Topic::TrackLimits, 20, 20);
        assert!(log.suggestions(&prefs).is_empty());
        assert_eq!(Suggestion::from_id("calar:seguranca"), None);
        assert_eq!(Suggestion::from_id("calar:limites-pista"), None);
    }

    #[test]
    fn accept_decline_and_forget() {
        let mut prefs = DriverPrefs::default();
        let mut log = UsageLog::new();
        many(&mut log, Topic::Braking, 10, 5);
        many(&mut log, Topic::Tyres, 10, 5);
        let s = log.suggestions(&prefs);
        assert_eq!(s.len(), 2);
        assert!(log.accept(Suggestion::Mute(Topic::Braking), &mut prefs));
        assert!(prefs.is_muted(Topic::Braking));
        log.decline(Suggestion::Mute(Topic::Tyres));
        assert!(log.suggestions(&prefs).is_empty());
        assert!(
            !log.accept(Suggestion::Mute(Topic::Tyres), &mut prefs),
            "recusada"
        );
        assert!(!prefs.is_muted(Topic::Tyres));
        log.forget();
        assert_eq!(log, UsageLog::new());
    }

    #[test]
    fn proposes_to_speak_slower_when_repeats_are_frequent() {
        let mut prefs = DriverPrefs::default();
        let mut log = UsageLog::new();
        many(&mut log, Topic::Braking, 30, 0);
        for _ in 0..5 {
            log.repeated(Topic::Braking);
        }
        assert_eq!(log.suggestions(&prefs), [Suggestion::Slower]);
        assert!(log.accept(Suggestion::Slower, &mut prefs));
        assert_eq!(prefs.voice_rate_pct, 90);
        assert!(log.suggestions(&prefs).is_empty(), "repetições esquecidas");
        // Já na velocidade mínima: não propõe.
        let mut prefs = DriverPrefs::default();
        prefs.voice_rate_pct = 80;
        for _ in 0..5 {
            log.repeated(Topic::Braking);
        }
        assert!(log.suggestions(&prefs).is_empty());
        assert!(!log.accept(Suggestion::Slower, &mut prefs));
    }

    #[test]
    fn old_use_weighs_less() {
        let prefs = DriverPrefs::default();
        let mut log = UsageLog::new();
        many(&mut log, Topic::Braking, 10, 5);
        assert_eq!(log.suggestions(&prefs).len(), 1);
        // Muito uso depois, sem cortes: a proposta deixa de valer.
        many(&mut log, Topic::Braking, DECAY_AT, 0);
        assert!(log.suggestions(&prefs).is_empty());
        assert!(log.total_said() < DECAY_AT);
    }

    #[test]
    fn file_round_trip_and_broken_files() {
        let mut log = UsageLog::new();
        many(&mut log, Topic::Braking, 12, 5);
        log.repeated(Topic::Gears);
        log.said(Topic::Gears);
        log.repeated(Topic::Gears);
        log.decline(Suggestion::Slower);
        log.decline(Suggestion::Mute(Topic::Tyres));
        let back = UsageLog::from_text(&log.to_text());
        assert_eq!(back, log);
        for mau in [
            "",
            "v2\ntravagem 1 1 1",
            "v1\ntravagem x 1 1\nrecusada calar:seguranca\nlixo",
            "v1\ntravagem 5 99 99",
        ] {
            let l = UsageLog::from_text(mau);
            assert!(l.declined.is_empty(), "{mau}");
            let c = l.counts[idx(Topic::Braking)];
            assert!(c.cut <= c.said && c.repeated <= c.said, "{mau}");
        }
        assert!(UsageLog::from_text(&"v1\n".repeat(10_000)).total_said() == 0);
    }
}
