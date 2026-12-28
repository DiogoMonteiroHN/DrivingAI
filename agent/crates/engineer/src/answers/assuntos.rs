//! As respostas aos outros assuntos ([`Subject`]): danos, chuva, penalizações, setores, setup…
//!
//! - **Por voz** só onde já há uma frase inteira gravada nas 4 línguas, com os mesmos limites com que o engenheiro
//!   a diz sozinho: a asa da frente a partir de [`WING_PCT`], a chuva até 30 minutos ([`chuva_dentro_de`])…
//! - **O resto** vê-se no painel: o que o jogo diz agora, ou, com franqueza, que não o diz.
//! - **Nunca um conselho.** A repartição de travagem de agora é um facto; "passa para trás" não se diz.
//! - **"Sem danos" é um dado:** só se escreve quando o jogo o disse. Sem dado nenhum, [`no_data`].

use super::{Facts, Reply, decimal, escolhe, fuel, gap, pit_window, race, time, tyres};
use crate::Lingua;
use crate::car_health::{FRONT_WING, WING_PCT};
use crate::conditions::{CHUVA_FORTE_TEXTO, chuva_dentro_de};
use crate::race_follow::SC_PIT;
use crate::speech::corrida::{
    BOX_NESTA_VOLTA, MODO_MEDIO, OVERTAKE, OVERTAKE_FECHADO, TEMPERATURA_DA_PISTA, com_numero,
};
use crate::steward::{DRIVE_THROUGH, LIMITS, PENALTY_5S, PENALTY_10S};
use crate::voice_request::Subject;

/// "Estás a ouvir-me?"
const ENTENDIDO: &str = "Entendido.";

/// O que se sabe agora destes assuntos. `None`: o jogo não o diz, ou ainda não o disse.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct More {
    /// O tempo das últimas voltas dele, da mais recente para a mais antiga (0: não há).
    pub laps: [u32; 3],
    /// O da última volta do carro da frente.
    pub ahead_last: Option<u32>,
    pub damage: Option<Damage>,
    pub weather: Option<Weather>,
    /// Como está o piso, nos jogos que o dizem ("seca", "humida", "molhada", "muitoMolhada").
    pub surface: Option<&'static str>,
    pub penalties: Option<Penalties>,
    /// O lugar em que o jogo prevê que ele volte à pista.
    pub rejoin: Option<u8>,
    pub track_c: Option<i8>,
    pub air_c: Option<i8>,
    /// Temperatura dos travões (°C): frente esquerda e direita, trás esquerda e direita.
    pub brakes_c: Option<[u16; 4]>,
    /// Os três setores da última volta e da melhor, e os dois primeiros desta (0: ainda não os fez).
    pub sectors_last: Option<[u32; 3]>,
    pub sectors_best: Option<[u32; 3]>,
    pub sectors_now: [u32; 2],
    /// A volta mais rápida de todos até agora, e se é dele.
    pub fastest: Option<(u32, bool)>,
    pub tyres: Option<TyreSet>,
    /// Os compostos que já usou nesta corrida.
    pub used: [Option<&'static str>; 4],
    /// As asas de agora, e a da frente que o jogo diz que fica na próxima paragem.
    pub front_wing: Option<u8>,
    pub rear_wing: Option<u8>,
    pub next_front_wing: Option<f32>,
    /// Travagem à frente (%).
    pub brake_bias: Option<u8>,
    /// Diferencial (%), com o acelerador e sem ele.
    pub differential: Option<(u8, u8)>,
    pub boost: Option<Boost>,
    /// Modo de energia: 0 nenhum, 1 médio, 2 volta rápida, 3 boost.
    pub energy_mode: Option<u8>,
    /// 0 nenhum, 1 Safety Car, 2 virtual, 3 volta de formação.
    pub safety_car: Option<u8>,
    /// O engenheiro diria agora "Safety Car: boa altura para parar.".
    pub sc_good_time: bool,
    /// Há uma volta de referência, e a curva de que ele falou nela.
    pub has_reference: bool,
    pub corner: Option<CornerRef>,
    /// As paragens do carro da frente e do de trás.
    pub stops_ahead: Option<OtherStops>,
    pub stops_behind: Option<OtherStops>,
}

/// Danos do carro (%).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Damage {
    /// Asa da frente: esquerda e direita.
    pub front_wing: [u8; 2],
    pub rear_wing: u8,
    pub floor: u8,
    pub diffuser: u8,
    pub sidepod: u8,
    pub gearbox: u8,
    pub engine: u8,
    /// O travão pior.
    pub brakes: u8,
    pub drs_fault: bool,
    pub ers_fault: bool,
    pub engine_failed: bool,
}

impl Damage {
    fn wing(&self) -> u8 {
        self.front_wing[0].max(self.front_wing[1])
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Weather {
    pub raining: bool,
    pub heavy: bool,
    pub forecast: Option<Forecast>,
}

/// A previsão do jogo para esta sessão, em minutos a contar de agora.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Forecast {
    /// Até onde vai.
    pub until_min: u8,
    /// A primeira vez que dá chuva, e com que probabilidade (%).
    pub rain: Option<(u8, u8)>,
    /// Com chuva agora: a primeira vez que não a dá.
    pub dry_min: Option<u8>,
    /// A maior probabilidade de chuva (%).
    pub max_pct: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Penalties {
    pub seconds: u8,
    /// Por cumprir.
    pub drive_throughs: u8,
    pub stop_gos: u8,
    /// Avisos de limites de pista.
    pub warnings: u8,
}

/// Os pneus que tem postos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TyreSet {
    /// "macio", "medio", "duro", "intermedio", "chuva", "seco" ou "superMacio".
    pub name: &'static str,
    /// O número C, nos de seco da F1.
    pub c: Option<u8>,
    pub laps: Option<u8>,
}

/// O que ele tem para passar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boost {
    /// Carros de 2026. `clear`: é altura de o dizer em voz alta (em corrida, sem bandeira amarela), como o
    /// engenheiro faz sozinho.
    Overtake {
        ready: bool,
        active: bool,
        clear: bool,
    },
    /// Os de 2025: o DRS, que se abre com um carro perto.
    Drs { ready: bool },
}

