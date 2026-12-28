//! As respostas às perguntas do piloto (combustível, distâncias, voltas, paragem, pneus, bateria, onde perde
//! tempo, como vai a corrida): do que se sabe agora para a frase a dizer e o texto a mostrar. Uma resposta
//! tem sempre áudio: no pior caso, "Tens os detalhes no painel.".
//!
//! Só se diz o que se mediu. O texto do ecrã diz também o que não se sabe, na língua da voz.

use crate::Lingua;
use crate::car_health::{SAVE_FUEL, WORN, WORN_PCT, fuel_too_close};
use crate::race_follow::WINDOW_OPEN;
use crate::speech::Recorded;
use crate::speech::corrida::{
    BATERIA_A_MEIO, BATERIA_BAIXA, BATERIA_CHEIA, BOX_NESTA_VOLTA, COMBUSTIVEL_A_JUSTA,
    EM_PRIMEIRO, FICA_FORA, JA_PARASTE, LONGE_DO_DA_FRENTE, LONGE_DO_DE_TRAS, MAIS_DE_METADE,
    MENOS_DE_METADE, MODO_MEDIO, PARAGEM_NO_JOGO, PARAMOS_NA_VOLTA, PERDESTE_MAIS, PNEUS_BEM,
    PNEUS_NAO_AGUENTAM, SEM_VOLTA_VALIDA, VER_PAINEL, com_numero, ultima_volta,
};
use crate::stint::{FINE_SLACK_PCT, READING_PCT, REAR_TYRES, SAVE_TYRES, StintCall};
use crate::voice_request::{NOT_UNDERSTOOD, Question, best_lap_call};

mod assuntos;

pub use assuntos::{
    Boost, CornerRef, Damage, Forecast, More, OtherStops, Penalties, TyreSet, Weather,
};

/// Bateria baixa: até isto (%), com a conta do ecrã ao vivo.
pub const BATTERY_LOW_PCT: f32 = 15.0;
/// "Bateria a meio": entre estes (%). Fora disto, sem ser baixa nem cheia, tem mais ou menos de metade.
pub const BATTERY_HALF_PCT: std::ops::RangeInclusive<f32> = 30.0..=70.0;
/// Bateria cheia: a partir disto (%), com a mesma conta. O máximo visto na sessão não serve: quem nunca
/// passou de 75 % ouvia sempre que estava cheia.
pub const BATTERY_FULL_PCT: f32 = 90.0;

/// "Onde perdeste mais tempo" só se diz de uma curva que custe pelo menos isto (ms) por volta.
pub const LOSS_WORTH_MS: f32 = 60.0;
/// No ecrã só aparece uma curva que custe pelo menos isto (ms) por volta: com menos lia-se "0,0 s".
pub const LOSS_SHOWN_MS: f32 = 50.0;
/// Uns pneus que chegassem ao fim da corrida com tanto (%) não aguentam até lá. ⚠️ Primeira estimativa, por
/// confirmar com dados do jogo.
pub const NOT_TO_END_PCT: f32 = 80.0;

/// Onde se perde tempo nas últimas voltas do stint, para a melhor passagem do piloto em cada curva.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Losses {
    /// Da curva que perde mais para a que perde menos: o número e os ms por volta.
    pub worst: [Option<(u8, f32)>; 3],
    /// Perde mais numa zona que não se sabe de que curva é (afinal são duas): os ms por volta.
    pub unnamed: Option<f32>,
}

impl Losses {
    /// Das zonas que [`crate::Priorities::losses`] dá, da pior para a menos má. `None`: ainda não há voltas que
    /// cheguem.
    pub fn of(places: &[(Option<u8>, f32)]) -> Option<Self> {
        let first = places.first()?;
        let mut named = places.iter().filter_map(|p| Some((p.0?, p.1)));
        Some(Self {
            worst: std::array::from_fn(|_| named.next()),
            unnamed: first.0.is_none().then_some(first.1),
        })
    }
}

