//! Spotter (passo 3.5, parte 2): carros ao lado, carro parado ou lento à frente e bandeiras.
//!
//! Carros ao lado: avisa sempre, a tempo, quem chega a um lado que estava livre, e cala-se no
//! resto (o mesmo carro que sai e volta, "Livre." depois de uma passagem rápida). Só conta
//! como dito o que o rádio disse mesmo ([`Spotter::on_air`]): um aviso espera na fila enquanto
//! o carro lá estiver, e o que se cortou ou se perdeu volta a dizer-se. Um simulador de
//! pelotão nos testes (`tests/pelotao.rs`) conta as frases por volta e confirma que nenhum
//! aviso se perde nem se atrasa.
//!
//! Só usa telemetria publicada pelo jogo (no F1 25: posições e direções de todos os carros no
//! pacote de movimento, distância na volta de cada carro no pacote das voltas, zonas dos
//! comissários no pacote de sessão e os eventos de bandeira vermelha e de xadrez). Diz só
//! frases já gravadas nas 4 línguas (`spot.*`, `flag.*`; ver [`crate::speech`]).
//!
//! ⚠️ POR CONFIRMAR no PC do Diogo com o F1 25: o comprimento usado para "ao lado"
//! ([`CAR_LENGTH_M`]), as larguras ([`SIDE_MIN_M`], [`SIDE_MAX_M`]), o sentido de
//! `right_dir` (assume-se que aponta para a direita do carro, como diz a especificação da EA) e
//! se os tempos de "Livre." e "Ainda lá está." ([`CLEAR_AFTER_MS`], [`STILL_THERE_MS`]) sabem
//! bem em corrida.

use crate::arbiter::{Arbiter, Message, Priority};
use crate::prefs::Topic;
use crate::team::Specialist;

/// Comprimento de um carro (m): dois carros "estão ao lado" se a distância entre eles na
/// direção do carro do piloto for menor do que isto. F1 2026: ~5,6 m (⚠️ por confirmar).
pub const CAR_LENGTH_M: f32 = 5.6;
/// Distância lateral mínima (m) para ser "ao lado" (menos do que isto é à frente ou atrás,
/// ou um toque, e não se diz).
pub const SIDE_MIN_M: f32 = 0.5;
/// Distância lateral máxima (m): mais longe do que isto não é o carro do lado.
pub const SIDE_MAX_M: f32 = 5.0;
/// Diferença de altura máxima (m): pontes e pistas que se cruzam não contam.
pub const HEIGHT_MAX_M: f32 = 4.0;
/// Velocidade mínima do piloto (m/s, ~32 km/h): parado ou nas boxes não há spotter…
pub const MIN_SPEED_MS: f32 = 9.0;
/// … e, depois de se calar, só volta a falar acima desta (m/s, ~40 km/h): com um limite só, a
/// velocidade a oscilar à volta dele repetia o aviso sem parar.
pub const RESUME_SPEED_MS: f32 = 11.0;
/// Um carro ao lado tem de estar lá este tempo (ms) antes de se dizer.
pub const SIDE_HOLD_MS: u64 = 100;
/// Um lado só conta como livre depois deste tempo (ms) sem ninguém, para não dizer livre/ao
/// lado em ciclo.
pub const CLEAR_HOLD_MS: u64 = 400;
/// "Livre." só se diz depois de uma luta com este tempo (ms) lado a lado, e só se o carro
/// ficou para trás do piloto, onde ele não o vê. Uma passagem rápida ou um carro que seguiu
/// em frente veem-se: não se diz nada.
pub const CLEAR_AFTER_MS: u64 = 3_000;
/// Para dizer "Livre." o carro tem de estar mais longe do que isto (m) na direção do carro do
/// piloto: a meio metro do para-choques ainda não há lugar para mudar de linha.
pub const CLEAR_LENGTH_M: f32 = 7.0;
/// "Livre." só interessa até este tempo (ms) depois de o carro se afastar.
pub const CLEAR_LATE_MS: u64 = 5_000;
/// O mesmo carro que sai e volta ao mesmo lado antes deste tempo (ms) não se repete: o piloto
/// foi avisado e não ouviu "Livre.". Outro carro diz-se sempre.
pub const SAME_CAR_BACK_MS: u64 = 3_000;
/// "Livre." espera este tempo (ms) depois de um aviso, para nunca ficar no lugar dele.
pub const CLEAR_GAP_MS: u64 = 1_500;
/// Com um carro ao lado e sem se dizer nada desse lado há este tempo (ms), lembra-se que ele
/// ainda lá está; e outra vez de tanto em tanto tempo, até ele sair. Conta desde a última
/// frase, e não desde que o carro chegou: um carro à roda de trás, a entrar e a sair do limite,
/// está na zona cega do piloto.
pub const STILL_THERE_MS: u64 = 10_000;
/// Validade das frases de lado na fila (ms). É larga de propósito: esperam pelas outras frases
/// de segurança enquanto forem verdade, e é o spotter que as muda ou as retira
/// ([`SpotCall::withdraw`]) mal deixem de o ser.
pub const SIDE_TTL_MS: u64 = 60_000;
/// Uma frase de lado que saiu da fila sem se dizer (não está gravada) só se tenta outra vez
/// passado este tempo (ms).
const RETRY_MS: u64 = 2_000;