/// Uma curva na volta de referência.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerRef {
    pub number: u8,
    /// Quantos metros antes do ponto mais lento se trava. `None`: não se trava para ela.
    pub brake_before_m: Option<f32>,
    /// No ponto mais lento.
    pub gear: Option<u8>,
    pub speed_kmh: f32,
    /// Com os números oficiais da pista. Senão são os da app, que ele vê no mapa.
    pub official: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OtherStops {
    pub stops: u8,
    pub in_pits: bool,
}

/// A resposta a um destes assuntos.
pub(super) fn reply(s: Subject, f: &Facts, l: Lingua) -> Reply {
    let m = &f.more;
    match s {
        Subject::Pace => (None, pace(m, l)),
        Subject::Damage => damage(m, l),
        Subject::Engine => (None, engine(m, l)),
        Subject::Rain => rain(m, l),
        Subject::Penalties => penalties(m, l),
        Subject::TrackLimits => track_limits(m, l),
        Subject::Rejoin => (None, rejoin(f, l)),
        Subject::TrackTemp => track_temp(m, l),
        Subject::Track => (None, track(m, l)),
        Subject::Brakes => (None, brakes(m, l)),
        Subject::Sectors => (None, sectors(m, l)),
        Subject::FastestLap => (None, fastest_lap(f, l)),
        Subject::TyresNow => (None, tyres_now(f, l)),
        Subject::TyresNext => (None, tyres_next(f, l)),
        Subject::WingSetup => (None, wing_setup(m, l)),
        Subject::Overtake => overtake(m, l),
        Subject::EnergyMode => energy_mode(f, l),
        Subject::SafetyCar => (None, safety_car(m, l).unwrap_or_else(|| no_data(l))),
        Subject::StopNow => stop_now(f, l),
        Subject::Report => (None, report(f, l)),
        Subject::Corner(n) => (None, corner(n, m, l)),
        Subject::BrakeBias => (None, brake_bias(m, l)),
        Subject::Differential => (None, differential(m, l)),
        Subject::OthersStop => (None, others_stop(m, l)),
        Subject::Radio => {
            let t = [
                "Estou a ouvir-te.",
                "Estou te ouvindo.",
                "Te oigo.",
                "I can hear you.",
            ];
            (Some(ENTENDIDO.into()), escolhe(l, t).into())
        }
        Subject::NotYet => (None, not_yet(l)),
    }
}

/// O jogo não o diz, ou ainda não o disse.
fn no_data(l: Lingua) -> String {
    let t = [
        "O jogo não me dá esse dado.",
        "O jogo não me dá esse dado.",
        "El juego no me da ese dato.",
        "The game does not give me that.",
    ];
    escolhe(l, t).into()
}

fn not_yet(l: Lingua) -> String {
    let t = [
        "Ainda não sei responder a isso.",
        "Ainda não sei responder a isso.",
        "Todavía no sé responder a eso.",
        "I can't answer that yet.",
    ];
    escolhe(l, t).into()
}

/// "12 %", sem o espaço em inglês.
fn pct(n: u8, l: Lingua) -> String {
    let sinal = if l == Lingua::EnGb { "%" } else { " %" };
    format!("{n}{sinal}")
}

/// As frases que houver, numa só.
fn juntas(partes: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let partes: Vec<String> = partes.into_iter().flatten().collect();
    (!partes.is_empty()).then(|| partes.join(" "))
}

fn pace(m: &More, l: Lingua) -> String {
    let voltas: Vec<String> = m
        .laps
        .iter()
        .filter(|&&t| t > 0)
        .map(|&t| time(t, l))
        .collect();
    if voltas.is_empty() {
        let t = [
            "Ainda não há voltas completas para ver o teu ritmo.",
            "Ainda não há voltas completas para ver o seu ritmo.",
            "Todavía no hay vueltas completas para ver tu ritmo.",
            "No complete laps yet to see your pace.",
        ];
        return escolhe(l, t).into();
    }
    let nome = [
        "As tuas últimas voltas",
        "Suas últimas voltas",
        "Tus últimas vueltas",
        "Your last laps",
    ];
    let suas = format!("{}: {}.", escolhe(l, nome), voltas.join(", "));
    let dele = m.ahead_last.filter(|&t| t > 0).map(|t| {
        let nome = [
            "A última do carro da frente",
            "A última do carro da frente",
            "La última del coche de delante",
            "Car ahead, last lap",
        ];
        format!("{}: {}.", escolhe(l, nome), time(t, l))
    });
    juntas([Some(suas), dele]).unwrap_or_default()
}

