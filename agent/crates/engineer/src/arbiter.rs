//! Árbitro de mensagens: uma só voz.
//!
//! Todos os especialistas (curvas, energia, pneus, spotter, regras…) entregam mensagens ao
//! árbitro; ele decide **qual** se diz, **quando** e **por que ordem**:
//! - segurança primeiro, sempre (e pode interromper);
//! - por defeito só nas retas; nas curvas só se o piloto o pediu (preferência);
//! - nunca duas mensagens em cima uma da outra (intervalo mínimo);
//! - mensagens velhas caducam (um aviso da curva 3 já não serve depois da curva 3);
//! - temas silenciados pelo piloto não passam (exceto segurança e limites de pista);
//! - fila com tamanho máximo: o que é menos importante sai primeiro;
//! - o que a segurança cortou a meio volta a dizer-se do princípio, uma vez, se ainda valer (o
//!   que só valia naquele instante não volta: [`Message::only_now`]). O que é importante (uma
//!   penalização, a chuva, a asa partida) volta as vezes que for preciso, enquanto não caducar;
//! - a informação que pode esperar não se mete no meio de avisos de segurança;
//! - com um carro ao lado, um conselho de curva não começa: espera que ele saia, ou caduca. Com um
//!   logo à frente, só o de travar mais tarde.

use crate::corners::Corner;
use crate::live::Call;
use crate::prefs::{DriverPrefs, Topic};
use crate::speech::Recorded;
use crate::team::{Specialist, TeamBoard, TeamLine};

/// Importância de uma mensagem (menor = mais importante).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    /// Perigo imediato: carro ao lado, bandeira amarela/vermelha, acidente à frente.
    Critical,
    /// Importante para a corrida: penalização, limites de pista, box, chuva a chegar.
    High,
    /// Conselhos de condução (curvas, energia).
    Normal,
    /// Informação que pode esperar (elogios, resumo de setor).
    Low,
}

/// Uma mensagem para o rádio.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// Identificador estável (ex.: "corner.3.brake"); mensagens com o mesmo id substituem-se.
    pub key: String,
    pub topic: Topic,
    pub priority: Priority,
    pub text: String,
    /// Momento em que foi criada (ms de sessão).
    pub created_ms: u64,
    /// Deixa de valer depois deste momento (ms de sessão).
    pub expires_ms: u64,
    /// Especialista que a entregou (por defeito, o do tema: [`Specialist::for_topic`]).
    pub from: Specialist,
    /// Uma mensagem crítica nova pode cortá-la a meio, mesmo que esta também seja crítica
    /// ("Livre." nunca atrasa um aviso).
    pub yields: bool,
    /// Só vale no momento em que se mede (a distância para outro carro): cortada a meio, não
    /// volta à fila.
    only_now: bool,
    /// Perigo encostado ao carro: passa à frente das outras críticas que esperam (as bandeiras
    /// aguentam mais uma frase; quem não sabe do carro ao lado, não).
    urgent: bool,
    /// Conselho para dizer **antes** de uma curva: a distância na volta (m) onde ela se trava.
    pub before_m: Option<f32>,
    /// Conselho de travar mais tarde: a diferença medida (m) para a referência.
    pub later_m: Option<f32>,
    /// Já foi cortada a meio uma vez e voltou à fila (não volta segunda vez, a não ser que seja
    /// [`Priority::High`]).
    cut: bool,
}

