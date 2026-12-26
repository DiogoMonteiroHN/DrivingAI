//! Equipa virtual (passo 3.5): quem observa o quê e quem fala.
//!
//! Como numa equipa de F1, **só o engenheiro de corrida fala com o piloto**. Os especialistas
//! trabalham em silêncio: cada mensagem que entregam ao árbitro ([`crate::Arbiter`]) diz de
//! quem vem, e o árbitro decide o que se diz e quando (segurança primeiro, uma de cada vez,
//! por defeito nas retas). Ver `.claude/skills/equipa-virtual/SKILL.md` e `PLANO.md` §4.4.
//!
//! O [`TeamBoard`] guarda, por especialista, a última observação e se é para ter atenção:
//! é o painel "Ver equipa" do ecrã ao vivo (fechado por defeito).

use crate::arbiter::Priority;
use crate::prefs::Topic;

/// Quem produziu uma mensagem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Specialist {
    /// O próprio engenheiro de corrida (respostas ao piloto, repetir a última mensagem).
    Engineer,
    /// Performance / treinador: travagem, velocidade em curva, aceleração, ritmo e cansaço.
    Performance,
    /// Carros ao lado, bandeiras, Safety Car, carro parado ou lento.
    Spotter,
    /// Diretor desportivo: limites de pista, penalizações, regras da sessão.
    Steward,
    /// Pneus: temperaturas, desgaste, quando trocar.
    Tyres,
    /// Energia e combustível.
    Energy,
    /// Estratega: plano de corrida, paragens, Safety Car como oportunidade.
    Strategist,
    /// Meteorologia: chuva prevista, a começar, a secar.
    Weather,
    /// Setup (na cloud, depois da sessão).
    Setup,
    /// Sistemas: saúde da telemetria e do agente, e dano no carro (asa da frente).
    Systems,
}

impl Specialist {
    /// Os especialistas do painel, pela ordem em que aparecem (o engenheiro não entra: é
    /// ele que fala).
    pub const TEAM: [Specialist; 9] = [
        Specialist::Performance,
        Specialist::Spotter,
        Specialist::Steward,
        Specialist::Tyres,
        Specialist::Energy,
        Specialist::Strategist,
        Specialist::Weather,
        Specialist::Setup,
        Specialist::Systems,
    ];

    /// Identificador estável (ecrã ao vivo, registos).
    pub fn id(self) -> &'static str {
        match self {
            Specialist::Engineer => "engenheiro",
            Specialist::Performance => "performance",
            Specialist::Spotter => "spotter",
            Specialist::Steward => "diretor",
            Specialist::Tyres => "pneus",
            Specialist::Energy => "energia",
            Specialist::Strategist => "estratega",
            Specialist::Weather => "meteorologia",
            Specialist::Setup => "setup",
            Specialist::Systems => "sistemas",
        }
    }

    /// Quem trata de cada tema, quando a mensagem não diz outra coisa.
    ///
    /// `Safety` é do spotter (bandeiras, Safety Car); a chuva também tem o tema `Safety`,
    /// mas quem a manda diz que vem da meteorologia ([`crate::Message::by`]).
    pub fn for_topic(topic: Topic) -> Specialist {
        match topic {
            Topic::Braking
            | Topic::CornerSpeed
            | Topic::Throttle
            | Topic::Gears
            | Topic::Fatigue => Specialist::Performance,
            Topic::Energy | Topic::Fuel => Specialist::Energy,
            Topic::Tyres => Specialist::Tyres,
            Topic::Gaps => Specialist::Strategist,
            Topic::Safety => Specialist::Spotter,
            Topic::TrackLimits => Specialist::Steward,
        }
    }
}

/// Estado de um especialista no painel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamStatus {
    /// Ainda não observou nada nesta sessão.
    Idle,
    /// A trabalhar, nada que peça atenção (verde).
    Ok,
    /// Observou há pouco uma coisa importante ou crítica (amarelo).
    Attention,
}