/// Chave das frases de lado (a nova toma o lugar da que espera ou da que está a ser dita).
pub const SIDE_KEY: &str = "spotter.lado";
/// Validade de uma amarela na fila (ms): dá para esperar pelos carros ao lado, que lhe passam à
/// frente, e pelas outras bandeiras.
const YELLOW_TTL_MS: u64 = 10_000;
/// Chaves das frases que deixam de valer antes de caducarem (ver [`Spotter::track_is_yellow`]
/// e [`Spotter::own_flag`]).
pub const TRACK_CLEAR_KEY: &str = "spotter.pista_livre";
pub const BLUE_KEY: &str = "spotter.azul";

/// Carro parado: abaixo desta velocidade (m/s, ~15 km/h).
pub const STOPPED_MS: f32 = 4.2;
/// Carro parado ou lento: só se está à frente entre estas distâncias na volta (m).
pub const AHEAD_MIN_M: f32 = 30.0;
pub const AHEAD_MAX_M: f32 = 400.0;
/// Carro lento: o piloto vai a mais do que isto (m/s, ~120 km/h)…
pub const SLOW_PLAYER_MIN_MS: f32 = 33.3;
/// … e o outro vai a menos do que esta fração da velocidade da volta de referência do
/// piloto **no ponto onde o outro está** (uma curva lenta não é um carro lento).
pub const SLOW_RATIO: f32 = 0.5;
/// Entre dois avisos de carro parado (ms), mesmo que sejam carros diferentes (acidente
/// com vários carros: diz-se uma vez).
pub const STOPPED_GAP_MS: u64 = 10_000;
/// O mesmo carro parado ou lento não se repete antes deste tempo (ms).
pub const SAME_CAR_MS: u64 = 30_000;
/// A mesma bandeira amarela no mesmo setor não se repete antes deste tempo (ms).
pub const YELLOW_REPEAT_MS: u64 = 20_000;
/// A bandeira azul só se repete depois deste tempo (ms), se ainda (ou outra vez) lá estiver.
pub const BLUE_REPEAT_MS: u64 = 30_000;

/// Frases (iguais ao catálogo PT-PT, `agent/voice/catalog/pt-PT.yaml`).
pub const LEFT: &str = "Carro do lado esquerdo.";
pub const RIGHT: &str = "Carro do lado direito.";
pub const THREE_WIDE: &str = "Três lado a lado.";
pub const STILL_THERE: &str = "Ainda lá está.";
pub const CLEAR: &str = "Livre.";
pub const CLEAR_LEFT: &str = "Livre à esquerda.";
pub const CLEAR_RIGHT: &str = "Livre à direita.";
pub const CAR_STOPPED: &str = "Carro parado na pista, cuidado.";
pub const SLOW_CAR: &str = "Carro lento à frente.";
pub const YELLOW: [&str; 3] = [
    "Bandeira amarela no setor um.",
    "Bandeira amarela no setor dois.",
    "Bandeira amarela no setor três.",
];
pub const TRACK_CLEAR: &str = "Pista livre.";
pub const RED_FLAG: &str = "Bandeira vermelha, volta às boxes.";
pub const CHEQUERED: &str = "Bandeira de xadrez.";
pub const BLUE: &str = "Bandeira azul, deixa passar.";
pub const SAFETY_CAR_IN: &str = "Safety Car a recolher nesta volta.";
pub const VSC_ENDING: &str = "Virtual Safety Car a terminar.";

/// Todas as frases do spotter e o pedaço gravado de cada uma.
pub const PHRASES: [(&str, &str); 18] = [
    (LEFT, "spot.left"),
    (RIGHT, "spot.right"),
    (THREE_WIDE, "spot.three_wide"),
    (STILL_THERE, "spot.still_there"),
    (CLEAR, "spot.clear"),
    (CLEAR_LEFT, "spot.clear_left"),
    (CLEAR_RIGHT, "spot.clear_right"),
    (CAR_STOPPED, "spot.car_stopped"),
    (SLOW_CAR, "spot.slow_car"),
    (YELLOW[0], "flag.yellow.1"),
    (YELLOW[1], "flag.yellow.2"),
    (YELLOW[2], "flag.yellow.3"),
    (TRACK_CLEAR, "flag.track_clear"),
    (RED_FLAG, "flag.red"),
    (CHEQUERED, "flag.chequered"),
    (BLUE, "flag.blue"),
    (SAFETY_CAR_IN, "flag.safety_car_in"),
    (VSC_ENDING, "flag.vsc_ending"),
];

