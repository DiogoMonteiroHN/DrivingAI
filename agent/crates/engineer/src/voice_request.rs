//! O que o piloto pediu ao rádio (passo 8, parte 2), a partir do texto reconhecido no PC.
//!
//! O reconhecimento local erra letras ("mado corrida", "modo carera"), por
//! isso os pedidos curtos que o engenheiro sabe responder procuram-se com tolerância a
//! erros pequenos, por língua. Os de parar nas boxes e as perguntas sobre a corrida estão em
//! [`falas`]. O que não for um destes pedidos vai, em PT-PT e PT-BR, para
//! [`crate::prefs::DriverPrefs::apply_command`] (que percebe pedidos mais livres, como "não
//! me fales dos pneus"). Em ES-ES e EN-GB só vai para lá, já em português, quem pede para
//! calar um tema ou para voltar a falar dele. O resto não se percebe: o engenheiro diz "Não
//! percebi, podes repetir?" (nunca inventa uma resposta).
//!
//! O texto lê-se primeiro à letra. Só se assim não se perceber se tenta o que o reconhecimento costuma trocar:
//! uma lista fechada de palavras ([`trocas`]), que vale para as ordens de parar e para as perguntas, e a pergunta
//! mais parecida ([`parecido`]), que nunca dá uma ordem. As frases do próprio engenheiro, apanhadas das colunas,
//! não são pedidos ([`eco`]).
//!
//! Uma queixa ("os pneus não têm aderência") não é um pedido e nunca muda nada: ver
//! [`complaint`].
//!
//! Em pista o engenheiro só responde com frases gravadas nas 4 línguas (regra da voz).

use std::borrow::Cow;

use crate::Lingua;
use crate::prefs::{DriverPrefs, PrefChange, Topic, temas};

mod assuntos;
mod eco;
mod falas;
mod formas;
mod juntas;
mod parecido;
#[cfg(test)]
mod testes_de_quem;
#[cfg(test)]
mod testes_ouvido;
#[cfg(test)]
mod testes_perguntas;
mod trocas;

use assuntos::Nomes;
pub use assuntos::Subject;
use falas::{Palavra, Paragem, Pergunta};

/// Uma pergunta sobre a corrida. Quem responde é [`crate::answers`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Question {
    Fuel,
    GapAhead,
    GapBehind,
    LastLap,
    BestLap,
    /// "Quando paramos?"
    PitWindow,
    Tyres,
    /// "Os pneus aguentam até ao fim?" Não é o mesmo que estarem bem agora.
    TyresLast,
    Battery,
    /// "Onde estou a perder tempo?", "o que posso melhorar?"
    WhereLosing,
    /// "Quantas voltas faltam?", "em que lugar estou?"
    Race,
    /// O resto do que se pergunta numa corrida: danos, chuva, penalizações, setup… ([`Subject::ALL`]).
    Other(Subject),
}

impl Question {
    /// As de sempre, que também se reconhecem mal ouvidas (têm [`formas`]). As outras estão em
    /// [`Subject::ALL`].
    pub const ALL: [Self; 11] = [
        Self::Fuel,
        Self::GapAhead,
        Self::GapBehind,
        Self::LastLap,
        Self::BestLap,
        Self::PitWindow,
        Self::Tyres,
        Self::TyresLast,
        Self::Battery,
        Self::WhereLosing,
        Self::Race,
    ];
}

/// Em que volta ele quer parar, quando não é nesta nem na próxima.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StopLap {
    /// "Na volta doze."
    Lap(u8),
    /// "Daqui a três voltas."
    In(u8),
    /// "Na última volta da janela."
    WindowEnd,
}

/// O que o piloto pediu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceRequest {
    /// "Repete": a última mensagem outra vez.
    Repeat,
    /// "Box": para nas boxes já nesta volta.
    BoxNow,
    /// "Box na próxima volta."
    BoxNextLap,
    /// "Vou parar na volta doze."
    BoxOn(StopLap),
    /// "Vou parar": quer parar, sem dizer em que volta.
    WantsStop,
    /// "Fico em pista": afinal não para.
    StayOut,
    /// "Não paro nesta volta", "mais uma volta": nesta não, e das outras não disse nada.
    NotThisLap,
    /// "Cancela", sem dizer o quê: só faz sentido com uma paragem pedida.
    Cancel,
    /// "Posso pedir a paragem por aqui?"
    HowToStop,
    /// "Quanto combustível tenho?"
    Ask(Question),
    /// O mesmo sobre outro carro: não se sabe, e nunca se responde com o que é do piloto.
    AskOtherCar,
    /// Uma queixa: um tema e uma negação sem verbo de falar ("não dá para travar na curva 4"), com o
    /// número da curva, se o piloto o disser. Não muda nenhuma preferência.
    Complaint { topic: Topic, corner: Option<u8> },
    /// Um pedido de preferência, já escrito como `apply_command` o percebe (PT-PT).
    Command(&'static str),
    /// Texto em português para `apply_command` (pedidos mais livres).
    Free(String),
    /// Falou de parar nas boxes, e não se sabe se para ("I will box" também é como se ouve "I won't box").
    UnsureStop,
    /// Não se percebeu.
    Unknown,
}

impl VoiceRequest {
    /// Uma ordem ou uma decisão sobre a paragem. Sem o princípio da frase pode ser a contrária: "Não vou às
    /// boxes" fica "Vou às boxes".
    pub fn decides_stop(&self) -> bool {
        match self {
            Self::BoxNow
            | Self::BoxNextLap
            | Self::BoxOn(_)
            | Self::WantsStop
            | Self::StayOut
            | Self::NotThisLap
            | Self::Cancel => true,
            Self::Repeat
            | Self::HowToStop
            | Self::Ask(_)
            | Self::AskOtherCar
            | Self::Complaint { .. }
            | Self::Command(_)
            | Self::Free(_)
            | Self::UnsureStop
            | Self::Unknown => false,
        }
    }
}

/// A queixa que o piloto fez ([`VoiceRequest::Complaint`]), se foi uma queixa: o tema e a curva. Não é
/// uma queixa: uma pergunta, um pedido para calar um tema ou para voltar a falar dele, nem "não te
/// preocupes com os pneus".
///
/// "Os pneus não têm aderência, fala mais devagar" é uma queixa **e** um pedido: [`interpret`] vê
/// primeiro o pedido.
pub fn complaint(heard: &str, lingua: Lingua) -> Option<(Topic, Option<u8>)> {
    let t = normalize(heard);
    let words: Vec<&str> = t.split_whitespace().collect();
    if is_question(heard, &words, lingua) {
        return None;
    }
    temas::queixa(heard, lingua)
}

/// A resposta quando não se percebe (pedaço gravado `prefs.not_understood`).
pub const NOT_UNDERSTOOD: &str = "Não percebi, podes repetir?";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Repeat,
    BestLap,
    Cmd(&'static str),
}

impl From<Act> for VoiceRequest {
    fn from(a: Act) -> Self {
        match a {
            Act::Repeat => Self::Repeat,
            Act::BestLap => Self::Ask(Question::BestLap),
            Act::Cmd(c) => Self::Command(c),
        }
    }
}

