//! Spotter (passo 3.5, parte 2): carros ao lado, carro parado ou lento à frente e bandeiras.
//!
//! Carros ao lado: avisa sempre, a tempo, quem chega a um lado que estava livre, e cala-se no
//! resto (o mesmo carro que sai e volta, "Livre." depois de uma passagem rápida). "O mesmo
//! carro" é um de que já se falou: quem chegou com o lado ocupado por outro nunca foi anunciado,
//! e avisa-se quando volta ou quando fica lá sozinho. Só conta como dito o que o rádio disse
//! mesmo ([`Spotter::on_air`]): um aviso espera na fila enquanto o carro lá estiver, e o que se
//! cortou ou se perdeu volta a dizer-se; o mesmo para um carro parado ou lento à frente. Um
//! simulador de pelotão nos testes (`tests/pelotao.rs`) conta as frases por volta e confirma que
//! nenhum aviso se perde nem se atrasa.
//!
//! Só usa telemetria publicada pelo jogo (no F1 25: posições e direções de todos os carros no
//! pacote de movimento, distância na volta de cada carro no pacote das voltas, zonas dos
//! comissários no pacote de sessão e os eventos de bandeira vermelha e de xadrez). Diz só
//! frases já gravadas nas 4 línguas (`spot.*`, `flag.*`; ver [`crate::speech`]).
//!
//! ⚠️ POR CONFIRMAR no PC do Diogo com o F1 25: o comprimento usado para "ao lado"
//! ([`CAR_LENGTH_M`]), as larguras ([`SIDE_MIN_M`], [`SIDE_MAX_M`], [`CLEAR_SIDE_M`]), o sentido de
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
/// … por mais aberto que vá, até esta distância lateral (m, cerca da largura da pista): um carro
/// roda com roda que abriu a linha para além de [`SIDE_MAX_M`] continua lá, e pode voltar a fechar.
pub const CLEAR_SIDE_M: f32 = 12.0;
/// "Livre." só interessa até este tempo (ms) depois de o carro se afastar.
pub const CLEAR_LATE_MS: u64 = 5_000;
/// O mesmo carro que sai e volta ao mesmo lado antes deste tempo (ms) não se repete: o piloto
/// foi avisado dele e não ouviu "Livre.". Outro carro, ou um de que nunca se falou, diz-se sempre.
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
/// Um "repete" depois de uma frase de lado espera este tempo (ms) por uma altura para se dizer.
pub const ASKED_MS: u64 = 15_000;

/// Chave das frases de lado (a nova toma o lugar da que espera ou da que está a ser dita).
pub const SIDE_KEY: &str = "spotter.lado";
/// Validade de uma amarela na fila (ms): dá para esperar pelos carros ao lado, que lhe passam à
/// frente, e pelas outras bandeiras.
const YELLOW_TTL_MS: u64 = 10_000;
/// Chaves das frases que deixam de valer antes de caducarem (ver [`Spotter::track_is_yellow`]
/// e [`Spotter::own_flag`]).
pub const TRACK_CLEAR_KEY: &str = "spotter.pista_livre";
pub const BLUE_KEY: &str = "spotter.azul";
/// Chaves das amarelas, por setor.
pub const YELLOW_KEYS: [&str; 3] = [
    "spotter.amarela.1",
    "spotter.amarela.2",
    "spotter.amarela.3",
];
/// Chaves do que se diz uma vez só, quando chega o evento do jogo.
pub const RED_KEY: &str = "spotter.vermelha";
pub const CHEQUERED_KEY: &str = "spotter.xadrez";
pub const COMING_IN_KEY: &str = "spotter.recolhe";