/// O que o spotter tem a dizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpotCall {
    /// Chave da mensagem (a mais nova com a mesma chave substitui a que está à espera).
    pub key: &'static str,
    pub text: &'static str,
    pub priority: Priority,
    pub ttl_ms: u64,
    /// Qualquer frase de segurança nova a pode cortar a meio (só "Livre.").
    pub yields: bool,
    /// Cortada a meio, não volta à fila: só valia naquele instante.
    pub only_now: bool,
    /// Passa à frente das bandeiras que esperam (um carro ao lado, ou parado à frente).
    pub urgent: bool,
}

impl SpotCall {
    fn new(key: &'static str, text: &'static str, priority: Priority, ttl_ms: u64) -> Self {
        SpotCall {
            key,
            text,
            priority,
            ttl_ms,
            yields: false,
            only_now: false,
            urgent: false,
        }
    }

    /// Sem texto: a frase de lado que ainda espera já não vale (o carro saiu, ou voltou).
    fn withdraw() -> Self {
        Self::new(SIDE_KEY, "", Priority::Critical, SIDE_TTL_MS)
    }

    /// A mensagem para o rádio (segurança: não se silencia).
    pub fn message(&self, now_ms: u64) -> Message {
        let m = Message::new(
            self.key,
            Topic::Safety,
            self.priority,
            self.text,
            now_ms,
            self.ttl_ms,
        )
        .by(Specialist::Spotter)
        .yielding(self.yields)
        .urgent(self.urgent);
        if self.only_now { m.only_now() } else { m }
    }
}

/// O que o rádio está a fazer com as frases de lado.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Radio {
    /// Há uma à espera de ser dita.
    pub waiting: bool,
    /// Está a ser dita uma.
    pub saying: bool,
}

impl Radio {
    pub fn of(arbiter: &Arbiter) -> Self {
        Radio {
            waiting: arbiter.waiting(SIDE_KEY),
            saying: arbiter.saying(SIDE_KEY),
        }
    }
}

/// O que uma frase de lado diz ao piloto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Chegou alguém.
    Warning,
    /// Continua lá (não é perigo novo: importante, mas não interrompe).
    Still,
    /// Já lá não está ninguém.
    Clear,
}

/// Uma frase de lado, desde que se entrega ao rádio até se acabar de dizer.
#[derive(Debug, Clone, Copy)]
struct Phrase {
    kind: Kind,
    text: &'static str,
    /// De que lados fala (esquerda, direita).
    sides: [bool; 2],
}

impl Phrase {
    /// Há alguém nestes lados.
    fn there(kind: Kind, sides: [bool; 2]) -> Self {
        let text = match sides {
            [true, true] => THREE_WIDE,
            [true, false] => LEFT,
            _ => RIGHT,
        };
        Phrase { kind, text, sides }
    }

    fn call(&self) -> SpotCall {
        let priority = match self.kind {
            Kind::Still => Priority::High,
            _ => Priority::Critical,
        };
        SpotCall {
            // "Livre." nunca atrasa um aviso novo.
            yields: self.kind == Kind::Clear,
            urgent: self.kind == Kind::Warning,
            only_now: true,
            ..SpotCall::new(SIDE_KEY, self.text, priority, SIDE_TTL_MS)
        }
    }
}

/// Um carro no pacote de movimento (coordenadas do mundo do jogo, metros).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CarPose {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub forward: [f32; 3],
    pub right: [f32; 3],
}

/// Um carro no pacote das voltas.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CarLap {
    /// Em pista e a contar (no F1 25: `m_resultStatus` 2 = ativo).
    pub active: bool,
    /// Nas boxes ou na via das boxes.
    pub in_pits: bool,
    /// Distância na volta (m).
    pub lap_distance_m: f32,
    /// Setor em que está (0, 1, 2).
    pub sector: u8,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn speed(v: [f32; 3]) -> f32 {
    dot(v, v).sqrt()
}

