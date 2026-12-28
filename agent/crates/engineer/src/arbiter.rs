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
//!
//! Em corrida ([`DrivingState::racing`]) há mais regras; em treino e qualificação, nenhuma destas:
//! - uma frase que não é urgente só começa se acabar antes da próxima travagem
//!   ([`Arbiter::poll_at`]); se a primeira da fila não cabe, tenta-se a seguinte;
//! - a resposta a um pedido do piloto ([`Message::reply`]) não espera pelo intervalo entre frases:
//!   sai na primeira reta onde caiba, depois do que é de segurança, de regras ou importante;
//! - um aviso de segurança ou de regras corta uma frase que podia esperar, em vez de esperar que ela
//!   acabe, e não espera pelo intervalo depois dela;
//! - entre conselhos, os da paragem, dos pneus e do combustível saem antes dos outros;
//! - o que a frase manda fazer ([`Manda`]) diz com que carros à volta se cala;
//! - há um orçamento de frases por volta ([`crate::budget`]), a partir do momento em que quem chama
//!   diz em que volta vai ([`Arbiter::on_lap`]).
//!
//! Nada disto atrasa nem cala a segurança, as regras, as penalizações, a chuva ou um dano. Há uma exceção, de
//! propósito: "Com esta chuva, trava mais cedo." espera pela ordem de parar que esteja na fila, uns
//! segundos (o aviso de que chove não espera).

use std::cell::OnceCell;

use crate::budget::Budget;
use crate::corners::Corner;
use crate::live::Call;
use crate::prefs::{DriverPrefs, Topic};
use crate::speech::Recorded;
use crate::speech::corrida::{Manda, marca};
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

/// Onde uma mensagem de curva se pode dizer (m na volta): de `from_m` em diante, e só enquanto
/// acabar [`BEFORE_BRAKE_MS`] antes de o carro travar em `brake_m`. Pode atravessar a meta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SayWindow {
    pub from_m: f32,
    pub brake_m: f32,
}

impl SayWindow {
    /// Antes de uma curva que se trava em `brake_m`, numa volta de `track_m` metros: desde
    /// [`WINDOW_M`] antes.
    pub fn before(brake_m: f32, track_m: f32) -> Self {
        Self {
            from_m: (brake_m - WINDOW_M).rem_euclid(track_m),
            brake_m,
        }
    }

