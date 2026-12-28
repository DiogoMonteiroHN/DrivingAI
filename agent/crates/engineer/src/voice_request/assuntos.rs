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
//! **O que é do piloto só se diz de quem pergunta por ele** ([`de_quem`]): "quem foi penalizado?" e "o Hamilton tem
//! danos?" são de outro carro, e na dúvida não se responde.
//!
//! ⚠️ POR CONFIRMAR com pilotos: as listas foram escritas por nós.

use super::falas::{Palavra, de_outro_carro, numero, tem_palavra};
use super::{Pergunta, Question, normalize};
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
    /// `None`: com estas palavras fala-se de outra coisa, e não se procura mais ("paro se chover?").
    pede: Option<Question>,
    /// Uma de cada um destes grupos tem de estar na frase.
    tem: &'static [Lista],
    /// Com uma destas fala-se de outra coisa.
    sem: Lista,
    /// Ganha às perguntas de [`super::falas`], que com estas palavras respondiam a outra coisa.
    antes: bool,
    /// É sobre o carro dele: do de outro diz-se que não se sabe ([`de_quem`]).
    do_carro: bool,
    /// É de todos, mas com uma destas, ou com um nome a seguir a "do", é só de outro: "a volta mais rápida **dele**".
    de_todos: Lista,
    /// Com uma destas é mesmo do carro dele, ainda que fale de outro: "**levei** uma penalização por tocar no
    /// Hamilton".
    dele: Lista,
    /// É um pedido, mesmo sem perguntar: "faz-me um ponto da situação".
    livre: bool,
}

const fn regra(pede: Question, tem: &'static [Lista]) -> Regra {
    Regra {
        pede: Some(pede),
        ..nada(tem)
    }
}