impl TeamStatus {
    /// Código curto para o ecrã ao vivo.
    pub fn code(self) -> &'static str {
        match self {
            TeamStatus::Idle => "i",
            TeamStatus::Ok => "o",
            TeamStatus::Attention => "a",
        }
    }
}

/// Durante quanto tempo (ms) uma observação importante ou crítica deixa o especialista em
/// "atenção".
pub const ATTENTION_MS: u64 = 30_000;

/// Uma linha do painel da equipa.
#[derive(Debug, Clone, PartialEq)]
pub struct TeamLine {
    pub who: Specialist,
    pub status: TeamStatus,
    /// Última observação (o texto da mensagem que entregou ao engenheiro).
    pub text: String,
    /// `true` se o engenheiro já a disse ao piloto.
    pub said: bool,
}

/// Quantas observações por dizer se guardam por especialista (para contar as ditas).
const PENDING_MAX: usize = 8;

#[derive(Debug, Clone)]
struct Observation {
    text: String,
    said: bool,
    /// Quantas observações entregou nesta sessão e quantas o engenheiro disse.
    observed: u32,
    said_count: u32,
    /// A observação mais importante da sessão (a de prioridade mais alta; empate: a mais
    /// recente), para o resumo do fim da sessão.
    important_text: Option<String>,
    important_priority: Option<Priority>,
    /// Observações entregues e ainda não ditas (as últimas [`PENDING_MAX`]): o engenheiro
    /// pode dizer uma que já não é a última (estava na fila quando chegou outra).
    pending: Vec<String>,
    /// Quando entregou a última observação importante ou crítica (pode não ser esta: um
    /// conselho que vem logo a seguir ao aviso não lhe tira o amarelo).
    attention_ms: Option<u64>,
}

/// O que um especialista fez numa sessão (resumo do fim da sessão).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamSummary {
    pub who: Specialist,
    /// Observações entregues ao engenheiro e quantas ele disse.
    pub observed: u32,
    pub said: u32,
    /// A última observação e a última importante ou crítica (texto PT-PT do motor).
    pub last: String,
    pub important: Option<String>,
}

/// Última observação de cada especialista.
#[derive(Debug, Default)]
pub struct TeamBoard {
    last: Vec<(Specialist, Observation)>,
    /// Frases que voltaram a quem as criou sem se ouvirem ([`TeamBoard::handed_back`]).
    back: Vec<(Specialist, String)>,
}