    /// `d` está neste troço, numa volta de `track_m` metros?
    pub fn contains(self, d: f32, track_m: f32) -> bool {
        (d - self.from_m).rem_euclid(track_m) < (self.brake_m - self.from_m).rem_euclid(track_m)
    }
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
    /// ("Livre." nunca atrasa um aviso). Se não for crítica, também a cortam os avisos de segurança e de
    /// regras ("Não percebi, podes repetir?").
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
    /// Só se diz neste troço da pista; quando já não couber lá, sai da fila.
    pub window: Option<SayWindow>,
    /// O que a frase manda fazer. Preenche-o [`Arbiter::push`], pelo texto.
    pub manda: Manda,
    /// Quanto dura (ms), na voz e à velocidade de agora. Preenche-o [`Arbiter::push`].
    pub ms: u32,
    /// Resposta a um pedido do piloto ([`Message::reply`]).
    reply: bool,
    /// Não conta para as frases da volta ([`Message::off_budget`]).
    pub(crate) off_budget: bool,
    /// Importante, mas até aqui (ms) espera por um sítio onde caiba ([`Message::when_it_fits`]).
    fits_until_ms: u64,
    /// Já foi cortada a meio uma vez e voltou à fila (não volta segunda vez, a não ser que seja
    /// [`Priority::High`] ou que o piloto a corte: [`Arbiter::driver_cuts`]).
    cut: bool,
    /// Foi o piloto que a cortou, para falar.
    by_driver: bool,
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
            window: None,
            manda: Manda::Nada,
            ms: 0,
            reply: false,
            off_budget: false,
            fits_until_ms: 0,
            cut: false,
            by_driver: false,
        }
    }

    /// Só se diz neste troço da pista.
    pub fn within(mut self, w: SayWindow) -> Self {
        self.window = Some(w);
        self
    }

    /// É a resposta a um pedido do piloto, feito em corrida: sai na primeira reta onde caiba, sem
    /// esperar pelo intervalo entre frases, e vale [`REPLY_TTL_MS`]. Ao fim de [`REPLY_WAIT_MS`] sai
    /// na reta mais comprida, mesmo que não caiba.
    pub fn reply(mut self) -> Self {
        self.reply = true;
        self.expires_ms = self.created_ms.saturating_add(REPLY_TTL_MS);
        self
    }

    pub fn is_reply(&self) -> bool {
        self.reply
    }

    /// Diz-se uma vez e não pode esperar pela volta seguinte ("Janela de paragem aberta.", "Volta de
    /// saída, aquece os pneus."): não gasta o lugar das outras na volta, nem precisa dele.
    pub fn off_budget(mut self) -> Self {
        self.off_budget = true;
        self
    }

    /// Uma frase importante que não é de segurança ("Box nesta volta.", por iniciativa do engenheiro): em
    /// corrida, durante `ms` só começa onde acabe antes da travagem. Depois sai como as outras importantes,
    /// que é melhor do que não sair.
    pub fn when_it_fits(mut self, ms: u64) -> Self {
        self.fits_until_ms = self.created_ms.saturating_add(ms);
        self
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

    /// Não atrasa ninguém: ver [`Self::yields`].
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
    /// Em corrida, com qualquer modo menos o de qualificação: ligam-se as regras de corrida.
    pub racing: bool,
    /// Há um carro logo atrás ([`crate::spotter::close_behind`]): levantar o pé era levar com ele.
    /// `None`: o jogo não diz onde andam os outros carros, e pode haver.
    pub close_behind: Option<bool>,
    /// O tempo até à travagem pode ser menos do que o medido
    /// ([`crate::LiveCoach::hurried`]): deixa-se mais margem.
    pub hurried: bool,
    /// O carro está na reta mais comprida da volta, com ela quase toda pela frente
    /// ([`crate::LiveCoach::on_longest_straight`]).
    pub longest_straight: bool,
}

/// Em corrida, por que ordem saem as frases que já podem sair (a menor primeiro). Fora dela conta só a
/// importância. Uma resposta pode esperar uma volta por uma reta: não passa à frente do que chegou
/// entretanto e é de segurança, de regras ou importante.
fn turn(m: &Message, racing: bool) -> u8 {
    match m.priority {
        Priority::Critical => 0,
        _ if racing && m.reply => 3,
        Priority::High => 1,
        Priority::Low => 6,
        Priority::Normal if racing && m.topic.mandatory() => 2,
        Priority::Normal if racing && matches!(m.topic, Topic::Tyres | Topic::Fuel) => 4,
        Priority::Normal => 5,
    }
}

/// Tempo (ms) até o carro chegar a um sítio da pista (`None`: à próxima travagem). `None` se não se
/// sabe.
pub type TimeTo<'a> = &'a dyn Fn(Option<f32>) -> Option<u32>;

/// O que o árbitro manda fazer.
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    /// Dizer esta mensagem.
    Say(Message),
    /// Interromper o que está a ser dito e dizer esta (uma mensagem crítica ou, em corrida, uma de
    /// segurança ou de regras por cima de uma frase que podia esperar).
    Interrupt(Message),
}

/// Máximo de mensagens à espera.
pub const MAX_QUEUE: usize = 16;
/// Intervalo mínimo (ms) entre o fim de uma mensagem e o início da seguinte (não críticas).
pub const MIN_GAP_MS: u64 = 2_500;
/// Depois de uma mensagem crítica, a informação que pode esperar ([`Priority::Low`]) espera
/// este tempo (ms): com carros à volta seria cortada a meio ou uma distração.
pub const CALM_MS: u64 = 6_000;

