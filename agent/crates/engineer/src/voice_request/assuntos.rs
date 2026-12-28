//! Os outros assuntos de uma corrida: ritmo, danos, chuva, penalizações, travões, setores, setup… O que aqui se
//! reconhece é **só uma pergunta**. Quem responde é [`crate::answers`]; o que a app ainda não sabe também é
//! resposta, e di-lo com franqueza.
//!
//! Cada assunto tem umas regras ([`Regra`]): palavras que têm de estar na frase, e outras com que ela já fala de
//! outra coisa. Uma frase só conta se perguntar mesmo: com o ponto de interrogação, ou a começar como uma pergunta
//! ([`pergunta_mesmo`]). "A asa da frente está partida" e "baixa o diferencial" não perguntam nada.
//!
//! **As ordens vêm primeiro:** o que [`super::falas::paragem`] percebe como parar ou ficar em pista nunca chega
//! aqui sem o ponto de interrogação, nem o que já era um pedido de modo ou de voz. Também não se adivinha uma
//! destas perguntas pelo som ([`super::parecido`]): mal ouvida, pede-se ao piloto para repetir.
//!
//! ⚠️ POR CONFIRMAR com pilotos: as listas foram escritas por nós.

use super::falas::{Palavra, de_outro_carro, numero, tem_palavra};
use super::{Pergunta, Question};
use crate::Lingua;

mod en;
mod es;
mod pt;

/// Um assunto de que só se fala quando o piloto pergunta. Percebe-se à letra, e responde-se quase sempre no
/// painel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Subject {
    /// "Como está o meu ritmo?"
    Pace,
    /// "Tenho danos?", "como está a asa da frente?"
    Damage,
    /// O motor e a caixa.
    Engine,
    /// "Vai chover?"
    Rain,
    /// "Tenho alguma penalização?"
    Penalties,
    /// "Quantos avisos de limites de pista tenho?"
    TrackLimits,
    /// "Se parar agora, em que lugar saio?"
    Rejoin,
    TrackTemp,
    /// "Como está a pista?", "está a secar?"
    Track,
    Brakes,
    Sectors,
    /// "Quem tem a volta mais rápida?"
    FastestLap,
    /// "Que pneus tenho?"
    TyresNow,
    /// "Que pneus ponho?"
    TyresNext,
    /// "Quanta asa meto na paragem?"
    WingSetup,
    /// O Overtake dos carros de 2026, ou o DRS dos de 2025.
    Overtake,
    EnergyMode,
    /// "Há Safety Car?"
    SafetyCar,
    /// "Paro com o Safety Car?", "compensa parar agora?"
    StopNow,
    /// "Como estamos?"
    Report,
    /// "Onde travo na curva 4?", "que mudança uso na curva 4?" (`None`: não disse qual).
    Corner(Option<u8>),
    BrakeBias,
    Differential,
    /// "O da frente já parou?"
    OthersStop,
    /// "Estás a ouvir-me?"
    Radio,
    /// Percebe-se, e a app ainda não sabe responder: o undercut, o tempo que se perde nas boxes, quem vai em
    /// primeiro.
    NotYet,
}

impl Subject {
    pub const ALL: [Self; 26] = [
        Self::Pace,
        Self::Damage,
        Self::Engine,
        Self::Rain,
        Self::Penalties,
        Self::TrackLimits,
        Self::Rejoin,
        Self::TrackTemp,
        Self::Track,
        Self::Brakes,
        Self::Sectors,
        Self::FastestLap,
        Self::TyresNow,
        Self::TyresNext,
        Self::WingSetup,
        Self::Overtake,
        Self::EnergyMode,
        Self::SafetyCar,
        Self::StopNow,
        Self::Report,
        Self::Corner(None),
        Self::BrakeBias,
        Self::Differential,
        Self::OthersStop,
        Self::Radio,
        Self::NotYet,
    ];
}

/// Palavras ou frases sem acentos, minúsculas. "travo*" é qualquer palavra que comece assim.
type Lista = &'static [&'static str];