/// O que se sabe agora. `None`: não se mediu, ou o jogo não o diz.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Facts {
    pub lap: u8,
    /// Voltas da corrida que lhe faltam, a contar com a que vai a meio.
    pub laps_to_go: Option<u8>,
    /// Mede-se o consumo nesta sessão (corrida do F1 25).
    pub measures_fuel: bool,
    /// Voltas que o depósito ainda dá, a contar do sítio onde o carro vai. Nunca mais do que as que dá a quem
    /// deixar de poupar.
    pub fuel_laps: Option<f32>,
    /// Só chega ao fim por se estar a poupar, como o engenheiro pediu.
    pub fuel_only_saving: bool,
    /// Está a poupar, e nunca se mediu o que gasta sem poupar com a pista assim: não se sabe se só chega por
    /// isso.
    pub fuel_unmeasured: bool,
    /// Não chega ao fim, e o engenheiro pede para poupar.
    pub fuel_short: bool,
    /// Voltas que faltam até ao fim, a contar do mesmo sítio. `None`: não se sabe.
    pub fuel_to_go: Option<f32>,
    /// Lugar na corrida (0: não se sabe).
    pub position: u8,
    pub ahead_ms: Option<u32>,
    pub behind_ms: Option<u32>,
    pub last: Option<u32>,
    pub best: Option<(u8, u32)>,
    /// Viram-se todas as voltas da sessão e nenhuma é válida (ou ainda não acabou nenhuma).
    pub no_valid_lap: bool,
    /// Janela de paragem do jogo (volta ideal, última).
    pub pit_window: Option<(u8, u8)>,
    pub pit_stops: u8,
    /// Já parou, e a janela é a da paragem seguinte ([`crate::StopOrders::window`]).
    pub next_window: bool,
    /// O engenheiro manda parar nesta volta, sem ele o ter pedido.
    pub box_now: bool,
    /// Só usou um composto e a regra pede dois: a paragem obrigatória ainda está por fazer.
    pub compound_due: bool,
    /// A volta em que o piloto pediu para parar.
    pub asked_stop: Option<u8>,
    /// Disse que fica em pista, até mudar de ideias: o engenheiro não o chama.
    pub stays_out: bool,
    /// Bandeira vermelha, e a corrida ainda não recomeçou.
    pub race_stopped: bool,
    /// Já vai no fim da volta: nesta já não dá para entrar nas boxes.
    pub late_in_lap: bool,
    /// Desgaste (%), pela ordem do jogo: trás esquerda, trás direita, frente esquerda, frente direita.
    pub wear: Option<[f32; 4]>,
    /// O engenheiro diz agora que estão gastos: uma ou duas voltas antes do limite.
    pub tyres_worn: bool,
    /// Já se pediu para poupar estes pneus, ou pedia-se agora, e ainda serve de alguma coisa.
    pub save_tyres: bool,
    /// O mesmo com "Cuidado com a traseira na saída das curvas lentas.".
    pub rear_tyres: bool,
    /// Já ouviu que estes estão bem: não se desdiz por um ponto ([`FINE_SLACK_PCT`]).
    pub tyres_said_fine: bool,
    /// Há outra coisa a dizer deles (furo, frios, quentes, chuva, já se pediu para os poupar): não se diz
    /// que estão bem.
    pub tyres_doubt: bool,
    /// O desgaste (%) do pior com que chegam à paragem, se é antes do fim e se sabe quando, e ao fim da
    /// corrida, ao ritmo medido.
    pub tyres_end: Option<(Option<f32>, f32)>,
    /// O do pior daqui a umas voltas, ou no fim da corrida se é antes ([`crate::stint::Stint::wear_soon`]).
    pub tyres_soon: Option<f32>,
    pub battery_pct: Option<f32>,
    /// O gasto e o recuperado (MJ) na última volta que fechou.
    pub battery_lap: Option<(f32, f32)>,
    /// Deixou o modo de energia forte ligado sem razão ([`crate::energy::EnergyCoach::forgot_mode`]).
    pub mode_left_on: bool,
    /// Comparam-se as curvas de umas voltas com as das outras (em corrida, sem ser em modo de qualificação).
    pub compares_corners: bool,
    /// `None`: ainda não há voltas que cheguem.
    pub losses: Option<Losses>,
    /// Ouviu há menos de uma volta que uma curva lhe tinha custado tempo: qual, e os ms que se disseram.
    pub just_lost: Option<(u8, f32)>,
    /// Danos, chuva, penalizações, setup e o resto do que se pergunta.
    pub more: More,
}

impl Facts {
    /// Já parou, e não se sabe da paragem seguinte: a janela do jogo pode ainda ser a de antes.
    fn stopped(&self) -> bool {
        self.pit_stops > 0 && !self.next_window
    }
}

/// Uma resposta: o que se ouve (texto em PT-PT, sempre gravado) e o que o ecrã mostra (na língua da
/// voz).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub say: String,
    pub screen: String,
}

impl Answer {
    /// Sem a frase, ou sem a gravação dela, vê-se no painel.
    fn new(say: Option<String>, screen: String, recorded: &Recorded) -> Self {
        let say = say.filter(|t| recorded.can_say(t));
        Self {
            say: say.unwrap_or_else(|| VER_PAINEL.into()),
            screen,
        }
    }
}

/// A resposta a uma pergunta, com o que se sabe agora.
pub fn answer(q: Question, f: &Facts, recorded: &Recorded, lingua: Lingua) -> Answer {
    let (say, screen) = match q {
        Question::Fuel => fuel(f, lingua),
        Question::GapAhead => gap(true, f, lingua),
        Question::GapBehind => gap(false, f, lingua),
        Question::LastLap => last_lap(f, lingua),
        Question::BestLap => best_lap(f, lingua),
        Question::PitWindow => pit_window(f, lingua),
        Question::Tyres => tyres(false, f, lingua),
        Question::TyresLast => tyres(true, f, lingua),
        Question::Battery => battery(f, lingua),
        Question::WhereLosing => where_losing(f, lingua),
        Question::Race => race(f, lingua),
        Question::Other(s) => assuntos::reply(s, f, lingua),
    };
    Answer::new(say, screen, recorded)
}

/// Quando é que o piloto quer parar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Now,
    /// Nesta volta, que ele disse.
    OnLap(u8),
    /// Quer parar e não disse quando: espera-se por esta volta.
    WaitsFor(u8),
    /// Não há lembrete (fora de corrida, ou já não há outra volta).
    NoReminder,
}