fn finite(v: [f32; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// O que o piloto sabe de um lado, pelo que ouviu.
///
/// A regra que segura tudo: o piloto só muda de ideia com o que ouve. Depois de "Carro do lado
/// esquerdo." o silêncio quer dizer "continua lá"; por isso não é preciso repetir o mesmo
/// carro, nem dizer "Livre." quando se vê que ele se foi.
#[derive(Debug, Clone, Copy, Default)]
struct Known {
    /// Foi avisado (ou o aviso está para sair) e não ouviu "Livre.": desde quando.
    told_ms: Option<u64>,
    /// A última frase que ouviu a dizer que este lado está ocupado.
    heard_ms: Option<u64>,
}

/// Um dos lados do piloto.
#[derive(Debug, Default)]
struct Side {
    /// Desde quando há alguém sem falhas (para [`SIDE_HOLD_MS`]).
    since_ms: Option<u64>,
    /// Conta como ocupado, e quando se viu lá alguém pela última vez.
    taken: bool,
    last_ms: u64,
    /// O mesmo, mas ainda perto demais para se dizer "Livre." ([`CLEAR_LENGTH_M`]).
    last_near_ms: u64,
    /// Algum dos últimos que lá estiveram ia atrás do piloto.
    was_behind: bool,
    known: Known,
    /// Quem lá esteve há pouco e quando.
    cars: Vec<(usize, u64)>,
}

/// Quem está de um lado neste momento.
#[derive(Debug, Default)]
struct SideNow {
    cars: Vec<usize>,
    /// Há alguém ao lado ou quase ([`CLEAR_LENGTH_M`]).
    near: bool,
    /// Algum vai atrás do piloto.
    behind: bool,
}

impl SideNow {
    fn here(&self) -> bool {
        !self.cars.is_empty()
    }
}

impl Side {
    /// Lê quem está deste lado; `true` se é preciso avisar o piloto. `may_warn`: pode-se
    /// avisar já (senão, tenta-se outra vez no pacote seguinte).
    fn read(&mut self, now: &SideNow, now_ms: u64, may_warn: bool) -> bool {
        let mut warn = false;
        if !now.here() {
            self.since_ms = None;
            if self.taken && now_ms.saturating_sub(self.last_ms) >= CLEAR_HOLD_MS {
                self.taken = false;
            }
        } else {
            // Ocupado e o piloto sem saber não pode ser: avisa-se.
            self.taken &= self.known.told_ms.is_some();
            let since = *self.since_ms.get_or_insert(now_ms);
            if !self.taken && now_ms.saturating_sub(since) >= SIDE_HOLD_MS {
                self.cars
                    .retain(|&(_, t)| now_ms.saturating_sub(t) <= SAME_CAR_BACK_MS);
                let same = self.known.told_ms.is_some()
                    && now.cars.iter().all(|c| self.cars.iter().any(|k| k.0 == *c));
                warn = !same && may_warn;
                self.taken = same || may_warn;
                if warn {
                    self.known.told_ms = Some(now_ms);
                }
            }
            if self.taken {
                self.last_ms = now_ms;
                self.was_behind = now.behind;
                for &c in &now.cars {
                    match self.cars.iter_mut().find(|k| k.0 == c) {
                        Some(k) => k.1 = now_ms,
                        None => self.cars.push((c, now_ms)),
                    }
                }
            }
        }
        if now.near {
            self.last_near_ms = now_ms;
        }
        warn
    }

    /// Está livre e vale a pena dizê-lo: houve luta, o carro já se afastou, e foi há pouco.
    fn clear_due(&self, now_ms: u64) -> bool {
        let Some(told) = self.known.told_ms.filter(|_| !self.taken) else {
            return false;
        };
        self.was_behind
            && self.last_ms.saturating_sub(told) >= CLEAR_AFTER_MS
            && (CLEAR_HOLD_MS..=CLEAR_LATE_MS).contains(&now_ms.saturating_sub(self.last_near_ms))
    }

    /// Está lá alguém e o piloto não ouve nada deste lado há muito ([`STILL_THERE_MS`]).
    fn still_due(&self, now_ms: u64) -> bool {
        self.taken
            && self
                .known
                .heard_ms
                .is_some_and(|t| now_ms.saturating_sub(t) >= STILL_THERE_MS)
    }

    /// O piloto já não conta com este lado ocupado.
    fn forget(&mut self) {
        self.known = Known::default();
        self.cars.clear();
    }

    /// O piloto não chegou a ouvir o aviso deste lado: se o carro ainda lá está (ou voltar), é
    /// um aviso novo.
    fn lose(&mut self) {
        self.forget();
        self.taken = false;
    }
}

#[derive(Debug, Default)]
pub struct Spotter {
    /// Esquerda e direita.
    sides: [Side; 2],
    /// Quando se disse o último aviso.
    warned_ms: Option<u64>,
    /// Os lados ocupados, pela última frase que o piloto ouviu.
    picture: [bool; 2],
    /// A frase de lado que espera na fila do rádio.
    waiting: Option<Phrase>,
    /// A que está a ser dita, e o que o piloto sabia antes dela (se for cortada, volta a ser o
    /// que ele sabe).
    saying: Option<(Phrase, [Known; 2], [bool; 2])>,
    /// Antes disto não se tenta outra vez uma frase que o rádio deitou fora.
    retry_ms: u64,
    /// O piloto vai devagar demais (ver [`MIN_SPEED_MS`] e [`RESUME_SPEED_MS`]).
    slow: bool,
    /// Velocidade (m/s) de cada carro, do último pacote de movimento.
    speeds: Vec<f32>,
    /// Último aviso de carro parado ou lento por carro.
    car_said_ms: Vec<(usize, u64)>,
    /// Onde começam os setores 2 e 3 (m), aprendido com o carro do piloto.
    sector_start_m: [Option<f32>; 2],
    last_sector: Option<u8>,
    /// Setores com amarela e quando foi dita cada uma.
    yellow: [bool; 3],
    yellow_said_ms: [Option<u64>; 3],
    /// Disse-se uma amarela desde o último "Pista livre." (sem ela, não há "Pista livre.").
    yellow_announced: bool,
    last_stopped_ms: Option<u64>,
    /// Quando se disse a bandeira azul.
    blue_said_ms: Option<u64>,
    safety_car: bool,
    /// Volta de formação, grelha antes da partida ou contrarrelógio (fantasmas): só as
    /// bandeiras; nada de carros ao lado, parados ou lentos.
    quiet_cars: bool,
    last_ms: Option<u64>,
}

impl Spotter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Esquece tudo (sessão nova).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Safety Car ou VSC em pista: não há avisos de carro lento (vão todos devagar) nem
    /// de amarelas (o Safety Car já foi dito).
    pub fn set_safety_car(&mut self, on: bool) {
        self.safety_car = on;
    }

    /// Volta de formação, grelha ou contrarrelógio: sem avisos de outros carros.
    pub fn set_quiet_cars(&mut self, on: bool) {
        self.quiet_cars = on;
    }

    /// Flashback: o que estava a contar era de uma linha do tempo apagada. Guarda só onde
    /// começam os setores e o modo (Safety Car, carros calados).
    pub fn on_flashback(&mut self) {
        let keep = (
            self.sector_start_m,
            self.speeds.clone(),
            self.safety_car,
            self.quiet_cars,
        );
        self.reset();
        (
            self.sector_start_m,
            self.speeds,
            self.safety_car,
            self.quiet_cars,
        ) = keep;
    }

    /// Se o relógio de quem chama voltar atrás (gravações), é como um flashback.
    fn clock(&mut self, now_ms: u64) {
        if self.last_ms.is_some_and(|t| now_ms < t) {
            self.on_flashback();
        }
        self.last_ms = Some(now_ms);
    }

    /// Pacote de movimento: carros ao lado. `laps`: o último pacote das voltas (quem está
    /// em pista e quem está nas boxes). `radio`: o que foi feito das frases de lado já entregues
    /// ([`Radio::of`]); quem chama diz também cada frase que começa ([`Self::on_air`]).
    pub fn on_motion(
        &mut self,
        player: usize,
        cars: &[CarPose],
        laps: &[CarLap],
        radio: Radio,
        now_ms: u64,
    ) -> Vec<SpotCall> {
        self.clock(now_ms);
        if !radio.saying {
            self.saying = None;
        }
        if !radio.waiting
            && let Some(p) = self.waiting.take()
        {
            // Saiu da fila sem se dizer: ninguém a ouviu.
            self.unheard(p, [false; 2]);
            self.retry_ms = now_ms.saturating_add(RETRY_MS);
        }
        self.speeds = cars
            .iter()
            .map(|c| if finite(c.vel) { speed(c.vel) } else { 0.0 })
            .collect();
        // Uma frase na fila de que já não se sabe (a linha do tempo recomeçou): fora.
        let mut out = Vec::new();
        if radio.waiting && self.waiting.is_none() {
            out.push(SpotCall::withdraw());
        }
        let Some(me) = cars.get(player).copied() else {
            return out;
        };
        let me_lap = laps.get(player).copied().unwrap_or_default();
        self.slow = self.speeds[player]
            < if self.slow {
                RESUME_SPEED_MS
            } else {
                MIN_SPEED_MS
            };
        let ok = finite(me.pos)
            && finite(me.forward)
            && finite(me.right)
            && !self.slow
            && !me_lap.in_pits
            && !self.quiet_cars;
        if !ok {
            // Parado, nas boxes ou calado: não se diz "Livre." (não se sabe se está). Se
            // continuar lá alguém quando o piloto voltar a andar, avisa-se de novo.
            out.extend(self.forget_sides());
            return out;
        }
        let mut now = [SideNow::default(), SideNow::default()];
        for (i, c) in cars.iter().enumerate() {
            if i == player || !finite(c.pos) {
                continue;
            }
            // Só carros em pista (fora das boxes) e a correr.
            match laps.get(i) {
                Some(l) if l.active && !l.in_pits => {}
                _ => continue,
            }
            let r = [
                c.pos[0] - me.pos[0],
                c.pos[1] - me.pos[1],
                c.pos[2] - me.pos[2],
            ];
            if r[1].abs() > HEIGHT_MAX_M {
                continue;
            }
            let along = dot(r, me.forward);
            let lateral = dot(r, me.right);
            if along.abs() < CLEAR_LENGTH_M && (SIDE_MIN_M..=SIDE_MAX_M).contains(&lateral.abs()) {
                let side = &mut now[usize::from(lateral > 0.0)];
                side.near = true;
                if along.abs() < CAR_LENGTH_M {
                    side.cars.push(i);
                    side.behind |= along <= 0.0;
                }
            }
        }
        out.extend(self.update_sides(&now, now_ms));
        out
    }

    /// O rádio começou a dizer uma frase, de qualquer especialista. `cut`: calou a que estava a
    /// ser dita. Só aqui é que uma frase de lado conta como ouvida.
    pub fn on_air(&mut self, m: &Message, cut: bool, now_ms: u64) {
        let new = self
            .waiting
            .take_if(|p| m.key == SIDE_KEY && p.text == m.text);
        if let Some((old, known, picture)) = self.saying.take().filter(|_| cut) {
            // Não se ouviu inteira: o piloto fica com o que sabia antes dela.
            let covered = new
                .filter(|n| n.kind == Kind::Warning)
                .map_or([false; 2], |n| n.sides);
            if old.kind == Kind::Warning {
                self.unheard(old, covered);
            } else {
                for ((side, known), covered) in self.sides.iter_mut().zip(known).zip(covered) {
                    if !covered {
                        side.known = known;
                    }
                }
            }
            self.picture = picture;
        }
        let Some(p) = new else {
            return;
        };
        let before = (
            [self.sides[0].known, self.sides[1].known],
            std::mem::replace(&mut self.picture, p.sides),
        );
        self.saying = Some((p, before.0, before.1));
        for k in 0..2 {
            let known = &mut self.sides[k].known;
            match (p.kind, p.sides[k]) {
                (Kind::Clear, true) => self.sides[k].forget(),
                // "Livre à esquerda." também diz que à direita não está.
                (Kind::Clear, false) => known.heard_ms = known.told_ms.map(|_| now_ms),
                (_, true) => {
                    known.told_ms.get_or_insert(now_ms);
                    known.heard_ms = Some(now_ms);
                }
                _ => {}
            }
            if p.kind == Kind::Clear {
                self.picture[k] = self.sides[k].known.told_ms.is_some();
            }
        }
        if p.kind == Kind::Warning {
            self.warned_ms = Some(now_ms);
        }
    }

    /// O piloto não ouviu esta frase. Um aviso não conta como dado, a não ser nos lados que a
    /// frase seguinte também diz (`covered`).
    fn unheard(&mut self, p: Phrase, covered: [bool; 2]) {
        for ((side, said), covered) in self.sides.iter_mut().zip(p.sides).zip(covered) {
            if p.kind == Kind::Warning && said && !covered {
                side.lose();
            }
        }
    }

    fn forget_sides(&mut self) -> Vec<SpotCall> {
        self.sides = Default::default();
        self.picture = [false; 2];
        if let Some((_, known, picture)) = &mut self.saying {
            (*known, *picture) = Default::default();
        }
        self.warned_ms = None;
        self.take_back()
    }

    /// A frase que esperava já não vale.
    fn take_back(&mut self) -> Vec<SpotCall> {
        self.waiting
            .take()
            .map(|_| SpotCall::withdraw())
            .into_iter()
            .collect()
    }

    /// Entrega uma frase ao rádio, no lugar da que esperava.
    fn say(&mut self, p: Phrase) -> Vec<SpotCall> {
        self.waiting = Some(p);
        vec![p.call()]
    }

    /// Avisa de quem está nestes lados.
    fn warn(&mut self, sides: [bool; 2], now_ms: u64) -> Vec<SpotCall> {
        let p = Phrase::there(Kind::Warning, sides);
        if let Some(old) = self.waiting {
            self.unheard(old, sides);
        }
        // Já se está a dizer isto mesmo: não se corta a si própria.
        if self.saying.is_some_and(|(q, ..)| q.text == p.text) {
            for (side, _) in self.sides.iter_mut().zip(sides).filter(|x| x.1) {
                side.known.heard_ms = Some(now_ms);
            }
            self.picture = sides;
            return self.take_back();
        }
        self.say(p)
    }

    /// Que lado ficou livre, se vale a pena dizê-lo.
    fn clear_now(&self, now: &[SideNow; 2], now_ms: u64) -> Option<Phrase> {
        let k = (0..2).find(|&k| self.sides[k].clear_due(now_ms))?;
        let other = 1 - k;
        let mut sides = [true; 2];
        sides[other] = !self.sides[other].taken && !now[other].near;
        let text = match sides {
            [true, true] => CLEAR,
            [true, false] => CLEAR_LEFT,
            _ => CLEAR_RIGHT,
        };
        Some(Phrase {
            kind: Kind::Clear,
            text,
            sides,
        })
    }

    /// "Ainda lá está.", se é altura de o lembrar; se o piloto conta com outra coisa (dos três
    /// lado a lado, um já se foi), diz-se de que lado. `here`: quem lá está agora.
    fn still_now(&self, here: [bool; 2], now_ms: u64) -> Option<Phrase> {
        if !(0..2).any(|k| here[k] && self.sides[k].still_due(now_ms)) {
            return None;
        }
        let mut p = Phrase::there(Kind::Still, here);
        if here == self.picture {
            p.text = STILL_THERE;
        }
        Some(p)
    }

    fn update_sides(&mut self, now: &[SideNow; 2], now_ms: u64) -> Vec<SpotCall> {
        let may_speak = now_ms >= self.retry_ms;
        let warn = [0, 1].map(|k| self.sides[k].read(&now[k], now_ms, may_speak));
        let here = [0, 1].map(|k| self.sides[k].taken && now[k].here());
        if warn[0] || warn[1] {
            // Só conta quem está lá agora: "Três lado a lado." com um lado vazio tira ao piloto
            // o lugar que ele tem.
            return self.warn(here, now_ms);
        }
        if let Some(p) = self.waiting.filter(|p| p.kind == Kind::Warning) {
            // Ainda não se disse; se o carro já saiu, o piloto não foi avisado dele.
            let mut left = p.sides;
            for k in 0..2 {
                let gone = !self.sides[k].taken || (!here[k] && p.sides[1 - k] && here[1 - k]);
                left[k] &= !gone;
            }
            if left == p.sides {
                return Vec::new();
            }
            if left != [false; 2] {
                return self.warn(left, now_ms);
            }
            self.unheard(p, left);
            return self.take_back();
        }
        let settled = self
            .warned_ms
            .is_none_or(|t| now_ms.saturating_sub(t) >= CLEAR_GAP_MS);
        let next = self
            .clear_now(now, now_ms)
            .filter(|_| settled)
            .or_else(|| self.still_now(here, now_ms));
        match (next, self.waiting) {
            (Some(p), Some(old)) if p.text == old.text && p.kind == old.kind => Vec::new(),
            (Some(p), _) if may_speak => self.say(p),
            // À beira do limite, a entrar e a sair: o lembrete não perde a vez.
            (None, Some(old))
                if old.text == STILL_THERE
                    && (0..2).any(|k| old.sides[k] && self.sides[k].taken) =>
            {
                Vec::new()
            }
            (None, Some(_)) => self.take_back(),
            _ => Vec::new(),
        }
    }

    /// Pacote das voltas: carro parado ou lento à frente; aprende onde começam os setores.
    /// `ref_speed`: velocidade (m/s) da volta de referência do piloto a uma distância da
    /// volta; sem referência não há avisos de carro lento.
    pub fn on_lap_data(
        &mut self,
        player: usize,
        laps: &[CarLap],
        track_length_m: f32,
        ref_speed: &dyn Fn(f32) -> Option<f32>,
        now_ms: u64,
    ) -> Vec<SpotCall> {
        self.clock(now_ms);
        let mut out = Vec::new();
        let Some(me) = laps.get(player).copied() else {
            return out;
        };
        // Onde muda de setor (só para a frente na volta; um flashback não estraga).
        if let Some(s) = self.last_sector
            && s.checked_add(1) == Some(me.sector)
            && (1..=2).contains(&me.sector)
            && me.lap_distance_m.is_finite()
            && me.lap_distance_m > 0.0
        {
            self.sector_start_m[usize::from(me.sector) - 1] = Some(me.lap_distance_m);
        }
        self.last_sector = Some(me.sector);

        let my_speed = self.speeds.get(player).copied().unwrap_or(0.0);
        if me.in_pits
            || self.quiet_cars
            || !me.active
            || my_speed < MIN_SPEED_MS
            || !(track_length_m.is_finite() && track_length_m > 0.0)
            || !me.lap_distance_m.is_finite()
        {
            return out;
        }
        self.car_said_ms
            .retain(|&(_, t)| now_ms.saturating_sub(t) < SAME_CAR_MS);
        // O mais perto primeiro; um aviso de cada vez.
        let mut best: Option<(f32, usize, &'static str)> = None;
        for (i, l) in laps.iter().enumerate() {
            if i == player || !l.active || l.in_pits || !l.lap_distance_m.is_finite() {
                continue;
            }
            let Some(&v) = self.speeds.get(i) else {
                continue;
            };
            let ahead = (l.lap_distance_m - me.lap_distance_m).rem_euclid(track_length_m);
            if !(AHEAD_MIN_M..=AHEAD_MAX_M).contains(&ahead) {
                continue;
            }
            let text = if v < STOPPED_MS {
                if self
                    .last_stopped_ms
                    .is_some_and(|t| now_ms.saturating_sub(t) < STOPPED_GAP_MS)
                {
                    continue;
                }
                CAR_STOPPED
            } else if !self.safety_car
                && my_speed >= SLOW_PLAYER_MIN_MS
                && ref_speed(l.lap_distance_m).is_some_and(|r| v < r * SLOW_RATIO)
            {
                SLOW_CAR
            } else {
                continue;
            };
            if self.car_said_ms.iter().any(|&(c, _)| c == i) {
                continue;
            }
            if best.is_none_or(|(d, _, _)| ahead < d) {
                best = Some((ahead, i, text));
            }
        }
        if let Some((_, i, text)) = best {
            self.car_said_ms.push((i, now_ms));
            if text == CAR_STOPPED {
                self.last_stopped_ms = Some(now_ms);
            }
            out.push(if text == CAR_STOPPED {
                SpotCall {
                    urgent: true,
                    ..SpotCall::new("spotter.parado", text, Priority::Critical, 4_000)
                }
            } else {
                SpotCall {
                    only_now: true,
                    ..SpotCall::new("spotter.lento", text, Priority::High, 3_000)
                }
            });
        }
        out
    }

    /// Zonas dos comissários (início da zona em fração da volta, bandeira: 3 = amarela).
    /// Sem saber ainda onde começam os setores (primeira volta), não diz nada.
    pub fn on_marshal_zones(
        &mut self,
        zones: &[(f32, i8)],
        track_length_m: f32,
        now_ms: u64,
    ) -> Vec<SpotCall> {
        self.clock(now_ms);
        let mut out = Vec::new();
        let (Some(s2), Some(s3)) = (self.sector_start_m[0], self.sector_start_m[1]) else {
            return out;
        };
        if !(track_length_m.is_finite() && track_length_m > 0.0) {
            return out;
        }
        let mut now = [false; 3];
        for &(start, flag) in zones {
            if flag != 3 || !start.is_finite() {
                continue;
            }
            let d = start.clamp(0.0, 1.0) * track_length_m;
            let sector = if d < s2 {
                0
            } else if d < s3 {
                1
            } else {
                2
            };
            now[sector] = true;
        }
        for s in 0..3 {
            if now[s]
                && !self.safety_car
                && !self.yellow[s]
                && self.yellow_said_ms[s]
                    .is_none_or(|t| now_ms.saturating_sub(t) >= YELLOW_REPEAT_MS)
            {
                self.yellow_said_ms[s] = Some(now_ms);
                self.yellow_announced = true;
                let key = [
                    "spotter.amarela.1",
                    "spotter.amarela.2",
                    "spotter.amarela.3",
                ][s];
                out.push(SpotCall::new(
                    key,
                    YELLOW[s],
                    Priority::Critical,
                    YELLOW_TTL_MS,
                ));
            }
        }
        self.yellow = now;
        // As amarelas ditas acabaram (sem Safety Car, que tem o seu "Bandeira verde.").
        if self.yellow_announced && !now.iter().any(|&y| y) && !self.safety_car {
            self.yellow_announced = false;
            out.push(SpotCall::new(
                TRACK_CLEAR_KEY,
                TRACK_CLEAR,
                Priority::High,
                5_000,
            ));
        }
        out
    }

    /// Há uma amarela (ou Safety Car): "Pista livre." que ainda espere já não é verdade.
    pub fn track_is_yellow(&self) -> bool {
        self.safety_car || self.yellow.iter().any(|&y| y)
    }

    /// "Pista livre." não se chegou a dizer: as amarelas que o piloto ouviu continuam por
    /// levantar (com Safety Car, é a "Bandeira verde." que o diz).
    pub fn track_clear_unheard(&mut self) {
        self.yellow_announced = !self.safety_car;
    }

    /// "Bandeira azul." não se chegou a dizer, e já lá não está: a próxima é nova.
    pub fn blue_unheard(&mut self) {
        self.blue_said_ms = None;
    }

    /// Bandeira vermelha (evento do jogo).
    pub fn red_flag(&self) -> SpotCall {
        SpotCall::new("spotter.vermelha", RED_FLAG, Priority::Critical, 10_000)
    }

    /// Bandeira que o jogo mostra ao carro do piloto (F1 25: `m_vehicleFiaFlags`; 2 = azul).
    pub fn own_flag(&mut self, flag: i8, now_ms: u64) -> Option<SpotCall> {
        self.clock(now_ms);
        if flag != 2
            || self.safety_car
            || self.quiet_cars
            || self
                .blue_said_ms
                .is_some_and(|t| now_ms.saturating_sub(t) < BLUE_REPEAT_MS)
        {
            return None;
        }
        self.blue_said_ms = Some(now_ms);
        Some(SpotCall::new(BLUE_KEY, BLUE, Priority::High, 5_000))
    }

    /// Evento do Safety Car. A especificação do F1 25 diz: tipo 1 = Safety Car, 2 = virtual,
    /// 3 = volta de formação; acontecimento 1 = a recolher. A entrada e a bandeira verde já
    /// se dizem pelo estado da sessão ([`crate::conditions`]).
    pub fn safety_car_event(&self, kind: u8, event: u8) -> Option<SpotCall> {
        let text = match (kind, event) {
            (1, 1) => SAFETY_CAR_IN,
            (2, 1) => VSC_ENDING,
            _ => return None,
        };
        Some(SpotCall::new(
            "spotter.recolhe",
            text,
            Priority::High,
            6_000,
        ))
    }

    /// Bandeira de xadrez (evento do jogo).
    pub fn chequered(&self) -> SpotCall {
        SpotCall::new("spotter.xadrez", CHEQUERED, Priority::High, 10_000)
    }
}

#[cfg(test)]
mod tests;