/// "Dano na asa da frente." só a partir do dano com que o engenheiro avisa sozinho.
fn damage(m: &More, l: Lingua) -> Reply {
    let Some(d) = m.damage else {
        return (None, no_data(l));
    };
    let outros = other_damage(&d, l);
    let screen = if d.wing() > 0 {
        juntas([Some(wing_damage(&d, l)), outros])
    } else if outros.is_some() {
        let t = [
            "Sem danos na asa da frente.",
            "Sem danos na asa dianteira.",
            "Sin daños en el alerón delantero.",
            "No front wing damage.",
        ];
        juntas([Some(escolhe(l, t).into()), outros])
    } else {
        let t = [
            "Sem danos na asa da frente nem no resto do carro.",
            "Sem danos na asa dianteira nem no resto do carro.",
            "Sin daños en el alerón delantero ni en el resto del coche.",
            "No damage to the front wing or the rest of the car.",
        ];
        Some(escolhe(l, t).into())
    };
    let say = (d.wing() >= WING_PCT).then(|| FRONT_WING.into());
    (say, screen.unwrap_or_default())
}

fn wing_damage(d: &Damage, l: Lingua) -> String {
    let [e, r] = d.front_wing.map(|p| pct(p, l));
    match l {
        Lingua::PtPt => format!("Dano na asa da frente: {e} (esquerda), {r} (direita)."),
        Lingua::PtBr => format!("Dano na asa dianteira: {e} (esquerda), {r} (direita)."),
        Lingua::EsEs => format!("Daños en el alerón delantero: {e} (izquierda), {r} (derecha)."),
        Lingua::EnGb => format!("Front wing damage: {e} (left), {r} (right)."),
    }
}

/// O que mais tem dano: as avarias, e as peças com a percentagem de cada uma.
fn other_damage(d: &Damage, l: Lingua) -> Option<String> {
    let avarias = [
        (d.engine_failed, ["motor", "motor", "motor", "engine"]),
        (d.drs_fault, ["DRS"; 4]),
        (d.ers_fault, ["ERS"; 4]),
    ];
    let avarias = avarias
        .iter()
        .filter(|a| a.0)
        .map(|a| escolhe(l, a.1).to_string());
    let avarias = avarias.collect::<Vec<_>>().join(", ");
    let pecas = [
        (
            d.rear_wing,
            ["asa de trás", "asa traseira", "alerón trasero", "rear wing"],
        ),
        (
            d.floor,
            ["fundo do carro", "assoalho", "fondo plano", "floor"],
        ),
        (d.diffuser, ["difusor", "difusor", "difusor", "diffuser"]),
        (
            d.sidepod,
            [
                "lateral do carro",
                "lateral do carro",
                "pontón lateral",
                "sidepod",
            ],
        ),
        (
            d.gearbox,
            [
                "caixa de velocidades",
                "câmbio",
                "caja de cambios",
                "gearbox",
            ],
        ),
        (d.engine, ["motor", "motor", "motor", "engine"]),
        (d.brakes, ["travões", "freios", "frenos", "brakes"]),
    ];
    let pecas = pecas
        .iter()
        .filter(|p| p.0 > 0)
        .map(|p| format!("{} {}", escolhe(l, p.1), pct(p.0, l)));
    let pecas = pecas.collect::<Vec<_>>().join(", ");
    let com = |nome: [&'static str; 4], t: String| {
        (!t.is_empty()).then(|| format!("{}: {t}.", escolhe(l, nome)))
    };
    juntas([
        com(["Avaria", "Avaria", "Avería", "Failure"], avarias),
        com(
            [
                "Outros danos",
                "Outros danos",
                "Otros daños",
                "Other damage",
            ],
            pecas,
        ),
    ])
}

fn engine(m: &More, l: Lingua) -> String {
    let Some(d) = m.damage else {
        return no_data(l);
    };
    if d.engine_failed {
        let t = [
            "Motor avariado.",
            "Motor quebrado.",
            "Motor averiado.",
            "Engine failure.",
        ];
        return escolhe(l, t).into();
    }
    let (motor, caixa) = (pct(d.engine, l), pct(d.gearbox, l));
    match l {
        Lingua::PtPt => format!("Dano no motor: {motor}. Na caixa de velocidades: {caixa}."),
        Lingua::PtBr => format!("Dano no motor: {motor}. No câmbio: {caixa}."),
        Lingua::EsEs => format!("Daños en el motor: {motor}. En la caja de cambios: {caixa}."),
        Lingua::EnGb => format!("Engine damage: {motor}. Gearbox damage: {caixa}."),
    }
}

/// Está a chover ou não, numa frase.
fn sky(w: &Weather, l: Lingua) -> &'static str {
    let t = match (w.raining, w.heavy) {
        (true, true) => [
            "Está a chover com força.",
            "Está chovendo forte.",
            "Está lloviendo fuerte.",
            "It is raining heavily.",
        ],
        (true, false) => [
            "Está a chover.",
            "Está chovendo.",
            "Está lloviendo.",
            "It is raining.",
        ],
        (false, _) => [
            "Não está a chover.",
            "Não está chovendo.",
            "No está lloviendo.",
            "It is not raining.",
        ],
    };
    escolhe(l, t)
}