/// Carro parado: abaixo desta velocidade (m/s, ~15 km/h).
pub const STOPPED_MS: f32 = 4.2;
/// Carro parado ou lento: só se está à frente entre estas distâncias na volta (m).
pub const AHEAD_MIN_M: f32 = 30.0;
pub const AHEAD_MAX_M: f32 = 400.0;
/// Na partida, um carro da grelha que ainda não se mexeu (vai a menos do que isto, em m/s) só conta
/// como parado depois deste tempo (ms) desde as luzes: pode só ter reagido tarde…
pub const GRID_STILL_MS: f32 = 0.5;
pub const GRID_REACT_MS: u64 = 1_200;
/// … e um que já rola, mas ainda abaixo de [`STOPPED_MS`], depois deste.
pub const GRID_ROLL_MS: u64 = 2_000;
/// Quem fica preso na grelha avisa-se até mais perto (m): anda-se devagar, e esperou-se.
pub const GRID_MIN_M: f32 = 10.0;
/// Carro lento: o piloto vai a mais do que isto (m/s, ~120 km/h)…
pub const SLOW_PLAYER_MIN_MS: f32 = 33.3;
/// … e o outro vai a menos do que esta fração da velocidade da volta de referência do
/// piloto **no ponto onde o outro está** (uma curva lenta não é um carro lento).
pub const SLOW_RATIO: f32 = 0.5;
/// Só se aprende onde começa um setor se o piloto não avançou mais do que isto (m) desde o pacote
/// anterior.
const SECTOR_STEP_M: f32 = 200.0;
/// Entre dois avisos de carro parado (ms), mesmo que sejam carros diferentes (acidente
/// com vários carros: diz-se uma vez).
pub const STOPPED_GAP_MS: u64 = 10_000;
/// O mesmo carro parado ou lento não se repete antes deste tempo (ms), se o piloto ouviu o
/// aviso. "Carro lento à frente." não cala "Carro parado na pista, cuidado." do mesmo carro.
pub const SAME_CAR_MS: u64 = 30_000;
/// Validade (ms) e chave de cada um desses avisos. Se caducar sem se ouvir, tenta-se outra vez.
const STOPPED_TTL_MS: u64 = 4_000;
const SLOW_TTL_MS: u64 = 3_000;
const STOPPED_KEY: &str = "spotter.parado";
const SLOW_KEY: &str = "spotter.lento";
/// Uma amarela que se apaga e volta no mesmo setor não se repete logo antes deste tempo (ms):
/// pode estar a oscilar…
pub const YELLOW_REPEAT_MS: u64 = 20_000;
/// … mas, se o piloto ouviu "Pista livre." (ou não chegou a ouvir a amarela), basta ela ficar
/// acesa este tempo (ms) para se dizer.
pub const YELLOW_STAYS_MS: u64 = 3_000;
/// Uma amarela só conta como apagada depois deste tempo (ms): é quando se diz "Pista livre.". Se
/// voltar antes, é a mesma, e não se diz nada.
pub const YELLOW_OFF_MS: u64 = 2_500;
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
    /// Responde a um "repete" feito neste momento: não é urgente.
    asked_ms: Option<u64>,
}

impl Phrase {
    /// Há alguém nestes lados.
    fn there(kind: Kind, sides: [bool; 2]) -> Self {
        let text = match sides {
            [true, true] => THREE_WIDE,
            [true, false] => LEFT,
            _ => RIGHT,
        };
        Phrase {
            kind,
            text,
            sides,
            asked_ms: None,
        }
    }