impl TeamBoard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Um especialista entregou uma mensagem (dita ou não: silenciada pelo piloto, caducada
    /// ou à espera, continua a ser o que ele observou).
    pub fn observe(&mut self, who: Specialist, priority: Priority, text: &str, now_ms: u64) {
        if who == Specialist::Engineer || text.trim().is_empty() {
            return;
        }
        let same = |(w, t): &(Specialist, String)| *w == who && t == text;
        let again = self.back.iter().position(same);
        if let Some(i) = again {
            self.back.remove(i);
        }
        let important = (priority <= Priority::High).then_some(now_ms);
        match self.last.iter_mut().find(|(w, _)| *w == who) {
            Some((_, o)) => {
                o.text = text.to_string();
                o.said = false;
                if again.is_none() {
                    o.observed = o.observed.saturating_add(1);
                }
                if important.is_some() {
                    o.attention_ms = important;
                }
                if important.is_some() && o.important_priority.is_none_or(|p| priority <= p) {
                    o.important_text = Some(text.to_string());
                    o.important_priority = Some(priority);
                }
                if again.is_none() {
                    if o.pending.len() == PENDING_MAX {
                        o.pending.remove(0);
                    }
                    o.pending.push(text.to_string());
                }
            }
            None => self.last.push((
                who,
                Observation {
                    text: text.to_string(),
                    said: false,
                    observed: 1,
                    said_count: 0,
                    important_text: important.map(|_| text.to_string()),
                    important_priority: important.map(|_| priority),
                    pending: vec![text.to_string()],
                    attention_ms: important,
                },
            )),
        }
    }

    /// Esta frase não se ouviu e voltou a quem a criou, que a pode entregar outra vez: é a mesma
    /// observação.
    pub fn handed_back(&mut self, who: Specialist, text: &str) {
        if !self.back.iter().any(|(w, t)| *w == who && t == text) {
            if self.back.len() == PENDING_MAX {
                self.back.remove(0);
            }
            self.back.push((who, text.to_string()));
        }
    }

    /// O engenheiro disse esta mensagem ao piloto.
    pub fn said(&mut self, who: Specialist, text: &str) {
        let Some((_, o)) = self.last.iter_mut().find(|(w, _)| *w == who) else {
            return;
        };
        // Conta cada observação entregue uma vez, mesmo que já não seja a última.
        if let Some(i) = o.pending.iter().position(|t| t == text) {
            o.pending.remove(i);
            o.said_count = o.said_count.saturating_add(1).min(o.observed);
        }
        if o.text == text {
            o.said = true;
        }
    }

    /// O resumo de cada especialista na sessão (para guardar no fim): quantas observações
    /// entregou, quantas foram ditas, a última e a última importante. Só quem observou
    /// alguma coisa, pela ordem de [`Specialist::TEAM`].
    pub fn summary(&self) -> Vec<TeamSummary> {
        Specialist::TEAM
            .iter()
            .filter_map(|&who| {
                let (_, o) = self.last.iter().find(|(w, _)| *w == who)?;
                Some(TeamSummary {
                    who,
                    observed: o.observed,
                    said: o.said_count,
                    last: o.text.clone(),
                    important: o.important_text.clone(),
                })
            })
            .collect()
    }

    /// Esquece tudo (sessão nova).
    pub fn clear(&mut self) {
        self.last.clear();
        self.back.clear();
    }

    /// As linhas do painel, pela ordem de [`Specialist::TEAM`].
    pub fn lines(&self, now_ms: u64) -> Vec<TeamLine> {
        Specialist::TEAM
            .iter()
            .map(|&who| match self.last.iter().find(|(w, _)| *w == who) {
                Some((_, o)) => {
                    // Se o tempo voltou atrás (flashback, gravação), a observação importante
                    // é de uma linha do tempo apagada: deixa de pedir atenção.
                    let status = if o
                        .attention_ms
                        .is_some_and(|t| now_ms >= t && now_ms - t < ATTENTION_MS)
                    {
                        TeamStatus::Attention
                    } else {
                        TeamStatus::Ok
                    };
                    TeamLine {
                        who,
                        status,
                        text: o.text.clone(),
                        said: o.said,
                    }
                }
                None => TeamLine {
                    who,
                    status: TeamStatus::Idle,
                    text: String::new(),
                    said: false,
                },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_has_a_specialist_on_the_team() {
        for t in Topic::ALL {
            let s = Specialist::for_topic(t);
            assert!(Specialist::TEAM.contains(&s), "{t:?} → {s:?}");
        }
        assert_eq!(Specialist::for_topic(Topic::Safety), Specialist::Spotter);
        assert_eq!(
            Specialist::for_topic(Topic::TrackLimits),
            Specialist::Steward
        );
        assert_eq!(
            Specialist::for_topic(Topic::Fatigue),
            Specialist::Performance
        );
    }

    #[test]
    fn ids_are_unique_and_safe() {
        let mut ids: Vec<&str> = Specialist::TEAM.iter().map(|s| s.id()).collect();
        ids.push(Specialist::Engineer.id());
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n);
        assert!(
            ids.iter()
                .all(|i| i.chars().all(|c| c.is_ascii_lowercase()))
        );
    }

    #[test]
    fn summary_counts_what_each_specialist_saw_and_said() {
        let mut b = TeamBoard::new();
        b.observe(
            Specialist::Spotter,
            Priority::Critical,
            "Carro do lado esquerdo.",
            0,
        );
        b.said(Specialist::Spotter, "Carro do lado esquerdo.");
        b.said(Specialist::Spotter, "Carro do lado esquerdo.");
        b.observe(Specialist::Spotter, Priority::Normal, "Livre.", 10);
        b.observe(
            Specialist::Steward,
            Priority::High,
            "Aviso de limites de pista: um.",
            20,
        );
        // Dita depois de chegar outra (estava na fila): conta na mesma.
        b.observe(Specialist::Steward, Priority::Normal, "Bom ritmo.", 30);
        b.said(Specialist::Steward, "Aviso de limites de pista: um.");
        // Um aviso só importante depois do crítico não lhe tira o lugar.
        b.observe(Specialist::Spotter, Priority::High, "Carro atrás.", 40);
        let s = b.summary();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].who, Specialist::Spotter);
        assert_eq!(
            (s[0].observed, s[0].said),
            (3, 1),
            "dita duas vezes, conta uma"
        );
        assert_eq!(s[0].last, "Carro atrás.");
        assert_eq!(s[0].important.as_deref(), Some("Carro do lado esquerdo."));
        assert_eq!(s[1].who, Specialist::Steward);
        assert_eq!((s[1].observed, s[1].said), (2, 1));
        b.clear();
        assert!(b.summary().is_empty());
    }

    #[test]
    fn board_keeps_the_last_observation_and_attention_fades() {
        let mut b = TeamBoard::new();
        assert!(b.lines(0).iter().all(|l| l.status == TeamStatus::Idle));
        assert_eq!(b.lines(0).len(), 9);

        b.observe(
            Specialist::Spotter,
            Priority::Critical,
            "Safety Car.",
            1_000,
        );
        b.observe(
            Specialist::Performance,
            Priority::Normal,
            "Curva 1: trava nos 50.",
            1_000,
        );
        b.observe(Specialist::Engineer, Priority::High, "Entendido.", 1_000);
        b.observe(Specialist::Tyres, Priority::Normal, "   ", 1_000);
        let l = b.lines(2_000);
        let spot = l.iter().find(|l| l.who == Specialist::Spotter).unwrap();
        assert_eq!(spot.status, TeamStatus::Attention);
        assert_eq!(spot.text, "Safety Car.");
        assert!(!spot.said);
        let perf = l.iter().find(|l| l.who == Specialist::Performance).unwrap();
        assert_eq!(perf.status, TeamStatus::Ok);
        assert_eq!(
            l.iter()
                .find(|l| l.who == Specialist::Tyres)
                .unwrap()
                .status,
            TeamStatus::Idle
        );

        b.said(Specialist::Spotter, "Safety Car.");
        let l = b.lines(1_000 + ATTENTION_MS);
        let spot = l.iter().find(|l| l.who == Specialist::Spotter).unwrap();
        assert!(spot.said);
        assert_eq!(spot.status, TeamStatus::Ok, "a atenção passa");

        // Uma observação nova substitui a anterior (e ainda não foi dita).
        b.observe(
            Specialist::Spotter,
            Priority::Critical,
            "Bandeira verde.",
            40_000,
        );
        let l = b.lines(40_000);
        let spot = l.iter().find(|l| l.who == Specialist::Spotter).unwrap();
        assert_eq!(spot.text, "Bandeira verde.");
        assert!(!spot.said);
        // Dizer outro texto não marca a observação atual.
        b.said(Specialist::Spotter, "Safety Car.");
        assert!(!b.lines(40_000)[1].said);

        // O tempo volta atrás (flashback): não rebenta e a atenção apagada não fica presa.
        assert_eq!(b.lines(0)[1].status, TeamStatus::Ok);

        // Um conselho logo a seguir ao aviso não lhe tira o amarelo.
        b.observe(
            Specialist::Weather,
            Priority::High,
            "Começa a chover.",
            50_000,
        );
        b.observe(
            Specialist::Weather,
            Priority::Normal,
            "Com esta chuva, trava mais cedo.",
            50_000,
        );
        let w = b.lines(51_000)[6].clone();
        assert_eq!(w.who, Specialist::Weather);
        assert_eq!(w.status, TeamStatus::Attention);
        assert_eq!(w.text, "Com esta chuva, trava mais cedo.");
        assert_eq!(b.lines(50_000 + ATTENTION_MS)[6].status, TeamStatus::Ok);

        b.clear();
        assert!(b.lines(0).iter().all(|l| l.status == TeamStatus::Idle));
    }
}