/// "Sem chuva prevista" só com uma previsão do jogo à frente, e só até onde ela vai.
fn rain(m: &More, l: Lingua) -> Reply {
    let Some(w) = m.weather else {
        return (None, no_data(l));
    };
    let agora = sky(&w, l);
    let Some(p) = w.forecast else {
        let t = [
            "O jogo não deu a previsão.",
            "O jogo não deu a previsão.",
            "El juego no ha dado la previsión.",
            "The game gave no forecast.",
        ];
        let say = w.heavy.then(|| CHUVA_FORTE_TEXTO.into());
        return (say, format!("{agora} {}", escolhe(l, t)));
    };
    if w.raining {
        let fim = p.dry_min.map(|n| match l {
            Lingua::PtPt | Lingua::PtBr => {
                format!("Pela previsão do jogo, para daqui a {n} minutos.")
            }
            Lingua::EsEs => format!("Según la previsión del juego, para dentro de {n} minutos."),
            Lingua::EnGb => format!("The game's forecast has it stopping in {n} minutes."),
        });
        let ate = p.until_min;
        let fim = fim.unwrap_or_else(|| match l {
            Lingua::PtPt | Lingua::PtBr => {
                format!("A previsão do jogo dá chuva para os próximos {ate} minutos.")
            }
            Lingua::EsEs => {
                format!("La previsión del juego da lluvia para los próximos {ate} minutos.")
            }
            Lingua::EnGb => format!("The game's forecast has rain for the next {ate} minutes."),
        });
        let say = w.heavy.then(|| CHUVA_FORTE_TEXTO.into());
        return (say, format!("{agora} {fim}"));
    }
    match p.rain {
        Some((n, prob)) => {
            let (min, prob) = (n.max(1), pct(prob, l));
            let screen = match l {
                Lingua::PtPt | Lingua::PtBr => {
                    format!("Chuva prevista daqui a {min} min ({prob} de probabilidade).")
                }
                Lingua::EsEs => {
                    format!("Lluvia prevista dentro de {min} min ({prob} de probabilidad).")
                }
                Lingua::EnGb => format!("Rain forecast in {min} min ({prob} chance)."),
            };
            (chuva_dentro_de(n), screen)
        }
        None => {
            let ate = p.until_min;
            let sem = match l {
                Lingua::PtPt | Lingua::PtBr => {
                    format!("Sem chuva prevista nos próximos {ate} minutos")
                }
                Lingua::EsEs => format!("Sin lluvia prevista en los próximos {ate} minutos"),
                Lingua::EnGb => format!("No rain forecast for the next {ate} minutes"),
            };
            let prob = (p.max_pct > 0).then(|| {
                let prob = pct(p.max_pct, l);
                match l {
                    Lingua::PtPt | Lingua::PtBr => format!(" (até {prob} de probabilidade)"),
                    Lingua::EsEs => format!(" (hasta un {prob} de probabilidad)"),
                    Lingua::EnGb => format!(" (up to a {prob} chance)"),
                }
            });
            (None, format!("{sem}{}.", prob.unwrap_or_default()))
        }
    }
}

/// Uma penalização só se diz se for a única, e das que têm frase: "cinco segundos" a quem também tem uma passagem
/// pelas boxes por cumprir era meia resposta.
fn penalties(m: &More, l: Lingua) -> Reply {
    let Some(p) = m.penalties else {
        return (None, no_data(l));
    };
    let say = match (p.seconds, p.drive_throughs, p.stop_gos) {
        (5, 0, 0) => Some(PENALTY_5S),
        (10, 0, 0) => Some(PENALTY_10S),
        (0, 1, 0) => Some(DRIVE_THROUGH),
        _ => None,
    };
    let screen = penalty_text(&p, l).unwrap_or_else(|| {
        let t = [
            "Sem penalizações.",
            "Sem punições.",
            "Sin sanciones.",
            "No penalties.",
        ];
        escolhe(l, t).into()
    });
    (say.map(Into::into), screen)
}

fn penalty_text(p: &Penalties, l: Lingua) -> Option<String> {
    let s = p.seconds;
    let segundos = (s > 0).then(|| match l {
        Lingua::PtPt => format!("Penalização de tempo: {s} s."),
        Lingua::PtBr => format!("Punição de tempo: {s} s."),
        Lingua::EsEs => format!("Sanción de tiempo: {s} s."),
        Lingua::EnGb => format!("Time penalty: {s} s."),
    });
    let por_cumprir = |n: u8, nome: [&'static str; 4]| {
        (n > 0).then(|| {
            let falta = ["por cumprir", "para cumprir", "por cumplir", "to serve"];
            format!("{} {}: {n}.", escolhe(l, nome), escolhe(l, falta))
        })
    };
    juntas([
        segundos,
        por_cumprir(
            p.drive_throughs,
            [
                "Passagens pelas boxes",
                "Drive-through",
                "Drive-through",
                "Drive-throughs",
            ],
        ),
        por_cumprir(p.stop_gos, ["Stop-go"; 4]),
    ])
}

fn track_limits(m: &More, l: Lingua) -> Reply {
    let Some(p) = m.penalties else {
        return (None, no_data(l));
    };
    let n = p.warnings;
    let nome = [
        "Avisos de limites de pista",
        "Avisos de limite de pista",
        "Avisos por límites de pista",
        "Track limits warnings",
    ];
    let say = usize::from(n).checked_sub(1).and_then(|i| LIMITS.get(i));
    let say = say.map(|t| (*t).to_string());
    (say, format!("{}: {n}.", escolhe(l, nome)))
}

fn rejoin(f: &Facts, l: Lingua) -> String {
    let Some(n) = f.more.rejoin.filter(|n| *n > 0) else {
        return no_data(l);
    };
    let agora = f.position;
    let volta = match l {
        Lingua::PtPt => format!("O jogo prevê que voltes à pista em {n}.º lugar."),
        Lingua::PtBr => format!("O jogo prevê que você volte à pista em {n}º lugar."),
        Lingua::EsEs => format!("El juego prevé que vuelvas a pista en la posición {n}."),
        Lingua::EnGb => format!("The game expects you to rejoin in P{n}."),
    };
    let vai = (agora > 0).then(|| match l {
        Lingua::PtPt => format!("Agora vais em {agora}.º."),
        Lingua::PtBr => format!("Agora você está em {agora}º."),
        Lingua::EsEs => format!("Ahora vas en la {agora}."),
        Lingua::EnGb => format!("You are P{agora} now."),
    });
    juntas([Some(volta), vai]).unwrap_or_default()
}