impl Message {
    pub fn new(
        key: impl Into<String>,
        topic: Topic,
        priority: Priority,
        text: impl Into<String>,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Self {
        Self {
            key: key.into(),
            topic,
            priority,
            text: text.into(),
            created_ms: now_ms,
            expires_ms: now_ms.saturating_add(ttl_ms),
            from: Specialist::for_topic(topic),
            yields: false,
            only_now: false,
            urgent: false,
            before_m: None,
            later_m: None,
            cut: false,
        }
    }

    /// Só vale agora: se for cortada a meio, não se repete.
    pub fn only_now(mut self) -> Self {
        self.only_now = true;
        self
    }

    /// Passa à frente das outras críticas à espera (não corta a que se está a dizer).
    pub fn urgent(mut self, urgent: bool) -> Self {
        self.urgent = urgent;
        self
    }

    /// Já se começou a dizer antes e foi cortada: é a mesma frase, do princípio.
    pub fn is_repeat(&self) -> bool {
        self.cut
    }

    /// Deixa que qualquer mensagem crítica nova a corte a meio.
    pub fn yielding(mut self, on: bool) -> Self {
        self.yields = on;
        self
    }

    /// Diz que especialista a entregou, quando não é o do tema (ex.: a chuva tem o tema
    /// segurança, mas vem da meteorologia).
    pub fn by(mut self, from: Specialist) -> Self {
        self.from = from;
        self
    }
}

/// Validade dos conselhos de curva (ms): se não houver uma reta a tempo, deixam de valer.
pub const CORNER_TIP_TTL_MS: u64 = 12_000;
/// Princípio da chave deles (segue-se o número da curva).
pub const CORNER_KEY: &str = "corner.";

impl Message {
    /// Conselho de curva vindo do treinador ao vivo.
    pub fn from_call(call: Call, now_ms: u64) -> Self {
        Message {
            before_m: call.before_m,
            later_m: call.later_m,
            ..Message::new(
                format!("{CORNER_KEY}{}", call.corner),
                call.topic,
                Priority::Normal,
                call.text,
                now_ms,
                CORNER_TIP_TTL_MS,
            )
        }
    }
}

/// O que se passa agora na condução (vem da telemetria).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DrivingState {
    /// Tempo de sessão (ms).
    pub now_ms: u64,
    /// O carro está numa curva (entre a travagem e a aceleração a fundo).
    pub in_corner: bool,
    /// A voz está a falar neste momento.
    pub speaking: bool,
    /// O piloto está a falar (botão do volante carregado): só passam mensagens críticas.
    pub driver_talking: bool,
    /// Há um carro ao lado ([`crate::spotter::Spotter::alongside`]): não é altura para travar
    /// noutro sítio.
    pub alongside: bool,
    /// Há um carro logo à frente ([`crate::spotter::close_ahead`]): travar mais tarde era bater-lhe.
    pub close_ahead: bool,
}

/// O que o árbitro manda fazer.
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    /// Dizer esta mensagem.
    Say(Message),
    /// Interromper o que está a ser dito e dizer esta (só para mensagens críticas).
    Interrupt(Message),
}

/// Máximo de mensagens à espera.
pub const MAX_QUEUE: usize = 16;
/// Intervalo mínimo (ms) entre o fim de uma mensagem e o início da seguinte (não críticas).
pub const MIN_GAP_MS: u64 = 2_500;
/// Depois de uma mensagem crítica, a informação que pode esperar ([`Priority::Low`]) espera
/// este tempo (ms): com carros à volta seria cortada a meio ou uma distração.
pub const CALM_MS: u64 = 6_000;

#[derive(Debug, Default)]
pub struct Arbiter {
    queue: Vec<Message>,
    /// Quando começou a última mensagem dita; passa a ser o fim dela quando o chamador
    /// avisa com [`Arbiter::finished_speaking`] (deve avisar sempre).
    last_said_ms: Option<u64>,
    /// Importância do que está a ser dito agora (até `finished_speaking`).
    current: Option<Priority>,
    /// O que está a ser dito agora pode ser cortado por esta mensagem crítica: por qualquer
    /// uma (`yields`) ou só pela que a vem substituir (mesma chave).
    current_yields: bool,
    current_key: String,
    /// O que está a ser dito (se não for crítico e for cortado, volta à fila).
    current_msg: Option<Message>,
    last_critical_ms: Option<u64>,
    dropped: u64,
    /// Última observação de cada especialista (painel "Ver equipa").
    team: TeamBoard,
    recorded: Recorded,
}

