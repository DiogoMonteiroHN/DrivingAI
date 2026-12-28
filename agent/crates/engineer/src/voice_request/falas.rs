//! O que se diz ao rádio para parar nas boxes ([`paragem`]) e para perguntar como vai a corrida
//! ([`pergunta`]), nas 4 línguas.
//!
//! Um pedido de paragem só conta se a frase não disser mais nada: "o da frente vai às boxes" e "vou parar
//! de poupar" não são "box". Uma pergunta reconhece-se pelo assunto e por uma palavra de quem pergunta
//! ("quanto", "como"…), ou pelo assunto sozinho ("pneus?"); "os pneus estão gastos" só com o ponto de
//! interrogação. Uma negação nunca é uma pergunta. Na dúvida não se adivinha: o engenheiro diz que não
//! percebeu.
//!
//! **Os outros carros não são o dele:** "como estão os pneus do da frente?" nunca se responde com os pneus
//! do piloto ([`Pergunta::OutroCarro`]).
//!
//! **O que o reconhecimento ouve mal** não se trata aqui: aqui só conta a palavra certa. As trocas que valem
//! para uma ordem ("fox" por "box") são a lista fechada de [`super::trocas`]; uma pergunta mal ouvida procura-se
//! em [`super::parecido`].
//!
//! ⚠️ POR FAZER: medir com pilotos (as listas e os limites vêm de vozes sintéticas). E uma negação que se perde
//! não se recupera pelo texto: "já não vou parar" ouve-se "então eu vou parar". Esta conhece-se e não combina
//! nenhuma paragem; outras podem passar. O que salva o piloto é ouvir o que ficou combinado e dizer "cancela".

use super::{Question, distance};
use crate::Lingua;

mod palavras;
mod paragem;

pub(super) use paragem::{Palavra, Paragem, Segue};

/// Uma pergunta com mais palavras do que isto é conversa.
const MAX_PALAVRAS: usize = 14;

/// O que o piloto quer saber.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pergunta {
    Sobre(Question),
    /// Os pneus, o combustível, a bateria, os tempos ou a paragem de outro carro.
    OutroCarro,
    /// "Posso pedir a paragem por aqui?"
    ComoParar,
}

/// Um assunto: as palavras dele, as que mostram que é uma pergunta sobre como ele está, e as que só o
/// mostram com um ponto de interrogação ou com uma palavra de quem pergunta.
struct Assunto {
    nome: &'static [&'static str],
    pergunta: &'static [&'static str],
    com_ponto: &'static [&'static str],
}