fn degrees(m: &More, l: Lingua) -> Option<String> {
    let com = |nome: [&'static str; 4], c: Option<i8>| {
        c.map(|c| format!("{}: {c} °C.", escolhe(l, nome)))
    };
    juntas([
        com(["Pista", "Pista", "Pista", "Track"], m.track_c),
        com(
            ["Ar", "Ar", "Aire", "Air"],
            m.air_c.filter(|_| m.track_c.is_some()),
        ),
    ])
}

fn track_temp(m: &More, l: Lingua) -> Reply {
    let say = m
        .track_c
        .and_then(|c| u8::try_from(c).ok())
        .map(|c| com_numero(TEMPERATURA_DA_PISTA, c));
    (say, degrees(m, l).unwrap_or_else(|| no_data(l)))
}

/// Se a pista está a secar, o F1 25 não o diz: vê-se se chove e a temperatura.
fn track(m: &More, l: Lingua) -> String {
    let piso = m.surface.map(|s| {
        let t = match s {
            "seca" => ["Pista seca.", "Pista seca.", "Pista seca.", "Dry track."],
            "humida" => [
                "Pista húmida.",
                "Pista úmida.",
                "Pista húmeda.",
                "Damp track.",
            ],
            "molhada" => [
                "Pista molhada.",
                "Pista molhada.",
                "Pista mojada.",
                "Wet track.",
            ],
            _ => [
                "Pista muito molhada.",
                "Pista muito molhada.",
                "Pista muy mojada.",
                "Very wet track.",
            ],
        };
        escolhe(l, t).to_string()
    });
    let piso = piso.or_else(|| {
        let t = [
            "O jogo não diz se a pista está molhada ou a secar.",
            "O jogo não diz se a pista está molhada ou secando.",
            "El juego no dice si la pista está mojada o secándose.",
            "The game does not say if the track is wet or drying.",
        ];
        m.weather
            .map(|w| format!("{} {}", sky(&w, l), escolhe(l, t)))
    });
    juntas([piso, degrees(m, l)]).unwrap_or_else(|| no_data(l))
}

fn brakes(m: &More, l: Lingua) -> String {
    let graus = m.brakes_c.map(|[fe, fd, te, td]| match l {
        Lingua::PtPt => {
            format!("Travões (esquerda / direita): frente {fe} / {fd} °C, trás {te} / {td} °C.")
        }
        Lingua::PtBr => format!(
            "Freios (esquerda / direita): dianteiros {fe} / {fd} °C, traseiros {te} / {td} °C."
        ),
        Lingua::EsEs => {
            format!("Frenos (izquierda / derecha): delante {fe} / {fd} °C, detrás {te} / {td} °C.")
        }
        Lingua::EnGb => {
            format!("Brakes (left / right): front {fe} / {fd} °C, rear {te} / {td} °C.")
        }
    });
    let dano = m.damage.map(|d| {
        let nome = [
            "Dano nos travões",
            "Dano nos freios",
            "Daños en los frenos",
            "Brake damage",
        ];
        format!("{}: {}.", escolhe(l, nome), pct(d.brakes, l))
    });
    juntas([graus, dano]).unwrap_or_else(|| no_data(l))
}

/// Um setor: "28,123", ou "1:02,123" se passar do minuto.
fn sector(ms: u32, l: Lingua) -> String {
    if ms >= 60_000 {
        return time(ms, l);
    }
    format!("{}{}{:03}", ms / 1_000, l.decimal(), ms % 1_000)
}

fn sectors(m: &More, l: Lingua) -> String {
    let linha = |nome: [&'static str; 4], t: &[u32]| {
        let feitos: Vec<String> = t
            .iter()
            .take_while(|t| **t > 0)
            .map(|t| sector(*t, l))
            .collect();
        (!feitos.is_empty()).then(|| format!("{}: {}.", escolhe(l, nome), feitos.join(" / ")))
    };
    let setores = juntas([
        linha(
            [
                "Setores desta volta",
                "Setores desta volta",
                "Sectores de esta vuelta",
                "Sectors this lap",
            ],
            &m.sectors_now,
        ),
        m.sectors_last.and_then(|t| {
            let nome = ["Última volta", "Última volta", "Última vuelta", "Last lap"];
            linha(nome, &t)
        }),
        m.sectors_best.and_then(|t| {
            let nome = ["Melhor volta", "Melhor volta", "Mejor vuelta", "Best lap"];
            linha(nome, &t)
        }),
    ]);
    setores.unwrap_or_else(|| {
        let t = [
            "Ainda não há tempos de setores.",
            "Ainda não há tempos de setores.",
            "Todavía no hay tiempos de sectores.",
            "No sector times yet.",
        ];
        escolhe(l, t).into()
    })
}