/// Em corrida, uma frase acaba pelo menos isto (ms) antes da próxima travagem.
pub const BRAKE_GAP_MS: u32 = 300;
/// O conselho para uma curva acaba isto (ms) antes da travagem dela: é preciso tempo para o usar.
pub const BEFORE_BRAKE_MS: u32 = 1_500;
/// Margem a mais (ms) quando se pode chegar à travagem mais cedo do que o medido.
pub const HURRIED_MS: u32 = 400;
/// Desde quantos metros antes da travagem se procura lugar para o conselho de uma curva.
pub const WINDOW_M: f32 = 600.0;
/// Quanto tempo (ms) uma resposta espera por uma reta onde caiba inteira.
pub const REPLY_WAIT_MS: u64 = 20_000;
/// Quanto tempo (ms) vale uma resposta; depois fica só no ecrã.
pub const REPLY_TTL_MS: u64 = 90_000;
/// O que o piloto cortou para falar espera isto (ms), depois de ele acabar, por se saber o que disse [nosso]:
/// pode ter respondido ao que ouviu. O reconhecimento demora menos.
pub const HEAR_OUT_MS: u64 = 4_000;
/// Máximo de mensagens guardadas por [`Arbiter::take_unheard`].
pub const MAX_UNHEARD: usize = 32;

#[derive(Debug, Default)]
pub struct Arbiter {
    queue: Vec<Message>,
    /// Quando começou a última mensagem dita; passa a ser o fim dela quando o chamador
    /// avisa com [`Arbiter::finished_speaking`] (deve avisar sempre).
    last_said_ms: Option<u64>,
    /// O mesmo, da última que não era das que podem esperar ([`Self::breaks_in`]).
    last_firm_ms: Option<u64>,
    /// Importância do que está a ser dito agora (até `finished_speaking`).
    current: Option<Priority>,
    /// O que está a ser dito agora pode ser cortado por esta mensagem crítica: por qualquer
    /// uma (`yields`) ou só pela que a vem substituir (mesma chave).
    current_yields: bool,
    current_key: String,
    /// O que está a ser dito (se não for crítico e for cortado, volta à fila).
    current_msg: Option<Message>,
    last_critical_ms: Option<u64>,
    /// Até quando espera o que o piloto cortou ([`HEAR_OUT_MS`]).
    hear_out_ms: u64,
    dropped: u64,
    /// Saíram da fila sem se ouvirem, por ler.
    unheard: Vec<Message>,
    /// Frases por volta, em corrida. Sem volta conhecida não há orçamento.
    budget: Option<Budget>,
    /// Última observação de cada especialista (painel "Ver equipa").
    team: TeamBoard,
    recorded: Recorded,
    /// Velocidade da voz (%) com que se mediram as frases da fila.
    rate: u8,
}

/// Uma frase que pode esperar: um conselho, uma informação, ou uma que cede.
fn can_wait(m: &Message) -> bool {
    let tip = m.priority > Priority::High && !m.topic.mandatory() && !m.reply;
    tip || m.yields && m.priority != Priority::Critical
}

/// Passou o intervalo entre frases desde `last`?
fn gap_over(last: Option<u64>, now_ms: u64) -> bool {
    last.is_none_or(|l| now_ms >= l.saturating_add(MIN_GAP_MS))
}

/// Onde está o carro para dizer uma mensagem com janela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Ainda não chegou lá.
    Before,
    Now,
    /// Já não acaba a tempo.
    Late,
}