impl Arbiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// As frases que a voz tem gravadas: em pista só se dizem essas.
    pub fn set_recorded(&mut self, recorded: Recorded) {
        self.recorded = recorded;
    }

    /// Prioridade do que está a ser dito agora (se a voz está a falar).
    pub fn current_priority(&self) -> Option<Priority> {
        self.current
    }

    pub fn pending(&self) -> &[Message] {
        &self.queue
    }

    /// Há uma mensagem com esta chave à espera de ser dita.
    pub fn waiting(&self, key: &str) -> bool {
        self.queue.iter().any(|m| m.key == key)
    }

    /// O que está a ser dito agora tem esta chave.
    pub fn saying(&self, key: &str) -> bool {
        self.current.is_some() && self.current_key == key
    }

    /// Tira da fila as mensagens que já não valem; `true` se havia alguma.
    pub fn withdraw(&mut self, stale: impl Fn(&Message) -> bool) -> bool {
        let before = self.queue.len();
        self.queue.retain(|m| !stale(m));
        let gone = before - self.queue.len();
        self.dropped += gone as u64;
        gone > 0
    }

    /// Como [`Arbiter::withdraw`], e a que se está a dizer, se for uma delas, já não volta à fila
    /// se a cortarem a meio.
    pub fn forget(&mut self, stale: impl Fn(&Message) -> bool) {
        if let Some(m) = self.current_msg.as_mut().filter(|m| stale(m)) {
            m.only_now = true;
        }
        self.withdraw(stale);
    }

    /// Mensagens descartadas (caducadas, silenciadas, por gravar ou por falta de espaço).
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// O painel da equipa: estado e última observação de cada especialista.
    pub fn team(&self, now_ms: u64) -> Vec<TeamLine> {
        self.team.lines(now_ms)
    }

    /// O resumo de cada especialista na sessão (ver [`crate::team::TeamBoard::summary`]).
    pub fn team_summary(&self) -> Vec<crate::team::TeamSummary> {
        self.team.summary()
    }

    /// Esquece o painel da equipa (sessão nova). [`Arbiter::clear`] não o apaga: um
    /// flashback não muda o que a equipa observou.
    pub fn clear_team(&mut self) {
        self.team.clear();
    }

    /// Entrega uma mensagem. Uma mensagem com o mesmo `key` substitui a anterior.
    /// Fica sempre no painel da equipa, mesmo que o tema esteja silenciado ou que a frase não
    /// esteja gravada (nesse caso não se diz: não entra na fila).
    /// Uma mensagem sem texto só retira a que estava à espera com a mesma chave. Uma crítica
    /// que muda de texto à espera (carros ao lado) não perde o lugar na fila.
    pub fn push(&mut self, mut msg: Message, prefs: &DriverPrefs) {
        if msg.text.trim().is_empty() {
            self.withdraw(|m| m.key == msg.key);
            return;
        }
        self.team
            .observe(msg.from, msg.priority, &msg.text, msg.created_ms);
        if prefs.is_muted(msg.topic) {
            self.dropped += 1;
            return;
        }
        if !self.recorded.has(&msg.text) {
            // A que esta vinha substituir já não vale.
            self.queue.retain(|m| m.key != msg.key);
            self.dropped += 1;
            return;
        }
        if let Some(old) = self.queue.iter_mut().find(|m| m.key == msg.key) {
            if old.priority == Priority::Critical && msg.priority == Priority::Critical {
                msg.created_ms = msg.created_ms.min(old.created_ms);
            }
            *old = msg;
            return;
        }
        // Antes de ver se há espaço, tira o que já não vale.
        let now = msg.created_ms;
        let before = self.queue.len();
        self.queue
            .retain(|m| m.expires_ms > now && !prefs.is_muted(m.topic));
        self.dropped += (before - self.queue.len()) as u64;
        if self.queue.len() >= MAX_QUEUE {
            // Sai a menos importante (e, entre iguais, a mais antiga) — se a nova for mais
            // importante do que ela; senão, a nova é que não entra.
            let worst = self
                .queue
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| {
                    a.priority
                        .cmp(&b.priority)
                        .then(b.created_ms.cmp(&a.created_ms))
                })
                .map(|(i, m)| (i, m.priority));
            // Uma mensagem crítica nova também empurra a crítica mais antiga.
            match worst {
                Some((i, p)) if msg.priority < p || msg.priority == Priority::Critical => {
                    self.queue.remove(i);
                    self.dropped += 1;
                }
                _ => {
                    self.dropped += 1;
                    return;
                }
            }
        }
        self.queue.push(msg);
    }

    /// A voz acabou de dizer uma mensagem (para contar o intervalo a partir daqui).
    pub fn finished_speaking(&mut self, now_ms: u64) {
        self.last_said_ms = Some(now_ms);
        self.current = None;
        self.current_msg = None;
    }

    /// Esquece tudo o que estava à espera (ex.: nova sessão, flashback, ida às boxes).
    pub fn clear(&mut self) {
        self.queue.clear();
        self.last_said_ms = None;
        self.current = None;
        self.current_msg = None;
        self.last_critical_ms = None;
    }

    /// Como [`Arbiter::clear`], mas o que `fica` aceitar continua à espera da sua vez ou, se se
    /// está a dizer, continua a ser dito (cortado, volta à fila). Uma bandeira que se está a
    /// dizer e continua a ser verdade (`vale`) acaba de se dizer: não volta à fila, e metade dela
    /// não serve. A que já não é verdade não faz esperar um aviso. Devolve o que saiu da fila: o
    /// piloto não o ouviu (ou não o ouviu inteiro).
    pub fn clear_except(
        &mut self,
        fica: impl Fn(&Message) -> bool,
        vale: impl Fn(&Message) -> bool,
    ) -> Vec<Message> {
        let (ficam, saem) = std::mem::take(&mut self.queue)
            .into_iter()
            .partition(|m| fica(m));
        self.queue = ficam;
        self.last_critical_ms = None;
        let acaba = |m: &Message| m.priority == Priority::Critical && !m.only_now && vale(m);
        if !self
            .current_msg
            .as_ref()
            .is_some_and(|m| acaba(m) || fica(m))
        {
            self.last_said_ms = None;
            self.current = None;
            self.current_msg = None;
        }
        saem
    }

    /// Decide o que dizer agora, se alguma coisa.
    pub fn poll(&mut self, s: DrivingState, prefs: &DriverPrefs) -> Option<Decision> {
        // O tempo voltou atrás (flashback, sessão nova): começa uma linha do tempo nova.
        if self.last_said_ms.is_some_and(|l| s.now_ms < l) {
            self.last_said_ms = None;
            self.last_critical_ms = None;
            let before = self.queue.len();
            self.queue.retain(|m| m.created_ms <= s.now_ms);
            self.dropped += (before - self.queue.len()) as u64;
        }
        if !s.speaking {
            self.current = None;
            self.current_msg = None;
        }
        let before = self.queue.len();
        self.queue
            .retain(|m| m.expires_ms > s.now_ms && !prefs.is_muted(m.topic));
        self.dropped += (before - self.queue.len()) as u64;

        let calm = self
            .last_critical_ms
            .is_none_or(|t| s.now_ms >= t.saturating_add(CALM_MS));
        let best = self
            .queue
            .iter()
            .enumerate()
            .filter(|(_, m)| calm || m.priority != Priority::Low)
            .filter(|(_, m)| !(s.alongside && m.key.starts_with(CORNER_KEY)))
            .filter(|(_, m)| !(s.close_ahead && m.later_m.is_some()))
            .min_by(|(_, a), (_, b)| {
                a.priority
                    .cmp(&b.priority)
                    .then(b.urgent.cmp(&a.urgent))
                    .then(a.created_ms.cmp(&b.created_ms))
            })
            .map(|(i, m)| (i, m.priority))?;
        let (i, priority) = best;

        if priority == Priority::Critical {
            // Não corta outra mensagem crítica: espera que acabe. Só corta a que ela própria
            // vem substituir (carros ao lado: a de há pouco já não vale) e as que cedem.
            if s.speaking
                && self.current == Some(Priority::Critical)
                && !self.current_yields
                && self.current_key != self.queue[i].key
            {
                return None;
            }
            let msg = self.queue.remove(i);
            self.team.said(msg.from, &msg.text);
            self.last_said_ms = Some(s.now_ms);
            self.current = Some(Priority::Critical);
            self.current_yields = msg.yields;
            self.current_key.clone_from(&msg.key);
            self.last_critical_ms = Some(s.now_ms);
            // A que foi cortada a meio volta à fila (se ainda servir e não houver já outra no
            // lugar dela).
            if let Some(mut m) = self.current_msg.replace(msg.clone())
                && m.priority != Priority::Critical
                && (!m.cut || m.priority == Priority::High)
                && !m.only_now
                && self.queue.len() < MAX_QUEUE
                && !self.queue.iter().any(|q| q.key == m.key)
            {
                m.cut = true;
                self.queue.push(m);
            }
            return Some(if s.speaking {
                Decision::Interrupt(msg)
            } else {
                Decision::Say(msg)
            });
        }
        if s.speaking || s.driver_talking {
            return None;
        }
        if s.in_corner && !prefs.speak_in_corners {
            return None;
        }
        if let Some(last) = self.last_said_ms
            && s.now_ms < last.saturating_add(MIN_GAP_MS)
        {
            return None;
        }
        let msg = self.queue.remove(i);
        self.team.said(msg.from, &msg.text);
        self.last_said_ms = Some(s.now_ms);
        self.current = Some(priority);
        self.current_key.clone_from(&msg.key);
        self.current_msg = Some(msg.clone());
        Some(Decision::Say(msg))
    }
}

/// `true` se a distância `d` está dentro de uma curva (da travagem à aceleração a fundo).
/// Uma curva que atravessa a meta (`brake_m > throttle_m`) conta dos dois lados da linha.
pub fn in_corner(corners: &[Corner], d: f32) -> bool {
    d.is_finite()
        && corners.iter().any(|c| {
            if c.brake_m <= c.throttle_m {
                d >= c.brake_m && d <= c.throttle_m
            } else {
                d >= c.brake_m || d <= c.throttle_m
            }
        })
}

#[cfg(test)]
mod tests;
