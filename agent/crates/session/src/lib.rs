//! Liga a telemetria do F1 25 ao modelo de voltas.
//!
//! O tracker segue o carro do jogador: junta a última telemetria (velocidade, pedais,
//! mudança) à distância e ao tempo de volta de cada pacote Lap Data, e fecha a volta quando
//! o número de volta aumenta. Lida com flashbacks (distância que volta atrás), valores
//! inválidos e limites de memória.

use drivingai_core::{DEFAULT_MICROSECTORS, Lap, Sample, SessionLaps};
use drivingai_telemetry_f1::{
    CarTelemetry, Event, LapData, Packet, PacketSessionHistory, SessionKind, parse,
};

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
/// F1 25: espera-se também até este tempo (ms) da volta nova. O histórico da sessão, que diz o
/// tempo de todas as voltas, chega para cada carro cerca de uma vez por segundo.
pub const LAP_TIME_WAIT_MS: u32 = 3_000;
/// F1 25: com o relógio da volta parado, não se espera mais do que estes pacotes.
pub const LAP_TIME_MAX_WAIT_PACKETS: u32 = 300;
/// F1 25: quanto (ms) o relógio da última amostra pode ir à frente do tempo oficial. O jogo pode
/// mandar um pacote já depois da meta ainda com o número da volta que acabou.
pub const CLOCK_AHEAD_MAX_MS: u32 = 100;
/// F1 25: a "última volta" que muda a menos disto (m) da meta é já a da volta que está a acabar.
const LAST_LAP_EARLY_M: f32 = 200.0;
/// Pacotes das voltas sem amostra, no máximo, à espera de telemetria nova depois de um flashback.
const TELEMETRY_WAIT_PACKETS: u8 = 3;
/// Os primeiros pacotes de uma volta podem trazer ainda a distância do fim da anterior: até
/// estes, não entram na volta nova.
const OLD_DISTANCE_PACKETS: u8 = 60;
/// Tempos diferentes da "última volta" que se guardam, para os reconhecer depois de um flashback.
const SHOWN_TIMES: usize = 8;
/// Notas para os registos da app: guardadas à espera de serem lidas e mudanças de estado do
/// piloto apontadas em cada volta.
const MAX_NOTES: usize = 32;
const MAX_STATUS_NOTES: u8 = 4;
/// De onde veio o tempo oficial de uma volta (nas notas).
const LAST_LAP: &str = "da última volta do jogo";
const HISTORY: &str = "do histórico da sessão";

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
    /// O jogo ainda não mostrou o tempo da volta anterior: a "última volta" que aparecer a seguir
    /// pode ser a dela.
    unsure: bool,
    /// O relógio (ms) a que a volta chegou.
    clock_ms: u32,
    waited: u32,
    flashbacks: u16,
    redone: Option<Redone>,
}

/// A última volta fechada, se fechou sem o tempo oficial: ainda pode chegar.
#[derive(Debug)]
struct Late {
    number: u8,
    /// O número da volta a decorrer enquanto a "última volta" pode mudar para a desta.
    next: u8,
    stale_last_ms: u32,
    /// Essa volta já passou do meio: a "última volta" que mudar a partir daqui já pode ser a dela.
    over: bool,
    /// Ver [`Pending::clock_ms`].
    clock_ms: u32,
    redone: Option<Redone>,
}

/// F1 25: a volta foi retomada por um flashback que passou a meta para trás. O jogo pode demorar
/// a repor a "última volta" e o histórico da sessão.
#[derive(Debug, Clone, Default)]
struct Redone {
    /// Tempos que o jogo já mostrou antes: o da volta anterior, o da volta desfeita… Nunca são o
    /// da volta refeita.
    old_ms: Vec<u32>,
    /// Não se chegou a ver o tempo da volta desfeita: um tempo que apareça antes da meta, ou no
    /// histórico, pode ser esse.
    unseen: bool,
}

impl Redone {
    fn add(&mut self, ms: u32) {
        if self.old_ms.len() < 2 * SHOWN_TIMES && !self.old_ms.contains(&ms) {
            self.old_ms.push(ms);
        }
    }