fn fastest_lap(f: &Facts, l: Lingua) -> String {
    let Some((t, dele)) = f.more.fastest else {
        let t = [
            "Ainda não sei qual é a volta mais rápida.",
            "Ainda não sei qual é a volta mais rápida.",
            "Todavía no sé cuál es la vuelta más rápida.",
            "I don't know the fastest lap yet.",
        ];
        return escolhe(l, t).into();
    };
    let nome = [
        "Volta mais rápida até agora",
        "Volta mais rápida até agora",
        "Vuelta más rápida hasta ahora",
        "Fastest lap so far",
    ];
    let toda = format!("{}: {}.", escolhe(l, nome), time(t, l));
    let quem = if dele {
        Some(escolhe(l, ["É tua.", "É sua.", "Es tuya.", "It is yours."]).to_string())
    } else {
        f.best.map(|(_, t)| {
            let nome = [
                "Não é tua. A tua melhor",
                "Não é sua. A sua melhor",
                "No es tuya. Tu mejor",
                "It is not yours. Your best",
            ];
            format!("{}: {}.", escolhe(l, nome), time(t, l))
        })
    };
    juntas([Some(toda), quem]).unwrap_or_default()
}

fn compound(id: &str, l: Lingua) -> &'static str {
    let t = match id {
        "macio" => ["macio", "macio", "blando", "soft"],
        "medio" => ["médio", "médio", "medio", "medium"],
        "duro" => ["duro", "duro", "duro", "hard"],
        "intermedio" => ["intermédio", "intermediário", "intermedio", "intermediate"],
        "chuva" => ["chuva", "chuva", "lluvia", "wet"],
        "superMacio" => ["supermacio", "supermacio", "superblando", "super soft"],
        _ => ["seco", "seco", "seco", "dry"],
    };
    escolhe(l, t)
}

fn compounds_used(f: &Facts, l: Lingua) -> Option<String> {
    let usados: Vec<&str> = f
        .more
        .used
        .iter()
        .flatten()
        .map(|c| compound(c, l))
        .collect();
    let usados = (!usados.is_empty()).then(|| {
        let nome = ["Já usaste", "Você já usou", "Ya has usado", "Already used"];
        format!("{}: {}.", escolhe(l, nome), usados.join(", "))
    });
    let falta = f.compound_due.then(|| {
        let t = [
            "Falta usar outro composto.",
            "Falta usar outro composto.",
            "Falta usar otro compuesto.",
            "You still have to use another compound.",
        ];
        escolhe(l, t).into()
    });
    juntas([usados, falta])
}

fn tyres_now(f: &Facts, l: Lingua) -> String {
    let Some(t) = f.more.tyres else {
        return no_data(l);
    };
    let nome = escolhe(l, ["Pneus", "Pneus", "Neumáticos", "Tyres"]);
    let c = t.c.map_or_else(String::new, |c| format!(" (C{c})"));
    let voltas = t.laps.map_or_else(String::new, |n| match (l, n) {
        (Lingua::PtPt | Lingua::PtBr, 1) => ", com 1 volta".into(),
        (Lingua::PtPt | Lingua::PtBr, n) => format!(", com {n} voltas"),
        (Lingua::EsEs, 1) => ", con 1 vuelta".into(),
        (Lingua::EsEs, n) => format!(", con {n} vueltas"),
        (Lingua::EnGb, 1) => ", 1 lap old".into(),
        (Lingua::EnGb, n) => format!(", {n} laps old"),
    });
    let postos = format!("{nome}: {}{c}{voltas}.", compound(t.name, l));
    juntas([Some(postos), compounds_used(f, l)]).unwrap_or_default()
}

/// Que pneus pôr é ele que escolhe: vê o que já usou e o que falta.
fn tyres_next(f: &Facts, l: Lingua) -> String {
    let t = [
        "O jogo não diz que pneus pôr: escolhes tu.",
        "O jogo não diz que pneus colocar: a escolha é sua.",
        "El juego no dice qué neumáticos poner: eliges tú.",
        "The game does not say which tyres to fit: your call.",
    ];
    juntas([Some(escolhe(l, t).into()), compounds_used(f, l)]).unwrap_or_default()
}

fn wing_setup(m: &More, l: Lingua) -> String {
    let com = |nome: [&'static str; 4], v: Option<String>| {
        v.map(|v| format!("{}: {v}.", escolhe(l, nome)))
    };
    let proxima = m.next_front_wing.map(|a| {
        if a.fract() == 0.0 {
            format!("{a:.0}")
        } else {
            decimal(a, l)
        }
    });
    let dano = m.damage.filter(|d| d.wing() > 0);
    let asas = juntas([
        com(
            [
                "Asa da frente agora",
                "Asa dianteira agora",
                "Alerón delantero ahora",
                "Front wing now",
            ],
            m.front_wing.map(|a| a.to_string()),
        ),
        com(
            [
                "Na próxima paragem fica",
                "Na próxima parada fica",
                "En la próxima parada queda",
                "After the next stop",
            ],
            proxima,
        ),
        com(
            ["Asa de trás", "Asa traseira", "Alerón trasero", "Rear wing"],
            m.rear_wing.map(|a| a.to_string()),
        ),
        dano.map(|d| wing_damage(&d, l)),
    ]);
    asas.unwrap_or_else(|| no_data(l))
}