/// As palavras de uma língua (sem acentos, minúsculas).
struct Falas {
    parar: paragem::DeParar,
    negam: &'static [&'static str],
    /// "Vou ficar sem combustível?": esse "sem" não nega nada.
    ficar_sem: &'static [&'static str],
    /// Quem pergunta, mesmo sem o ponto de interrogação.
    interroga: &'static [&'static str],
    /// Quem fala de fazer alguma coisa ("como poupo a bateria") não pergunta como ela está.
    fazer: &'static [&'static str],
    combustivel: Assunto,
    bateria: Assunto,
    pneus: Assunto,
    /// "Qual é o desgaste?": é o dos pneus.
    desgaste: &'static [&'static str],
    /// "Os pneus **aguentam**?"
    aguentar: &'static [&'static str],
    /// Outra pessoa: "ele", "dele", "os outros".
    outro: &'static [&'static str],
    /// O carro da frente ou o de trás, e não os pneus dessa ponta do carro dele.
    carro_dele: &'static [&'static str],
    /// Quem diz isto antes de um modo ou da voz fala de outro carro, ou conta o que se passa: "**está em** modo
    /// atacar", "**vou mais** devagar aqui".
    sobre_ele: &'static [&'static str],
    /// O mesmo, se houver um nome antes: "o Hamilton **vai mais** depressa".
    faz: &'static [&'static str],
    /// "Os pneus **do** Hamilton"…
    de_quem: &'static [&'static str],
    /// … e o que pode vir a seguir sem ser de outro: "os pneus do **lado** direito".
    dele_proprio: &'static [&'static str],
    safety_car: &'static [&'static str],
    /// "Quando vai parar": não é o piloto…
    terceiro: &'static [&'static str],
    /// … a não ser "a gente vai parar".
    nos: &'static [&'static str],
    /// Peças do carro: "a asa da frente" não é o carro da frente.
    pecas: &'static [&'static str],
    frente: &'static [&'static str],
    tras: &'static [&'static str],
    distancia: &'static [&'static str],
    /// "Quem vem atrás?"
    quem: &'static [&'static str],
    /// Sozinha, é para o de trás: "qual é a minha vantagem?".
    vantagem: &'static [&'static str],
    /// Sozinha, é para o da frente: "gap?".
    diferenca: &'static [&'static str],
    /// Sozinhas são a pergunta: "o da frente?".
    so_frente: &'static [&'static str],
    so_tras: &'static [&'static str],
    ultima: &'static [&'static str],
    pergunta_ultima: &'static [&'static str],
    /// "Que tempo fiz?", sem falar de nenhuma volta.
    que_tempo: &'static [&'static str],
    volta: &'static [&'static str],
    /// "A melhor **volta** do Hamilton": de quem é, como nos pneus.
    da_volta: &'static [&'static str],
    melhor: &'static [&'static str],
    /// Palavras à volta de uma pergunta curta ("diz-me a última volta").
    curtas: &'static [&'static str],
    /// As de quem pergunta quanto tem ("quanta vantagem tenho").
    tenho: &'static [&'static str],
    /// As de quem pergunta pelo carro da frente ou de trás ("como vai o da frente").
    como_vai: &'static [&'static str],
    /// "Quanto falta para a última volta": não é o tempo dela.
    falta: &'static [&'static str],
    quanto: &'static [&'static str],
    janela: &'static [&'static str],
    quando: &'static [&'static str],
    paramos: &'static [&'static str],
    /// "Paramos?" sozinho.
    paramos_nos: &'static [&'static str],
    /// "Quando troco de pneus?"
    trocar: &'static [&'static str],
    /// Pedir a paragem a alguém.
    pedir: &'static [&'static str],
    saber: &'static [&'static str],
    como_quanto: &'static [&'static str],
    /// Frases inteiras, sem as palavras de `enche`: onde perde tempo ou o que pode melhorar…
    onde_perco: &'static [&'static str],
    /// … quantas voltas faltam, ou em que lugar vai…
    da_corrida: &'static [&'static str],
    /// … e se tem de poupar, com ou sem um dos nomes de cima ("preciso de poupar os pneus?").
    poupar: &'static [&'static str],
    enche: &'static [&'static str],
    artigos: &'static [&'static str],
}

impl Falas {
    fn de(lingua: Lingua) -> &'static Falas {
        match lingua {
            Lingua::PtPt | Lingua::PtBr => &palavras::PT,
            Lingua::EsEs => &palavras::ES,
            Lingua::EnGb => &palavras::EN,
        }
    }
}

/// Os inícios destas palavras chegam ("poup": poupo, poupar, poupança)…
const SO_O_INICIO: usize = 3;

/// `frase` começa em que palavra de `em`?
fn onde(em: &[&str], frase: &str) -> Option<(usize, usize)> {
    let k = frase.split(' ').count();
    em.windows(k.max(1))
        .position(|w| w.iter().copied().eq(frase.split(' ')))
        .map(|i| (i, k))
}

/// Uma palavra que se diz à volta de um pedido de paragem, e que sozinha não pede nada ("ok", "engenheiro").
pub(super) fn so_enche(w: &str, lingua: Lingua) -> bool {
    Falas::de(lingua).parar.enche_o_pedido(w)
}

/// O que vem no princípio destas palavras, até à primeira pausa: nada, só a volta, ou mais alguma coisa.
pub(super) fn a_seguir(palavras: &[Palavra], lingua: Lingua) -> Segue {
    paragem::a_seguir(palavras, &Falas::de(lingua).parar, lingua)
}