/// Uma maneira de falar de um assunto.
struct Regra {
    pede: Question,
    /// Uma de cada um destes grupos tem de estar na frase.
    tem: &'static [Lista],
    /// Com uma destas fala-se de outra coisa.
    sem: Lista,
    /// Ganha às perguntas de [`super::falas`], que com estas palavras respondiam a outra coisa.
    antes: bool,
    /// É sobre o carro dele: do de outro diz-se que não se sabe.
    do_carro: bool,
    /// É um pedido, mesmo sem perguntar: "faz-me um ponto da situação".
    livre: bool,
}

const fn regra(pede: Question, tem: &'static [Lista]) -> Regra {
    Regra {
        pede,
        tem,
        sem: &[],
        antes: false,
        do_carro: false,
        livre: false,
    }
}

const fn sobre(pede: Subject, tem: &'static [Lista]) -> Regra {
    regra(Question::Other(pede), tem)
}

impl Regra {
    const fn sem(mut self, sem: Lista) -> Self {
        self.sem = sem;
        self
    }

    const fn antes(mut self) -> Self {
        self.antes = true;
        self
    }

    const fn do_carro(mut self) -> Self {
        self.do_carro = true;
        self
    }

    const fn livre(mut self) -> Self {
        self.livre = true;
        self
    }
}

/// O que se diz numa língua.
struct Assuntos {
    /// Por ordem: ganha a primeira que servir.
    regras: &'static [Regra],
    /// Frases inteiras, sem as palavras de `enche`.
    inteiras: &'static [(Question, Lista)],
    /// Idem, mas só com o ponto de interrogação: "travões?".
    curtas: &'static [(Question, Lista)],
    enche: Lista,
    negam: Lista,
    /// "Vai chover ou não?" não nega nada, nem "não vai chover?".
    nao_negam: Lista,
    /// Começam como uma pergunta e não o são: "what a penalty".
    conversa: Lista,
    /// Com que palavras começa uma pergunta, mesmo sem o ponto…
    comeca: Lista,
    /// … e as que podem vir antes delas: "**em** que lugar".
    preposicoes: Lista,
    curva: Lista,
    /// "Terceira curva".
    ordinais: Lista,
    /// De quem é, e quem faz: a seguir a uma de `de` ou antes de uma de `faz` só pode vir uma de `meu`. O resto é um
    /// nome ("o Hamilton tem danos?"), e não se responde com o que é do piloto.
    de: Lista,
    faz: Lista,
    meu: Lista,
    /// Em inglês o verbo vem antes: "has Hamilton stopped".
    faz_antes: bool,
}

impl Assuntos {
    fn de(lingua: Lingua) -> &'static Self {
        match lingua {
            Lingua::PtPt | Lingua::PtBr => &pt::PT,
            Lingua::EsEs => &es::ES,
            Lingua::EnGb => &en::EN,
        }
    }
}

/// Uma pergunta com mais palavras do que isto é conversa.
const MAX_PALAVRAS: usize = 16;

