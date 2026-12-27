//! O orçamento de voz em corrida: quantas frases por volta, contando todos os temas juntos, no
//! nível de conversa que o piloto escolheu ([`Detail`]).
//!
//! Não contam (e nunca se calam por causa dele): a segurança, as regras, o que é importante para a
//! corrida ([`Priority::High`]: penalização, chuva, asa partida) e as respostas ao piloto. A última
//! vaga da volta fica para conselhos: o que pode esperar ([`Priority::Low`]) não a gasta, nem tira
//! o lugar a um conselho do mesmo tema (a leitura do combustível não cala "Pneus gastos"). Uma frase
//! cortada a meio e dita outra vez conta uma vez; a que o piloto corta ao carregar no botão conta como
//! ouvida. "Janela de paragem aberta." diz-se uma vez por corrida, "Volta de saída, aquece os pneus." uma
//! vez por paragem ([`Message::off_budget`]), e também não contam: não podem ficar para a volta seguinte.

use crate::arbiter::{Message, Priority};
use crate::prefs::{Detail, DriverPrefs, Topic};

/// Os temas do orçamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Corner,
    Energy,
    TyresFuel,
    Gaps,
    Other,
}

impl Theme {
    pub fn of(t: Topic) -> Self {
        match t {
            Topic::Braking | Topic::CornerSpeed | Topic::Throttle | Topic::Gears => Theme::Corner,
            Topic::Energy => Theme::Energy,
            Topic::Tyres | Topic::Fuel => Theme::TyresFuel,
            Topic::Gaps => Theme::Gaps,
            Topic::Fatigue | Topic::Safety | Topic::TrackLimits => Theme::Other,
        }
    }
}

/// Frases por volta: o total e, pela ordem de [`Theme`], as de cada tema.
fn limits(detail: Detail) -> (u8, [u8; 5]) {
    match detail {
        Detail::Minimal => (1, [1, 1, 1, 0, 0]),
        Detail::Normal => (3, [2, 1, 1, 1, 1]),
        Detail::Full => (5, [3, 1, 2, 1, 1]),
    }
}

/// Frases deste tema por volta, neste nível de conversa.
pub fn limit(detail: Detail, theme: Theme) -> u8 {
    limits(detail).1[theme as usize]
}

/// No princípio da volta, quanto tempo (ms) uma dica de curva deixa vago o último lugar: é na meta que
/// se sabe do combustível e dos pneus, e quem chega primeiro não é o mais importante.
pub const LINE_MS: u64 = 1_000;

/// O que já se disse na volta em curso.
#[derive(Debug, Clone, Default)]
pub struct Budget {
    lap: u8,
    /// Frases ditas, pela ordem de [`Theme`], e quantas delas podiam esperar.
    said: [u8; 5],
    low: [u8; 5],
    /// Quando começou (ms), pela primeira decisão da volta.
    since_ms: Option<u64>,
}

impl Budget {
    /// O piloto vai na volta `n`: se é outra, recomeça-se a contar (também depois de um flashback
    /// para a volta anterior).
    pub fn on_lap(&mut self, n: u8) {
        if n != self.lap {
            *self = Self {
                lap: n,
                ..Self::default()
            };
        }
    }

    /// Está-se a decidir o que dizer (ms).
    pub(crate) fn at(&mut self, now_ms: u64) {
        self.since_ms.get_or_insert(now_ms);
    }

    /// Esta dica de curva ia gastar o último lugar da volta, que ainda agora começou: espera
    /// ([`LINE_MS`]).
    pub(crate) fn waits(&self, m: &Message, prefs: &DriverPrefs, now_ms: u64) -> bool {
        !exempt(m)
            && !m.is_repeat()
            && Theme::of(m.topic) == Theme::Corner
            && self.total().saturating_add(1) >= limits(prefs.detail).0
            && self
                .since_ms
                .is_some_and(|t| (t..t.saturating_add(LINE_MS)).contains(&now_ms))
    }

    /// Frases ditas nesta volta.
    fn total(&self) -> u8 {
        self.said.iter().fold(0u8, |a, &n| a.saturating_add(n))
    }