/// "Box", "boxes": uma palavra que sozinha é um pedido para parar.
pub(super) fn e_box(w: &str, lingua: Lingua) -> bool {
    Falas::de(lingua).parar.caixa.contains(&w)
}

/// As palavras que se dizem antes de se falar de outro carro: "o da frente **está em** modo atacar", "**ele** vai
/// mais depressa". As que vêm a seguir são sobre ele. (`palavras`: sem pausas pelo meio.)
pub(super) fn antes_do_outro<'a, 'b>(palavras: &'a [&'b str], lingua: Lingua) -> &'a [&'b str] {
    let f = Falas::de(lingua);
    let dele = [f.outro, f.carro_dele, f.sobre_ele];
    let dele = dele.into_iter().flatten().filter_map(|x| onde(palavras, x));
    // "Vai mais devagar" é um pedido; "o Hamilton vai mais devagar" não.
    let faz = f
        .faz
        .iter()
        .filter_map(|x| onde(palavras, x))
        .filter(|(i, _)| palavras[..*i].iter().any(|w| !so_enche(w, lingua)));
    let fim = dele.chain(faz).map(|(i, _)| i).min();
    &palavras[..fim.unwrap_or(palavras.len())]
}

/// O piloto quer parar nas boxes, ou já não quer?
pub(super) fn paragem(palavras: &[Palavra], lingua: Lingua) -> Option<Paragem> {
    paragem::paragem(palavras, &Falas::de(lingua).parar, lingua)
}

/// "Quero saber **como** estão os pneus", "quero saber **o** desgaste dos pneus": é uma pergunta. "Quero saber dos pneus" é querer voltar a ouvir
/// falar deles.
pub(super) fn quer_saber(words: &[&str], lingua: Lingua) -> bool {
    let f = Falas::de(lingua);
    f.saber.iter().any(|s| {
        onde(words, s).is_some_and(|(i, k)| {
            let depois = words.get(i + k);
            depois.is_some_and(|w| f.como_quanto.contains(w))
        })
    })
}