/// As frases do Overtake são as do motor da bateria: "disponível" quer dizer que o jogo o diz e que a direção de
/// prova não o desligou.
fn overtake(m: &More, l: Lingua) -> Reply {
    let (say, t) = match m.boost {
        Some(Boost::Overtake {
            ready: true, clear, ..
        }) => (
            clear.then_some(OVERTAKE),
            [
                "Overtake disponível.",
                "Overtake disponível.",
                "Overtake disponible.",
                "Overtake available.",
            ],
        ),
        Some(Boost::Overtake { active: true, .. }) => (
            None,
            [
                "Estás a usar o Overtake.",
                "Você está usando o Overtake.",
                "Estás usando el Overtake.",
                "You are using Overtake.",
            ],
        ),
        Some(Boost::Overtake { .. }) => (
            Some(OVERTAKE_FECHADO),
            [
                "Overtake indisponível agora.",
                "Overtake não disponível agora.",
                "Overtake no disponible ahora.",
                "Overtake not available now.",
            ],
        ),
        Some(Boost::Drs { ready: true }) => (
            None,
            [
                "Este carro não tem Overtake. DRS disponível.",
                "Este carro não tem Overtake. DRS disponível.",
                "Este coche no tiene Overtake. DRS disponible.",
                "This car has no Overtake. DRS available.",
            ],
        ),
        Some(Boost::Drs { ready: false }) => (
            None,
            [
                "Este carro não tem Overtake. DRS indisponível agora.",
                "Este carro não tem Overtake. DRS não disponível agora.",
                "Este coche no tiene Overtake. DRS no disponible ahora.",
                "This car has no Overtake. DRS not available now.",
            ],
        ),
        None => return (None, no_data(l)),
    };
    (say.map(Into::into), escolhe(l, t).into())
}

/// "Volta ao modo de energia médio." só quando o engenheiro o diria sozinho.
fn energy_mode(f: &Facts, l: Lingua) -> Reply {
    let Some(modo) = f.more.energy_mode else {
        return (None, no_data(l));
    };
    let modo = match modo {
        0 => ["nenhum", "nenhum", "ninguno", "none"],
        1 => ["médio", "médio", "medio", "medium"],
        2 => ["volta rápida", "volta rápida", "vuelta rápida", "hotlap"],
        _ => ["boost"; 4],
    };
    let nome = [
        "Modo de energia agora",
        "Modo de energia agora",
        "Modo de energía ahora",
        "Energy mode now",
    ];
    let say = f.mode_left_on.then(|| MODO_MEDIO.into());
    (say, format!("{}: {}.", escolhe(l, nome), escolhe(l, modo)))
}

fn safety_car(m: &More, l: Lingua) -> Option<String> {
    let t = match m.safety_car? {
        1 => [
            "Safety Car em pista.",
            "Safety Car na pista.",
            "Safety Car en pista.",
            "Safety Car is out.",
        ],
        2 => ["Virtual Safety Car."; 4],
        3 => [
            "Volta de formação.",
            "Volta de apresentação.",
            "Vuelta de formación.",
            "Formation lap.",
        ],
        _ => [
            "Não há Safety Car.",
            "Não há Safety Car.",
            "No hay Safety Car.",
            "No Safety Car.",
        ],
    };
    Some(escolhe(l, t).into())
}

/// "Boa altura para parar" é a frase do plano da corrida, e só se diz quando ele a diria. Atrás do Safety Car e
/// fora disso, vê-se a janela, a não ser que seja já para parar nesta volta; sem Safety Car, a resposta é a de quem pergunta quando para.
fn stop_now(f: &Facts, l: Lingua) -> Reply {
    let (say, janela) = pit_window(f, l);
    let say = match f.more.safety_car {
        _ if f.more.sc_good_time => Some(SC_PIT.into()),
        Some(1 | 2) => say.filter(|t| t == BOX_NESTA_VOLTA),
        _ => say,
    };
    let carro = safety_car(&f.more, l);
    (say, juntas([carro, Some(janela)]).unwrap_or_default())
}

/// O essencial, e o que estiver mal: só entra o que se sabe.
fn report(f: &Facts, l: Lingua) -> String {
    let sabe = |sim: bool, r: Reply| sim.then_some(r.1);
    let danos = f
        .more
        .damage
        .filter(|d| d.wing() > 0 || other_damage(d, l).is_some());
    let chuva = f
        .more
        .weather
        .filter(|w| w.raining || w.forecast.is_some_and(|p| p.rain.is_some()));
    let tudo = juntas([
        sabe(f.position > 0 || f.laps_to_go.is_some(), race(f, l)),
        sabe(f.ahead_ms.is_some_and(|t| t > 0), gap(true, f, l)),
        sabe(f.behind_ms.is_some_and(|t| t > 0), gap(false, f, l)),
        sabe(f.fuel_laps.is_some(), fuel(f, l)),
        sabe(f.wear.is_some(), tyres(false, f, l)),
        sabe(danos.is_some(), damage(&f.more, l)),
        f.more.penalties.and_then(|p| penalty_text(&p, l)),
        sabe(chuva.is_some(), rain(&f.more, l)),
    ]);
    tudo.unwrap_or_else(|| race(f, l).1)
}

