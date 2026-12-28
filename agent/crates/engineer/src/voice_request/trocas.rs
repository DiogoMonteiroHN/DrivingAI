//! As palavras que o reconhecimento escreve em vez das certas: uma lista fechada por língua.
//!
//! **De onde vêm:** de gravações de teste feitas com vozes sintéticas (Piper, a várias velocidades, com e sem
//! ruído de motor) e passadas pelo motor da app (Parakeet TDT 0.6b v3). Uma palavra só entra se saiu em vez da
//! certa em duas gravações ou mais, e nunca em vez de outra coisa que também se testou (conversa, frases do
//! engenheiro, ruído). Nenhuma vem de um piloto.
//!
//! São as únicas trocas que valem para ordens, e só quando a frase inteira fica uma frase de paragem: "Fox na
//! próxima volta" é "box na próxima volta"; "gosto desta fox" não é nada. Os modos têm uma lista à parte, ainda
//! mais fechada: ver [`modo`].
//!
//! **O que ficou de fora de propósito**, por também se dizer numa corrida: "foco na próxima volta" (era "box"),
//! "hit this lap" (era "pit"), "vos en la próxima vuelta" (era "box"), "para na próxima volta" (era "paro").
//! E "então eu vou parar" ("já não vou parar") não se corrige: ver [`super::falas`].
//!
//! **Palavrões:** em inglês "fox" sozinho não conta, porque também é o que se ouve de um palavrão muito dito (14 em
//! 32 gravações). Com as vozes de português e de espanhol gravaram-se os mais comuns e outros gritos curtos, e o
//! inglês dito por elas (760 gravações): nenhum saiu "fox" nem "vox".

use super::falas::{Palavra, Segue, a_seguir, e_box, so_enche};
use crate::Lingua;

/// O que se ouviu, e a palavra certa.
type Lista = &'static [(&'static str, &'static str)];

struct Trocas {
    /// Não querem dizer nada nesta língua: valem mesmo sozinhas.
    sozinhas: Lista,
    /// Também podem ser outra coisa: só com mais alguma palavra de um pedido ("walks agora").
    acompanhadas: Lista,
    /// O mesmo, e só se a seguir não vem nada, ou só a volta: "vou parar se chover" não é "vou parar".
    no_fim: Lista,
    /// O mesmo, e só ao pé da volta ou de outro "box": "fox, my tyres are gone" podia ser um palavrão.
    com_a_volta: Lista,
    /// Só em português de Portugal.
    em_portugal: Lista,
    /// Só valem se a frase ficar uma pergunta sobre a corrida, nunca para uma ordem.
    perguntas: Lista,
}

const PT: Trocas = Trocas {
    sozinhas: &[
        ("fox", "box"),
        ("foxes", "boxes"),
        ("vox", "box"),
        ("boks", "box"),
        ("foks", "box"),
        ("foksis", "boxes"),
        ("boas boxes", "vou as boxes"),
        ("box em essa volta", "box nessa volta"),
        ("fica em pista", "fico em pista"),
        ("fica vista", "fico em pista"),
        ("nao pago", "nao paro"),
        ("nao quero pai", "nao quero parar"),
        ("nao quero par", "nao quero parar"),
    ],
    acompanhadas: &[
        // Sozinhas podiam ser um "ok" mal ouvido.
        ("ox", "box"),
        ("oks", "box"),
        ("books", "box"),
        ("blocos", "box"),
        ("locks", "box"),
        ("walks", "box"),
        ("botes", "boxes"),
        ("botas", "boxes"),
        ("proximo volta", "proxima volta"),
        ("voa as", "vou as"),
        ("voar as", "vou as"),
        ("nao quer vir", "nao quero ir"),
        ("trocar te", "trocar de"),
        ("parar me", "parar"),
        ("tragem", "paragem"),
    ],
    no_fim: &[("parar se", "parar"), ("fox se", "box")],
    com_a_volta: &[],
    // "Quero ir" diz-se "quer' ir". No Brasil não, e "quer ir pro box" é de outro.
    em_portugal: &[("quer ir", "quero ir")],
    perguntas: &[
        ("o que traz", "o de tras"),
        ("e o caso de tras", "e o carro de tras"),
        ("quando estou atras", "quanto estou atras"),
        ("senhor volta", "melhor volta"),
        ("bastos", "gastos"),
        ("comeros", "pneus"),
        ("comeus", "pneus"),
        ("os meus aguentam", "os pneus aguentam"),
        ("os que meus aguentam", "os pneus aguentam"),
        // "Pneus" ouve-se muitas vezes "primeiros". Mas esses também são os da frente da corrida: só nestas
        // frases, onde é raro.
        ("como estao os primeiros", "como estao os pneus"),
        ("como e que estao os primeiros", "como e que estao os pneus"),
        ("como vao os primeiros", "como vao os pneus"),
        ("estado dos primeiros", "estado dos pneus"),
        ("desgaste dos primeiros", "desgaste dos pneus"),
        ("como estao os comecos", "como estao os pneus"),
        ("meus primeiros", "meus pneus"),
        ("estamos de primeiros", "estamos de pneus"),
        ("duram os primeiros", "duram os pneus"),
        ("nestes primeiros", "nestes pneus"),
        ("os primeiros chegam ao fim", "os pneus chegam ao fim"),
        ("os primeiros dao ate", "os pneus dao ate"),
    ],
};