    /// Ainda há lugar para esta frase nesta volta?
    pub fn allows(&self, m: &Message, prefs: &DriverPrefs) -> bool {
        // A que se cortou a meio já contou.
        if exempt(m) || m.is_repeat() {
            return true;
        }
        let (total, themes) = limits(prefs.detail);
        let theme = Theme::of(m.topic) as usize;
        let (last, counted) = if m.priority == Priority::Low {
            (1, self.said[theme])
        } else {
            (0, self.said[theme].saturating_sub(self.low[theme]))
        };
        self.total().saturating_add(last) < total && counted < themes[theme]
    }

    /// Esta frase começou a ser dita.
    pub fn heard(&mut self, m: &Message) {
        if !exempt(m) && !m.is_repeat() {
            let theme = Theme::of(m.topic) as usize;
            self.said[theme] = self.said[theme].saturating_add(1);
            if m.priority == Priority::Low {
                self.low[theme] = self.low[theme].saturating_add(1);
            }
        }
    }
}

/// Fora do orçamento: segurança, regras, o que é importante para a corrida, as respostas e o que só serve
/// nesta volta.
fn exempt(m: &Message) -> bool {
    m.priority <= Priority::High || m.topic.mandatory() || m.is_reply() || m.off_budget
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(topic: Topic, p: Priority) -> Message {
        Message::new("k", topic, p, "uma frase", 0, 10_000)
    }

    /// Tenta dizer estas mensagens por ordem, na mesma volta; devolve quais passaram.
    fn ditas(b: &mut Budget, prefs: &DriverPrefs, msgs: &[Message]) -> Vec<usize> {
        let mut out = Vec::new();
        for (i, m) in msgs.iter().enumerate() {
            if b.allows(m, prefs) {
                b.heard(m);
                out.push(i);
            }
        }
        out
    }

    fn com(detail: Detail) -> DriverPrefs {
        let mut p = DriverPrefs::default();
        p.detail = detail;
        p
    }

    #[test]
    fn three_phrases_a_lap_at_the_normal_level() {
        use Priority::Normal;
        let msgs = [
            m(Topic::Braking, Normal),
            m(Topic::Throttle, Normal),
            m(Topic::Gears, Normal), // terceira de curva: só duas
            m(Topic::Energy, Normal),
            m(Topic::Energy, Normal),
            m(Topic::Tyres, Normal), // a quarta
            m(Topic::Gaps, Normal),
        ];
        let mut b = Budget::default();
        b.on_lap(4);
        assert_eq!(ditas(&mut b, &com(Detail::Normal), &msgs), [0, 1, 3]);
        // A mesma volta não recomeça a contar; a seguinte sim.
        b.on_lap(4);
        assert!(!b.allows(&msgs[5], &com(Detail::Normal)));
        b.on_lap(5);
        assert_eq!(ditas(&mut b, &com(Detail::Normal), &msgs), [0, 1, 3]);
        // Só o essencial: uma. Mais detalhe: cinco, três delas de curva.
        b.on_lap(6);
        assert_eq!(ditas(&mut b, &com(Detail::Minimal), &msgs), [0]);
        b.on_lap(7);
        assert_eq!(ditas(&mut b, &com(Detail::Full), &msgs), [0, 1, 2, 3, 5]);
    }

    #[test]
    fn each_theme_has_its_own_limit() {
        for (topic, limites) in [
            (Topic::CornerSpeed, [1, 2, 3]),
            (Topic::Energy, [1, 1, 1]),
            (Topic::Tyres, [1, 1, 2]),
            (Topic::Fuel, [1, 1, 2]),
            (Topic::Gaps, [0, 1, 1]),
            (Topic::Fatigue, [0, 1, 1]),
        ] {
            for (detail, n) in [Detail::Minimal, Detail::Normal, Detail::Full]
                .into_iter()
                .zip(limites)
            {
                let msgs = vec![m(topic, Priority::Normal); 8];
                let ditas = ditas(&mut Budget::default(), &com(detail), &msgs);
                assert_eq!(ditas.len(), n, "{topic:?} {detail:?}");
            }
        }
    }

    #[test]
    fn what_can_wait_never_takes_the_last_place() {
        let (dica, gaps) = (
            m(Topic::Braking, Priority::Normal),
            m(Topic::Gaps, Priority::Low),
        );
        let p = com(Detail::Normal);
        let mut b = Budget::default();
        b.heard(&dica);
        assert!(b.allows(&gaps, &p));
        b.heard(&dica);
        assert!(!b.allows(&gaps, &p), "a última é para um conselho");
        assert!(b.allows(&m(Topic::Energy, Priority::Normal), &p));
        // Só o essencial: a única frase da volta nunca é uma informação.
        let fuel = m(Topic::Fuel, Priority::Low);
        assert!(!Budget::default().allows(&fuel, &com(Detail::Minimal)));
    }

    #[test]
    fn what_can_wait_does_not_silence_advice_on_the_same_theme() {
        let p = com(Detail::Normal);
        let (leitura, janela) = (
            m(Topic::Fuel, Priority::Low),
            m(Topic::Tyres, Priority::Normal),
        );
        let mut b = Budget::default();
        assert_eq!(
            ditas(
                &mut b,
                &p,
                &[leitura.clone(), janela.clone(), janela.clone()]
            ),
            [0, 1],
            "um conselho do tema por volta, mesmo depois da leitura"
        );
        // Ao contrário não: depois do conselho, a informação do mesmo tema espera pela outra volta.
        let mut b = Budget::default();
        assert_eq!(ditas(&mut b, &p, &[janela, leitura.clone()]), [0]);
        assert_eq!(
            ditas(&mut Budget::default(), &p, &[leitura.clone(), leitura]),
            [0]
        );
    }

    #[test]
    fn safety_rules_and_answers_do_not_count() {
        let p = com(Detail::Minimal);
        let mut b = Budget::default();
        let livres = [
            m(Topic::Safety, Priority::Critical),
            m(Topic::TrackLimits, Priority::High),
            m(Topic::Tyres, Priority::High), // "Última volta da janela"
            m(Topic::Safety, Priority::Normal), // conselho de chuva
            m(Topic::Gaps, Priority::Normal).reply(),
        ];
        for m in &livres {
            b.heard(m);
        }
        let dica = m(Topic::Braking, Priority::Normal);
        assert!(b.allows(&dica, &p), "não gastaram a vez de ninguém");
        b.heard(&dica);
        assert!(!b.allows(&dica, &p));
        for m in &livres {
            assert!(b.allows(m, &p), "{m:?}");
        }
    }

    /// Em "só o essencial" há um lugar por volta: na meta, a dica de curva deixa chegar primeiro o que se
    /// sabe do combustível e dos pneus.
    #[test]
    fn a_corner_tip_leaves_the_last_place_free_at_the_line() {
        let (dica, poupa) = (
            m(Topic::Braking, Priority::Normal),
            m(Topic::Fuel, Priority::Normal),
        );
        let mut b = Budget::default();
        for (volta, t0) in [(4, 10_000), (5, 90_000)] {
            b.on_lap(volta);
            b.at(t0);
            b.at(t0 + 500);
            let espera = |m: &Message, detail, t| b.waits(m, &com(detail), t0 + t);
            assert!(espera(&dica, Detail::Minimal, 500));
            assert!(!espera(&dica, Detail::Minimal, LINE_MS));
            assert!(!espera(&poupa, Detail::Minimal, 0));
            assert!(!espera(&dica, Detail::Normal, 0), "há mais lugares");
            assert!(!espera(&dica.clone().reply(), Detail::Minimal, 0));
        }
    }

    #[test]
    fn what_is_said_once_a_race_does_not_wait_for_the_next_lap() {
        let p = com(Detail::Minimal);
        let (poupa, janela) = (
            m(Topic::Fuel, Priority::Normal),
            m(Topic::Tyres, Priority::Normal).off_budget(),
        );
        for ordem in [
            [poupa.clone(), janela.clone()],
            [janela.clone(), poupa.clone()],
        ] {
            assert_eq!(ditas(&mut Budget::default(), &p, &ordem), [0, 1]);
        }
    }

    #[test]
    fn many_phrases_do_not_overflow_the_count() {
        let mut b = Budget::default();
        let dica = m(Topic::Braking, Priority::Normal);
        for _ in 0..1_000 {
            b.heard(&dica);
        }
        assert!(!b.allows(&dica, &com(Detail::Full)));
    }
}