    fn call(&self) -> SpotCall {
        let priority = match self.kind {
            Kind::Still => Priority::High,
            _ if self.asked_ms.is_some() => Priority::High,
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

/// A menos de tantos segundos do carro da frente, o piloto trava por causa dele.
pub const CLOSE_AHEAD_S: f32 = 1.0;

/// Há um carro em pista logo à frente do piloto, a menos de [`CLOSE_AHEAD_S`] à velocidade
/// `speed_ms` (m/s) a que ele vai? Conta quem lá está, mesmo que seja para dobrar.
pub fn close_ahead(player: usize, laps: &[CarLap], track_length_m: f32, speed_ms: f32) -> bool {
    let Some(me) = laps.get(player) else {
        return false;
    };
    laps.iter().enumerate().any(|(i, l)| {
        // Sem pista ou sem distância isto dá NaN, que não está em intervalo nenhum.
        let ahead_m = (l.lap_distance_m - me.lap_distance_m).rem_euclid(track_length_m);
        i != player && l.active && !l.in_pits && (0.0..=speed_ms * CLOSE_AHEAD_S).contains(&ahead_m)
    })
}

/// O mesmo, medido no tempo: `until` diz quanto se demora (ms) de um sítio da pista a outro, e conta quem
/// vai onde o piloto só chega daqui a [`CLOSE_AHEAD_S`]. Em metros, numa travagem, um carro a segundo e meio
/// já parecia logo à frente: ele vai a acelerar e o piloto quase parado. `None`: não se sabe.
pub fn close_ahead_in_time(
    player: usize,
    laps: &[CarLap],
    until: impl Fn(f32, f32) -> Option<u32>,
) -> Option<bool> {
    let me = laps.get(player)?;
    let others = laps.iter().enumerate();
    let mut others = others.filter(|(i, l)| *i != player && l.active && !l.in_pits);
    others.try_fold(false, |close, (_, l)| {
        let ms = until(me.lap_distance_m, l.lap_distance_m)?;
        Some(close || ms as f32 <= CLOSE_AHEAD_S * 1_000.0)
    })
}

/// A menos de tantos segundos do carro de trás, levantar o pé era levar com ele.
pub const CLOSE_BEHIND_S: f32 = 1.0;

/// Há um carro em pista logo atrás do piloto, a menos de [`CLOSE_BEHIND_S`] à velocidade `speed_ms`
/// (m/s) a que ele vai? O mesmo que [`close_ahead`], para o outro lado.
pub fn close_behind(player: usize, laps: &[CarLap], track_length_m: f32, speed_ms: f32) -> bool {
    let Some(me) = laps.get(player) else {
        return false;
    };
    laps.iter().enumerate().any(|(i, l)| {
        let behind_m = (me.lap_distance_m - l.lap_distance_m).rem_euclid(track_length_m);
        i != player
            && l.active
            && !l.in_pits
            && (0.0..=speed_ms * CLOSE_BEHIND_S).contains(&behind_m)
    })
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

/// Um carro que esteve há pouco de um lado do piloto.
#[derive(Debug, Clone, Copy)]
struct Seen {
    car: usize,
    /// Quando se viu lá pela última vez.
    last_ms: u64,
    /// O mesmo, contando também enquanto abre a linha sem se ir embora ([`CLEAR_SIDE_M`]).
    near_ms: u64,
    /// Estava lá quando o piloto ouviu dizer que este lado está ocupado: quando foi. Sem isto, o
    /// silêncio não quer dizer nada sobre este carro.
    told_ms: Option<u64>,
}

/// Um dos lados do piloto.
#[derive(Debug, Default)]
struct Side {
    /// Desde quando há alguém sem falhas (para [`SIDE_HOLD_MS`]).
    since_ms: Option<u64>,
    /// Conta como ocupado, e quando se viu lá alguém pela última vez.
    taken: bool,
    last_ms: u64,
    /// O mesmo, mas ainda perto demais para se dizer "Livre." ([`CLEAR_LENGTH_M`]): quando foi, e se
    /// está lá agora.
    last_near_ms: u64,
    near: bool,
    /// Algum dos últimos que lá estiveram ia atrás do piloto, ou ficou para trás depois de abrir a
    /// linha.
    was_behind: bool,
    known: Known,
    /// Quem lá esteve há pouco.
    cars: Vec<Seen>,
    /// Desde quando só lá está quem nunca foi anunciado (o anunciado foi-se embora).
    untold_ms: Option<u64>,
}

/// Quem está de um lado neste momento.
#[derive(Debug, Default)]
struct SideNow {
    cars: Vec<usize>,
    /// Há alguém ao lado ou quase ([`CLEAR_LENGTH_M`], [`CLEAR_SIDE_M`]).
    near: bool,
    /// Algum vai atrás do piloto.
    behind: bool,
    /// Os que estão perto mas não ao lado, e se vão atrás do piloto.
    almost: Vec<(usize, bool)>,
}

impl SideNow {
    fn here(&self) -> bool {
        !self.cars.is_empty()
    }
}

impl Side {
    /// O piloto sabe deste carro: ouviu falar dele e viu-se aqui há pouco.
    fn told(&self, car: usize, now_ms: u64) -> bool {
        self.cars.iter().any(|k| {
            k.car == car
                && k.told_ms.is_some()
                && now_ms.saturating_sub(k.last_ms) <= SAME_CAR_BACK_MS
        })
    }

    /// Lê quem está deste lado; `true` se é preciso avisar o piloto. `may_warn`: pode-se
    /// avisar já (senão, tenta-se outra vez no pacote seguinte). `coming`: um aviso deste lado
    /// já espera para se dizer.
    fn read(&mut self, now: &SideNow, now_ms: u64, may_warn: bool, coming: bool) -> bool {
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
            if !self.taken {
                if now_ms.saturating_sub(since) >= SIDE_HOLD_MS {
                    let same = self.known.told_ms.is_some()
                        && now.cars.iter().all(|&c| self.told(c, now_ms));
                    warn = !same && may_warn;
                    self.taken = same || may_warn;
                    if warn {
                        self.known.told_ms = Some(now_ms);
                    }
                }
            } else if coming || now.cars.iter().any(|&c| self.told(c, now_ms)) {
                self.untold_ms = None;
            } else {
                // O piloto viu ir-se embora o carro de que ouviu falar; deste não sabe nada.
                let alone = *self.untold_ms.get_or_insert(now_ms);
                warn = may_warn && now_ms.saturating_sub(alone) >= CLEAR_HOLD_MS;
            }
            if self.taken {
                self.last_ms = now_ms;
                self.was_behind = now.behind;
                self.cars
                    .retain(|k| now_ms.saturating_sub(k.last_ms) <= SAME_CAR_BACK_MS);
                for &car in &now.cars {
                    match self.cars.iter_mut().find(|k| k.car == car) {
                        Some(k) => (k.last_ms, k.near_ms) = (now_ms, now_ms),
                        None => self.cars.push(Seen {
                            car,
                            last_ms: now_ms,
                            near_ms: now_ms,
                            told_ms: None,
                        }),
                    }
                }
            }
        }
        // Quem só abriu a linha ainda não se foi embora: se entretanto ficou para trás, o piloto
        // deixou de o ver.
        for &(car, behind) in &now.almost {
            if let Some(k) = self
                .cars
                .iter_mut()
                .find(|k| k.car == car && now_ms.saturating_sub(k.near_ms) <= CLEAR_HOLD_MS)
            {
                k.near_ms = now_ms;
                self.was_behind |= behind;
            }
        }
        self.near = now.near;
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

    /// O piloto ouviu dizer que este lado está ocupado: fica a saber de quem lá está.
    fn heard(&mut self, now_ms: u64) {
        self.known.told_ms.get_or_insert(now_ms);
        self.known.heard_ms = Some(now_ms);
        self.untold_ms = None;
        for k in self.cars.iter_mut().filter(|k| k.last_ms == self.last_ms) {
            k.told_ms.get_or_insert(now_ms);
        }
    }

    /// A última frase cortou-se a meio: o piloto fica com o que sabia antes dela.
    fn unhear(&mut self, before: Known) {
        self.known = before;
        for k in &mut self.cars {
            k.told_ms = k
                .told_ms
                .filter(|&t| before.heard_ms.is_some_and(|h| t <= h));
        }
    }

    /// O piloto já não conta com este lado ocupado.
    fn forget(&mut self) {
        self.known = Known::default();
        self.cars.clear();
        self.untold_ms = None;
    }

    /// O piloto não chegou a ouvir o aviso deste lado: se o carro ainda lá está (ou voltar), é
    /// um aviso novo.
    fn lose(&mut self) {
        self.forget();
        self.taken = false;
    }
}

/// Um aviso de carro parado ou lento à frente.
#[derive(Debug, Clone, Copy)]
struct Ahead {
    car: usize,
    stopped: bool,
    /// Quando se entregou ao rádio, e quando se começou a dizer.
    ms: u64,
    heard_ms: Option<u64>,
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
    /// O piloto pediu para repetir a última frase de lado ([`Self::ask_again`]).
    asked_ms: Option<u64>,
    /// O piloto vai devagar demais (ver [`MIN_SPEED_MS`] e [`RESUME_SPEED_MS`]).
    slow: bool,
    /// Velocidade (m/s) de cada carro, do último pacote de movimento.
    speeds: Vec<f32>,
    /// Os avisos de carro parado ou lento que ainda contam.
    ahead: Vec<Ahead>,
    /// Está a dizer-se um deles, desde quando.
    ahead_on_air_ms: Option<u64>,
    /// Há agora um carro parado ou lento à frente, dito ou não ([`Self::slow_ahead`]).
    slow_ahead: bool,
    /// Quando se apagaram as luzes, e que carros ainda não arrancaram ([`GRID_REACT_MS`]).
    grid: Option<(u64, Vec<bool>)>,
    /// Onde começam os setores 2 e 3 (m), aprendido com o carro do piloto.
    sector_start_m: [Option<f32>; 2],
    /// O setor e a distância na volta do pacote anterior.
    last_sector: Option<(u8, f32)>,
    /// Setores com amarela (ou apagada há menos de [`YELLOW_OFF_MS`]), quando se viu lá pela última
    /// vez, desde quando (sem Safety Car), e quando se entregou cada uma.
    yellow: [bool; 3],
    yellow_last_ms: [u64; 3],
    yellow_since_ms: [u64; 3],
    yellow_said_ms: [Option<u64>; 3],
    /// O piloto ouviu a amarela deste setor, e não ouviu "Pista livre." depois.
    yellow_heard: [bool; 3],
    /// Disse-se uma amarela desde o último "Pista livre." (sem ela, não há "Pista livre.").
    yellow_announced: bool,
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
        if on {
            // O que lá ficar depois da "Bandeira verde." é novidade; o que se apagar com ela, já
            // ela o diz.
            self.yellow_heard = [false; 3];
            self.yellow_announced = false;
        }
        self.safety_car = on;
    }

    /// Volta de formação, grelha ou contrarrelógio: sem avisos de outros carros.
    pub fn set_quiet_cars(&mut self, on: bool) {
        if self.quiet_cars && !on {
            self.lights_out(self.last_ms.unwrap_or_default());
        }
        self.quiet_cars = on;
    }

    /// As luzes apagaram-se aos `at_ms` (o evento do jogo, o fim do silêncio da grelha, ou um
    /// flashback para esse momento): ainda ninguém arrancou.
    pub fn lights_out(&mut self, at_ms: u64) {
        self.grid = Some((at_ms, vec![true; self.speeds.len()]));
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
        if let Some((_, on_grid)) = &mut self.grid {
            for (g, &v) in on_grid.iter_mut().zip(&self.speeds) {
                *g &= v < STOPPED_MS;
            }
        }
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
            if along.abs() < CLEAR_LENGTH_M && lateral.abs() <= CLEAR_SIDE_M {
                let side = &mut now[usize::from(lateral > 0.0)];
                side.near = true;
                if along.abs() < CAR_LENGTH_M && (SIDE_MIN_M..=SIDE_MAX_M).contains(&lateral.abs())
                {
                    side.cars.push(i);
                    side.behind |= along <= 0.0;
                } else {
                    side.almost.push((i, along <= 0.0));
                }
            }
        }
        out.extend(self.update_sides(&now, now_ms));
        out
    }

    /// O rádio começou a dizer uma frase, de qualquer especialista. `cut`: calou a que estava a
    /// ser dita. Só aqui é que uma frase de lado conta como ouvida.
    pub fn on_air(&mut self, m: &Message, cut: bool, now_ms: u64) {
        // Cortado a meio, o aviso de um carro parado ou lento não conta.
        if let Some(t) = self.ahead_on_air_ms.take().filter(|_| cut) {
            self.ahead.retain(|a| a.heard_ms != Some(t));
        }
        if m.key == STOPPED_KEY || m.key == SLOW_KEY {
            self.ahead_on_air_ms = Some(now_ms);
            for a in &mut self.ahead {
                // A frase não diz que carro é: vale por todos os que esperavam.
                if a.stopped == (m.key == STOPPED_KEY) {
                    a.heard_ms.get_or_insert(now_ms);
                }
            }
        }
        if let Some(s) = YELLOW_KEYS.iter().position(|k| *k == m.key) {
            self.yellow_heard[s] = true;
        } else if m.key == TRACK_CLEAR_KEY {
            self.yellow_heard = [false; 3];
        }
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
                        side.unhear(known);
                    }
                }
            }
            self.picture = picture;
            // A resposta a um "repete" foi cortada: ainda se deve.
            self.asked_ms = old.asked_ms;
        }
        let Some(p) = new else {
            return;
        };
        // Qualquer frase de lado, dita agora, responde ao "repete".
        self.asked_ms = None;
        let before = (
            [self.sides[0].known, self.sides[1].known],
            std::mem::replace(&mut self.picture, p.sides),
        );
        self.saying = Some((p, before.0, before.1));
        for k in 0..2 {
            let side = &mut self.sides[k];
            match (p.kind, p.sides[k]) {
                (Kind::Clear, true) => side.forget(),
                // "Livre à esquerda." também diz que à direita não está.
                (Kind::Clear, false) => {
                    side.known.heard_ms = side.known.told_ms.map(|_| now_ms);
                }
                (_, true) => side.heard(now_ms),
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
        self.asked_ms = None;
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
                side.heard(now_ms);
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
            asked_ms: None,
        })
    }

    /// Há alguém ao lado, ou quase: é altura de avisos, não de conselhos.
    pub fn alongside(&self) -> bool {
        self.sides.iter().any(|s| s.taken || s.near)
    }

    /// Há um carro parado ou lento até [`AHEAD_MAX_M`] à frente: não é altura de travar mais tarde.
    pub fn slow_ahead(&self) -> bool {
        self.slow_ahead
    }

    /// O piloto pediu para repetir a última frase de lado. O texto dela já pode ser mentira
    /// ("Livre." com um carro que entretanto encostou): diz-se o que há agora, quando houver
    /// vez, e muda ou retira-se como as outras frases de lado.
    pub fn ask_again(&mut self, now_ms: u64) {
        self.asked_ms = Some(now_ms);
    }

    /// A resposta a um "repete". Com um carro quase ao lado não há nada certo para dizer.
    fn asked_now(&self, now: &[SideNow; 2], here: [bool; 2], now_ms: u64) -> Option<Phrase> {
        let asked_ms = self.asked_ms;
        asked_ms.filter(|&t| now_ms.saturating_sub(t) < ASKED_MS)?;
        let p = if here[0] || here[1] {
            Phrase::there(Kind::Still, here)
        } else if (0..2).all(|k| {
            let s = &self.sides[k];
            !s.taken && !now[k].near && now_ms.saturating_sub(s.last_near_ms) >= CLEAR_HOLD_MS
        }) {
            Phrase {
                text: CLEAR,
                ..Phrase::there(Kind::Clear, [true; 2])
            }
        } else {
            return None;
        };
        Some(Phrase { asked_ms, ..p })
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
        let coming = self
            .waiting
            .filter(|p| p.kind == Kind::Warning)
            .map_or([false; 2], |p| p.sides);
        let warn = [0, 1].map(|k| self.sides[k].read(&now[k], now_ms, may_speak, coming[k]));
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
            .or_else(|| self.asked_now(now, here, now_ms))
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
        self.slow_ahead = false;
        let Some(me) = laps.get(player).copied() else {
            return out;
        };
        // Onde muda de setor, só a andar: um flashback do segundo setor para o terceiro da volta
        // anterior também parece uma passagem, mas é um salto.
        if let Some((s, from_m)) = self.last_sector
            && s.checked_add(1) == Some(me.sector)
            && (1..=2).contains(&me.sector)
            && me.lap_distance_m > 0.0
            && (0.0..=SECTOR_STEP_M).contains(&(me.lap_distance_m - from_m))
        {
            self.sector_start_m[usize::from(me.sector) - 1] = Some(me.lap_distance_m);
        }
        self.last_sector = Some((me.sector, me.lap_distance_m));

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
        self.ahead.retain(|a| {
            // O que ninguém ouviu só conta enquanto ainda se pode dizer.
            let dura = match (a.heard_ms, a.stopped) {
                (Some(_), _) => SAME_CAR_MS,
                (None, true) => STOPPED_TTL_MS,
                (None, false) => SLOW_TTL_MS,
            };
            now_ms.saturating_sub(a.ms) < dura
        });
        let just_stopped = self
            .ahead
            .iter()
            .any(|a| a.stopped && now_ms.saturating_sub(a.ms) < STOPPED_GAP_MS);
        // O mais perto primeiro; um aviso de cada vez.
        let mut best: Option<(f32, usize, &'static str)> = None;
        for (i, l) in laps.iter().enumerate() {
            if i == player || !l.active || l.in_pits || !l.lap_distance_m.is_finite() {
                continue;
            }
            let Some(&v) = self.speeds.get(i) else {
                continue;
            };
            // Há quanto tempo está na grelha por arrancar.
            let on_grid_ms = self
                .grid
                .as_ref()
                .filter(|(_, g)| g.get(i) == Some(&true))
                .map(|(t, _)| now_ms.saturating_sub(*t));
            let min = on_grid_ms.map_or(AHEAD_MIN_M, |_| GRID_MIN_M);
            let ahead = (l.lap_distance_m - me.lap_distance_m).rem_euclid(track_length_m);
            if !(min..=AHEAD_MAX_M).contains(&ahead) {
                continue;
            }
            let text = if v < STOPPED_MS {
                let wait = if v < GRID_STILL_MS {
                    GRID_REACT_MS
                } else {
                    GRID_ROLL_MS
                };
                if on_grid_ms.is_some_and(|t| t < wait) {
                    continue;
                }
                self.slow_ahead = true;
                if just_stopped {
                    continue;
                }
                CAR_STOPPED
            } else if !self.safety_car
                && ref_speed(l.lap_distance_m).is_some_and(|r| v < r * SLOW_RATIO)
            {
                self.slow_ahead = true;
                if my_speed < SLOW_PLAYER_MIN_MS {
                    continue;
                }
                SLOW_CAR
            } else {
                continue;
            };
            // Ter dito que ia lento não chega, se entretanto parou.
            let said = |a: &Ahead| a.car == i && (a.stopped || text == SLOW_CAR);
            if self.ahead.iter().any(said) {
                continue;
            }
            if best.is_none_or(|(d, _, _)| ahead < d) {
                best = Some((ahead, i, text));
            }
        }
        if let Some((_, i, text)) = best {
            let stopped = text == CAR_STOPPED;
            self.ahead.push(Ahead {
                car: i,
                stopped,
                ms: now_ms,
                heard_ms: None,
            });
            out.push(if stopped {
                SpotCall {
                    urgent: true,
                    ..SpotCall::new(STOPPED_KEY, text, Priority::Critical, STOPPED_TTL_MS)
                }
            } else {
                SpotCall {
                    only_now: true,
                    ..SpotCall::new(SLOW_KEY, text, Priority::High, SLOW_TTL_MS)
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
            if now[s] {
                self.yellow_last_ms[s] = now_ms;
            }
            let was = self.yellow[s];
            self.yellow[s] =
                now[s] || was && now_ms.saturating_sub(self.yellow_last_ms[s]) < YELLOW_OFF_MS;
            if !self.yellow[s] || !was || self.safety_car {
                self.yellow_since_ms[s] = now_ms;
            }
            if !now[s] || self.safety_car {
                continue;
            }
            let due = self.yellow_said_ms[s].is_none_or(|t| {
                let said = now_ms.saturating_sub(t);
                let stays = now_ms.saturating_sub(self.yellow_since_ms[s]) >= YELLOW_STAYS_MS;
                !was && said >= YELLOW_REPEAT_MS
                    || !self.yellow_heard[s] && stays && said >= YELLOW_TTL_MS
            });
            if due {
                self.yellow_said_ms[s] = Some(now_ms);
                self.yellow_announced = true;
                out.push(SpotCall::new(
                    YELLOW_KEYS[s],
                    YELLOW[s],
                    Priority::Critical,
                    YELLOW_TTL_MS,
                ));
            }
        }
        // As amarelas ditas acabaram (sem Safety Car, que tem o seu "Bandeira verde.").
        if self.yellow_announced && !self.yellow.contains(&true) && !self.safety_car {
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
        self.safety_car || self.yellow.contains(&true)
    }

    /// Há uma amarela no setor onde fica este sítio (m na volta)? Quem lá passa abranda por
    /// obrigação. Sem se saber onde começam os setores, não.
    pub fn yellow_at(&self, d: f32) -> bool {
        let [Some(s2), Some(s3)] = self.sector_start_m else {
            return false;
        };
        d.is_finite() && self.yellow[usize::from(d >= s2) + usize::from(d >= s3)]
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
        SpotCall::new(RED_KEY, RED_FLAG, Priority::Critical, 10_000)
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
        Some(SpotCall::new(COMING_IN_KEY, text, Priority::High, 6_000))
    }

    /// Bandeira de xadrez (evento do jogo).
    pub fn chequered(&self) -> SpotCall {
        SpotCall::new(CHEQUERED_KEY, CHEQUERED, Priority::High, 10_000)
    }
}

#[cfg(test)]
mod tests;