/// O que se responde a quem quer parar: a app não mexe no jogo.
pub fn stop(when: Stop, f: &Facts, recorded: &Recorded, lingua: Lingua) -> Answer {
    let l = lingua;
    let pede = escolhe(
        l,
        [
            "A paragem pede-se no jogo.",
            "A parada se pede no jogo.",
            "La parada se pide en el juego.",
            "Request the stop in the game.",
        ],
    );
    let na_volta = |v: u8| on_lap(v, l);
    let quando = match when {
        Stop::Now => escolhe(
            l,
            [
                "É nesta volta.",
                "É nesta volta.",
                "Es en esta vuelta.",
                "It is this lap.",
            ],
        )
        .into(),
        Stop::OnLap(v) => na_volta(v),
        Stop::WaitsFor(v) => {
            let diz = escolhe(
                l,
                [
                    "Diz box se for já nesta volta.",
                    "Diga box se for já nesta volta.",
                    "Di box si es en esta vuelta.",
                    "Say box if it is this lap.",
                ],
            );
            let janela = f.pit_window.filter(|w| w.0 == v && !f.stopped());
            let volta = janela.map_or_else(|| na_volta(v), |w| window_text(w, l));
            format!("{volta} {diz}")
        }
        Stop::NoReminder => String::new(),
    };
    Answer::new(
        Some(PARAGEM_NO_JOGO.into()),
        format!("{pede} {quando}").trim_end().into(),
        recorded,
    )
}

fn on_lap(v: u8, l: Lingua) -> String {
    match l {
        Lingua::PtPt | Lingua::PtBr => format!("É na volta {v}."),
        Lingua::EsEs => format!("Es en la vuelta {v}."),
        Lingua::EnGb => format!("It is on lap {v}."),
    }
}

/// "Afinal não": fica em pista.
pub fn stay_out(recorded: &Recorded, lingua: Lingua) -> Answer {
    let t = [
        "Ficas em pista.",
        "Você fica na pista.",
        "Te quedas en pista.",
        "You are staying out.",
    ];
    Answer::new(Some(FICA_FORA.into()), escolhe(lingua, t).into(), recorded)
}

/// "Mais uma volta": fica em pista nesta volta. `next`: a volta em que para, se a pediu.
pub fn not_this_lap(next: Option<u8>, recorded: &Recorded, lingua: Lingua) -> Answer {
    let t = [
        "Ficas em pista nesta volta.",
        "Você fica na pista nesta volta.",
        "Te quedas en pista en esta vuelta.",
        "You are staying out this lap.",
    ];
    let quando = next.map_or_else(String::new, |v| on_lap(v, lingua));
    let screen = format!("{} {quando}", escolhe(lingua, t)).trim_end().into();
    Answer::new(Some(FICA_FORA.into()), screen, recorded)
}

/// Perguntou pelos pneus, pelo combustível, pela bateria, pelos tempos ou pela paragem de outro carro.
pub fn other_car(recorded: &Recorded, lingua: Lingua) -> Answer {
    let t = [
        "Dos outros carros só sei a distância e as paragens.",
        "Dos outros carros só sei a distância e as paradas.",
        "De los otros coches solo sé la distancia y las paradas.",
        "For the other cars I only know the gap and their stops.",
    ];
    Answer::new(None, escolhe(lingua, t).into(), recorded)
}

/// "Repete", e não há nada para repetir (ou o que se disse já não é verdade).
pub fn nothing_to_repeat(recorded: &Recorded, lingua: Lingua) -> Answer {
    let t = [
        "Não há nada para repetir agora.",
        "Não há nada para repetir agora.",
        "No hay nada que repetir ahora.",
        "There is nothing to repeat now.",
    ];
    Answer::new(None, escolhe(lingua, t).into(), recorded)
}

/// Falou de parar, e não se sabe se para: ouve que não se percebeu, e o ecrã diz-lhe que palavras se percebem
/// (quem diz "I will box" repetia-o sempre com as mesmas).
pub fn unsure_stop(lingua: Lingua) -> Answer {
    let t = [
        "Não percebi se paras. Diz «box» ou «fico em pista».",
        "Não entendi se você para. Diga \"box\" ou \"fico na pista\".",
        "No he entendido si paras. Di «box» o «me quedo en pista».",
        "Not sure if you are stopping. Say \"box\" or \"stay out\".",
    ];
    Answer {
        say: NOT_UNDERSTOOD.into(),
        screen: escolhe(lingua, t).into(),
    }
}

/// Uma frase das que respondem a esta pergunta. `None`: só se responde no painel.
fn example(q: Question) -> Option<String> {
    Some(match q {
        Question::Fuel => StintCall::FuelLaps(12).text(),
        Question::GapAhead => StintCall::GapAhead(12).text(),
        Question::GapBehind => StintCall::GapBehind(12).text(),
        Question::LastLap => ultima_volta(83_456)?,
        Question::BestLap => best_lap_call(3, 83_456)?,
        Question::PitWindow => com_numero(PARAMOS_NA_VOLTA, 12),
        Question::Tyres | Question::TyresLast => PNEUS_BEM.into(),
        Question::Battery => BATERIA_A_MEIO.into(),
        Question::WhereLosing => com_numero(PERDESTE_MAIS, 12),
        // (As dos outros assuntos dependem do que houver para dizer.)
        Question::Race | Question::Other(_) => return None,
    })
}