const ES: Trocas = Trocas {
    sozinhas: &[
        ("vox", "box"),
        ("boks", "box"),
        ("books", "box"),
        ("me quedo en vista", "me quedo en pista"),
    ],
    acompanhadas: &[
        ("boxen", "box en"),
        ("voxen", "box en"),
        ("we are box", "voy a box"),
    ],
    no_fim: &[],
    com_a_volta: &[],
    em_portugal: &[],
    perguntas: &[("de adelante", "de delante")],
};

const EN: Trocas = Trocas {
    sozinhas: &[
        ("boks", "box"),
        ("oxing", "boxing"),
        ("oxene", "boxing"),
        ("unboxing", "im boxing"),
        // Quer parar, mas não disse que é já.
        ("a box", "ill box"),
        ("i went box", "i wont box"),
        ("and not boxing", "im not boxing"),
        ("cancel the stall", "cancel the stop"),
        ("im coming next slap", "im coming in next lap"),
    ],
    acompanhadas: &[
        ("next slap", "next lap"),
        ("next clap", "next lap"),
        ("next lab", "next lap"),
        ("next slot", "next lap"),
        ("this slap", "this lap"),
        ("this lab", "this lap"),
        ("this lamp", "this lap"),
        ("this laugh", "this lap"),
        ("to slap", "this lap"),
    ],
    no_fim: &[],
    com_a_volta: &[("fox", "box"), ("ox", "box")],
    em_portugal: &[],
    perguntas: &[
        ("luck time", "lap time"),
        ("last slap", "last lap"),
        ("the ties", "the tyres"),
    ],
};

/// O modo que se ouviu escrito com outra palavra, só se a frase inteira for essa, letra a letra: "estou todo atacado"
/// não é um modo. Com ruído, em gravações de teste de 28/12/2026: "modo culpar pneus" saiu em três; "modo atacado"
/// em uma só, mas no Windows, onde a app corre.
pub(super) fn modo(frase: &str, lingua: Lingua) -> Option<&'static str> {
    match (lingua, frase) {
        (Lingua::PtPt | Lingua::PtBr, "modo atacado") => Some("modo atacar"),
        (Lingua::PtPt | Lingua::PtBr, "modo culpar pneus") => Some("modo poupar pneus"),
        _ => None,
    }
}