/// O que o piloto pergunta sobre a corrida, se é uma pergunta destas. `marcada`: há um ponto de
/// interrogação, ou a frase começa como uma pergunta.
pub(super) fn pergunta(words: &[&str], lingua: Lingua, marcada: bool) -> Option<Pergunta> {
    use Pergunta::{ComoParar, OutroCarro, Sobre};
    let f = Falas::de(lingua);
    if let Some(q) = frase_inteira(words, f, marcada) {
        return Some(Sobre(q));
    }
    let ficar_sem = f.ficar_sem.iter().find_map(|x| onde(words, x));
    let nega = |(i, w): (usize, &&str)| {
        f.negam.contains(w) && !ficar_sem.is_some_and(|(a, k)| (a..a + k).contains(&i))
    };
    if words.len() > MAX_PALAVRAS || words.iter().enumerate().any(nega) {
        return None;
    }
    let tem = |l: &[&str]| l.iter().any(|x| tem_palavra(words, x));
    let fazer = words
        .iter()
        .any(|w| f.fazer.iter().any(|x| w == x || comeca(w, x)));
    if fazer {
        return None;
    }
    let marcada = marcada || tem(f.interroga);
    let curta = sem(words, &[f.curtas]);
    let sozinha = |l: &[&str]| l.contains(&curta.as_str());
    // "Pneus?" é a pergunta toda.
    let sobre = |a: &Assunto| {
        tem(a.nome) && (tem(a.pergunta) || marcada && tem(a.com_ponto)) || sozinha(a.nome)
    };
    let vizinho = tem(f.frente) || tem(f.tras);
    let outro = tem(f.outro) || lingua == Lingua::EsEs && fala_de_el(words);
    // "Posso parar de defender", "should I stop defending": não é nas boxes.
    let deixar = |w: &[&str]| w == ["parar", "de"] || w[0] == "stop" && w[1].ends_with("ing");
    let parar = tem(f.paramos) && !words.windows(2).any(deixar);
    if tem(f.pedir) && parar && !vizinho && !outro {
        return Some(ComoParar);
    }
    let pneus = tem(f.pneus.nome);
    // "Quando paramos?", "quando troco de pneus?", "quanto falta para a paragem?", "paramos?".
    let da_paragem = tem(f.quando) && (parar || tem(f.trocar) && pneus)
        || tem(f.falta) && tem(f.quanto) && parar
        || marcada && tem(f.paramos_nos);
    if da_paragem {
        if tem(f.safety_car) {
            return None;
        }
        if outro || vizinho {
            return Some(OutroCarro);
        }
        return (!terceira_pessoa(words, f, lingua)).then_some(Sobre(Question::PitWindow));
    }
    // "Os pneus da frente" são dele; os do carro da frente não se sabem, nem o combustível e a bateria.
    if pneus || tem(f.desgaste) && !tem(f.pecas) {
        let aguentam = marcada && !tem(f.ultima) && (tem(f.aguentar) || ficar_sem.is_some());
        let pergunta = aguentam || sobre(&f.pneus) || !pneus && (marcada || sozinha(f.desgaste));
        return match pergunta {
            false => None,
            true if outro
                || tem(f.carro_dele)
                || !pneus && vizinho
                || de_alguem(words, f, f.pneus.nome) =>
            {
                Some(OutroCarro)
            }
            true if aguentam => Some(Sobre(Question::TyresLast)),
            true => Some(Sobre(Question::Tyres)),
        };
    }
    let combustivel = sobre(&f.combustivel) || ficar_sem.is_some() && tem(f.combustivel.nome);
    let bateria =
        (sobre(&f.bateria) || ficar_sem.is_some() && tem(f.bateria.nome)) && !tem(f.pecas);
    if combustivel || bateria {
        return Some(match combustivel {
            _ if outro || vizinho => OutroCarro,
            true => Sobre(Question::Fuel),
            false => Sobre(Question::Battery),
        });
    }
    // "Paramos nesta volta": sem ponto de interrogação, continua a ser quem espera por uma resposta.
    let nesta = || {
        tem(f.paramos_nos)
            && [f.parar.nesta, f.parar.agora, f.parar.seguinte]
                .iter()
                .any(|l| tem(l))
    };
    if !vizinho && !outro && (tem(f.janela) || nesta()) {
        return Some(Sobre(Question::PitWindow));
    }
    // Os tempos dos outros também não se sabem.
    let (melhor, ultima) = (tem(f.melhor), tem(f.ultima) && !parar && !tem(f.falta));
    let da_volta = melhor || ultima && (tem(f.pergunta_ultima) || sozinha(f.ultima));
    if da_volta && !tem(f.pecas) && (vizinho || outro || de_alguem(words, f, f.da_volta)) {
        return Some(OutroCarro);
    }
    if vizinho && !tem(f.pecas) && !tem(f.combustivel.nome) && !tem(f.bateria.nome) {
        return distancia(words, f, lingua).map(Sobre);
    }
    let resto = sem(words, &[f.curtas, f.tenho]);
    if f.vantagem.contains(&resto.as_str()) {
        return Some(Sobre(Question::GapBehind));
    }
    if f.diferenca.contains(&resto.as_str()) {
        return Some(Sobre(Question::GapAhead));
    }
    if melhor && !vizinho {
        return Some(Sobre(Question::BestLap));
    }
    let tempo = !outro && tem(f.que_tempo) && !tem(f.volta);
    (da_volta || tempo).then_some(Sobre(Question::LastLap))
}