    /// `ms` pode ser o tempo de uma volta (`None`: não foi retomada por um flashback)?
    fn allows(redone: Option<&Self>, ms: u32) -> bool {
        redone.is_none_or(|r| !r.old_ms.contains(&ms))
    }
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
    /// Os últimos valores diferentes da "última volta" (no máximo [`SHOWN_TIMES`]).
    shown_ms: std::collections::VecDeque<u32>,
    /// A volta atual foi retomada por um flashback.
    redone: Option<Redone>,
    /// Pacotes da volta nova que ainda podem trazer a distância do fim da anterior.
    old_distance: u8,
    samples: Vec<Sample>,
    /// O relógio (ms) da última amostra antes de ele voltar atrás nesta volta: no fim, o jogo pode
    /// pô-lo a zero antes de mudar o número, e isso apaga as amostras.
    peak_ms: u32,
    pending: Option<Pending>,
    last_telemetry: Option<CarTelemetry>,
    /// Houve um flashback e a última telemetria ainda é a de antes dele: pacotes das voltas que
    /// ainda se podem deixar sem amostra à espera da nova.
    telemetry_wait: u8,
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
    /// A sessão é uma corrida.
    race: bool,
    late: Option<Late>,
    /// Volta que recebeu o tempo oficial depois de fechada, até alguém a ler.
    completed: Option<u8>,
    /// O que o último histórico disse da volta à espera do tempo: voltas que trazia e o tempo
    /// dela (0 = sem tempo).
    history: Option<(u8, u32)>,
    /// Estado do piloto e das boxes no último pacote, e quantas mudanças já se apontaram.
    status: Option<(u8, u8)>,
    status_notes: u8,
    notes: std::collections::VecDeque<String>,
}

impl F1SessionTracker {
    pub fn new() -> Self {
        Self {
            laps: SessionLaps::new(DEFAULT_MICROSECTORS),
            ..Default::default()
        }
    }

    /// O jogo manda o tempo oficial logo depois da meta e o histórico da sessão (o F1 25): o
    /// tempo aceita-se com o relógio da última amostra uns ms à frente
    /// ([`CLOCK_AHEAD_MAX_MS`]) e espera-se mais por ele antes de o estimar. Nos outros jogos
    /// nada disto se sabe. Em todos, o tempo que chegar depois completa a última volta.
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

    /// O número da última volta, se o tempo oficial dela chegou só agora, já depois de fechada
    /// com uma estimativa (uma vez). A volta completa é a última de [`Self::laps`].
    pub fn take_completed(&mut self) -> Option<u8> {
        self.completed.take()
    }

    /// A próxima nota para os registos da app (F1 25): o que faltou para fechar uma volta com o
    /// tempo oficial e as mudanças do estado do piloto. Só números da telemetria.
    pub fn take_note(&mut self) -> Option<String> {
        self.notes.pop_front()
    }