/// As perguntas que se podem anunciar nesta língua: as que têm a sua frase gravada. As outras respondem-se
/// na mesma, mas só no painel.
pub fn announced(recorded: &Recorded) -> Vec<Question> {
    let said = |q: &Question| example(*q).is_some_and(|t| recorded.can_say(&t));
    Question::ALL.into_iter().filter(said).collect()
}

type Reply = (Option<String>, String);

/// O texto da língua, por esta ordem: PT-PT, PT-BR, ES, EN.
fn escolhe(l: Lingua, t: [&'static str; 4]) -> &'static str {
    t[match l {
        Lingua::PtPt => 0,
        Lingua::PtBr => 1,
        Lingua::EsEs => 2,
        Lingua::EnGb => 3,
    }]
}

/// Um número com uma casa decimal, com o separador da língua.
fn decimal(v: f32, l: Lingua) -> String {
    format!("{v:.1}").replace('.', &l.decimal().to_string())
}

/// "1:23,456".
fn time(ms: u32, l: Lingua) -> String {
    let (min, s, mil) = (ms / 60_000, ms % 60_000 / 1_000, ms % 1_000);
    format!("{min}:{s:02}{}{mil:03}", l.decimal())
}

/// O número só se diz quando chega: quem o ouvisse a faltar julgava que podia deixar de poupar. Se falta,
/// diz-se a ordem, e o ecrã mostra quanto.
fn fuel(f: &Facts, l: Lingua) -> Reply {
    let nome = escolhe(l, ["Combustível", "Combustível", "Combustible", "Fuel"]);
    if f.fuel_only_saving {
        // Quem ouvisse que chega deixava de poupar, e voltava a faltar. A ordem está em vigor.
        let t = if f.fuel_unmeasured {
            [
                "a poupar, chega. Sem poupar, com a pista assim, ainda não se mediu.",
                "poupando, chega. Sem poupar, com a pista assim, ainda não foi medido.",
                "ahorrando, llega. Sin ahorrar, con la pista así, aún no se ha medido.",
                "enough while you save. Without saving, on a track like this, not measured yet.",
            ]
        } else {
            [
                "só chega se continuares a poupar.",
                "só chega se você continuar poupando.",
                "solo llega si sigues ahorrando.",
                "only enough if you keep saving.",
            ]
        };
        return (Some(SAVE_FUEL.into()), format!("{nome}: {}", escolhe(l, t)));
    }
    let Some(laps) = f.fuel_laps.filter(|v| v.is_finite() && *v >= 0.0) else {
        let falta = if f.measures_fuel {
            [
                "ainda sem medida. Precisa de duas voltas normais.",
                "ainda sem medida. Precisa de duas voltas normais.",
                "aún sin medida. Necesita dos vueltas normales.",
                "not measured yet. It needs two normal laps.",
            ]
        } else {
            [
                "sem medida nesta sessão.",
                "sem medida nesta sessão.",
                "sin medida en esta sesión.",
                "not measured in this session.",
            ]
        };
        return (None, format!("{nome}: {}", escolhe(l, falta)));
    };
    let voltas = decimal(laps, l);
    let screen = match l {
        Lingua::PtPt | Lingua::PtBr => format!("{nome} para mais {voltas} voltas."),
        Lingua::EsEs => format!("{nome} para {voltas} vueltas más."),
        Lingua::EnGb => format!("{nome} for {voltas} more laps."),
    };
    // Voltas inteiras: nunca se promete mais do que há.
    let n = laps.floor() as u8;
    let missing = f.fuel_to_go.map(|n| n - laps).filter(|n| *n > 0.0);
    if f.fuel_short {
        let screen = missing.map_or(screen.clone(), |n| format!("{screen} {}", short_by(n, l)));
        return (Some(SAVE_FUEL.into()), screen);
    }
    if missing.is_some() || f.fuel_to_go.is_some_and(|t| fuel_too_close(laps, t)) {
        // Pode ser só o erro da medida: não se diz que chega, nem se pede para poupar.
        let t = [
            "À justa para chegar ao fim.",
            "No limite para chegar ao fim.",
            "Muy justo para llegar al final.",
            "Only just enough to finish.",
        ];
        let say = COMBUSTIVEL_A_JUSTA.into();
        return (Some(say), format!("{screen} {}", escolhe(l, t)));
    }
    let say = (n >= 1).then(|| StintCall::FuelLaps(n).text());
    (say, screen)
}

/// Quantas voltas faltam ao combustível para chegar ao fim.
fn short_by(laps: f32, l: Lingua) -> String {
    let n = decimal((laps * 10.0).ceil() / 10.0, l);
    match l {
        Lingua::PtPt | Lingua::PtBr => format!("Falta para {n} voltas."),
        Lingua::EsEs => format!("Falta para {n} vueltas."),
        Lingua::EnGb => format!("Short by {n} laps."),
    }
}

fn gap(ahead: bool, f: &Facts, l: Lingua) -> Reply {
    let nome = if ahead {
        escolhe(
            l,
            [
                "Carro da frente",
                "Carro da frente",
                "Coche de delante",
                "Car ahead",
            ],
        )
    } else {
        escolhe(
            l,
            [
                "Carro de trás",
                "Carro de trás",
                "Coche de detrás",
                "Car behind",
            ],
        )
    };
    // Zero é o jogo a não dizer, não é estar colado a ele.
    let ms = if ahead { f.ahead_ms } else { f.behind_ms };
    let Some(ms) = ms.filter(|&ms| ms > 0) else {
        if ahead && f.position == 1 {
            let t = [
                "Vais em primeiro.",
                "Você está em primeiro.",
                "Vas primero.",
                "You are in first place.",
            ];
            return (Some(EM_PRIMEIRO.into()), escolhe(l, t).into());
        }
        let t = [
            "não se sabe a distância.",
            "não se sabe a distância.",
            "no se sabe la distancia.",
            "gap not known.",
        ];
        return (None, format!("{nome}: {}", escolhe(l, t)));
    };
    let screen = format!("{nome}: {} s.", decimal(ms as f32 / 1_000.0, l));
    let say = match u8::try_from((ms.saturating_add(50)) / 100) {
        Ok(0) => None,
        Ok(t) if t <= 100 && ahead => Some(StintCall::GapAhead(t).text()),
        Ok(t) if t <= 100 => Some(StintCall::GapBehind(t).text()),
        _ if ahead => Some(LONGE_DO_DA_FRENTE.into()),
        _ => Some(LONGE_DO_DE_TRAS.into()),
    };
    (say, screen)
}

fn last_lap(f: &Facts, l: Lingua) -> Reply {
    let nome = escolhe(
        l,
        ["Última volta", "Última volta", "Última vuelta", "Last lap"],
    );
    match f.last.filter(|&t| t > 0) {
        Some(t) => (ultima_volta(t), format!("{nome}: {}.", time(t, l))),
        None => no_lap(nome, f, l),
    }
}

fn best_lap(f: &Facts, l: Lingua) -> Reply {
    let nome = escolhe(
        l,
        ["Melhor volta", "Melhor volta", "Mejor vuelta", "Best lap"],
    );
    match f.best {
        Some((n, t)) => {
            let volta = escolhe(l, ["volta", "volta", "vuelta", "lap"]);
            let screen = format!("{nome}: {} ({volta} {n}).", time(t, l));
            (best_lap_call(n, t), screen)
        }
        None => no_lap(nome, f, l),
    }
}

/// Sem o tempo que ele pede. "Ainda não tens nenhuma volta válida" só se for mesmo verdade.
fn no_lap(nome: &str, f: &Facts, l: Lingua) -> Reply {
    if f.best.is_none() && f.no_valid_lap {
        let t = [
            "Ainda não tens nenhuma volta válida.",
            "Você ainda não tem nenhuma volta válida.",
            "Todavía no tienes ninguna vuelta válida.",
            "You do not have a valid lap yet.",
        ];
        return (Some(SEM_VOLTA_VALIDA.into()), escolhe(l, t).into());
    }
    let t = [
        "ainda sem tempo medido.",
        "ainda sem tempo medido.",
        "aún sin tiempo medido.",
        "no time measured yet.",
    ];
    (None, format!("{nome}: {}", escolhe(l, t)))
}

fn window_text((ideal, latest): (u8, u8), l: Lingua) -> String {
    let nome = escolhe(
        l,
        [
            "Janela de paragem",
            "Janela de parada",
            "Ventana de parada",
            "Pit window",
        ],
    );
    let (voltas, a) = match l {
        Lingua::PtPt | Lingua::PtBr => ("voltas", "a"),
        Lingua::EsEs => ("vueltas", "a"),
        Lingua::EnGb => ("laps", "to"),
    };
    if latest > ideal {
        format!("{nome}: {voltas} {ideal} {a} {latest}.")
    } else {
        let volta = escolhe(l, ["volta", "volta", "vuelta", "lap"]);
        format!("{nome}: {volta} {ideal}.")
    }
}

fn pit_window(f: &Facts, l: Lingua) -> Reply {
    let na_volta = |n: u8| match l {
        Lingua::PtPt | Lingua::PtBr => format!("Pediste para parar na volta {n}."),
        Lingua::EsEs => format!("Has pedido parar en la vuelta {n}."),
        Lingua::EnGb => format!("You asked to stop on lap {n}."),
    };
    // Ele já disse em que volta para: é essa.
    if let Some(n) = f.asked_stop {
        let say = if n > f.lap {
            Some(com_numero(PARAMOS_NA_VOLTA, n))
        } else {
            (!f.late_in_lap).then(|| BOX_NESTA_VOLTA.into())
        };
        let screen = if l == Lingua::PtBr {
            format!("Você pediu para parar na volta {n}.")
        } else {
            na_volta(n)
        };
        return (say, screen);
    }
    // A ordem do engenheiro vale mais do que a janela, que o jogo pode mudar a meio da volta: "Paramos na volta 5."
    // e "Janela de paragem aberta." diziam-lhe que ainda podia esperar.
    if f.box_now && !f.late_in_lap {
        let t = [
            "A paragem é nesta volta.",
            "A parada é nesta volta.",
            "La parada es en esta vuelta.",
            "The stop is this lap.",
        ];
        let janela = f.pit_window.filter(|_| !f.stopped());
        let janela = janela.map_or_else(String::new, |w| window_text(w, l));
        let screen = format!("{janela} {}", escolhe(l, t));
        return (Some(BOX_NESTA_VOLTA.into()), screen.trim_start().into());
    }
    if f.stopped() && f.compound_due {
        // Parou por um dano, com o mesmo composto: "Já paraste." soava a paragem feita.
        let t = [
            "Já paraste. Falta usar outro composto.",
            "Você já parou. Falta usar outro composto.",
            "Ya has parado. Falta usar otro compuesto.",
            "You have already stopped. You still have to use another compound.",
        ];
        return (None, escolhe(l, t).into());
    }
    if f.stopped() {
        // A janela que o jogo dá pode ainda ser a da paragem que já se fez.
        let t = [
            "Já paraste. O jogo não diz a volta da próxima paragem.",
            "Você já parou. O jogo não diz a volta da próxima parada.",
            "Ya has parado. El juego no dice la vuelta de la próxima parada.",
            "You have already stopped. The game does not give the next stop lap.",
        ];
        return (Some(JA_PARASTE.into()), escolhe(l, t).into());
    }
    let Some((ideal, latest)) = f.pit_window else {
        let t = [
            "O jogo não deu uma janela de paragem.",
            "O jogo não deu uma janela de parada.",
            "El juego no ha dado una ventana de parada.",
            "The game gave no pit window.",
        ];
        return (None, escolhe(l, t).into());
    };
    let janela = window_text((ideal, latest), l);
    if f.race_stopped {
        // Já se mandou toda a gente às boxes: a janela não diz quando se para.
        let t = [
            "Bandeira vermelha: corrida parada.",
            "Bandeira vermelha: corrida parada.",
            "Bandera roja: carrera parada.",
            "Red flag: race stopped.",
        ];
        return (None, format!("{janela} {}", escolhe(l, t)));
    }
    if f.lap < ideal {
        if f.stays_out {
            // Ninguém o vai chamar nessa volta.
            let t = [
                "Disseste que ficas em pista.",
                "Você disse que fica na pista.",
                "Has dicho que te quedas en pista.",
                "You said you are staying out.",
            ];
            return (None, format!("{janela} {}", escolhe(l, t)));
        }
        return (Some(com_numero(PARAMOS_NA_VOLTA, ideal)), janela);
    }
    let (say, estado) = if f.lap <= latest.max(ideal) {
        let t = [
            "Está aberta.",
            "Está aberta.",
            "Está abierta.",
            "It is open.",
        ];
        (Some(WINDOW_OPEN.into()), t)
    } else {
        let t = [
            "Já passou.",
            "Já passou.",
            "Ya ha pasado.",
            "It has passed.",
        ];
        (None, t)
    };
    (say, format!("{janela} {}", escolhe(l, estado)))
}

/// `last`: perguntou se aguentam até ao fim. Estarem bem agora não chega para lhe dizer que sim, nem
/// aguentarem só até à paragem. A quem pergunta como estão, também não se diz que estão bem se se sabe quando
/// para e lá não chegam bem: a leitura a meio do stint ia dizer o contrário. Sem se saber da paragem, estão
/// bem se não chegam a gastos nas próximas voltas, e o ecrã mostra como chegam ao fim.
fn tyres(last: bool, f: &Facts, l: Lingua) -> Reply {
    let known = |w: &[f32; 4]| w.iter().all(|x| x.is_finite() && (0.0..=100.0).contains(x));
    let Some(w) = f.wear.filter(known) else {
        let t = [
            "Pneus: não se sabe o desgaste.",
            "Pneus: não se sabe o desgaste.",
            "Neumáticos: no se sabe el desgaste.",
            "Tyres: wear not known.",
        ];
        return (None, escolhe(l, t).into());
    };
    let worst = w.iter().copied().fold(0.0_f32, f32::max);
    let wears = |e: f32| e.is_finite() && e >= worst;
    let end = f.tyres_end.filter(|e| wears(e.1) && e.0.is_none_or(wears));
    let fine = if last {
        end.is_some_and(|e| e.1 < READING_PCT)
    } else {
        let slack = if f.tyres_said_fine {
            FINE_SLACK_PCT
        } else {
            0.0
        };
        let ahead = match end.and_then(|e| e.0) {
            Some(stop) => stop < READING_PCT + slack,
            // Dizia-se que estavam bem, e duas voltas depois "Pneus gastos".
            None => f.tyres_soon.is_none_or(|e| e < WORN_PCT),
        };
        worst < READING_PCT && ahead
    };
    // "Poupa os pneus" é uma ordem: só quando a regra dela a dava. Quem só pergunta vê os números.
    let say = if worst >= WORN_PCT || f.tyres_worn {
        Some(WORN)
    } else if f.save_tyres {
        Some(SAVE_TYRES)
    } else if f.rear_tyres {
        Some(REAR_TYRES)
    } else if last && end.is_some_and(|e| e.1 >= NOT_TO_END_PCT) {
        Some(PNEUS_NAO_AGUENTAM)
    } else {
        (fine && !f.tyres_doubt).then_some(PNEUS_BEM)
    };
    let [te, td, fe, fd] = w.map(|x| x.round() as u8);
    let screen = match l {
        Lingua::PtPt | Lingua::PtBr => {
            format!("Desgaste (esquerda / direita): frente {fe} / {fd} %, trás {te} / {td} %.")
        }
        Lingua::EsEs => {
            format!("Desgaste (izquierda / derecha): delante {fe} / {fd} %, detrás {te} / {td} %.")
        }
        Lingua::EnGb => {
            format!("Tyre wear (left / right): front {fe} / {fd}%, rear {te} / {td}%.")
        }
    };
    let screen = if last || end.is_some() {
        format!("{screen} {}", at_the_end(end, l))
    } else {
        screen
    };
    (say.map(Into::into), screen)
}

/// Com que desgaste os pneus chegam à paragem e ao fim da corrida.
fn at_the_end(end: Option<(Option<f32>, f32)>, l: Lingua) -> String {
    let pct = |e: f32| e.min(100.0).round() as u8;
    let Some((stop, e)) = end.map(|(s, e)| (s.map(pct), pct(e))) else {
        let t = [
            "Ainda não se sabe se chegam ao fim.",
            "Ainda não se sabe se chegam ao fim.",
            "Aún no se sabe si llegan al final.",
            "Not known yet if they will last.",
        ];
        return escolhe(l, t).into();
    };
    match (l, stop) {
        (Lingua::PtPt, Some(s)) => {
            format!("A este ritmo, {s} % na paragem e {e} % no fim da corrida sem parar.")
        }
        (Lingua::PtBr, Some(s)) => {
            format!("Neste ritmo, {s} % na parada e {e} % no fim da corrida sem parar.")
        }
        (Lingua::EsEs, Some(s)) => {
            format!("A este ritmo, {s} % en la parada y {e} % al final de la carrera sin parar.")
        }
        (Lingua::EnGb, Some(s)) => {
            format!("At this rate, {s}% at the stop and {e}% at the end of the race without one.")
        }
        (Lingua::PtPt, None) => format!("A este ritmo, {e} % no fim da corrida."),
        (Lingua::PtBr, None) => format!("Neste ritmo, {e} % no fim da corrida."),
        (Lingua::EsEs, None) => format!("A este ritmo, {e} % al final de la carrera."),
        (Lingua::EnGb, None) => format!("At this rate, {e}% at the end of the race."),
    }
}

/// "Há pouco perdeste 0,2 s na curva 8.", com as mesmas décimas que ouviu.
fn just_lost((corner, ms): (u8, f32), l: Lingua) -> String {
    let s = decimal((ms / 100.0).floor() / 10.0, l);
    match l {
        Lingua::PtPt => format!("Há pouco perdeste {s} s na curva {corner}."),
        Lingua::PtBr => format!("Há pouco você perdeu {s} s na curva {corner}."),
        Lingua::EsEs => format!("Hace poco has perdido {s} s en la curva {corner}."),
        Lingua::EnGb => format!("A moment ago you lost {s} s in corner {corner}."),
    }
}

/// Onde perdeu mais tempo: a pior curva diz-se, as seguintes vêem-se. Quem acabou de ouvir o que uma curva lhe
/// custou não ouve que perde pouco em todas.
fn where_losing(f: &Facts, l: Lingua) -> Reply {
    let (say, screen) = where_on_average(f, l);
    match f.just_lost {
        Some(j) if screen.is_empty() => (say, just_lost(j, l)),
        Some(j) => (say, format!("{} {screen}", just_lost(j, l))),
        None => (say, screen),
    }
}

/// O mesmo, com o que perde por volta. Ecrã vazio: há uma pior, mas por volta custa pouco.
fn where_on_average(f: &Facts, l: Lingua) -> Reply {
    let Some(losses) = f.losses else {
        let t = if f.compares_corners {
            [
                "Ainda não há voltas limpas que cheguem para comparar as tuas curvas.",
                "Ainda não há voltas limpas suficientes para comparar as suas curvas.",
                "Todavía no hay vueltas limpias suficientes para comparar tus curvas.",
                "Not enough clean laps yet to compare your corners.",
            ]
        } else {
            [
                "As curvas só se comparam em corrida, fora do modo qualificação.",
                "As curvas só são comparadas em corrida, fora do modo classificação.",
                "Las curvas solo se comparan en carrera, fuera del modo clasificación.",
                "Corners are only compared in a race, outside qualifying mode.",
            ]
        };
        return (None, escolhe(l, t).into());
    };
    let worst: Vec<(u8, f32)> = losses.worst.into_iter().flatten().collect();
    let curva = escolhe(l, ["curva", "curva", "curva", "corner"]);
    let todas = worst.iter().filter(|w| w.1 >= LOSS_SHOWN_MS);
    let todas = todas.map(|(n, ms)| format!("{curva} {n} ({} s)", decimal(ms / 1_000.0, l)));
    let todas = todas.collect::<Vec<_>>().join(", ");
    let nome = escolhe(
        l,
        [
            "Onde perdes mais tempo por volta",
            "Onde você perde mais tempo por volta",
            "Donde pierdes más tiempo por vuelta",
            "Where you lose most time per lap",
        ],
    );
    if let Some(ms) = losses.unnamed.filter(|&ms| ms >= LOSS_WORTH_MS) {
        // A curva a seguir não é onde ele perde mais: não se diz que é.
        let s = decimal(ms / 1_000.0, l);
        let zona = match l {
            Lingua::PtPt => format!("uma zona sem número de curva certo ({s} s)."),
            Lingua::PtBr => format!("um trecho sem número de curva certo ({s} s)."),
            Lingua::EsEs => format!("una zona sin número de curva claro ({s} s)."),
            Lingua::EnGb => format!("a section without a clear corner number ({s} s)."),
        };
        let depois = escolhe(l, ["Depois", "Depois", "Después", "Then"]);
        let resto = match todas.as_str() {
            "" => String::new(),
            t => format!(" {depois}: {t}."),
        };
        return (None, format!("{nome}: {zona}{resto}"));
    }
    // (A quem ouviu há pouco o que uma curva custou diz-se a pior, mesmo que por volta custe pouco.)
    let just_heard = f.just_lost.is_some() && losses.unnamed.is_none();
    let worth = |w: &&(u8, f32)| w.1 >= LOSS_WORTH_MS || just_heard && w.1 > 0.0;
    let Some(&(corner, _)) = worst.first().filter(worth) else {
        let t = [
            "Nenhuma curva se destaca: perdes pouco em todas.",
            "Nenhuma curva se destaca: você perde pouco em todas.",
            "Ninguna curva destaca: pierdes poco en todas.",
            "No corner stands out: you lose little in all of them.",
        ];
        return (None, escolhe(l, t).into());
    };
    // (Só vem vazia a quem ouviu há pouco o que uma curva custou: vê isso.)
    let screen = if todas.is_empty() {
        todas
    } else {
        format!("{nome}: {todas}.")
    };
    (Some(com_numero(PERDESTE_MAIS, corner)), screen)
}

/// Em que lugar vai e quantas voltas faltam: não há frases gravadas para isso, vê-se.
fn race(f: &Facts, l: Lingua) -> Reply {
    let lugar = (f.position > 0).then(|| {
        let n = f.position;
        match l {
            Lingua::PtPt => format!("Vais em {n}.º lugar."),
            Lingua::PtBr => format!("Você está em {n}º lugar."),
            Lingua::EsEs => format!("Vas en la posición {n}."),
            Lingua::EnGb => format!("You are P{n}."),
        }
    });
    let faltam = f.laps_to_go.filter(|&n| n > 0);
    let faltam = faltam.map(|n| match (l, n) {
        (Lingua::PtPt | Lingua::PtBr, 1) => "É a última volta.".to_string(),
        (Lingua::EsEs, 1) => "Es la última vuelta.".into(),
        (Lingua::EnGb, 1) => "This is the last lap.".into(),
        (Lingua::PtPt | Lingua::PtBr, n) => format!("Faltam {n} voltas, a contar com esta."),
        (Lingua::EsEs, n) => format!("Faltan {n} vueltas, contando esta."),
        (Lingua::EnGb, n) => format!("{n} laps to go, counting this one."),
    });
    let partes: Vec<String> = lugar.into_iter().chain(faltam).collect();
    if partes.is_empty() {
        let t = [
            "Não se sabe o lugar nem as voltas que faltam.",
            "Não se sabe o lugar nem as voltas que faltam.",
            "No se sabe la posición ni las vueltas que faltan.",
            "Position and laps to go not known.",
        ];
        return (None, escolhe(l, t).into());
    }
    (None, partes.join(" "))
}

fn battery(f: &Facts, l: Lingua) -> Reply {
    let nome = escolhe(l, ["Bateria", "Bateria", "Batería", "Battery"]);
    let known = |v: &f32| v.is_finite() && (0.0..=100.0).contains(v);
    let Some(pct) = f.battery_pct.filter(known) else {
        let t = ["não se sabe.", "não se sabe.", "no se sabe.", "not known."];
        return (None, format!("{nome}: {}", escolhe(l, t)));
    };
    let say = if pct <= BATTERY_LOW_PCT {
        Some(BATERIA_BAIXA)
    } else if pct >= BATTERY_FULL_PCT {
        Some(BATERIA_CHEIA)
    } else if BATTERY_HALF_PCT.contains(&pct) {
        Some(BATERIA_A_MEIO)
    } else if f.mode_left_on {
        // O que há a fazer serve-lhe mais do que a conta.
        Some(MODO_MEDIO)
    } else if pct > *BATTERY_HALF_PCT.end() {
        Some(MAIS_DE_METADE)
    } else {
        Some(MENOS_DE_METADE)
    };
    let sinal = if l == Lingua::EnGb { "%" } else { " %" };
    let mut screen = format!("{nome}: {}{sinal}.", pct.round() as u8);
    if let Some((spent, got)) = f.battery_lap {
        let mj = |x: f32| format!("{x:.1}").replace('.', &l.decimal().to_string());
        let (spent, got) = (mj(spent), mj(got));
        screen += &match l {
            Lingua::PtPt => format!(" Na última volta gastaste {spent} MJ e recuperaste {got} MJ."),
            Lingua::PtBr => {
                format!(" Na última volta você gastou {spent} MJ e recuperou {got} MJ.")
            }
            Lingua::EsEs => {
                format!(" En la última vuelta gastaste {spent} MJ y recuperaste {got} MJ.")
            }
            Lingua::EnGb => {
                format!(" On the last lap you used {spent} MJ and recovered {got} MJ.")
            }
        };
    }
    (say.map(Into::into), screen)
}

#[cfg(test)]
mod tests;