/// O que ele pergunta, se é um destes assuntos. `marcada`: há um ponto de interrogação. `antes`: só o que [`super::falas`]
/// percebia mal.
pub(super) fn pergunta(
    palavras: &[Palavra],
    lingua: Lingua,
    marcada: bool,
    antes: bool,
) -> Option<Pergunta> {
    let a = Assuntos::de(lingua);
    let words: Vec<&str> = palavras.iter().map(|p| p.w).collect();
    let conversa = a.conversa.iter().any(|x| ha(&words, x));
    if words.is_empty() || words.len() > MAX_PALAVRAS || conversa || nega(&words, a, marcada) {
        return None;
    }
    let resto: Vec<&str> = words
        .iter()
        .copied()
        .filter(|w| !a.enche.contains(w))
        .collect();
    let sem_enche = |x: &'static str| x.split(' ').filter(|w| !a.enche.contains(w));
    let toda = |l: &Lista| l.iter().any(|x| resto.iter().copied().eq(sem_enche(x)));
    let curtas = a.curtas.iter().filter(|_| marcada);
    let mut inteiras = a.inteiras.iter().chain(curtas);
    if !antes && let Some((q, _)) = inteiras.find(|(_, l)| toda(l)) {
        return Some(Pergunta::Sobre(*q));
    }
    let pergunta = marcada || pergunta_mesmo(palavras, a);
    let tem = |l: &Lista| l.iter().any(|x| ha(&words, x));
    let r = a.regras.iter().find(|r| {
        (r.antes || !antes) && (pergunta || r.livre) && r.tem.iter().all(tem) && !tem(&r.sem)
    })?;
    if r.do_carro {
        if de_outro_carro(&words, lingua) {
            return Some(Pergunta::OutroCarro);
        }
        if de_alguem(&words, a) {
            return None;
        }
    }
    Some(Pergunta::Sobre(match r.pede {
        Question::Other(Subject::Corner(_)) => {
            Question::Other(Subject::Corner(curva(palavras, a, lingua)))
        }
        q => q,
    }))
}

/// Está lá esta palavra, esta frase, ou uma palavra que comece assim ("travo*")?
fn ha(words: &[&str], x: &str) -> bool {
    match x.strip_suffix('*') {
        Some(inicio) => words.iter().any(|w| w.starts_with(inicio)),
        None => tem_palavra(words, x),
    }
}

/// Uma negação é uma queixa ou uma conversa, a não ser no fim ("chove ou não?") ou em "não vai chover?".
fn nega(words: &[&str], a: &Assuntos, marcada: bool) -> bool {
    let salva = marcada && a.nao_negam.iter().any(|x| ha(words, x));
    !salva && words.iter().any(|w| a.negam.contains(w))
}

/// Pergunta mesmo, sem o ponto de interrogação: a frase, ou um bocado dela depois de uma pausa, começa como uma
/// pergunta.
fn pergunta_mesmo(palavras: &[Palavra], a: &Assuntos) -> bool {
    palavras.chunk_by(|_, b| !b.pausa).any(|bocado| {
        let mut w = bocado
            .iter()
            .map(|p| p.w)
            .skip_while(|w| a.enche.contains(w))
            .skip_while(|w| a.preposicoes.contains(w));
        w.next().is_some_and(|w| a.comeca.contains(&w))
    })
}

/// Fala-se de alguém que não se conhece: "os danos do Hamilton", "o Hamilton tem danos?", "has Hamilton stopped".
fn de_alguem(words: &[&str], a: &Assuntos) -> bool {
    let conhecida = |w: &str| {
        a.meu.contains(&w)
            || a.de.contains(&w)
            || a.enche.contains(&w)
            || a.comeca.contains(&w)
            || a.preposicoes.contains(&w)
            || w.bytes().all(|b| b.is_ascii_digit())
    };
    words.windows(2).any(|w| {
        let faz = if a.faz_antes {
            a.faz.contains(&w[0]) && !conhecida(w[1])
        } else {
            a.faz.contains(&w[1]) && !conhecida(w[0])
        };
        a.de.contains(&w[0]) && !conhecida(w[1]) || faz
    })
}

/// O número da curva de que ele fala: "curva quatro", "turn 9", "a terceira curva".
fn curva(palavras: &[Palavra], a: &Assuntos, lingua: Lingua) -> Option<u8> {
    let k = palavras.iter().position(|p| a.curva.contains(&p.w))?;
    let ordinal = || {
        let antes = palavras.get(k.checked_sub(1)?)?.w;
        let i = a
            .ordinais
            .iter()
            .position(|x| x.split('|').any(|y| y == antes))?;
        u8::try_from(i + 1).ok()
    };
    let max = u8::try_from(crate::corners::MAX_CORNERS).unwrap_or(u8::MAX);
    numero(palavras, k + 1, lingua)
        .filter(|n| *n <= max)
        .or_else(ordinal)
}