fn place(m: &Message, w: SayWindow, extra_ms: u32, ms_to: TimeTo) -> Option<Place> {
    let (from, brake) = (ms_to(Some(w.from_m))?, ms_to(Some(w.brake_m))?);
    // Passado o início da janela, falta quase uma volta para ele: menos falta para a travagem.
    Some(if from != 0 && from < brake {
        Place::Before
    } else if m
        .ms
        .saturating_add(BEFORE_BRAKE_MS)
        .saturating_add(extra_ms)
        <= brake
    {
        Place::Now
    } else {
        Place::Late
    })
}

impl Arbiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// As frases que a voz tem gravadas: em pista só se dizem essas.
    pub fn set_recorded(&mut self, recorded: Recorded) {
        self.recorded = recorded;
        self.recorded.set_rate(self.rate);
        self.measure_queue();
    }

    fn measure_queue(&mut self) {
        for m in &mut self.queue {
            m.ms = self.recorded.ms(&m.text);
        }
    }

    /// O piloto mudou a velocidade da voz: o que está à espera dura outro tempo.
    fn follow_rate(&mut self, prefs: &DriverPrefs) {
        if self.rate != prefs.voice_rate_pct {
            self.rate = prefs.voice_rate_pct;
            self.recorded.set_rate(self.rate);
            self.measure_queue();
        }
    }

    /// O piloto vai na volta `n` da corrida: conta-se o que se diz em cada volta
    /// ([`crate::budget`]). Enquanto ninguém o chamar, não há orçamento.
    pub fn on_lap(&mut self, n: u8) {
        self.budget.get_or_insert_default().on_lap(n);
    }

    /// As mensagens que saíram da fila sem se ouvirem desde a última leitura: caducaram, foram
    /// retiradas ([`Self::withdraw`]), o tema foi silenciado, já não cabiam na janela delas ou
    /// não havia lugar. Quem as criou pode voltar a dizer. A que foi substituída por outra com a
    /// mesma chave não conta, nem a que nem chegou a entrar (tema silenciado, por gravar). A que
    /// foi cortada a meio e não se voltou a dizer vem com [`Message::is_repeat`].
    pub fn take_unheard(&mut self) -> Vec<Message> {
        std::mem::take(&mut self.unheard)
    }

    /// Esta mensagem, que saiu sem se ouvir ([`Self::take_unheard`]), voltou a quem a criou: se ele a
    /// entregar outra vez, no painel da equipa é a mesma observação.
    pub fn handed_back(&mut self, m: &Message) {
        self.team.handed_back(m.from, &m.text);
    }

    /// Tira estas mensagens da fila: ninguém as ouviu.
    fn leave(&mut self, gone: impl Fn(&Message) -> bool) -> bool {
        let before = self.queue.len();
        for m in self.queue.extract_if(.., |m| gone(m)) {
            keep_unheard(&mut self.unheard, m);
        }
        let n = before - self.queue.len();
        self.dropped += n as u64;
        n > 0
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
        self.leave(stale)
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
            // Quem a criou é que a retira: não a quer de volta.
            let before = self.queue.len();
            self.queue.retain(|m| m.key != msg.key);
            self.dropped += (before - self.queue.len()) as u64;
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
        // Uma vez só: ao escolher o que dizer (a cada pacote) já não se procuram os pedaços.
        self.follow_rate(prefs);
        msg.ms = self.recorded.ms(&msg.text);
        msg.manda = marca(&msg.text);
        if let Some(old) = self.queue.iter_mut().find(|m| m.key == msg.key) {
            if old.priority == Priority::Critical && msg.priority == Priority::Critical {
                msg.created_ms = msg.created_ms.min(old.created_ms);
            }
            *old = msg;
            return;
        }
        // Antes de ver se há espaço, tira o que já não vale.
        let now = msg.created_ms;
        self.leave(|m| m.expires_ms <= now || prefs.is_muted(m.topic));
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
                    let out = self.queue.remove(i);
                    keep_unheard(&mut self.unheard, out);
                    self.dropped += 1;
                }
                _ => {
                    keep_unheard(&mut self.unheard, msg);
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
        // (Sem mensagem, foi a voz da conversa.)
        if !self.current_msg.take().is_some_and(|m| can_wait(&m)) {
            self.last_firm_ms = Some(now_ms);
        }
        self.current = None;
    }

    /// O piloto carregou no botão para falar por cima do que se dizia (que não era crítico): cala-se. O que
    /// `volta` aceitar ainda não foi ouvido inteiro e volta à fila, para se dizer do princípio quando ele
    /// acabar ([`Self::driver_done`]); o resto conta como ouvido. Se já lá está outra com a mesma chave, é essa
    /// que vale.
    pub fn driver_cuts(&mut self, now_ms: u64, volta: impl Fn(&Message) -> bool) {
        let said = self.current_msg.clone();
        self.finished_speaking(now_ms);
        let back = |m: &Message| m.priority != Priority::Critical && !m.only_now && volta(m);
        if let Some(mut m) = said.filter(back)
            && !self.waiting(&m.key)
        {
            (m.cut, m.by_driver) = (true, true);
            if self.queue.len() < MAX_QUEUE {
                self.queue.push(m);
            } else {
                keep_unheard(&mut self.unheard, m);
            }
        }
    }

    /// O piloto acabou de falar: o que ele cortou espera até se saber o que disse ([`Self::driver_heard`]), ou
    /// [`HEAR_OUT_MS`].
    pub fn driver_done(&mut self, now_ms: u64) {
        self.hear_out_ms = now_ms.saturating_add(HEAR_OUT_MS);
    }

    /// Já se sabe o que ele disse, ou que não se percebeu nada.
    pub fn driver_heard(&mut self) {
        self.hear_out_ms = 0;
    }

    /// Ele cortou a frase com esta chave e quer ouvi-la: já não espera, e serve pelo menos até `until_ms`, por
    /// muito que tenha esperado antes de se dizer.
    pub fn wanted_again(&mut self, key: &str, until_ms: u64) {
        self.driver_heard();
        let cut = self.queue.iter_mut().filter(|m| m.is_repeat());
        for m in cut.filter(|m| m.key == key) {
            m.expires_ms = m.expires_ms.max(until_ms);
        }
    }

    /// Foi o piloto que a cortou, e ainda não se sabe o que ele disse. Nunca se perde por esperar.
    fn hears_out(&self, m: &Message, now_ms: u64) -> bool {
        // (Mais do que isto é o relógio que voltou atrás.)
        let left = self.hear_out_ms.saturating_sub(now_ms);
        m.by_driver && (1..=HEAR_OUT_MS).contains(&left) && self.hear_out_ms < m.expires_ms
    }

    /// Esquece tudo o que estava à espera (ex.: nova sessão, flashback, ida às boxes).
    pub fn clear(&mut self) {
        self.queue.clear();
        self.unheard.clear();
        self.budget = None;
        self.last_said_ms = None;
        self.last_firm_ms = None;
        self.current = None;
        self.current_msg = None;
        self.last_critical_ms = None;
        self.hear_out_ms = 0;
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
            self.last_firm_ms = None;
            self.current = None;
            self.current_msg = None;
        }
        saem
    }

    /// Decide o que dizer agora, se alguma coisa, sem saber quanto falta para travar.
    pub fn poll(&mut self, s: DrivingState, prefs: &DriverPrefs) -> Option<Decision> {
        self.poll_at(s, &|_| None, prefs)
    }

    /// Decide o que dizer agora, se alguma coisa. `ms_to` diz quanto falta para o carro chegar à
    /// próxima travagem ou a um sítio da pista ([`crate::LiveCoach::ms_until`]): em corrida, o que
    /// não é urgente só começa se acabar antes. Sem medida (`None`) não se espera por isso, mas uma
    /// mensagem com janela não se diz: não se sabe se é ali.
    pub fn poll_at(
        &mut self,
        s: DrivingState,
        ms_to: TimeTo,
        prefs: &DriverPrefs,
    ) -> Option<Decision> {
        // O tempo voltou atrás (flashback, sessão nova): começa uma linha do tempo nova.
        if self.last_said_ms.is_some_and(|l| s.now_ms < l) {
            self.last_said_ms = None;
            self.last_firm_ms = None;
            self.last_critical_ms = None;
            self.leave(|m| m.created_ms > s.now_ms);
        }
        self.follow_rate(prefs);
        if !s.speaking {
            self.current = None;
            self.current_msg = None;
        }
        if let Some(b) = &mut self.budget {
            b.at(s.now_ms);
        }
        let extra = if s.hurried { HURRIED_MS } else { 0 };
        // Mede-se uma vez, por muitas que sejam as mensagens à espera.
        let brake = OnceCell::new();
        let ms_to: TimeTo = &|to| match to {
            Some(_) => ms_to(to),
            None => *brake.get_or_init(|| ms_to(None)),
        };
        let late = |m: &Message| {
            m.window
                .is_some_and(|w| place(m, w, extra, ms_to) == Some(Place::Late))
        };
        self.leave(|m| m.expires_ms <= s.now_ms || prefs.is_muted(m.topic) || late(m));

        let calm = self
            .last_critical_ms
            .is_none_or(|t| s.now_ms >= t.saturating_add(CALM_MS));
        let best = |ok: &dyn Fn(&Message) -> bool| {
            self.queue
                .iter()
                .enumerate()
                .filter(|(_, m)| ok(m))
                .filter(|(_, m)| calm || m.priority != Priority::Low)
                .filter(|(_, m)| !(s.alongside && m.key.starts_with(CORNER_KEY)))
                .filter(|(_, m)| !(s.close_ahead && m.later_m.is_some()))
                .filter(|(_, m)| self.can_start(m, &s, extra, ms_to, prefs))
                .min_by(|(_, a), (_, b)| {
                    turn(a, s.racing)
                        .cmp(&turn(b, s.racing))
                        .then(b.urgent.cmp(&a.urgent))
                        .then(a.created_ms.cmp(&b.created_ms))
                })
                .map(|(i, _)| i)
        };
        // O que não espera pela frase que está a tocar, nem pelo intervalo depois dela, passa à frente do que
        // espera. Só "Com esta chuva, trava mais cedo.", que não é urgente, dá a vez à ordem de parar quando já
        // ninguém tem de esperar.
        let free = !s.speaking && gap_over(self.last_said_ms, s.now_ms);
        let first = |m: &Message| !free || m.priority == Priority::High;
        let now =
            |m: &Message| m.priority == Priority::Critical || first(m) && self.breaks_in(m, &s);
        let i = best(&now).or_else(|| best(&|_| true))?;
        let priority = self.queue[i].priority;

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
            self.last_critical_ms = Some(s.now_ms);
            self.current_yields = self.queue[i].yields;
            return Some(self.start(i, &s));
        }
        let breaks_in = self.breaks_in(&self.queue[i], &s);
        if s.speaking && !breaks_in || s.driver_talking {
            return None;
        }
        if s.in_corner && !prefs.speak_in_corners {
            return None;
        }
        let answers = s.racing && self.queue[i].reply;
        if !gap_over(self.last_said_ms, s.now_ms) && !answers && !breaks_in {
            return None;
        }
        if let Some(b) = self.budget.as_mut().filter(|_| s.racing) {
            b.heard(&self.queue[i]);
        }
        Some(self.start(i, &s))
    }

    /// Começa a dizer a mensagem `i` da fila, por cima da que estiver a tocar.
    fn start(&mut self, i: usize, s: &DrivingState) -> Decision {
        let msg = self.queue.remove(i);
        self.team.said(msg.from, &msg.text);
        self.last_said_ms = Some(s.now_ms);
        if !can_wait(&msg) {
            self.last_firm_ms = Some(s.now_ms);
        }
        self.current = Some(msg.priority);
        self.current_key.clone_from(&msg.key);
        // A que foi cortada a meio volta à fila ou, se já não se diz outra vez, a quem a criou (se já há
        // outra no lugar dela, é essa que fica).
        if let Some(mut m) = self.current_msg.replace(msg.clone())
            && m.priority != Priority::Critical
            && !self.queue.iter().any(|q| q.key == m.key)
        {
            let again = (!m.cut || m.priority == Priority::High)
                && !m.only_now
                && self.queue.len() < MAX_QUEUE;
            m.cut = true;
            if again {
                self.queue.push(m);
            } else {
                keep_unheard(&mut self.unheard, m);
            }
        }
        if s.speaking {
            Decision::Interrupt(msg)
        } else {
            Decision::Say(msg)
        }
    }

    /// Em corrida, um aviso de segurança ou de regras sai no mesmo instante com e sem conselhos: não
    /// espera por uma frase que podia esperar, nem pelo intervalo depois dela. Por outro aviso, por uma
    /// resposta ou por uma frase importante, espera como sempre.
    fn breaks_in(&self, m: &Message, s: &DrivingState) -> bool {
        let safety = m.topic.mandatory() && !m.reply && m.priority != Priority::Low;
        let over = || !s.speaking || self.current_msg.as_ref().is_some_and(can_wait);
        s.racing && safety && over() && gap_over(self.last_firm_ms, s.now_ms)
    }

    /// Esta mensagem pode começar agora, com os carros que há à volta e o que falta para travar? As
    /// críticas podem sempre. Fora de corrida só conta a janela da mensagem.
    fn can_start(
        &self,
        m: &Message,
        s: &DrivingState,
        extra_ms: u32,
        ms_to: TimeTo,
        prefs: &DriverPrefs,
    ) -> bool {
        if m.priority == Priority::Critical {
            return true;
        }
        if self.hears_out(m, s.now_ms) {
            return false;
        }
        if let Some(w) = m.window
            && place(m, w, extra_ms, ms_to) != Some(Place::Now)
        {
            return false;
        }
        if !s.racing {
            return true;
        }
        // Segurança e regras (o que não responde a um pedido) nunca se calam nem esperam.
        let safety = m.topic.mandatory() && !m.reply;
        let car_in_the_way = match m.manda {
            Manda::Nada => false,
            Manda::Conduzir => s.alongside,
            Manda::LevantarOPe => s.alongside || s.close_behind != Some(false),
        };
        if car_in_the_way && !safety {
            return false;
        }
        if let Some(b) = &self.budget
            && (!b.allows(m, prefs) || b.waits(m, prefs, s.now_ms))
        {
            return false;
        }
        let important = m.priority == Priority::High && !m.reply && s.now_ms >= m.fits_until_ms;
        if safety || prefs.speak_in_corners || important {
            return true;
        }
        let needs = m.ms.saturating_add(BRAKE_GAP_MS).saturating_add(extra_ms);
        ms_to(None).is_none_or(|left| needs < left)
            || m.reply
                && s.longest_straight
                && s.now_ms >= m.created_ms.saturating_add(REPLY_WAIT_MS)
    }

    /// Há uma resposta que já esperou o que tinha a esperar por uma reta onde coubesse: vale a pena
    /// saber se esta é a mais comprida ([`DrivingState::longest_straight`]).
    pub fn late_reply(&self, now_ms: u64) -> bool {
        self.queue
            .iter()
            .any(|m| m.reply && now_ms >= m.created_ms.saturating_add(REPLY_WAIT_MS))
    }
}

/// Guarda uma mensagem que ninguém ouviu; as mais antigas perdem-se.
fn keep_unheard(unheard: &mut Vec<Message>, m: Message) {
    if unheard.len() >= MAX_UNHEARD {
        unheard.remove(0);
    }
    unheard.push(m);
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