/// As perguntas que se dizem quase sempre com as mesmas palavras: a frase toda tem de ser uma delas. Uma
/// ordem ("poupar combustível") só é pergunta com o ponto de interrogação.
fn frase_inteira(words: &[&str], f: &Falas, marcada: bool) -> Option<Question> {
    if words.len() > MAX_PALAVRAS {
        return None;
    }
    let frase: Vec<char> = sem(words, &[f.enche]).chars().collect();
    let uma_de = |frase: &[char], l: &[&str]| {
        l.iter().any(|x| {
            let x: Vec<char> = x.chars().collect();
            distance(&x, frase) <= super::allowed_errors(x.len())
        })
    };
    if uma_de(&frase, f.onde_perco) {
        return Some(Question::WhereLosing);
    }
    // "Quantas voltas faltam para o pit?" está a duas letras de "para o fim", e é pela paragem.
    let da_paragem = f.paramos.iter().any(|x| onde(words, x).is_some());
    if !da_paragem && uma_de(&frase, f.da_corrida) {
        return Some(Question::Race);
    }
    let (pneus, bateria, combustivel) = (f.pneus.nome, f.bateria.nome, f.combustivel.nome);
    let nomes = [f.enche, f.artigos, pneus, bateria, combustivel];
    let resto: Vec<char> = sem(words, &nomes).chars().collect();
    let de = |nome: &[&str]| words.iter().any(|w| nome.contains(w));
    (marcada && uma_de(&resto, f.poupar)).then(|| match () {
        () if de(pneus) => Question::Tyres,
        () if de(bateria) => Question::Battery,
        () => Question::Fuel,
    })
}

/// "Os pneus do Hamilton", "Hamilton's tyres": `nome` (os pneus, a volta) são de quem?
fn de_alguem(words: &[&str], f: &Falas, nome: &[&str]) -> bool {
    let da_volta = |w: &str| {
        let frases = f.ultima.iter().chain(f.melhor);
        frases.into_iter().any(|x| x.split(' ').any(|y| y == w))
    };
    let conhecida = |w: &str| {
        [
            f.dele_proprio,
            f.curtas,
            f.como_vai,
            f.pneus.nome,
            f.pneus.pergunta,
            f.pneus.com_ponto,
        ]
        .iter()
        .any(|l| l.contains(&w))
            || f.interroga.contains(&w)
            || f.aguentar.contains(&w)
            || da_volta(w)
    };
    let nome = |w: &str| nome.contains(&w);
    let do_pneu = |w: &str| nome(w) || f.frente.contains(&w) || f.tras.contains(&w);
    let de = |w: &[&str]| do_pneu(w[0]) && f.de_quem.contains(&w[1]) && !conhecida(w[2]);
    // Sem o apóstrofo, "Hamilton's" fica "hamiltons".
    let ingles =
        |w: &[&str]| w[0].len() > 3 && w[0].ends_with('s') && !conhecida(w[0]) && nome(w[1]);
    words.windows(3).any(de) || f.de_quem == ["of"] && words.windows(2).any(ingles)
}

/// "¿Cuándo va a parar **él**?": sem o acento é igual ao artigo, e por isso só no fim ou antes do verbo.
fn fala_de_el(words: &[&str]) -> bool {
    let verbo = ["va", "para", "entra", "sale", "ha", "tiene", "lleva"];
    words
        .iter()
        .enumerate()
        .any(|(i, w)| *w == "el" && i > 0 && words.get(i + 1).is_none_or(|x| verbo.contains(x)))
}

/// "Quando vai parar o Hamilton?", "when is Hamilton stopping?": não é o piloto.
fn terceira_pessoa(words: &[&str], f: &Falas, lingua: Lingua) -> bool {
    let tem = |l: &[&str]| l.iter().any(|x| onde(words, x).is_some());
    if lingua != Lingua::EnGb {
        return tem(f.terceiro) && !tem(f.nos);
    }
    let conhecida = |w: &str| {
        [
            f.nos,
            f.paramos,
            f.dele_proprio,
            f.janela,
            &["it", "best", "next", "a", "there", "last"],
        ]
        .iter()
        .any(|l| l.contains(&w))
    };
    words
        .windows(2)
        .any(|w| ["is", "does", "did", "has", "will", "whens"].contains(&w[0]) && !conhecida(w[1]))
}