/// Pedidos curtos por língua (texto sem acentos, minúsculas) → o que fazer.
const PT: &[(&str, Act)] = &[
    ("repete", Act::Repeat),
    ("repita", Act::Repeat),
    ("podes repetir", Act::Repeat),
    ("nao ouvi", Act::Repeat),
    ("melhor volta", Act::BestLap),
    ("modo corrida", Act::Cmd("modo corrida")),
    ("modo qualificacao", Act::Cmd("modo qualificação")),
    ("modo quali", Act::Cmd("modo qualificação")),
    ("modo atacar", Act::Cmd("modo atacar")),
    ("modo ataque", Act::Cmd("modo atacar")),
    ("modo defender", Act::Cmd("modo defender")),
    ("modo defesa", Act::Cmd("modo defender")),
    ("poupar pneus", Act::Cmd("modo poupar pneus")),
    ("poupa os pneus", Act::Cmd("modo poupar pneus")),
    ("poupar combustivel", Act::Cmd("modo poupar combustível")),
    ("poupa combustivel", Act::Cmd("modo poupar combustível")),
    ("so o essencial", Act::Cmd("só o essencial")),
    ("mais devagar", Act::Cmd("fala mais devagar")),
    ("mais depressa", Act::Cmd("fala mais depressa")),
    ("mais alto", Act::Cmd("fala mais alto")),
    ("sobe o volume", Act::Cmd("fala mais alto")),
    ("mais baixo", Act::Cmd("fala mais baixo")),
    ("baixa o volume", Act::Cmd("fala mais baixo")),
    ("mais detalhe", Act::Cmd("quero mais detalhe")),
];

const BR: &[(&str, Act)] = &[
    ("pode repetir", Act::Repeat),
    ("nao entendi", Act::Repeat),
    ("modo classificacao", Act::Cmd("modo qualificação")),
    ("economizar pneus", Act::Cmd("modo poupar pneus")),
    ("economiza os pneus", Act::Cmd("modo poupar pneus")),
    (
        "economizar combustivel",
        Act::Cmd("modo poupar combustível"),
    ),
    ("economiza combustivel", Act::Cmd("modo poupar combustível")),
    ("mais rapido", Act::Cmd("fala mais depressa")),
];

const ES: &[(&str, Act)] = &[
    ("repite", Act::Repeat),
    ("repitelo", Act::Repeat),
    ("puedes repetir", Act::Repeat),
    ("no te he oido", Act::Repeat),
    ("mejor vuelta", Act::BestLap),
    ("modo carrera", Act::Cmd("modo corrida")),
    ("modo clasificacion", Act::Cmd("modo qualificação")),
    ("modo atacar", Act::Cmd("modo atacar")),
    ("modo ataque", Act::Cmd("modo atacar")),
    ("modo defender", Act::Cmd("modo defender")),
    ("modo defensa", Act::Cmd("modo defender")),
    ("cuidar los neumaticos", Act::Cmd("modo poupar pneus")),
    ("ahorrar neumaticos", Act::Cmd("modo poupar pneus")),
    ("ahorrar combustible", Act::Cmd("modo poupar combustível")),
    ("solo lo esencial", Act::Cmd("só o essencial")),
    ("mas despacio", Act::Cmd("fala mais devagar")),
    ("mas rapido", Act::Cmd("fala mais depressa")),
    ("mas alto", Act::Cmd("fala mais alto")),
    ("sube el volumen", Act::Cmd("fala mais alto")),
    ("mas bajo", Act::Cmd("fala mais baixo")),
    ("baja el volumen", Act::Cmd("fala mais baixo")),
    ("mas detalle", Act::Cmd("quero mais detalhe")),
];

const EN: &[(&str, Act)] = &[
    ("repeat", Act::Repeat),
    ("say again", Act::Repeat),
    ("come again", Act::Repeat),
    ("best lap", Act::BestLap),
    ("race mode", Act::Cmd("modo corrida")),
    ("qualifying mode", Act::Cmd("modo qualificação")),
    ("quali mode", Act::Cmd("modo qualificação")),
    ("attack mode", Act::Cmd("modo atacar")),
    ("defend mode", Act::Cmd("modo defender")),
    ("defence mode", Act::Cmd("modo defender")),
    ("save the tyres", Act::Cmd("modo poupar pneus")),
    ("save tyres", Act::Cmd("modo poupar pneus")),
    ("tyre saving", Act::Cmd("modo poupar pneus")),
    ("save fuel", Act::Cmd("modo poupar combustível")),
    ("fuel saving", Act::Cmd("modo poupar combustível")),
    ("lift and coast", Act::Cmd("modo poupar combustível")),
    ("essentials only", Act::Cmd("só o essencial")),
    ("only the essentials", Act::Cmd("só o essencial")),
    ("speak slower", Act::Cmd("fala mais devagar")),
    ("talk slower", Act::Cmd("fala mais devagar")),
    ("speak faster", Act::Cmd("fala mais depressa")),
    ("talk faster", Act::Cmd("fala mais depressa")),
    ("louder", Act::Cmd("fala mais alto")),
    ("volume up", Act::Cmd("fala mais alto")),
    ("quieter", Act::Cmd("fala mais baixo")),
    ("volume down", Act::Cmd("fala mais baixo")),
    ("more detail", Act::Cmd("quero mais detalhe")),
];

/// Palavras que negam, cancelam ou perguntam ("sai do modo atacar", "devo poupar pneus?",
/// "stop race mode"): aí não se adivinha um pedido curto (só "repete" e "melhor volta"). Em
/// português o texto segue para `apply_command`, que tem as suas próprias proteções.
const BLOCK_PT: &[&str] = &[
    "nao", "sem", "chega", "para", "pare", "parar", "sai", "sair", "esquece", "acabou", "acaba",
    "deixa", "larga", "devo", "deveria", "devia", "sera", "nunca", "jamais", "cancela",
];
const BLOCK_ES: &[&str] = &[
    // ("para" sozinho não: em espanhol também é "para a última volta".)
    "no", "deja", "dejar", "sal", "salir", "parar", "basta", "debo", "deberia", "nunca", "sin",
    "quita", "cancela", "jamas", "tampoco",
];
const BLOCK_EN: &[&str] = &[
    "no", "not", "dont", "stop", "quit", "cancel", "exit", "leave", "end", "never", "should",
    "shall", "without",
    // "I can't save the tyres", "the tyres won't…": uma queixa não muda o modo nem a voz.
    "cant", "cannot", "wont", "isnt", "arent", "wasnt", "doesnt", "didnt", "havent", "hasnt",
    "couldnt", "wouldnt", "shouldnt", "aint",
];
/// "Desliga o modo atacar", "tira o modo atacar", "nada de poupar pneus": não quer esse modo. Como em "sai do modo
/// atacar", não se muda nada e pede-se de novo, porque ele não disse que modo quer.
pub(crate) fn desliga_um_modo(words: &[&str], lingua: Lingua) -> bool {
    // Estas só servem para desligar, onde quer que estejam ("modo atacar, desliga").
    let sempre: &[&str] = match lingua {
        Lingua::PtPt | Lingua::PtBr => &[
            "desliga",
            "desligar",
            "desligue",
            "desligas",
            "desligado",
            "desativa",
            "desativar",
            "desative",
            "desactiva",
            "desactivar",
        ],
        Lingua::EsEs => &[
            "desactiva",
            "desactivar",
            "desactivado",
            "desconecta",
            "desconectar",
            "apaga",
            "apagar",
            "apagado",
        ],
        Lingua::EnGb => &["disable", "disabled", "deactivate", "deactivated"],
    };
    // Estas também servem para outras coisas ("tira o pé, modo poupar pneus"): só logo antes do modo.
    let antes: &[&str] = match lingua {
        Lingua::PtPt | Lingua::PtBr => &[
            "tira", "tirar", "tire", "retira", "retirar", "retire", "remove", "remover", "evita",
            "evitar", "evite", "nada",
        ],
        Lingua::EsEs => &[
            "quitar", "quite", "saca", "sacar", "evita", "evitar", "nada", "fuera",
        ],
        Lingua::EnGb => &["off", "drop", "remove", "avoid", "kill"],
    };
    const PELO_MEIO: [&str; 16] = [
        "o", "a", "de", "do", "da", "esse", "este", "ja", "me", "el", "del", "ese", "the", "that",
        "this", "of",
    ];
    const MODO: [&str; 21] = [
        "modo",
        "atacar",
        "ataque",
        "defender",
        "defesa",
        "defensa",
        "poupar",
        "poupanca",
        "economizar",
        "ahorrar",
        "cuidar",
        "qualificacao",
        "quali",
        "attack",
        "defend",
        "defence",
        "race",
        "qualifying",
        "save",
        "saving",
        "tyre",
    ];
    let logo_antes = |i: usize| {
        words[i + 1..]
            .iter()
            .find(|w| !PELO_MEIO.contains(w))
            .is_some_and(|w| MODO.contains(w))
    };
    // "Nada, modo corrida" é um pedido; "back off, save the tyres" também.
    let desliga = |i: usize| match words[i] {
        "nada" => words.get(i + 1) == Some(&"de"),
        "off" => i > 0 && ["turn", "switch", "take", "get", "come"].contains(&words[i - 1]),
        _ => true,
    };
    // "Attack mode off", "turn attack mode off".
    let mode_off = lingua == Lingua::EnGb && words.windows(2).any(|w| w == ["mode", "off"]);
    mode_off
        || words
            .iter()
            .enumerate()
            .any(|(i, w)| sempre.contains(w) || antes.contains(w) && desliga(i) && logo_antes(i))
}