fn corner(n: Option<u8>, m: &More, l: Lingua) -> String {
    let Some(n) = n else {
        let t = [
            "Diz o número da curva: «onde travo na curva 4?».",
            "Diga o número da curva: \"onde freio na curva 4?\".",
            "Di el número de la curva: «¿dónde freno en la curva 4?».",
            "Say the turn number: \"where do I brake for turn 4?\".",
        ];
        return escolhe(l, t).into();
    };
    let nome = escolhe(l, ["Curva", "Curva", "Curva", "Turn"]);
    let Some(c) = m.corner.filter(|c| c.number == n) else {
        let t = if m.has_reference {
            [
                "não está na tua volta de referência.",
                "não está na sua volta de referência.",
                "no está en tu vuelta de referencia.",
                "not in your reference lap.",
            ]
        } else {
            [
                "ainda não há uma volta de referência.",
                "ainda não há uma volta de referência.",
                "todavía no hay una vuelta de referencia.",
                "no reference lap yet.",
            ]
        };
        return format!("{nome} {n}: {}", escolhe(l, t));
    };
    let volta = escolhe(
        l,
        [
            "na tua volta de referência",
            "na sua volta de referência",
            "en tu vuelta de referencia",
            "in your reference lap",
        ],
    );
    let trava = match c.brake_before_m.map(|d| d.round()) {
        Some(d) => match l {
            Lingua::PtPt => format!("travas {d:.0} m antes do ponto mais lento"),
            Lingua::PtBr => format!("você freia {d:.0} m antes do ponto mais lento"),
            Lingua::EsEs => format!("frenas {d:.0} m antes del punto más lento"),
            Lingua::EnGb => format!("you brake {d:.0} m before the slowest point"),
        },
        None => escolhe(
            l,
            [
                "não travas",
                "você não freia",
                "no frenas",
                "you do not brake",
            ],
        )
        .into(),
    };
    let kmh = c.speed_kmh.round();
    let passa = match (l, c.gear) {
        (Lingua::PtPt | Lingua::PtBr, Some(g)) => {
            format!("e passas nele em {g}.ª, a {kmh:.0} km/h")
        }
        (Lingua::PtPt | Lingua::PtBr, None) => format!("e passas nele a {kmh:.0} km/h"),
        (Lingua::EsEs, Some(g)) => format!("y pasas por él en {g}.ª, a {kmh:.0} km/h"),
        (Lingua::EsEs, None) => format!("y pasas por él a {kmh:.0} km/h"),
        (Lingua::EnGb, Some(g)) => format!("and take it in gear {g} at {kmh:.0} km/h"),
        (Lingua::EnGb, None) => format!("and take it at {kmh:.0} km/h"),
    };
    let da_app = [
        " (O número é o da app, não o oficial.)",
        " (O número é o do app, não o oficial.)",
        " (El número es el de la app, no el oficial.)",
        " (The number is the app's, not the official one.)",
    ];
    let da_app = if c.official { "" } else { escolhe(l, da_app) };
    format!("{nome} {n}: {volta} {trava} {passa}.{da_app}")
}

fn brake_bias(m: &More, l: Lingua) -> String {
    let Some(p) = m.brake_bias else {
        return no_data(l);
    };
    let p = pct(p, l);
    match l {
        Lingua::PtPt => format!("Repartição de travagem agora: {p} à frente."),
        Lingua::PtBr => format!("Balanço de freio agora: {p} na dianteira."),
        Lingua::EsEs => format!("Reparto de frenada ahora: {p} delante."),
        Lingua::EnGb => format!("Brake bias now: {p} front."),
    }
}

fn differential(m: &More, l: Lingua) -> String {
    let Some((com, sem)) = m.differential else {
        return no_data(l);
    };
    let (com, sem) = (pct(com, l), pct(sem, l));
    match l {
        Lingua::PtPt | Lingua::PtBr => {
            format!("Diferencial agora: {com} com acelerador, {sem} sem acelerador.")
        }
        Lingua::EsEs => format!("Diferencial ahora: {com} con acelerador, {sem} sin acelerador."),
        Lingua::EnGb => format!("Differential now: {com} on throttle, {sem} off throttle."),
    }
}

/// As paragens que os vizinhos já fizeram. Quando vão parar, ninguém o sabe.
fn others_stop(m: &More, l: Lingua) -> String {
    let carro = |nome: [&'static str; 4], o: Option<OtherStops>| {
        o.map(|o| {
            let n = o.stops;
            let paragens = match (l, n) {
                (Lingua::PtPt, 0) => "ainda não parou".to_string(),
                (Lingua::PtBr, 0) => "ainda não parou".into(),
                (Lingua::EsEs, 0) => "todavía no ha parado".into(),
                (Lingua::EnGb, 0) => "has not stopped yet".into(),
                (Lingua::PtPt, 1) => "1 paragem".into(),
                (Lingua::PtPt, n) => format!("{n} paragens"),
                (Lingua::PtBr | Lingua::EsEs, 1) => "1 parada".into(),
                (Lingua::PtBr | Lingua::EsEs, n) => format!("{n} paradas"),
                (Lingua::EnGb, 1) => "1 stop".into(),
                (Lingua::EnGb, n) => format!("{n} stops"),
            };
            let la = [
                ", está nas boxes agora",
                ", está no box agora",
                ", está en boxes ahora",
                ", in the pits now",
            ];
            let la = if o.in_pits { escolhe(l, la) } else { "" };
            format!("{}: {paragens}{la}.", escolhe(l, nome))
        })
    };
    let sabe = juntas([
        carro(
            [
                "Carro da frente",
                "Carro da frente",
                "Coche de delante",
                "Car ahead",
            ],
            m.stops_ahead,
        ),
        carro(
            [
                "Carro de trás",
                "Carro de trás",
                "Coche de detrás",
                "Car behind",
            ],
            m.stops_behind,
        ),
    ]);
    let Some(sabe) = sabe else {
        return no_data(l);
    };
    let t = [
        "Quando vão parar, o jogo não diz.",
        "Quando vão parar, o jogo não diz.",
        "Cuándo van a parar, el juego no lo dice.",
        "The game does not say when they will stop.",
    ];
    format!("{sabe} {}", escolhe(l, t))
}

#[cfg(test)]
mod tests;
