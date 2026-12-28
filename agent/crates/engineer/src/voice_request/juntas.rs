//! Uma ordem e uma pergunta na mesma frase: "**vou às boxes** e que pneus ponho?". Responder só à pergunta era deixar
//! cair a ordem sem o dizer, e o piloto ficava a pensar que a paragem estava pedida: pede-se-lhe para repetir, como
//! antes de haver estes [`super::assuntos`].
//!
//! O reconhecimento nem sempre escreve a vírgula entre as duas. Por isso a frase corta-se em cada palavra: se um dos
//! lados, sozinho, manda, e o outro, sozinho, pergunta, são duas coisas. "Vou parar com o Safety Car?" é uma só: "com o
//! Safety Car" não pergunta nada.

use super::assuntos::{self, Nomes};
use super::falas::Pergunta;
use super::{Question, Subject, VoiceRequest, com_pausa, de_sempre, duvida_se_para};
use crate::Lingua;

/// Juntam duas frases.
const JUNTAM_PT: &[&str] = &["e", "mas", "entao"];
const JUNTAM_ES: &[&str] = &["y", "pero", "entonces"];
const JUNTAM_EN: &[&str] = &["and", "but", "so", "then"];

/// Antes de um pedido fazem dele outra coisa: "em que lugar saio **se** paro nesta volta", "**as** boxes agora".
const LIGAM_PT: &[&str] = &[
    "se", "quando", "que", "para", "pra", "pro", "de", "do", "da", "a", "as", "o", "os", "ao",
    "aos", "na", "nas", "no", "nos", "em", "com", "por", "ou", "sem", "eu", "ja", "nao", "devo",
    "posso", "vou", "vamos", "ir", "caso", "depois", "antes", "ate",
];
const LIGAM_ES: &[&str] = &[
    "si", "cuando", "que", "para", "de", "del", "a", "al", "el", "la", "los", "las", "en", "con",
    "por", "o", "sin", "yo", "ya", "no", "debo", "puedo", "voy", "vamos", "ir", "despues", "antes",
    "hasta", "me",
];
const LIGAM_EN: &[&str] = &[
    "if", "when", "that", "to", "of", "the", "a", "in", "into", "on", "at", "for", "with", "by",
    "or", "i", "we", "ill", "im", "were", "do", "dont", "not", "should", "can", "will", "am",
    "are", "is", "after", "before", "until", "till",
];

/// Destas, as que também começam um pedido: "**vou** às boxes".
const VOU: &[&str] = &["vou", "vamos", "voy", "me", "ill", "im", "i", "we"];

/// O que ele perguntou é `pede`: na mesma frase também mandou alguma coisa? `palavras` são as de `heard`.
pub(super) fn manda_tambem(
    heard: &str,
    palavras: &[(String, bool)],
    lingua: Lingua,
    marcada: bool,
    pede: Pergunta,
) -> bool {
    pela_pontuacao(heard, lingua) || pelas_palavras(heard, palavras, lingua, marcada, pede)
}

/// Sozinho, isto é uma ordem, ou fala de parar e não se sabe se para ("I will box")? É o que se percebia antes de haver
/// estes assuntos.
fn ordem(t: &str, lingua: Lingua) -> bool {
    use VoiceRequest::{Ask, AskOtherCar, Complaint, HowToStop, Unknown, UnsureStop};
    match de_sempre(t, lingua) {
        Some(r) => !matches!(
            r,
            Ask(_) | AskOtherCar | HowToStop | Complaint { .. } | Unknown | UnsureStop
        ),
        None => duvida_se_para(t, lingua),
    }
}

/// "Si paro ahora, ¿en qué posición salgo?": sem o acento de "sí", é uma condição.
fn condicao(t: &str, lingua: Lingua) -> bool {
    let t = t.trim_start_matches(['¿', ' ']).to_lowercase();
    lingua == Lingua::EsEs && t.starts_with("si ")
}