    fn note(&mut self, text: String) {
        if self.prompt_lap_times && self.notes.len() < MAX_NOTES {
            self.notes.push_back(text);
        }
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
                if s.header.session_uid != 0 {
                    self.race = SessionKind::from_f1(s.session_type) == SessionKind::Race;
                }
                if s.track_length_m > 0 {
                    self.track_length_m = Some(f32::from(s.track_length_m));
                }
                None
            }
            Packet::CarTelemetry(t) => {
                self.check_session(t.header.session_uid);
                if let Some(i) = t.header.player_index() {
                    self.last_telemetry = Some(t.cars[i]);
                    self.telemetry_wait = 0;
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
            Packet::SessionHistory(h) => {
                self.check_session(h.header.session_uid);
                let i = h.header.player_index()?;
                if !self.prompt_lap_times || usize::from(h.car_idx) != i {
                    return None;
                }
                self.on_history(h)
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
        let notes = std::mem::take(&mut self.notes);
        let race = self.race;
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
        self.notes = notes;
        // O mesmo tipo de sessão até o jogo dizer outro.
        self.race = race;
    }

    fn on_lap_data(&mut self, car: &LapData) -> Option<&Lap> {
        let lap_num = car.current_lap_num;
        // Voltas de entrada (2) e de saída (3): nos treinos e na qualificação não contam. Numa
        // corrida são voltas normais, a não ser que passem mesmo pelo pit lane.
        let in_pit = car.pit_status != 0
            || car.pit_lane_timer_active
            || car.driver_status == 0
            || (!self.race && matches!(car.driver_status, 2 | 3));
        let clock = car.current_lap_time_ms;
        // Só na volta a seguir à que espera: noutra, a "última volta" já não é a dela.
        let next = |n: u8| n.wrapping_add(1) == lap_num;
        let mut closed = self.pending.as_ref().is_some_and(|p| next(p.number))
            && self.try_close_pending(car.last_lap_time_ms, clock);
        if !closed {
            self.late_last_lap(car);
        }
        let new_number = self.current_lap != Some(lap_num);

        match self.current_lap {
            Some(cur) if lap_num == cur.wrapping_add(1) => {
                // Se ainda havia uma volta à espera, fecha-a já com uma estimativa.
                closed |= self.close_waiting(car.last_lap_time_ms);
                self.late = None;
                let before = self.laps.laps().last();
                let stale = self.stale_last_ms;
                let clock_ms = self.samples.last().map_or(0, |s| s.time_ms);
                self.pending = Some(Pending {
                    number: cur,
                    invalidation: std::mem::take(&mut self.invalidation),
                    pit: self.current_pit,
                    samples: std::mem::take(&mut self.samples),
                    stale_last_ms: stale,
                    unsure: before.is_some_and(|l| l.time_estimated || l.time_ms != stale),
                    clock_ms: clock_ms.max(std::mem::take(&mut self.peak_ms)),
                    waited: 0,
                    flashbacks: self.current_flashbacks,
                    redone: self.redone.take(),
                });
                self.current_flashbacks = 0;
                self.history = None;
                // Uma volta por pacote: se a anterior fechou agora, esta fecha no seguinte.
                if !closed {
                    closed = self.try_close_pending(car.last_lap_time_ms, clock);
                }
                self.current_pit = false;
                self.seen_m = None;
                self.old_distance = OLD_DISTANCE_PACKETS;
            }
            Some(cur) if lap_num != cur => {
                // Flashback para uma volta anterior: o jogo deitou fora as voltas seguintes.
                self.samples.clear();
                self.peak_ms = 0;
                self.current_pit = false;
                // Um salto (pacotes perdidos, ou o contador do jogo voltou atrás): não se viu
                // esta volta começar. Se já vier anulada, não se sabe onde foi.
                self.invalidation = Invalidation::Unknown;
                self.seen_m = None;
                self.old_distance = 0;
                self.redone = None;
                if lap_num.wrapping_sub(cur) > 128 {
                    self.late = None;
                    self.completed = None;
                    let to = car.lap_distance_m.max(0.0);
                    self.wait_for_telemetry();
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
                    self.redone = self.prompt_lap_times.then(|| self.redo(lap_num));
                    self.laps.truncate_from(lap_num);
                    if self
                        .pending
                        .as_ref()
                        .is_some_and(|p| p.number.wrapping_sub(lap_num) < 100)
                    {
                        self.pending = None;
                    }
                } else {
                    // Saltou para a frente: a volta que esperava pelo tempo fecha já. Se a
                    // "última volta" ainda não mudou, o tempo dela ainda pode chegar.
                    closed |= self.close_waiting(car.last_lap_time_ms);
                    if closed
                        && let Some(l) = &mut self.late
                        && l.stale_last_ms == car.last_lap_time_ms
                    {
                        l.next = lap_num;
                    }
                }
            }
            _ => {}
        }
        self.current_lap = Some(lap_num);
        self.current_pit |= in_pit;
        self.see_last_lap(car.last_lap_time_ms, new_number);
        self.note_status(car, new_number);
        let d = car.lap_distance_m;
        if self.old_distance > 0 && self.track_length_m.is_some_and(|len| d > len / 2.0) {
            // Ainda é a distância do fim da volta anterior: não é uma amostra desta, nem um sítio
            // dela. A marca de anulada já é a dela.
            self.old_distance -= 1;
            self.track_invalidation(car.current_lap_invalid, -1.0);
        } else {
            if d >= 0.0 {
                self.old_distance = 0;
            }
            self.add_sample(d, clock);
            self.track_invalidation(car.current_lap_invalid, d);
        }

        if closed {
            self.laps.laps().last()
        } else {
            None
        }
    }

    /// A "última volta" que o jogo mostra durante a volta em curso: não é o tempo dela.
    fn see_last_lap(&mut self, ms: u32, new_number: bool) {
        // Se muda mesmo antes da meta, já é a desta volta: o valor antigo fica, para a
        // reconhecer quando o número da volta mudar. Depois de um flashback também pode ser o da
        // volta desfeita, a chegar tarde: aí só se confia se esse já se tinha visto.
        let unseen = self.redone.as_ref().is_some_and(|r| r.unseen);
        if new_number || unseen || !self.near_the_line() {
            self.stale_last_ms = ms;
            if let Some(r) = &mut self.redone {
                r.add(ms);
            }
        }
        if self.shown_ms.back() != Some(&ms) {
            self.shown_ms.retain(|&x| x != ms);
            if self.shown_ms.len() >= SHOWN_TIMES {
                self.shown_ms.pop_front();
            }
            self.shown_ms.push_back(ms);
        }
    }

    /// Um flashback voltou para dentro da volta `number`: o que já se sabe que não é o tempo
    /// dela. Lê as voltas antes de o flashback as apagar.
    fn redo(&self, number: u8) -> Redone {
        let mut r = Redone::default();
        self.shown_ms.iter().for_each(|&ms| r.add(ms));
        let mut laps = self.laps.laps().iter().rev();
        match laps.find(|l| l.number == number && !l.time_estimated) {
            Some(l) => r.add(l.time_ms),
            None => r.unseen = true,
        }
        r
    }

    /// F1 25: a volta em curso está mesmo a acabar.
    fn near_the_line(&self) -> bool {
        self.prompt_lap_times
            && self
                .samples
                .last()
                .zip(self.track_length_m)
                .is_some_and(|(s, len)| s.distance_m > len - LAST_LAP_EARLY_M)
    }

    /// Aponta as mudanças do estado do piloto e das boxes: é o que decide se uma volta conta
    /// como volta de boxes.
    fn note_status(&mut self, car: &LapData, new_lap: bool) {
        if new_lap {
            self.status_notes = 0;
        }
        let now = (car.driver_status, car.pit_status);
        let before = self.status.replace(now);
        if let Some((d, p)) = before
            && (d, p) != now
            && self.status_notes < MAX_STATUS_NOTES
        {
            self.status_notes += 1;
            self.note(format!(
                "volta {} aos {:.0} m: estado do piloto {d} para {}, boxes {p} para {}",
                car.current_lap_num, car.lap_distance_m, now.0, now.1
            ));
        }
    }

    /// O histórico da sessão do carro do piloto: o jogo diz lá o tempo de cada volta acabada.
    /// Só se lê para a volta que está à espera do tempo, ou para a última se fechou sem ele.
    fn on_history(&mut self, h: &PacketSessionHistory) -> Option<&Lap> {
        let (number, redone) = match (&self.pending, &self.late) {
            (Some(p), _) => (p.number, p.redone.as_ref()),
            (None, Some(l)) => (l.number, l.redone.as_ref()),
            _ => return None,
        };
        // Pode ainda ser o tempo da volta que um flashback desfez.
        let undone = |ms: u32| redone.is_some_and(|r| r.unseen) || !Redone::allows(redone, ms);
        let Some(ms) = h.finished_lap(number).map(|l| l.time_ms) else {
            self.history = Some((h.num_laps, 0));
            return None;
        };
        // Sem uma volta a seguir no histórico, o tempo tem de vir igual duas vezes: assim nunca
        // é o de uma volta ainda a contar.
        let before = self.history.replace((h.num_laps, ms));
        if (number == h.num_laps && before != self.history) || undone(ms) {
            return None;
        }
        if self.pending.is_none() {
            self.complete_late(ms, HISTORY);
            return None;
        }
        if self.close_official(ms, HISTORY) {
            self.laps.laps().last()
        } else {
            None
        }
    }

    /// A "última volta" do jogo mudou já depois de a volta fechar com uma estimativa. Só na
    /// primeira metade da volta seguinte: mais tarde já pode ser o tempo dessa.
    fn late_last_lap(&mut self, car: &LapData) {
        let (d, ms) = (car.lap_distance_m, car.last_lap_time_ms);
        let Some(l) = &mut self.late else { return };
        // Sem distância (negativa) não se sabe onde vai o carro.
        if car.current_lap_num != l.next || d.is_nan() || d < 0.0 {
            return;
        }
        // Voltar muito atrás também conta: no fim da volta a distância pode passar a zero antes
        // de o número mudar, com a "última volta" já nova.
        let seen = self.samples.last().map_or(0.0, |s| s.distance_m);
        l.over |= d < seen / 2.0 || self.track_length_m.is_none_or(|len| d > len / 2.0);
        if !l.over
            && ms != l.stale_last_ms
            && clock_near(l.clock_ms, ms)
            && Redone::allows(l.redone.as_ref(), ms)
        {
            self.complete_late(ms, LAST_LAP);
        }
    }

    /// Completa a última volta, que fechou com uma estimativa, com o tempo oficial.
    fn complete_late(&mut self, ms: u32, origin: &str) {
        let Some(number) = self.late.as_ref().map(|l| l.number) else {
            return;
        };
        let fits = self
            .laps
            .laps()
            .last()
            .is_some_and(|x| self.is_possible(x.samples(), ms));
        if fits && self.laps.complete_last(number, ms).is_some() {
            self.late = None;
            self.completed = Some(number);
            self.note(format!(
                "volta {number}: tempo oficial {ms} ms {origin}, já depois de fechada"
            ));
        }
    }

    /// `ms` pode ser o tempo oficial de uma volta com estas amostras?
    fn is_possible(&self, samples: &[Sample], ms: u32) -> bool {
        let ahead = if self.prompt_lap_times {
            CLOCK_AHEAD_MAX_MS
        } else {
            0
        };
        // Zero é "não há tempo".
        ms > 0 && ms.saturating_add(ahead) >= samples.last().map_or(0, |s| s.time_ms)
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

    /// Flashback: a última telemetria já não é deste sítio. O jogo manda a nova no mesmo quadro,
    /// a seguir ao pacote das voltas; se se perder, não se espera mais do que
    /// [`TELEMETRY_WAIT_PACKETS`].
    fn wait_for_telemetry(&mut self) {
        self.telemetry_wait = if self.last_telemetry.is_some() {
            TELEMETRY_WAIT_PACKETS
        } else {
            0
        };
    }

    fn add_sample(&mut self, distance: f32, lap_time_ms: u32) {
        if !distance.is_finite() || distance < 0.0 {
            return;
        }
        // O relógio do primeiro pacote ainda era o da volta anterior: a volta começa agora.
        if let [only] = self.samples[..]
            && distance >= only.distance_m
            && lap_time_ms < only.time_ms
        {
            self.samples.clear();
        }
        if let Some(last) = self.samples.last() {
            if distance < last.distance_m {
                // Distância para trás com o relógio também para trás = flashback: descarta o
                // que ficou "no futuro". Sem o relógio para trás é ruído ou a passagem da
                // linha antes de mudar o número da volta: ignora.
                if lap_time_ms < last.time_ms {
                    self.peak_ms = self.peak_ms.max(last.time_ms);
                    let keep = self.samples.partition_point(|s| s.distance_m < distance);
                    self.samples.truncate(keep);
                    self.invalidation = self.invalidation.rewound_to(distance);
                    self.seen_m = None;
                    self.wait_for_telemetry();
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
        // Logo a seguir a um flashback, a velocidade e os pedais ainda são os de antes dele.
        if self.telemetry_wait > 0 {
            self.telemetry_wait -= 1;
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

    /// Fecha a volta pendente quando o jogo já mandou o tempo oficial dela. Depois de esperar
    /// demasiado (`clock_ms`: o relógio da volta nova), fecha-a com uma estimativa.
    fn try_close_pending(&mut self, last_lap_ms: u32, clock_ms: u32) -> bool {
        let Some(p) = &self.pending else {
            return false;
        };
        let new = last_lap_ms != p.stale_last_ms
            && Redone::allows(p.redone.as_ref(), last_lap_ms)
            && (!p.unsure || clock_near(p.clock_ms, last_lap_ms));
        if new && self.close_official(last_lap_ms, LAST_LAP) {
            return true;
        }
        let prompt = self.prompt_lap_times;
        let Some(p) = &mut self.pending else {
            return false;
        };
        p.waited += 1;
        let waited_enough = p.waited >= LAP_TIME_WAIT_PACKETS
            && (!prompt || clock_ms >= LAP_TIME_WAIT_MS || p.waited >= LAP_TIME_MAX_WAIT_PACKETS);
        waited_enough && self.close_estimated(last_lap_ms)
    }

    /// Fecha a volta pendente com o tempo que o jogo disse, se pode ser o dela.
    fn close_official(&mut self, ms: u32, origin: &str) -> bool {
        let Some(p) = self
            .pending
            .as_ref()
            .filter(|p| self.is_possible(&p.samples, ms))
        else {
            return false;
        };
        let last = p.samples.last().copied().unwrap_or_default();
        if last.time_ms > ms || origin == HISTORY {
            let note = format!(
                "volta {}: tempo oficial {ms} ms {origin} (última amostra aos {} ms e {:.1} m, {} \
                 pacotes à espera)",
                p.number, last.time_ms, last.distance_m, p.waited
            );
            self.note(note);
        }
        self.close(ms, true)
    }

    /// Fecha já, com uma estimativa, a volta que esperava pelo tempo oficial, se havia alguma.
    fn close_waiting(&mut self, last_lap_ms: u32) -> bool {
        self.pending.is_some() && self.close_estimated(last_lap_ms)
    }

    /// Fecha a volta pendente sem o tempo oficial, com uma estimativa a partir das amostras,
    /// marcada como tal. Aponta o que faltou.
    fn close_estimated(&mut self, last_lap_ms: u32) -> bool {
        let (Some(p), Some(len)) = (&self.pending, self.track_length_m) else {
            self.pending = None;
            return false;
        };
        let estimate = estimate_lap_ms(&p.samples, len);
        let last = p.samples.last().copied().unwrap_or_default();
        let history = match self.history {
            None => "não chegou".to_string(),
            Some((n, 0)) => format!("{n} voltas, sem o tempo desta"),
            Some((n, ms)) => format!("{n} voltas, esta com {ms} ms"),
        };
        let note = format!(
            "volta {} sem tempo oficial: a última volta do jogo era {} ms e ficou {last_lap_ms} \
             ms; {} amostras, a última aos {} ms e {:.1} m de {len:.0}; estimativa {estimate} ms; \
             {} pacotes à espera; histórico: {history}",
            p.number,
            p.stale_last_ms,
            p.samples.len(),
            last.time_ms,
            last.distance_m,
            p.waited
        );
        self.note(note);
        self.close(estimate, false)
    }

    fn close(&mut self, time_ms: u32, official: bool) -> bool {
        let (Some(p), Some(len)) = (self.pending.take(), self.track_length_m) else {
            return false;
        };
        let valid = p.invalidation == Invalidation::No;
        let received = p.samples.len();
        let mut lap = Lap::new(p.number, time_ms, valid, len, p.samples);
        lap.invalidated_m = p.invalidation.place(p.pit);
        lap.pit = p.pit;
        lap.flashbacks = p.flashbacks;
        if official {
            lap.set_official_time(time_ms);
        } else {
            lap.time_estimated = true;
        }
        self.late = (!official).then_some(Late {
            number: p.number,
            next: p.number.wrapping_add(1),
            stale_last_ms: p.stale_last_ms,
            over: false,
            clock_ms: p.clock_ms,
            redone: p.redone,
        });
        self.note_samples(&lap, received);
        self.laps.push(lap);
        true
    }

    /// Aponta as amostras de uma volta com o tempo oficial que fica sem microssetores: diz se foi
    /// por faltarem (pacotes perdidos ou deitados fora) ou por outra razão.
    fn note_samples(&mut self, lap: &Lap, received: usize) {
        if !self.prompt_lap_times
            || lap.time_estimated
            || lap.measured_microsectors_ms(DEFAULT_MICROSECTORS).is_some()
        {
            return;
        }
        let s = lap.samples();
        let ends = |x: Option<&Sample>| x.map_or(0.0, |s| s.distance_m);
        let gap = s
            .windows(2)
            .map(|w| w[1].distance_m - w[0].distance_m)
            .fold(0.0, f32::max);
        self.note(format!(
            "volta {} sem microssetores: {} amostras aproveitadas de {received}, dos {:.1} aos \
             {:.1} m de {:.0}, a maior falha com {gap:.0} m; boxes: {}",
            lap.number,
            s.len(),
            ends(s.first()),
            ends(s.last()),
            lap.track_length_m,
            if lap.pit { "sim" } else { "não" },
        ));
    }

    /// Fecha já, com uma estimativa, a volta que ainda esperava pelo tempo oficial: a sessão
    /// acabou ou o jogo calou-se. Só no F1 25, em que o histórico ainda a pode completar depois;
    /// nos outros jogos continua à espera do tempo, que pode chegar já depois do fim da sessão.
    pub fn close_pending(&mut self) -> Option<&Lap> {
        if self.prompt_lap_times && self.close_estimated(self.stale_last_ms) {
            self.laps.laps().last()
        } else {
            None
        }
    }
}

/// O relógio da volta chegou perto de `ms` (95 %)? Uma volta interrompida nunca lá chega: esse
/// tempo é de outra volta.
fn clock_near(clock_ms: u32, ms: u32) -> bool {
    clock_ms >= ms - ms / 20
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