/// A frase com as palavras certas; `None` se não tem nenhuma das trocadas, ou se só tem dessas e não chegam.
/// `palavras`: cada uma com a pausa que havia antes dela. `pergunta`: também com as que só valem para perguntas.
pub(super) fn corrige(
    palavras: &[(String, bool)],
    lingua: Lingua,
    pergunta: bool,
) -> Option<String> {
    let t = match lingua {
        Lingua::PtPt | Lingua::PtBr => &PT,
        Lingua::EsEs => &ES,
        Lingua::EnGb => &EN,
    };
    let mut out: Vec<Palavra> = Vec::new();
    let (mut trocou, mut precisa, mut acompanhada) = (0, false, false);
    let mut seguidas = false;
    // Onde acabam as trocas que só valem conforme o que vem a seguir.
    let (mut no_fim, mut com_a_volta) = (Vec::new(), Vec::new());
    let mut i = 0;
    while let Some((w, pausa)) = palavras.get(i) {
        let bate = |l: Lista| {
            l.iter().copied().find_map(|(ouvido, certo)| {
                let k = ouvido.split(' ').count();
                let aqui = palavras.get(i..i + k)?;
                let sem_pausas = aqui.iter().skip(1).all(|p| !p.1);
                let iguais = aqui.iter().map(|p| p.0.as_str()).eq(ouvido.split(' '));
                (iguais && sem_pausas).then_some((certo, k))
            })
        };
        let sozinha = bate(t.sozinhas).or_else(|| bate(t.perguntas).filter(|_| pergunta));
        let (fim, volta) = (bate(t.no_fim), bate(t.com_a_volta));
        let em_portugal = || bate(t.em_portugal).filter(|_| lingua == Lingua::PtPt);
        let acompanhadas = fim.or(volta).or_else(|| bate(t.acompanhadas));
        // Primeiro as de duas palavras: "fox se" antes de "fox".
        let (certo, k) = match (acompanhadas.or_else(em_portugal), sozinha) {
            (Some(a), s) if s.is_none_or(|s| a.1 > s.1) => {
                (trocou, precisa) = (trocou + 1, true);
                seguidas |= a.1 > 1;
                let depois = out.len() + a.0.split(' ').count();
                no_fim.extend(fim.map(|_| depois));
                com_a_volta.extend(volta.map(|_| depois));
                a
            }
            // Uma que não quer dizer mais nada também acompanha as outras: "próximo volta, vox".
            (_, Some(s)) => {
                (trocou, acompanhada) = (trocou + 1, true);
                s
            }
            _ => {
                acompanhada |= !so_enche(w, lingua);
                (w.as_str(), 1)
            }
        };
        out.extend(certo.split(' ').enumerate().map(|(n, w)| Palavra {
            w,
            pausa: n == 0 && *pausa,
        }));
        i += k;
    }
    // Duas palavras trocadas seguidas são menos por acaso: "ox next slap" chega, "walks, books" não.
    let chega = !precisa || acompanhada || seguidas && trocou > 1;
    let a_seguir = |k: &usize| a_seguir(&out[*k..], lingua);
    let outro_box = || {
        let dela = |i: usize| com_a_volta.contains(&(i + 1));
        out.iter()
            .enumerate()
            .any(|(i, p)| e_box(p.w, lingua) && !dela(i))
    };
    let serve = no_fim.iter().all(|k| a_seguir(k) != Segue::Mais)
        && (com_a_volta.iter().all(|k| a_seguir(k) == Segue::Volta) || outro_box());
    (trocou > 0 && chega && serve).then(|| {
        let mut frase = String::new();
        for p in &out {
            if !frase.is_empty() {
                frase.push_str(if p.pausa { ", " } else { " " });
            }
            frase.push_str(p.w);
        }
        frase
    })
}

/// O texto em letras latinas: em frases muito curtas o reconhecimento às vezes escreve noutro alfabeto
/// ("Бокс" por "box"). O que não se sabe escrever sai.
pub(super) fn em_latim(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for c in t.chars().flat_map(char::to_lowercase) {
        match super::sem_acento(c) {
            c if c.is_ascii() => out.push(c),
            c @ ('¿' | '¡' | '…' | '’') => out.push(c),
            c => out.push_str(latina(c)),
        }
    }
    out
}

fn latina(c: char) -> &'static str {
    match c {
        'а' | 'я' | 'ą' | 'å' => "a",
        'б' => "b",
        'в' => "v",
        'г' | 'ґ' => "g",
        'д' => "d",
        'е' | 'э' | 'є' | 'ё' | 'ę' | 'ě' | 'æ' => "e",
        'ж' | 'ż' | 'ž' | 'ź' => "j",
        'з' => "z",
        'и' | 'й' | 'ы' | 'і' | 'ї' => "i",
        'к' | 'х' => "k",
        'л' | 'ł' => "l",
        'м' => "m",
        'н' | 'ń' => "n",
        'о' | 'ø' => "o",
        'п' => "p",
        'р' | 'ř' => "r",
        'с' | 'ц' | 'ś' | 'ć' | 'ß' => "s",
        'т' => "t",
        'у' | 'ў' | 'ů' => "u",
        'ю' => "iu",
        'ф' => "f",
        'ч' | 'ш' | 'щ' | 'š' | 'č' => "ch",
        _ => "",
    }
}