/// "A quanto está o da frente?", "o de trás?". O carro de que se fala é o último que se diz: "a quanto
/// estou atrás do da frente".
fn distancia(words: &[&str], f: &Falas, lingua: Lingua) -> Option<Question> {
    let curta = sem(words, &[f.curtas, f.como_vai]);
    let so = |l: &[&str]| l.contains(&curta.as_str());
    if so(f.so_frente) {
        return Some(Question::GapAhead);
    }
    if so(f.so_tras) {
        return Some(Question::GapBehind);
    }
    let ultimo = |l: &[&str]| words.iter().rposition(|w| l.contains(w));
    let (frente, tras) = (ultimo(f.frente), ultimo(f.tras));
    // "Quem vem atrás?" ("quem vai à frente?" é o primeiro da corrida.)
    let quem = || frente.is_none() && words.iter().any(|w| f.quem.contains(w));
    if !words.iter().any(|w| f.distancia.contains(w)) && !quem() {
        return None;
    }
    let onde = frente.max(tras)?;
    // "A quanto estou atrás?": quem vai à frente é o outro.
    let sou_eu = frente.is_none() != tras.is_none() && fala_dele(words, onde, lingua);
    Some(if (frente > tras) != sou_eu {
        Question::GapAhead
    } else {
        Question::GapBehind
    })
}

/// A palavra `k` ("frente", "atrás") diz onde vai o próprio piloto, e não o outro carro?
fn fala_dele(words: &[&str], k: usize, lingua: Lingua) -> bool {
    let antes = k.checked_sub(1).map(|i| words[i]);
    let ha = |l: &[&str]| words[..k].iter().any(|w| l.contains(w));
    match lingua {
        Lingua::PtPt | Lingua::PtBr => {
            ha(&["estou", "vou", "ando", "to"])
                && !ha(&["carro", "cara", "do", "da", "ao"])
                && (words[k] == "atras" || antes == Some("a"))
        }
        Lingua::EsEs => {
            ha(&["estoy", "voy"]) && !ha(&["coche", "carro", "del"]) && antes == Some("por")
        }
        Lingua::EnGb => {
            words[k + 1..].starts_with(&["am", "i"]) || words[..k].ends_with(&["am", "i"])
        }
    }
}

/// A frase sem as palavras que não a mudam: "e o da frente" é "frente".
fn sem(words: &[&str], tirar: &[&[&str]]) -> String {
    let fica = |w: &&str| !tirar.iter().any(|l| l.contains(w));
    let ficam: Vec<&str> = words.iter().copied().filter(fica).collect();
    ficam.join(" ")
}

/// Fala-se de outro carro: "o da frente", "ele", "os outros".
pub(super) fn de_outro_carro(words: &[&str], lingua: Lingua) -> bool {
    let f = Falas::de(lingua);
    let tem = |l: &[&str]| l.iter().any(|x| tem_palavra(words, x));
    tem(f.outro) || tem(f.carro_dele) || lingua == Lingua::EsEs && fala_de_el(words)
}

/// O número escrito a partir da palavra `i` (sem uma pausa antes), em algarismos ou por extenso.
pub(super) fn numero(palavras: &[Palavra], i: usize, lingua: Lingua) -> Option<u8> {
    paragem::numero(palavras, i, &Falas::de(lingua).parar, lingua)
}

fn comeca(w: &str, inicio: &str) -> bool {
    inicio.len() >= SO_O_INICIO && w.starts_with(inicio)
}

/// Está lá esta palavra (ou estas, seguidas)? Só numa palavra comprida se aceita um erro de letra.
pub(super) fn tem_palavra(words: &[&str], x: &str) -> bool {
    if x.contains(' ') {
        return onde(words, x).is_some();
    }
    let letras: Vec<char> = x.chars().collect();
    words.iter().any(|w| {
        *w == x
            || super::allowed_errors(letras.len()) > 0
                && distance(&letras, &w.chars().collect::<Vec<_>>()) <= 1
    })
}

#[cfg(test)]
mod tests;