/// Sem o ponto de interrogação (o reconhecimento nem sempre o escreve), estas palavras no
/// princípio são uma pergunta: "porque é que os pneus não aguentam".
const QUESTION_PT: &[&str] = &[
    "porque", "por", "qual", "quais", "quanto", "quantos", "quantas", "como", "onde", "quando",
    "quem", "sera",
];
const QUESTION_ES: &[&str] = &[
    "por", "cual", "cuales", "cuanto", "cuantos", "cuantas", "como", "donde", "cuando", "quien",
];
/// Em inglês, uma pergunta começa assim ("is it louder now", "should I save the tyres").
const QUESTION_EN: &[&str] = &[
    "is", "are", "do", "does", "did", "should", "can", "could", "would", "will", "why", "how",
    "which", "when",
];

/// Um pedido curto ao rádio tem no máximo tantas palavras a mais do que o pedido da tabela
/// ("vamos lá, modo corrida agora"); conversa mais comprida não é um destes pedidos.
const EXTRA_WORDS: usize = 4;

/// A letra minúscula sem acento (o que não for letra acentuada fica igual).
pub(crate) fn sem_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    }
}

/// Minúsculas, sem acentos, só letras e algarismos separados por um espaço.
pub fn normalize(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for c in t.chars().flat_map(char::to_lowercase) {
        match sem_acento(c) {
            '\'' | '’' => {}
            c if c.is_alphanumeric() => out.push(c),
            _ => out.push(' '),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Distância de edição entre duas palavras ou frases (em letras).
fn distance(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, &x) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, &y) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(x != y))
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Erros aceites num pedido com tantas letras: nenhum em pedidos curtos ("repete",
/// "louder", "mais alto"), 1 a partir de 10 letras ("mado corrida"), 2 a partir de 18.
fn allowed_errors(len: usize) -> usize {
    match len {
        0..=9 => 0,
        10..=17 => 1,
        _ => 2,
    }
}

/// O pedido da tabela que aparece no texto (palavras inteiras, com os erros aceites), ou
/// `None`. Compara com grupos de palavras seguidas do texto com o mesmo número de palavras
/// do pedido, ou uma a mais ou a menos (o reconhecimento junta ou separa palavras: "vou lume").
fn best_match(words: &[&str], table: &[(&'static str, Act)]) -> Option<Act> {
    let mut best: Option<(usize, usize, Act)> = None;
    for &(phrase, act) in table {
        let k = phrase.split(' ').count();
        if words.len() > k + EXTRA_WORDS {
            continue;
        }
        let needle: Vec<char> = phrase.chars().collect();
        let max = allowed_errors(needle.len());
        let mut d_min = usize::MAX;
        for n in k.saturating_sub(1).max(1)..=k + 1 {
            for w in words.windows(n) {
                let hay: Vec<char> = w.join(" ").chars().collect();
                d_min = d_min.min(distance(&needle, &hay));
            }
        }
        if d_min > max {
            continue;
        }
        // Menos erros ganha; com os mesmos erros, o pedido mais comprido (mais preciso).
        let better = match best {
            None => true,
            Some((bd, bl, _)) => d_min < bd || (d_min == bd && needle.len() > bl),
        };
        if better {
            best = Some((d_min, needle.len(), act));
        }
    }
    best.map(|(_, _, a)| a)
}

/// O piloto fez uma pergunta: pela pontuação ou pela primeira palavra.
fn is_question(heard: &str, words: &[&str], lingua: Lingua) -> bool {
    let first = words.first().copied().unwrap_or("");
    let asks = match lingua {
        // "Por favor, …" não pergunta; "por que…" sim.
        Lingua::PtPt | Lingua::PtBr => QUESTION_PT,
        Lingua::EsEs => QUESTION_ES,
        Lingua::EnGb => QUESTION_EN,
    };
    let second = words.get(1).copied().unwrap_or("");
    let order = match first {
        "por" => second != "que",
        // "Do not talk about the tyres", "can you stop talking about the tyres".
        "do" => second == "not",
        // Do "I'll box this lap" o reconhecimento pode comer o princípio.
        "will" if ["box", "pit", "stop", "come"].contains(&second) => true,
        "can" | "could" | "will" | "would" => {
            second == "you" && words.iter().skip(2).take(2).any(|w| *w == "stop")
        }
        _ => false,
    };
    tem_ponto(heard) || asks.contains(&first) && !order
}

/// Em ES e EN: quem pede para calar um tema, ou para voltar a falar dele, já escrito em
/// português para `apply_command`.
fn topic_request(heard: &str, lingua: Lingua) -> Option<String> {
    let calar = temas::calar(heard, lingua);
    let ligar = temas::ligar(heard, lingua);
    // "Don't talk about the tyres, talk about braking again": as duas metades.
    let partes: Vec<String> = [(ligar, false), (calar, true)]
        .iter()
        .filter(|(t, _)| !t.is_empty())
        .map(|(t, calar)| temas::em_portugues(t, *calar))
        .collect();
    (!partes.is_empty()).then(|| partes.join(", mas "))
}

/// "Quero saber como estão os pneus" é uma pergunta; com os pneus calados é querer voltar a ouvir falar
/// deles. (Só em português: nas outras línguas isso diz-se com outras palavras.)
pub fn wants_topic_back(heard: &str, lingua: Lingua, prefs: &DriverPrefs) -> bool {
    matches!(lingua, Lingua::PtPt | Lingua::PtBr)
        && que_caiba(heard).is_some_and(|t| {
            temas::ligar(&t, lingua)
                .into_iter()
                .any(|t| prefs.is_muted(t))
        })
}

/// O que o piloto pediu, a partir do texto reconhecido na língua da voz.
///
/// Primeiro à letra. Só o que assim não se percebe se lê com as palavras que o reconhecimento costuma trocar
/// ([`trocas`]) e, se for uma pergunta, pela mais parecida ([`parecido`]). Uma ordem nunca se adivinha.
pub fn interpret(heard: &str, lingua: Lingua) -> VoiceRequest {
    let Some(heard) = que_caiba(heard) else {
        return VoiceRequest::Unknown;
    };
    let t = normalize(&heard);
    let words: Vec<&str> = t.split_whitespace().collect();
    let marcada = tem_ponto(&heard);
    if words.is_empty() || eco::do_engenheiro(&words, lingua, marcada) {
        return VoiceRequest::Unknown;
    }
    certo(&heard, lingua)
        .or_else(|| mal_ouvido(&heard, lingua, marcada))
        .unwrap_or_else(|| match lingua {
            _ if duvida_se_para(&heard, lingua) => VoiceRequest::UnsureStop,
            // O `apply_command` também não o percebe: diz-se que não se percebeu.
            Lingua::PtPt | Lingua::PtBr => VoiceRequest::Free(heard.trim().to_string()),
            Lingua::EsEs | Lingua::EnGb => VoiceRequest::Unknown,
        })
}

/// O reconhecimento escreveu um ponto de interrogação, mesmo que não seja o último sinal ("modo atacar?!").
pub(crate) fn tem_ponto(heard: &str) -> bool {
    let fim = |c: char| c.is_whitespace() || matches!(c, '!' | '.' | '…');
    heard.trim_end_matches(fim).ends_with('?') || heard.trim_start().starts_with('¿')
}

/// O maior texto que se lê: um pedido ao rádio tem poucas palavras, e isto corre na thread do engenheiro.
const MAX_TEXTO: usize = 300;

/// O texto, se não for comprido demais. O reconhecimento às vezes repete a mesma palavra sem parar: conta uma vez.
fn que_caiba(heard: &str) -> Option<Cow<'_, str>> {
    if heard.len() <= MAX_TEXTO {
        return Some(Cow::Borrowed(heard));
    }
    let mut out = String::new();
    let mut antes = "";
    for w in heard.split_whitespace().filter(|w| {
        let outra = *w != antes;
        antes = w;
        outra
    }) {
        if out.len() + w.len() >= MAX_TEXTO {
            return None;
        }
        out.push_str(w);
        out.push(' ');
    }
    Some(Cow::Owned(out))
}

/// O que ele quis dizer, se o que se ouviu está mal escrito. `marcada`: com um ponto de interrogação.
fn mal_ouvido(heard: &str, lingua: Lingua, marcada: bool) -> Option<VoiceRequest> {
    if let Some(m) = trocas::modo(&normalize(heard), lingua).filter(|_| !marcada) {
        return Some(VoiceRequest::Command(m));
    }
    let se_e = pergunta_se_e(heard, lingua);
    let heard = trocas::em_latim(heard);
    let palavras = com_pausas(&heard, lingua);
    let trocada = |pergunta: bool| {
        let mut t = trocas::corrige(&palavras, lingua, pergunta)?;
        if marcada {
            t.push('?');
        }
        Some(t)
    };
    let pergunta = |r: &VoiceRequest| matches!(r, VoiceRequest::Ask(_));
    let para_ordem = trocada(false);
    let ordem = para_ordem
        .as_deref()
        .and_then(|t| certo(t, lingua).filter(e_da_corrida));
    if ordem.is_some() {
        return ordem;
    }
    let para_pergunta = trocada(true);
    if let Some(t) = para_pergunta
        .as_ref()
        .filter(|t| Some(*t) != para_ordem.as_ref())
    {
        let r = certo(t, lingua).filter(pergunta);
        if r.is_some() {
            return r;
        }
    }
    let heard = para_pergunta.unwrap_or(heard);
    let p = parecido::pergunta(&heard, lingua, marcada)?;
    if se_e && *p.pede == VoiceRequest::Ask(Question::LastLap) {
        return None;
    }
    // "Os pneus estão gastos" só é uma pergunta com o ponto.
    if marcada || p.sem_ponto {
        return Some(p.pede.clone());
    }
    certo(p.texto.trim_matches(['?', '¿']), lingua).filter(pergunta)
}

/// "É a última volta?" não pergunta pelo tempo dela.
fn pergunta_se_e(heard: &str, lingua: Lingua) -> bool {
    let baixo = heard.trim_start_matches(['¿', ' ']).to_lowercase();
    match lingua {
        Lingua::PtPt | Lingua::PtBr => baixo.starts_with('é'),
        Lingua::EsEs => baixo.starts_with("es "),
        Lingua::EnGb => baixo.starts_with("is "),
    }
}

/// Uma paragem ou uma pergunta sobre a corrida: o que se pode perceber por palavras trocadas. Mudar de modo não
/// (só pelas frases inteiras de [`trocas::modo`]), nem o número de uma volta: onde "box" se ouviu "fox", "volta
/// vinte" ouviu-se "volta 2".
fn e_da_corrida(r: &VoiceRequest) -> bool {
    match r {
        VoiceRequest::BoxOn(l) => *l == StopLap::WindowEnd,
        VoiceRequest::BoxNow
        | VoiceRequest::BoxNextLap
        | VoiceRequest::WantsStop
        | VoiceRequest::StayOut
        | VoiceRequest::NotThisLap
        | VoiceRequest::Ask(_) => true,
        VoiceRequest::Repeat
        | VoiceRequest::Cancel
        | VoiceRequest::HowToStop
        | VoiceRequest::AskOtherCar
        | VoiceRequest::Complaint { .. }
        | VoiceRequest::Command(_)
        | VoiceRequest::Free(_)
        | VoiceRequest::UnsureStop
        | VoiceRequest::Unknown => false,
    }
}

/// O que ele pediu, à letra. `None`: não se percebe.
fn certo(heard: &str, lingua: Lingua) -> Option<VoiceRequest> {
    a_letra(heard, lingua, true)
}

/// O mesmo, sem os outros [`assuntos`]: os pedidos e as perguntas de sempre.
fn de_sempre(heard: &str, lingua: Lingua) -> Option<VoiceRequest> {
    a_letra(heard, lingua, false)
}

fn a_letra(heard: &str, lingua: Lingua, outros: bool) -> Option<VoiceRequest> {
    let t = normalize(heard);
    let portuguese = matches!(lingua, Lingua::PtPt | Lingua::PtBr);
    let words: Vec<&str> = t.split(' ').collect();
    let block: &[&str] = match lingua {
        Lingua::PtPt | Lingua::PtBr => BLOCK_PT,
        Lingua::EsEs => BLOCK_ES,
        Lingua::EnGb => BLOCK_EN,
    };
    // Em PT e ES só a pontuação conta aqui: "quando puderes, modo corrida" é um pedido.
    let question = tem_ponto(heard) || lingua == Lingua::EnGb && is_question(heard, &words, lingua);
    let blocked = question || words.iter().any(|w| block.contains(w));
    // "I can't hear you, louder": quem não ouve ou não percebe pode mudar a voz. (Em português
    // quem trata disso é o `apply_command`.)
    let cannot_hear = !question
        && !portuguese
        && (0..words.len())
            .filter(|&k| block.contains(&words[k]))
            .all(|k| temas::nao_ouviu(&words, k, lingua));
    let table: Vec<(&'static str, Act)> = match lingua {
        Lingua::PtPt => PT.to_vec(),
        // O piloto brasileiro também pode dizer as palavras de Portugal.
        Lingua::PtBr => BR.iter().chain(PT.iter()).copied().collect(),
        Lingua::EsEs => ES.to_vec(),
        Lingua::EnGb => EN.to_vec(),
    };
    // "Não ouvi, repete" e "qual é a minha melhor volta?" valem mesmo com o "não" ou a
    // pergunta; mudar o modo ou a voz não.
    let found = if blocked {
        let safe: Vec<(&'static str, Act)> = table
            .iter()
            .copied()
            .filter(|(_, a)| match a {
                Act::Repeat | Act::BestLap => true,
                Act::Cmd(c) => cannot_hear && c.starts_with("fala "),
            })
            .collect();
        best_match(&words, &safe)
    } else {
        best_match(&words, &table)
    };
    let found = match found {
        Some(Act::Cmd(c)) if c.starts_with("modo ") && desliga_um_modo(&words, lingua) => None,
        f => f,
    };
    // "O da frente está em modo atacar", "ele vai mais depressa nas retas": é dele que se fala.
    let (deste, do_outro) = sem_o_outro(heard, lingua);
    let found = match found {
        Some(Act::Cmd(_)) if do_outro => {
            best_match(&normalize(&deste).split(' ').collect::<Vec<_>>(), &table)
        }
        f => f,
    };
    // Quem pede para calar um tema, ou para voltar a falar dele, diz o nome do tema: não é uma pergunta.
    // "Quero saber dos pneus" é isso; "quero saber como estão os pneus" não.
    let sobre_falar = !temas::calar(heard, lingua).is_empty()
        || !temas::ligar(heard, lingua).is_empty() && !falas::quer_saber(&words, lingua);
    if !sobre_falar && let Some(r) = race_request(heard, lingua, question, outros) {
        // "Repete" e os pedidos da tabela são mais certos do que uma pergunta que só se parece com elas.
        return Some(match (found, r) {
            // "A melhor volta dele" não é a do piloto.
            (Some(Act::BestLap), VoiceRequest::AskOtherCar) => VoiceRequest::AskOtherCar,
            // Nem a melhor volta da corrida.
            (Some(Act::BestLap), r @ VoiceRequest::Ask(Question::Other(_))) => r,
            (Some(a), VoiceRequest::Ask(_) | VoiceRequest::AskOtherCar) => a.into(),
            (_, r) => r,
        });
    }
    if let Some(a) = found {
        return Some(a.into());
    }
    let request = if portuguese {
        // Em português só o `apply_command` sabe se percebe a frase: pergunta-se-lhe, sem mudar nada.
        let percebe =
            |t: &&str| DriverPrefs::default().apply_command(t) != PrefChange::NotUnderstood;
        match Some(heard.trim()).filter(percebe) {
            // Só conta o que ele disse antes de falar do outro.
            Some(_) if do_outro && !sobre_falar => match percebe(&deste.as_str()) {
                true => Some(deste),
                false => return Some(VoiceRequest::Unknown),
            },
            pede => pede.map(str::to_string),
        }
    } else {
        topic_request(heard, lingua).filter(|_| !question)
    };
    if let Some(t) = request {
        return Some(VoiceRequest::Free(t));
    }
    // Só agora: nenhuma destas perguntas tira o lugar a um pedido.
    if outros
        && !sobre_falar
        && let Some(r) = outro_assunto(heard, lingua, question, false)
    {
        return Some(r);
    }
    // "Box não tem pneus": respondia-se "Entendido.", e ele ficava a pensar que era à paragem.
    let (topic, corner) = complaint(heard, lingua).filter(|_| !duvida_se_para(heard, lingua))?;
    Some(VoiceRequest::Complaint { topic, corner })
}

/// Falou de parar nas boxes, e não se sabe se para.
fn duvida_se_para(heard: &str, lingua: Lingua) -> bool {
    da_paragem(&com_pausas(heard, lingua), lingua) == Some(Paragem::Duvida)
}

fn da_paragem(palavras: &[(String, bool)], lingua: Lingua) -> Option<Paragem> {
    falas::paragem(&com_pausa(palavras), lingua)
}

fn com_pausa(palavras: &[(String, bool)]) -> Vec<Palavra<'_>> {
    palavras
        .iter()
        .map(|p| Palavra {
            w: &p.0,
            pausa: p.1,
        })
        .collect()
}

/// A frase sem o que se diz de outro carro: em cada bocado entre pausas, até onde se começa a falar dele. E se
/// se tirou alguma coisa.
fn sem_o_outro(heard: &str, lingua: Lingua) -> (String, bool) {
    let palavras = com_pausas(heard, lingua);
    let bocados = palavras.chunk_by(|_, b| !b.1).map(|c| {
        let c: Vec<&str> = c.iter().map(|p| p.0.as_str()).collect();
        let fica = falas::antes_do_outro(&c, lingua);
        (fica.join(" "), fica.len() < c.len())
    });
    let (fica, tirou): (Vec<String>, Vec<bool>) = bocados.unzip();
    let fica: Vec<String> = fica.into_iter().filter(|b| !b.is_empty()).collect();
    (fica.join(", "), tirou.contains(&true))
}

/// As palavras da frase, cada uma com a pausa escrita antes dela, se a havia (vírgula, ponto…). O
/// reconhecimento escreve muitas vezes "tires" e "boxe", e "do not" é "don't".
fn com_pausas(heard: &str, lingua: Lingua) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for parte in heard.split([',', '.', ';', ':', '!', '?', '¡', '¿', '…', '(', ')', '\n']) {
        for (k, w) in normalize(parte).split_whitespace().enumerate() {
            let antes = out.last().filter(|_| k > 0).map(|a| a.0.as_str());
            let junta = match (antes, w) {
                (Some("do"), "not") => Some("dont"),
                (Some("will"), "not") => Some("wont"),
                _ => None,
            };
            if let Some(j) = junta.filter(|_| lingua == Lingua::EnGb)
                && let Some(a) = out.last_mut()
            {
                a.0 = j.into();
                continue;
            }
            let w = match w {
                "tire" if lingua == Lingua::EnGb => "tyre",
                "tires" if lingua == Lingua::EnGb => "tyres",
                "boxe" => "box",
                w => w,
            };
            out.push((w.into(), k == 0));
        }
    }
    out
}

/// Um pedido de paragem ou uma pergunta sobre a corrida.
fn race_request(heard: &str, lingua: Lingua, question: bool, outros: bool) -> Option<VoiceRequest> {
    let palavras = com_pausas(heard, lingua);
    let pede = da_paragem(&palavras, lingua);
    // "Há Safety Car, paro?", "que pneus ponho na paragem?": é mais do que perguntar quando para. Sem o ponto de
    // interrogação, um pedido para parar é sempre um pedido.
    if outros
        && (question || matches!(pede, None | Some(Paragem::Duvida)))
        && let Some(r) = outro_assunto(heard, lingua, question, true)
    {
        return Some(r);
    }
    match pede {
        // "Cancela?": não se sabe o que quer saber.
        Some(Paragem::Cancela) if question => {}
        // Ainda pode ser outra coisa ([`interpret`]).
        None | Some(Paragem::Duvida) => {}
        // "Vamos às boxes?", "box?": quer saber, não pede.
        Some(_) if question => return Some(VoiceRequest::Ask(Question::PitWindow)),
        Some(Paragem::Ja) => return Some(VoiceRequest::BoxNow),
        Some(Paragem::NaSeguinte) => return Some(VoiceRequest::BoxNextLap),
        Some(Paragem::Numa(l)) => return Some(VoiceRequest::BoxOn(l)),
        Some(Paragem::Quer) => return Some(VoiceRequest::WantsStop),
        Some(Paragem::Fica) => return Some(VoiceRequest::StayOut),
        Some(Paragem::FicaNesta) => return Some(VoiceRequest::NotThisLap),
        Some(Paragem::Cancela) => return Some(VoiceRequest::Cancel),
    }
    let words: Vec<&str> = palavras.iter().map(|p| p.0.as_str()).collect();
    match falas::pergunta(&words, lingua, question)? {
        Pergunta::Sobre(Question::LastLap) if pergunta_se_e(heard, lingua) => None,
        p => Some(p.into()),
    }
}

impl From<Pergunta> for VoiceRequest {
    fn from(p: Pergunta) -> Self {
        match p {
            Pergunta::Sobre(q) => Self::Ask(q),
            Pergunta::OutroCarro => Self::AskOtherCar,
            Pergunta::ComoParar => Self::HowToStop,
        }
    }
}

/// Uma pergunta sobre um dos outros [`assuntos`]. `antes`: só o que as perguntas de sempre percebiam mal.
fn outro_assunto(heard: &str, lingua: Lingua, question: bool, antes: bool) -> Option<VoiceRequest> {
    let heard = &parou_e_entrou(heard, lingua);
    let palavras = com_pausas(heard, lingua);
    let nomes = Nomes::de(heard);
    let r = assuntos::pergunta(&com_pausa(&palavras), lingua, question, antes, &nomes)?;
    // "¿Entro si llueve?": não se sabe se manda parar, e por isso também não se responde a outra coisa.
    let se_para = matches!(
        r,
        Pergunta::Sobre(Question::Other(Subject::StopNow)) | Pergunta::OutroCarro
    );
    let duvida = !se_para && da_paragem(&palavras, lingua) == Some(Paragem::Duvida);
    (!duvida && !juntas::manda_tambem(heard, &palavras, lingua, question, r)).then(|| r.into())
}

/// "¿Hamilton **paró**?", "¿**entró** el Safety Car?": sem o acento eram "paro" e "entro", que são do piloto.
fn parou_e_entrou(heard: &str, lingua: Lingua) -> Cow<'_, str> {
    let troca = [
        ("paró", "ha parado"),
        ("Paró", "Ha parado"),
        ("entró", "ha entrado"),
        ("Entró", "Ha entrado"),
        ("aprovechó", "ha aprovechado"),
    ];
    if lingua != Lingua::EsEs || !troca.iter().any(|(de, _)| heard.contains(de)) {
        return Cow::Borrowed(heard);
    }
    let heard = troca
        .iter()
        .fold(heard.to_string(), |t, (de, para)| t.replace(de, para));
    Cow::Owned(heard)
}

/// "A tua melhor volta foi a volta 3: 1:23,456." — dita com pedaços gravados
/// (`summary.best_lap.N` e o tempo em `time.*`). `None` se a volta ou o tempo não se puderem
/// dizer com o que está gravado (volta 1 a 120, tempo até 9:59,949).
pub fn best_lap_call(lap: u8, time_ms: u32) -> Option<String> {
    if !(1..=120).contains(&lap) || time_ms == 0 || time_ms > crate::target::MAX_MS {
        return None;
    }
    let (min, resto) = (time_ms / 60_000, time_ms % 60_000);
    let (seg, mil) = (resto / 1000, resto % 1000);
    Some(if min == 0 {
        format!("{BEST_LAP_PREFIX}{lap}: {seg},{mil:03}.")
    } else {
        format!("{BEST_LAP_PREFIX}{lap}: {min}:{seg:02},{mil:03}.")
    })
}

const BEST_LAP_PREFIX: &str = "A tua melhor volta foi a volta ";

/// Os pedaços de [`best_lap_call`]: `summary.best_lap.N` e o tempo (como a volta-alvo).
pub fn best_lap_pieces(text: &str) -> Option<Vec<String>> {
    let rest = text.strip_prefix(BEST_LAP_PREFIX)?;
    let (n, tempo) = rest.split_once(": ")?;
    if n.is_empty() || !n.chars().all(|c| c.is_ascii_digit()) || n.starts_with('0') {
        return None;
    }
    let lap: u32 = n.parse().ok().filter(|l| (1..=120).contains(l))?;
    // O tempo diz-se como na volta-alvo: reaproveita-se a leitura dela.
    let mut out = crate::target::pieces(&format!("{} {tempo}", crate::target::TODAY))?;
    out[0] = format!("summary.best_lap.{lap}");
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(t: &str) -> VoiceRequest {
        interpret(t, Lingua::PtPt)
    }

    /// O que o Parakeet escreveu, com ruído, em vez de um modo (gravações de teste, 28/12/2026).
    #[test]
    fn modes_heard_as_another_word() {
        for l in [Lingua::PtPt, Lingua::PtBr] {
            let ouve = |t| interpret(t, l);
            assert_eq!(ouve("Modo Atacado."), VoiceRequest::Command("modo atacar"));
            assert_eq!(
                ouve("Modo culpar pneus."),
                VoiceRequest::Command("modo poupar pneus")
            );
            // Só a frase inteira, letra a letra: "todo" está a uma letra de "modo".
            for t in [
                "Fui atacado na curva três.",
                "Estou todo atacado.",
                "O Hamilton está todo atacado.",
                "Modo atacada.",
                "Estou em modo atacado.",
                "Desliga o modo atacado.",
                "Vou culpar pneus.",
                "Todo culpar pneus.",
                "Não quero o modo atacado.",
                "Modo atacado?",
                "O da frente está em modo atacado.",
            ] {
                let r = ouve(t);
                assert!(!matches!(r, VoiceRequest::Command(_)), "{l:?} {t:?}: {r:?}");
            }
            // Um pedido certo dito ao lado ganha.
            for (t, quer) in [
                ("Modo corrida, modo culpar pneus.", "modo corrida"),
                ("Poupar pneus, modo atacado.", "modo poupar pneus"),
                ("Mais devagar, modo atacado.", "fala mais devagar"),
            ] {
                assert_eq!(ouve(t), VoiceRequest::Command(quer), "{l:?} {t:?}");
            }
        }
    }

    /// Desligar um modo ligava-o, e "?!" era lido como uma ordem.
    #[test]
    fn turning_a_mode_off_does_not_turn_it_on() {
        let sem_modo = |t: &str, l: Lingua| {
            let r = interpret(t, l);
            let aplica = match &r {
                VoiceRequest::Command(c) => c.starts_with("modo "),
                VoiceRequest::Free(t) => {
                    let mut p = DriverPrefs::default();
                    p.apply_command(t);
                    p.mode != DriverPrefs::default().mode
                }
                _ => false,
            };
            assert!(!aplica, "{l:?} {t:?}: {r:?}");
        };
        for l in [Lingua::PtPt, Lingua::PtBr] {
            for t in [
                "Desliga o modo atacar.",
                "Desliga o modo de ataque.",
                "Modo atacar, desliga.",
                "Podes desligar o modo defender?",
                "Desativa o modo qualificação.",
                "Tira o modo atacar.",
                "Tira-me do modo atacar.",
                "Evita o modo atacar.",
                "Nada de poupar pneus.",
                "Nada de modo atacar.",
                "Desliga o poupar combustível.",
                "Modo atacar?!",
                "Modo atacar?...",
            ] {
                sem_modo(t, l);
            }
        }
        for t in [
            "Desactiva el modo atacar.",
            "Apaga el modo ataque.",
            "Nada de ahorrar neumáticos.",
            "¿Modo atacar?!",
        ] {
            sem_modo(t, Lingua::EsEs);
        }
        for t in [
            "Turn off attack mode.",
            "Turn attack mode off.",
            "Switch off the attack mode.",
            "Attack mode off.",
            "Disable race mode.",
            "Attack mode?!",
        ] {
            sem_modo(t, Lingua::EnGb);
        }
        // Continua a ser um pedido.
        for (t, l, quer) in [
            (
                "Tira o pé, modo poupar pneus.",
                Lingua::PtPt,
                "modo poupar pneus",
            ),
            ("Modo atacar!", Lingua::PtPt, "modo atacar"),
            ("Modo atacar...", Lingua::PtBr, "modo atacar"),
            ("Nada, modo corrida.", Lingua::PtPt, "modo corrida"),
            ("Liga o modo atacar.", Lingua::PtPt, "modo atacar"),
            ("Activa el modo atacar.", Lingua::EsEs, "modo atacar"),
            ("Turn on attack mode.", Lingua::EnGb, "modo atacar"),
            (
                "Back off, save the tyres.",
                Lingua::EnGb,
                "modo poupar pneus",
            ),
        ] {
            assert_eq!(interpret(t, l), VoiceRequest::Command(quer), "{l:?} {t:?}");
        }
    }

    #[test]
    fn what_whisper_tiny_heard_in_the_tests() {
        // Textos que o Whisper tiny devolveu ao ouvir os pedaços gravados (ver o teste do
        // crate `drivingai-stt`), com os erros dele.
        assert_eq!(
            pt("Mado corrida, modo corrida,"),
            VoiceRequest::Command("modo corrida")
        );
        // Dois erros ("Mado-currida", sem o vocabulário no Whisper) já é demais: não adivinha.
        assert_eq!(
            pt("Mado-currida."),
            VoiceRequest::Free("Mado-currida.".into())
        );
        assert_eq!(
            pt("modo poupar pneu,"),
            VoiceRequest::Command("modo poupar pneus")
        );
        assert_eq!(pt("modo aticar."), VoiceRequest::Command("modo atacar"));
        assert_eq!(
            pt("Vamo mais alto, v"),
            VoiceRequest::Command("fala mais alto")
        );
        assert_eq!(
            interpret("Vou lume mais alto.", Lingua::PtBr),
            VoiceRequest::Command("fala mais alto")
        );
        assert_eq!(
            interpret("modo economizar pneus,", Lingua::PtBr),
            VoiceRequest::Command("modo poupar pneus")
        );
        assert_eq!(
            interpret("modo classificação, modo", Lingua::PtBr),
            VoiceRequest::Command("modo qualificação")
        );
        assert_eq!(
            interpret("modo carera, modo", Lingua::EsEs),
            VoiceRequest::Command("modo corrida")
        );
        assert_eq!(
            interpret("modo clacificación, modo clasificación, modo", Lingua::EsEs),
            VoiceRequest::Command("modo qualificação")
        );
        assert_eq!(
            interpret("modo cuidar los neumáticos. Modo", Lingua::EsEs),
            VoiceRequest::Command("modo poupar pneus")
        );
        assert_eq!(
            interpret("tyre saving mode, tyre", Lingua::EnGb),
            VoiceRequest::Command("modo poupar pneus")
        );
        assert_eq!(
            interpret("Volume up,", Lingua::EnGb),
            VoiceRequest::Command("fala mais alto")
        );
    }

    #[test]
    fn repeat_and_best_lap() {
        assert_eq!(pt("Repete!"), VoiceRequest::Repeat);
        assert_eq!(pt("Não ouvi, repete."), VoiceRequest::Repeat);
        assert_eq!(
            pt("Qual é a minha melhor volta?"),
            VoiceRequest::Ask(Question::BestLap)
        );
        assert_eq!(
            interpret("¿Cuál es mi mejor vuelta?", Lingua::EsEs),
            VoiceRequest::Ask(Question::BestLap)
        );
        assert_eq!(interpret("Say again?", Lingua::EnGb), VoiceRequest::Repeat);
        assert_eq!(
            interpret("What's my best lap?", Lingua::EnGb),
            VoiceRequest::Ask(Question::BestLap)
        );
    }

    #[test]
    fn negations_and_free_requests_go_to_apply_command() {
        assert_eq!(
            pt("Não me fales dos pneus"),
            VoiceRequest::Free("Não me fales dos pneus".into())
        );
        assert_eq!(
            pt("podes falar nas curvas"),
            VoiceRequest::Free("podes falar nas curvas".into())
        );
        // Em ES/EN só vai para o `apply_command`, já em português, quem pede para calar um
        // tema ou voltar a falar dele. (Até aqui este pedido não se percebia em ES/EN: a regra
        // "negação e verbo de falar" passou a valer nas 4 línguas.)
        assert_eq!(
            interpret("don't talk about the tyres", Lingua::EnGb),
            VoiceRequest::Free("não me fales de pneus".into())
        );
        assert_eq!(
            interpret(
                "No me hables de los neumáticos ni de la frenada.",
                Lingua::EsEs
            ),
            VoiceRequest::Free("não me fales de pneus nem de travagem".into())
        );
        assert_eq!(
            interpret("Talk about the tyres again.", Lingua::EnGb),
            VoiceRequest::Free("volta a falar de pneus".into())
        );
        // O resto não se adivinha.
        assert_eq!(
            interpret("Can you talk about the tyres again?", Lingua::EnGb),
            VoiceRequest::Unknown
        );
        assert_eq!(interpret("Música,", Lingua::EsEs), VoiceRequest::Unknown);
        assert_eq!(pt("   "), VoiceRequest::Unknown);
    }

    /// O que o piloto ouve e o que muda, como em `Pipeline::on_driver_said`.
    fn answer(p: &mut crate::DriverPrefs, heard: &str, lingua: Lingua) -> String {
        use crate::PrefChange;
        let r = match interpret(heard, lingua) {
            VoiceRequest::Command(c) => p.apply_command(c),
            VoiceRequest::Free(t) => p.apply_command(&t),
            VoiceRequest::Unknown | VoiceRequest::Complaint { .. } => PrefChange::NotUnderstood,
            other => panic!("{heard} → {other:?}"),
        };
        match r {
            PrefChange::Applied(t) | PrefChange::Refused(t) => t,
            PrefChange::NotUnderstood => NOT_UNDERSTOOD.into(),
        }
    }

    #[test]
    fn a_complaint_in_any_language_changes_nothing_and_never_gets_an_ok() {
        for (l, heard, topic, corner) in [
            (
                Lingua::PtPt,
                "Não dá para travar aos cinquenta.",
                Topic::Braking,
                None,
            ),
            (
                Lingua::PtPt,
                "Os pneus não têm aderência.",
                Topic::Tyres,
                None,
            ),
            (Lingua::PtPt, "A bateria não chega.", Topic::Energy, None),
            (
                Lingua::PtPt,
                "Não consigo travar na curva 4.",
                Topic::Braking,
                Some(4),
            ),
            (
                Lingua::PtBr,
                "Não dá pra frear nos cinquenta.",
                Topic::Braking,
                None,
            ),
            (
                Lingua::PtBr,
                "Os pneus não têm aderência.",
                Topic::Tyres,
                None,
            ),
            (Lingua::PtBr, "A bateria não chega.", Topic::Energy, None),
            (
                Lingua::EsEs,
                "No puedo frenar a los cincuenta.",
                Topic::Braking,
                None,
            ),
            (
                Lingua::EsEs,
                "Los neumáticos no tienen agarre.",
                Topic::Tyres,
                None,
            ),
            (Lingua::EsEs, "La batería no llega.", Topic::Energy, None),
            (
                Lingua::EnGb,
                "I can't brake at fifty.",
                Topic::Braking,
                None,
            ),
            (Lingua::EnGb, "The tyres have no grip.", Topic::Tyres, None),
            (Lingua::EnGb, "The battery won't last.", Topic::Energy, None),
            // Com palavras de um pedido curto pelo meio.
            (Lingua::EnGb, "I can't save the tyres.", Topic::Tyres, None),
            (
                Lingua::EnGb,
                "The battery isn't louder.",
                Topic::Energy,
                None,
            ),
            (
                Lingua::EsEs,
                "No puedo ahorrar combustible.",
                Topic::Fuel,
                None,
            ),
            (
                Lingua::PtPt,
                "Não consigo poupar pneus.",
                Topic::Tyres,
                None,
            ),
            (
                Lingua::PtPt,
                "Não consigo travar mais devagar.",
                Topic::Braking,
                None,
            ),
        ] {
            let mut p = crate::DriverPrefs::default();
            assert_eq!(answer(&mut p, heard, l), NOT_UNDERSTOOD, "{l:?}: {heard}");
            assert_eq!(p, crate::DriverPrefs::default(), "{l:?}: {heard}");
            assert_eq!(complaint(heard, l), Some((topic, corner)), "{heard}");
            assert_eq!(
                interpret(heard, l),
                VoiceRequest::Complaint { topic, corner },
                "{l:?}: {heard}"
            );
        }
    }

    #[test]
    fn muting_and_bringing_back_works_in_the_four_languages() {
        for (l, mute, unmute) in [
            (
                Lingua::PtPt,
                "não me fales dos pneus",
                "volta a falar dos pneus",
            ),
            (
                Lingua::PtBr,
                "não fala dos pneus",
                "volte a falar dos pneus",
            ),
            (
                Lingua::EsEs,
                "no me hables de los neumáticos",
                "vuelve a hablar de los neumáticos",
            ),
            (
                Lingua::EnGb,
                "stop talking about the tyres",
                "talk about the tyres again",
            ),
        ] {
            let mut p = crate::DriverPrefs::default();
            assert_eq!(answer(&mut p, mute, l), "Combinado, deixo de falar disso.");
            assert_eq!(p.muted().collect::<Vec<_>>(), [Topic::Tyres], "{mute}");
            assert_eq!(complaint(mute, l), None, "{mute}");
            assert_eq!(answer(&mut p, unmute, l), "Combinado, volto a falar disso.");
            assert_eq!(p, crate::DriverPrefs::default(), "{unmute}");
            assert_eq!(complaint(unmute, l), None, "{unmute}");
        }
    }

    /// Quem não ouve ou não percebe pede para mudar a voz: essa negação não trava o pedido.
    /// Nas outras, e nos modos, continua a travar.
    #[test]
    fn who_cannot_hear_can_still_change_the_voice() {
        for (l, heard, reply) in [
            (
                Lingua::EnGb,
                "I can't hear you, louder.",
                "Volume mais alto.",
            ),
            (
                Lingua::EnGb,
                "Can't hear you, louder please.",
                "Volume mais alto.",
            ),
            (
                Lingua::EnGb,
                "I can't hear you, volume up.",
                "Volume mais alto.",
            ),
            (
                Lingua::EnGb,
                "i cannot hear you louder",
                "Volume mais alto.",
            ),
            (Lingua::EnGb, "cant hear talk slower", "Falo mais devagar."),
            (Lingua::EsEs, "No te oigo, más alto.", "Volume mais alto."),
            (Lingua::PtPt, "Não te ouço, mais alto.", "Volume mais alto."),
            // Não é a voz que o piloto quer mudar.
            (
                Lingua::EnGb,
                "I didn't understand race mode",
                NOT_UNDERSTOOD,
            ),
            (Lingua::EnGb, "The tyres aren't louder.", NOT_UNDERSTOOD),
            (
                Lingua::EnGb,
                "I can hear you, don't talk faster",
                NOT_UNDERSTOOD,
            ),
            (Lingua::EsEs, "No entiendo el modo carrera.", NOT_UNDERSTOOD),
        ] {
            let mut p = crate::DriverPrefs::default();
            assert_eq!(answer(&mut p, heard, l), reply, "{l:?}: {heard}");
        }
    }

    #[test]
    fn a_question_is_not_a_complaint() {
        for (l, t) in [
            (Lingua::PtPt, "Os pneus não têm aderência?"),
            (Lingua::PtPt, "porque é que os pneus não têm aderência"),
            (Lingua::PtBr, "por que os pneus não têm aderência"),
            (Lingua::EsEs, "¿Por qué los neumáticos no tienen agarre?"),
            (Lingua::EsEs, "por qué los neumáticos no tienen agarre"),
            (Lingua::EnGb, "why can't I brake later"),
            (Lingua::PtPt, ""),
        ] {
            assert_eq!(complaint(t, l), None, "{t}");
        }
        assert!(complaint("por favor, os pneus não têm aderência", Lingua::PtPt).is_some());
    }

    #[test]
    fn cancelling_or_asking_never_changes_the_mode() {
        // Casos do revisor: com a tolerância, estas frases mudavam o modo ao contrário.
        for t in [
            "para de poupar pneus",
            "sai do modo atacar",
            "esquece o modo corrida",
            "acabou o modo qualificação",
            "devo poupar pneus?",
            "poupar pneus ou atacar?",
        ] {
            assert!(
                !matches!(pt(t), VoiceRequest::Command(_)),
                "{t} → {:?}",
                pt(t)
            );
        }
        for t in [
            "stop attack mode",
            "quit race mode",
            "cancel fuel saving",
            "is it louder now",
        ] {
            assert_eq!(interpret(t, Lingua::EnGb), VoiceRequest::Unknown, "{t}");
        }
        // (Pergunta como estão os pneus: responde-se.)
        assert_eq!(
            interpret("should I save the tyres?", Lingua::EnGb),
            VoiceRequest::Ask(Question::Tyres)
        );
        assert_eq!(
            interpret("modo carrera para la última vuelta", Lingua::EsEs),
            VoiceRequest::Command("modo corrida")
        );
        for t in ["deja de ahorrar combustible", "sal del modo ataque"] {
            assert_eq!(interpret(t, Lingua::EsEs), VoiceRequest::Unknown, "{t}");
        }
    }

    #[test]
    fn radio_talk_is_not_a_request() {
        // Conversa normal de rádio (casos do revisor) não vira pedido curto.
        for t in [
            "muda para o modo de energia máximo",
            "modo de energia médio",
            "o carro à direita",
            "estou a perder na direita",
            "o volume está mais alto que o jogo",
            "a pressão está mais alta",
            "Bandeira vermelha, volta às boxes",
        ] {
            assert!(
                !matches!(
                    pt(t),
                    VoiceRequest::Command(_)
                        | VoiceRequest::Repeat
                        | VoiceRequest::Ask(_)
                        | VoiceRequest::BoxNow
                        | VoiceRequest::BoxNextLap
                        | VoiceRequest::WantsStop
                        | VoiceRequest::StayOut
                ),
                "{t} → {:?}",
                pt(t)
            );
        }
        assert!(!matches!(
            interpret("pode atacar", Lingua::PtBr),
            VoiceRequest::Command(_)
        ));
    }

    #[test]
    fn unrelated_words_are_not_requests() {
        for t in ["Música,", "E aí!", "o carro da frente travou cedo", "modo"] {
            assert!(
                matches!(pt(t), VoiceRequest::Free(_)),
                "{t} não devia ser um pedido curto"
            );
        }
        assert_eq!(
            interpret("hello there", Lingua::EnGb),
            VoiceRequest::Unknown
        );
    }

    #[test]
    fn best_lap_is_said_with_recorded_pieces() {
        let t = best_lap_call(3, 83_456).unwrap();
        assert_eq!(t, "A tua melhor volta foi a volta 3: 1:23,456.");
        assert_eq!(
            best_lap_pieces(&t).unwrap(),
            [
                "summary.best_lap.3",
                "time.min.1",
                "time.sec.23",
                "time.end.5"
            ]
        );
        let t = best_lap_call(12, 58_031).unwrap();
        assert_eq!(
            best_lap_pieces(&t).unwrap(),
            ["summary.best_lap.12", "time.sec.58", "time.end.0"]
        );
        assert_eq!(best_lap_call(0, 83_456), None);
        assert_eq!(best_lap_call(121, 83_456), None);
        assert_eq!(best_lap_call(3, 0), None);
        assert_eq!(best_lap_call(3, 600_000), None);
        // Tudo o que se escreve tem pedaços: até ao último tempo, e nenhum depois.
        assert!(best_lap_pieces(&best_lap_call(3, 599_949).unwrap()).is_some());
        assert_eq!(best_lap_call(3, 599_950), None);
        assert_eq!(
            best_lap_pieces("A tua melhor volta foi a volta 03: 1:23,456."),
            None
        );
        assert_eq!(
            best_lap_pieces("A tua melhor volta foi a volta 200: 1:23,456."),
            None
        );
    }

    #[test]
    fn every_command_is_understood_by_apply_command() {
        // Cada pedido curto, passado a `apply_command`, muda mesmo alguma coisa (e a
        // resposta é uma frase gravada).
        for (_, act) in PT.iter().chain(BR).chain(ES).chain(EN) {
            if let Act::Cmd(c) = act {
                let mut p = crate::DriverPrefs::default();
                match p.apply_command(c) {
                    crate::PrefChange::Applied(r) => {
                        assert!(crate::speech::pieces(&r).is_some(), "{c} → {r}")
                    }
                    other => panic!("{c} → {other:?}"),
                }
            }
        }
    }
}