/// "**Cala-te**, vai chover?": o ponto de interrogação é só da última parte.
fn pela_pontuacao(heard: &str, lingua: Lingua) -> bool {
    let partes: Vec<&str> = heard
        .split_inclusive([',', '.', ';', ':', '!', '?', '¿', '…', '\n'])
        .collect();
    partes.len() > 1
        && partes
            .iter()
            .filter(|p| !p.ends_with('?') && !condicao(p, lingua))
            .any(|p| ordem(p, lingua))
}

/// A frase destas palavras, com as pausas que tinha.
fn texto(palavras: &[(String, bool)]) -> String {
    let mut t = String::new();
    for (i, (w, pausa)) in palavras.iter().enumerate() {
        t.push_str(match i {
            0 => "",
            _ if *pausa => ", ",
            _ => " ",
        });
        t.push_str(w);
    }
    t
}

fn pelas_palavras(
    heard: &str,
    palavras: &[(String, bool)],
    lingua: Lingua,
    marcada: bool,
    pede: Pergunta,
) -> bool {
    let (juntam, ligam) = match lingua {
        Lingua::PtPt | Lingua::PtBr => (JUNTAM_PT, LIGAM_PT),
        Lingua::EsEs => (JUNTAM_ES, LIGAM_ES),
        Lingua::EnGb => (JUNTAM_EN, LIGAM_EN),
    };
    let nomes = Nomes::de(heard);
    let pergunta = |p: &[(String, bool)]| {
        assuntos::pergunta(&com_pausa(p), lingua, marcada, false, &nomes).is_some()
    };
    // "… **que pneus** queres que ponha?": começa como uma pergunta, mesmo que sozinha não se perceba qual.
    let comeca = |p: &[(String, bool)]| marcada && assuntos::comeca(&com_pausa(p), lingua);
    let manda = |p: &[(String, bool)]| ordem(&texto(p), lingua);
    let decide =
        |p: &[(String, bool)]| de_sempre(&texto(p), lingua).is_some_and(|r| r.decides_stop());
    // "Is the safety car **coming in** this lap?": é ele que entra.
    let sai_ele = pede == Pergunta::Sobre(Question::Other(Subject::NotYet));
    // Aqui pode começar outra frase: "que lugar | **vou** às boxes", e não "se vou às | **boxes** agora".
    let separa = |antes: &str, w: &str| {
        !ligam.contains(&antes)
            && !(sai_ele && antes == "car")
            && (!ligam.contains(&w) || VOU.contains(&w))
    };
    // Um pedido para parar não tem de vir no princípio: "quando puderes **vou às boxes** que pneus ponho?".
    let decidiu = |p: &[(String, bool)]| {
        (0..p.len()).any(|i| (i == 0 || separa(&p[i - 1].0, &p[i].0)) && decide(&p[i..]))
    };
    // "Há Safety Car, paro já?" pergunta mesmo se para.
    let se_para = marcada && pede == Pergunta::Sobre(Question::Other(Subject::StopNow));
    (1..palavras.len()).any(|k| {
        let (antes, depois) = palavras.split_at(k);
        let (ultima, primeira) = (antes[k - 1].0.as_str(), depois[0].0.as_str());
        let pausa = depois[0].1 || juntam.contains(&primeira);
        // "Estou a andar bem **mais rápido**?" não manda falar mais depressa.
        let mandou = || {
            pausa && manda(depois)
                || separa(ultima, primeira)
                    && (decide(depois) || !["mais", "mas"].contains(&primeira) && manda(depois))
        };
        // "Paro agora **que** há Safety Car?"
        let porque = se_para && primeira == "que";
        !condicao(heard, lingua)
            && !porque
            && (pergunta(depois) && (manda(antes) || decidiu(antes))
                || comeca(depois) && decidiu(antes))
            || !se_para
                && !(lingua == Lingua::EsEs && primeira == "si")
                && pergunta(antes)
                && mandou()
    })
}