const fn nada(tem: &'static [Lista]) -> Regra {
    Regra {
        pede: None,
        tem,
        sem: &[],
        antes: false,
        do_carro: false,
        de_todos: &[],
        dele: &[],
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

    const fn de_todos(mut self, de_outro: Lista) -> Self {
        self.de_todos = de_outro;
        self
    }

    const fn dele(mut self, dele: Lista) -> Self {
        self.dele = dele;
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
    /// Idem, e antes de se ver se é um pedido para parar: "Safety Car, box?".
    paro_com_ele: Lista,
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
    /// Um carro que não é o dele, sem dizer qual: "**quem** tem penalizações?", "o carro **à minha frente**".
    de_outro: Lista,
    /// É dele que fala: "**tenho**", "**estou**".
    eu: Lista,
    /// "O **meu** Ferrari tem danos?"
    meus: Lista,
    /// De quem é, e quem faz: a seguir a uma de `de`, antes de uma de `faz` ou em "tem **o** …" só pode vir uma palavra
    /// conhecida. O resto é um nome ("o Hamilton tem danos?"), e não se responde com o que é do piloto.
    de: Lista,
    artigos: Lista,
    faz: Lista,
    /// As conhecidas, além das que estão nas regras.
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

/// Também se escrevem com maiúscula, e não são ninguém: "que asa uso em Monza?".
const PISTAS: Lista = &[
    "abu",
    "dhabi",
    "algarve",
    "aragon",
    "atlanta",
    "austin",
    "australia",
    "austria",
    "azerbaijao",
    "bahrain",
    "bahrein",
    "baku",
    "barcelona",
    "barein",
    "bathurst",
    "brands",
    "brasil",
    "brazil",
    "budapeste",
    "canada",
    "catalunha",
    "catalunya",
    "cataluna",
    "catar",
    "china",
    "cota",
    "daytona",
    "donington",
    "estoril",
    "francorchamps",
    "glen",
    "hatch",
    "hungaroring",
    "hungria",
    "hungary",
    "imola",
    "indianapolis",
    "interlagos",
    "jeddah",
    "jeda",
    "jerez",
    "kyalami",
    "laguna",
    "lusail",
    "madrid",
    "mans",
    "melbourne",
    "mexico",
    "miami",
    "misano",
    "monaco",
    "montreal",
    "monza",
    "mugello",
    "nordschleife",
    "nurburgring",
    "oulton",
    "portimao",
    "qatar",
    "ricard",
    "sebring",
    "shanghai",
    "silverstone",
    "singapore",
    "singapura",
    "singapur",
    "snetterton",
    "spa",
    "spielberg",
    "suzuka",
    "valencia",
    "vegas",
    "watkins",
    "xangai",
    "zandvoort",
    "zolder",
];

/// O que ele pergunta, se é um destes assuntos. `marcada`: há um ponto de interrogação. `antes`: só o que [`super::falas`]
/// percebia mal.
pub(super) fn pergunta(
    palavras: &[Palavra],
    lingua: Lingua,
    marcada: bool,
    antes: bool,
    nomes: &Nomes,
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
    if marcada && toda(&a.paro_com_ele) {
        return Some(Pergunta::Sobre(Question::Other(Subject::StopNow)));
    }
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
    let corner = matches!(r.pede, Some(Question::Other(Subject::Corner(_))));
    let n = curva(palavras, a, lingua).filter(|_| corner);
    if r.do_carro && !tem(&r.dele) {
        // Sem o número da curva não se mostra nada dele: "a curva Copse" é um sítio, e não alguém.
        let nomes = if corner && n.is_none() {
            &Nomes::default()
        } else {
            nomes
        };
        match de_quem(&words, a, lingua, nomes) {
            Dono::Piloto => {}
            Dono::Outro => return Some(Pergunta::OutroCarro),
            Dono::NaoSei => return None,
        }
    }
    let pede = r.pede?;
    if tem(&r.de_todos) || !r.de_todos.is_empty() && nomes.dono(&words, a, r) {
        return Some(Pergunta::OutroCarro);
    }
    Some(Pergunta::Sobre(if corner {
        Question::Other(Subject::Corner(n))
    } else {
        pede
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

/// Começa como uma pergunta: "**em que** lugar", "**que** pneus".
pub(super) fn comeca(palavras: &[Palavra], lingua: Lingua) -> bool {
    let a = Assuntos::de(lingua);
    let mut w = palavras.iter().map(|p| p.w);
    w.find(|w| !a.enche.contains(w) && !a.preposicoes.contains(w))
        .is_some_and(|w| a.comeca.contains(&w) || w == "que")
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

/// As palavras que o reconhecimento escreveu com maiúscula: é assim que ele escreve um nome.
#[derive(Debug, Default)]
pub(super) struct Nomes {
    /// A meio de uma frase.
    meio: Vec<String>,
    /// A primeira de cada frase: tem-na sempre, por isso sozinha não diz nada.
    inicio: Vec<String>,
}

impl Nomes {
    pub(super) fn de(heard: &str) -> Self {
        let mut nomes = Self::default();
        let mut comeca = true;
        for w in heard.split_whitespace() {
            comeca |= w.starts_with(['¿', '¡']);
            let mut letras = w.trim_start_matches(|c: char| !c.is_alphabetic()).chars();
            let maiuscula = letras.next().is_some_and(char::is_uppercase)
                && letras.next().is_some_and(char::is_lowercase);
            if maiuscula {
                let onde = if comeca {
                    &mut nomes.inicio
                } else {
                    &mut nomes.meio
                };
                onde.extend(normalize(w).split(' ').map(str::to_string));
            }
            comeca = w.ends_with(['.', '?', '!', '…', ':']);
        }
        nomes
    }
}

impl Nomes {
    /// "A volta mais rápida **do Hamilton**", "**Hamilton's** fastest lap".
    fn dono(&self, words: &[&str], a: &Assuntos, r: &Regra) -> bool {
        let nome = |w: &str| self.meio.iter().any(|n| n == w) && !a.meu.contains(&w);
        let do_que = |w: &str| {
            let mut frases = r.tem.iter().copied().flatten();
            frases.any(|x| x.split(' ').next() == Some(w))
        };
        words.windows(2).any(|w| {
            (a.de.contains(&w[0]) || w[0] == "de") && nome(w[1]) || nome(w[0]) && do_que(w[1])
        })
    }
}

/// De quem é o carro de que se fala.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dono {
    Piloto,
    Outro,
    /// Há ali uma palavra que pode ser um nome mal escrito.
    NaoSei,
}

/// De quem se fala: "os danos do Hamilton", "o Hamilton tem danos?", "has Hamilton stopped", "quem tem danos?".
fn de_quem(words: &[&str], a: &Assuntos, lingua: Lingua, nomes: &Nomes) -> Dono {
    if de_outro_carro(words, lingua) || a.de_outro.iter().any(|x| ha(words, x)) {
        return Dono::Outro;
    }
    let das_regras = |w: &str| {
        let frases = a.regras.iter().flat_map(|r| r.tem).copied().flatten();
        frases
            .flat_map(|x| x.split(' '))
            .any(|x| ha(&[w], x) || x == w)
    };
    let estranha = |w: &str| {
        let sabidas = [
            a.meu,
            a.eu,
            a.meus,
            a.enche,
            a.comeca,
            a.preposicoes,
            a.ordinais,
            a.de,
            a.artigos,
            a.faz,
            a.curva,
            PISTAS,
        ];
        !sabidas.iter().any(|l| l.contains(&w))
            && !w.bytes().all(|b| b.is_ascii_digit())
            && !das_regras(w)
    };
    let nome = |l: &[String], w: &str| l.iter().any(|n| n == w);
    // "O meu Ferrari" é o dele.
    let meu = |i: usize| i > 0 && a.meus.contains(&words[i - 1]);
    let mut nomeados = words.iter().enumerate();
    if nomeados.any(|(i, w)| nome(&nomes.meio, w) && estranha(w) && !meu(i)) {
        return Dono::Outro;
    }
    let faz = |w: &str| a.faz.contains(&w);
    let alguem = (0..words.len()).find(|&i| {
        let antes = |k: usize| i.checked_sub(k).map(|i| words[i]);
        let de = antes(1).is_some_and(|w| a.de.contains(&w));
        let quem_faz = if a.faz_antes {
            antes(1).is_some_and(faz)
        } else {
            words.get(i + 1).is_some_and(|w| faz(w))
                || antes(1).is_some_and(|w| a.artigos.contains(&w)) && antes(2).is_some_and(faz)
        };
        (de || quem_faz) && estranha(words[i]) && !meu(i)
    });
    match alguem {
        None => Dono::Piloto,
        Some(i) if nome(&nomes.inicio, words[i]) => Dono::Outro,
        // "Tenho os travões a ferver?" é dele.
        Some(_) if a.eu.iter().any(|x| ha(words, x)) => Dono::Piloto,
        Some(_) => Dono::NaoSei,
    }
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
