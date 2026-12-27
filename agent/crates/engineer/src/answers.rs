//! As respostas às perguntas do piloto (combustível, distâncias, voltas, paragem, pneus, bateria):
//! do que se sabe agora para a frase a dizer e o texto a mostrar. Uma resposta tem sempre áudio: no
//! pior caso, "Tens os detalhes no painel.".
//!
//! Só se diz o que se mediu. O texto do ecrã diz também o que não se sabe, na língua da voz.

use crate::Lingua;
use crate::car_health::{SAVE_FUEL, WORN, WORN_PCT};
use crate::race_follow::WINDOW_OPEN;
use crate::speech::Recorded;
use crate::speech::corrida::{
    BATERIA_A_MEIO, BATERIA_BAIXA, BATERIA_CHEIA, BOX_NESTA_VOLTA, FICA_FORA, LONGE_DO_DA_FRENTE,
    LONGE_DO_DE_TRAS, MODO_MEDIO, PARAGEM_NO_JOGO, PARAMOS_NA_VOLTA, PNEUS_BEM, SEM_VOLTA_VALIDA,
    VER_PAINEL, com_numero, ultima_volta,
};
use crate::stint::{READING_PCT, REAR_TYRES, SAVE_TYRES, StintCall};
use crate::voice_request::{Question, best_lap_call};

/// Bateria baixa: até isto (%), com a conta do ecrã ao vivo.
pub const BATTERY_LOW_PCT: f32 = 15.0;
/// "Bateria a meio": entre estes (%). De fora fica o que não é baixo, nem meio, nem cheio: diz-o o ecrã.
pub const BATTERY_HALF_PCT: std::ops::RangeInclusive<f32> = 30.0..=70.0;
/// Bateria cheia: a partir disto (%), com a mesma conta. O máximo visto na sessão não serve: quem nunca
/// passou de 75 % ouvia sempre que estava cheia.
pub const BATTERY_FULL_PCT: f32 = 90.0;

/// O que se sabe agora. `None`: não se mediu, ou o jogo não o diz.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Facts {
    pub lap: u8,
    /// Mede-se o consumo nesta sessão (corrida do F1 25).
    pub measures_fuel: bool,
    /// Voltas que o depósito ainda dá, a contar do sítio onde o carro vai. Nunca mais do que as que dá a quem
    /// deixar de poupar.
    pub fuel_laps: Option<f32>,
    /// Só chega ao fim por se estar a poupar, como o engenheiro pediu.
    pub fuel_only_saving: bool,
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
    /// A volta em que o piloto pediu para parar.
    pub asked_stop: Option<u8>,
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
    /// Há outra coisa a dizer deles (furo, frios, quentes, chuva, já se pediu para os poupar): não se diz
    /// que estão bem.
    pub tyres_doubt: bool,
    /// O desgaste (%) do pior com que chegam à paragem, se é antes do fim e se sabe quando, e ao fim da
    /// corrida, ao ritmo medido.
    pub tyres_end: Option<(Option<f32>, f32)>,
    pub battery_pct: Option<f32>,
    /// O gasto e o recuperado (MJ) na última volta que fechou.
    pub battery_lap: Option<(f32, f32)>,
    /// Deixou o modo de energia forte ligado sem razão ([`crate::energy::EnergyCoach::forgot_mode`]).
    pub mode_left_on: bool,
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
            let janela = f.pit_window.filter(|w| w.0 == v && f.pit_stops == 0);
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
        "Dos outros carros só sei a distância.",
        "Dos outros carros só sei a distância.",
        "De los otros coches solo sé la distancia.",
        "For the other cars I only know the gap.",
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

/// As perguntas que se podem anunciar nesta língua: as que têm a sua frase gravada. As outras respondem-se
/// na mesma, mas só no painel.
pub fn announced(recorded: &Recorded) -> Vec<Question> {
    let phrase = |q: Question| match q {
        Question::Fuel => StintCall::FuelLaps(12).text(),
        Question::GapAhead => StintCall::GapAhead(12).text(),
        Question::GapBehind => StintCall::GapBehind(12).text(),
        Question::LastLap => ultima_volta(83_456).unwrap_or_default(),
        Question::BestLap => best_lap_call(3, 83_456).unwrap_or_default(),
        Question::PitWindow => com_numero(PARAMOS_NA_VOLTA, 12),
        Question::Tyres | Question::TyresLast => PNEUS_BEM.into(),
        Question::Battery => BATERIA_A_MEIO.into(),
    };
    Question::ALL
        .into_iter()
        .filter(|&q| recorded.can_say(&phrase(q)))
        .collect()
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

fn fuel(f: &Facts, l: Lingua) -> Reply {
    let nome = escolhe(l, ["Combustível", "Combustível", "Combustible", "Fuel"]);
    if f.fuel_only_saving {
        // Quem ouvisse que chega deixava de poupar, e voltava a faltar. A ordem está em vigor.
        let t = [
            "só chega se continuares a poupar.",
            "só chega se você continuar poupando.",
            "solo llega si sigues ahorrando.",
            "only enough if you keep saving.",
        ];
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
    let say = (n >= 1).then(|| StintCall::FuelLaps(n).text());
    (say, screen)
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
            return (None, escolhe(l, t).into());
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
    if f.pit_stops > 0 {
        // A janela que o jogo dá pode ainda ser a da paragem que já se fez.
        let t = [
            "Já paraste. O jogo não diz a volta da próxima paragem.",
            "Você já parou. O jogo não diz a volta da próxima parada.",
            "Ya has parado. El juego no dice la vuelta de la próxima parada.",
            "You have already stopped. The game does not give the next stop lap.",
        ];
        return (None, escolhe(l, t).into());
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
    if f.lap < ideal {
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
/// aguentarem só até à paragem. A quem pergunta como estão, também não se diz que estão bem se a este ritmo não
/// acabam bem o stint: a leitura a meio dele ia dizer o contrário.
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
        worst < READING_PCT && end.is_none_or(|e| e.0.unwrap_or(e.1) < READING_PCT)
    };
    // "Poupa os pneus" é uma ordem: só quando a regra dela a dava. Quem só pergunta vê os números.
    let say = if worst >= WORN_PCT || f.tyres_worn {
        Some(WORN)
    } else if f.save_tyres {
        Some(SAVE_TYRES)
    } else if f.rear_tyres {
        Some(REAR_TYRES)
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
    let screen = if last {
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
    } else {
        // Nem baixa, nem a meio, nem cheia: o que há a fazer, se há, serve-lhe mais do que o painel.
        let half = BATTERY_HALF_PCT.contains(&pct).then_some(BATERIA_A_MEIO);
        half.or_else(|| f.mode_left_on.then_some(MODO_MEDIO))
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
