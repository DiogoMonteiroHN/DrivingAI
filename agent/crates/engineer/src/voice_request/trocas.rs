//! As palavras que o reconhecimento escreve em vez das certas: uma lista fechada por língua.
//!
//! **De onde vêm:** de gravações de teste feitas com vozes sintéticas (Piper, a várias velocidades, com e sem
//! ruído de motor) e passadas pelo motor da app (Parakeet TDT 0.6b v3). Uma palavra só entra se saiu em vez da
//! certa em duas gravações ou mais, e nunca em vez de outra coisa que também se testou (conversa, frases do
//! engenheiro, ruído). Nenhuma vem de um piloto.
//!
//! São as únicas trocas que valem para ordens, e só quando a frase inteira fica uma frase de paragem: "Fox na
//! próxima volta" é "box na próxima volta"; "gosto desta fox" não é nada.
//!
//! **O que ficou de fora de propósito**, por também se dizer numa corrida: "foco na próxima volta" (era "box"),
//! "hit this lap" (era "pit"), "vos en la próxima vuelta" (era "box"), "para na próxima volta" (era "paro").
//! E "então eu vou parar" ("já não vou parar") não se corrige: ver [`super::falas`].
//!
//! **Palavrões:** em inglês "fox" sozinho não conta, porque também é o que se ouve de um palavrão muito dito (14 em
//! 32 gravações). Com as vozes de português e de espanhol gravaram-se os mais comuns e outros gritos curtos, e o
//! inglês dito por elas (760 gravações): nenhum saiu "fox" nem "vox".

use super::falas::so_enche;
use crate::Lingua;

/// O que se ouviu, e a palavra certa.
type Lista = &'static [(&'static str, &'static str)];

struct Trocas {
    /// Não querem dizer nada nesta língua: valem mesmo sozinhas.
    sozinhas: Lista,
    /// Também podem ser outra coisa: só com mais alguma palavra de um pedido ("walks agora").
    acompanhadas: Lista,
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
        ("fox se", "box"),
        ("botes", "boxes"),
        ("botas", "boxes"),
        ("proximo volta", "proxima volta"),
        ("voa as", "vou as"),
        ("voar as", "vou as"),
        // "Quero ir" diz-se "quer' ir".
        ("quer ir", "quero ir"),
        ("quer vir", "quero ir"),
        ("quer trocar", "quero trocar"),
        ("trocar te", "trocar de"),
        ("parar me", "parar"),
        ("parar se", "parar"),
        ("tragem", "paragem"),
    ],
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
    perguntas: &[("de adelante", "de delante")],
};

const EN: Trocas = Trocas {
    sozinhas: &[
        ("boks", "box"),
        ("oxing", "boxing"),
        ("oxene", "boxing"),
        ("unboxing", "im boxing"),
        ("i went box", "i wont box"),
        ("and not boxing", "im not boxing"),
        ("cancel the stall", "cancel the stop"),
        ("im coming next slap", "im coming in next lap"),
    ],
    acompanhadas: &[
        // Sozinha podia ser um palavrão.
        ("fox", "box"),
        ("ox", "box"),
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
    perguntas: &[
        ("luck time", "lap time"),
        ("last slap", "last lap"),
        ("the ties", "the tyres"),
    ],
};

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
    let mut out = String::new();
    let (mut trocou, mut precisa, mut acompanhada) = (0, false, false);
    let mut seguidas = false;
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
        // Primeiro as de duas palavras: "fox se" antes de "fox".
        let (certo, k) = match (bate(t.acompanhadas), sozinha) {
            (Some(a), s) if s.is_none_or(|s| a.1 > s.1) => {
                (trocou, precisa) = (trocou + 1, true);
                seguidas |= a.1 > 1;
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
        if !out.is_empty() {
            out.push_str(if *pausa { ", " } else { " " });
        }
        out.push_str(certo);
        i += k;
    }
    // Duas palavras trocadas seguidas são menos por acaso: "ox next slap" chega, "walks, books" não.
    let chega = !precisa || acompanhada || seguidas && trocou > 1;
    (trocou > 0 && chega).then_some(out)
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
