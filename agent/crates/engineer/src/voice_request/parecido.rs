//! Uma pergunta mal ouvida: a forma de perguntar mais parecida com o que se ouviu.
//!
//! O reconhecimento troca letras e junta ou separa palavras ("Fiz-me como está a bateria"). Compara-se o som da
//! frase toda, sem espaços, com o das [`super::formas`], letra a letra: trocar "o" por "u" custa menos do que
//! trocar "p" por "l". Só se aceita a mais parecida se estiver perto, se estiver longe da segunda, se nenhuma
//! palavra importante estiver toda trocada, e se não se ouvir nada que seja de outro assunto.
//!
//! **Só para perguntas.** Uma ordem (parar, ficar em pista, mudar de modo) nunca sai daqui: "passo na próxima
//! volta" está a uma letra de "paro na próxima volta". Se o mais parecido é uma ordem, não se percebeu. As trocas
//! que valem para ordens são as da lista fechada de [`super::trocas`].
//!
//! Os limites foram afinados com vozes sintéticas (Piper) passadas pelo motor (Parakeet TDT 0.6b v3) e medidos
//! com outras frases e outras vozes. Falta medi-los com pilotos.

use super::formas::{FORMAS, MAIS, SEM_PONTO};
use super::{VoiceRequest, normalize};
use crate::Lingua;
use palavras::{conhecidas, fracas};
use std::sync::LazyLock;

mod palavras;

/// Mais letras do que isto é conversa: nenhuma forma é tão comprida.
const MAX_LETRAS: usize = 60;
/// Menos do que isto não chega para comparar.
const MIN_LETRAS: usize = 6;

/// O custo de trocar uma letra por outra sem nada a ver, e o de lá faltar ou sobrar uma.
const TROCA: u32 = 10;
const FALTA_VOGAL: u32 = 5;
const FALTA: u32 = 9;

// A diferença entre duas frases é a soma dos custos a dividir por `TROCA` em todas as letras da maior, em
// milésimas.

/// A diferença que se aceita, sem e com o ponto de interrogação ouvido.
const LIMITE: u32 = 260;
const LIMITE_COM_PONTO: u32 = 300;
/// Numa frase com poucas letras, uma troca já é outra palavra.
const LIMITE_CURTA: u32 = 200;
const LETRAS_DE_CURTA: usize = 12;
/// A segunda mais parecida, que pede outra coisa, tem de estar a esta distância da primeira.
const MARGEM: u32 = 80;
/// A diferença de uma só palavra importante, na forma e no que se ouviu.
const LIMITE_PALAVRA: u32 = 560;

/// Uma palavra parece-se com outra que se conhece até esta diferença, e se a da forma estiver mais longe do que
/// isto.
const LIMITE_OUTRA: u32 = 300;
const MARGEM_OUTRA: u32 = 50;

/// Chega para as palavras [`conhecidas`] de cada língua (há um teste).
const SABIDAS: usize = 3;

const LINGUAS: [Lingua; 4] = [Lingua::PtPt, Lingua::PtBr, Lingua::EsEs, Lingua::EnGb];

/// O som de uma frase, letra a letra, e onde fica cada palavra.
struct Som {
    letras: Vec<u8>,
    palavras: Vec<Lugar>,
    /// As palavras [`conhecidas`] que tem, uma por bit.
    sabidas: [u64; SABIDAS],
}

struct Lugar {
    w: String,
    inicio: usize,
    fim: usize,
}

/// Uma forma de pedir, com o som já feito.
struct Forma {
    pede: &'static VoiceRequest,
    texto: &'static str,
    sem_ponto: bool,
    som: Som,
}

/// A forma mais parecida com o que se ouviu.
pub(super) struct Parecida {
    /// O que se pede com ela: sempre uma pergunta.
    pub(super) pede: &'static VoiceRequest,
    pub(super) texto: &'static str,
    /// Vale mesmo sem o ponto de interrogação ([`SEM_PONTO`]).
    pub(super) sem_ponto: bool,
}

/// O que se compara numa língua, com os sons já feitos.
struct Tabela {
    formas: Vec<Forma>,
    /// O som de cada palavra [`conhecidas`], pela mesma ordem.
    conhecidas: Vec<Vec<u8>>,
}

/// As de cada língua, pela ordem de [`LINGUAS`]. Fazem-se uma vez, na primeira frase por perceber.
static TABELAS: [LazyLock<Tabela>; 4] = [
    LazyLock::new(|| tabela(Lingua::PtPt)),
    LazyLock::new(|| tabela(Lingua::PtBr)),
    LazyLock::new(|| tabela(Lingua::EsEs)),
    LazyLock::new(|| tabela(Lingua::EnGb)),
];

fn tabela(l: Lingua) -> Tabela {
    let quinze = FORMAS.iter().map(|(x, p, f)| (*x, p, &f[..], false));
    let mais = MAIS.iter().map(|(x, p, f)| (*x, p, *f, false));
    let sem_ponto = SEM_PONTO.iter().map(|(x, p, f)| (*x, p, *f, true));
    let mut formas = Vec::new();
    // Com a mesma diferença fica a primeira: as que valem sem o ponto.
    for (x, pede, textos, sem_ponto) in sem_ponto.chain(quinze).chain(mais) {
        for &texto in textos.iter().filter(|_| x == l) {
            formas.push(Forma {
                pede,
                texto,
                sem_ponto,
                som: Som::de(&normalize(texto), l),
            });
        }
    }
    let som = |w: &&str| {
        let mut letras = Vec::new();
        sons(w, l, &mut letras);
        letras
    };
    Tabela {
        formas,
        conhecidas: conhecidas(l).iter().map(som).collect(),
    }
}

/// A pergunta mais parecida com o que se ouviu. `marcada`: ouviu-se um ponto de interrogação. `None`: não há
/// nenhuma parecida, ou é parecido com duas coisas.
pub(super) fn pergunta(heard: &str, lingua: Lingua, marcada: bool) -> Option<Parecida> {
    let ouvido = Som::de(&normalize(heard), lingua);
    let n = ouvido.letras.len();
    if !(MIN_LETRAS..=MAX_LETRAS).contains(&n) {
        return None;
    }
    let limite = match marcada {
        _ if n < LETRAS_DE_CURTA => LIMITE_CURTA,
        true => LIMITE_COM_PONTO,
        false => LIMITE,
    };
    let mut melhor: Option<(u32, &Forma)> = None;
    let mut segunda = u32::MAX;
    let qual = LINGUAS.iter().position(|x| *x == lingua)?;
    let tabela = &*TABELAS[qual];
    for f in &tabela.formas {
        // Uma palavra que se conhece e que não está na forma quer dizer outra coisa: "como estão os travões?"
        // não é "como estão os pneus?" mal ouvido.
        let tem_todas = |(o, f): (&u64, &u64)| o & !f == 0;
        if !ouvido.sabidas.iter().zip(&f.som.sabidas).all(tem_todas) {
            continue;
        }
        let teto = melhor.map_or(limite, |m| m.0) + MARGEM;
        let Some(d) = diferenca(&f.som.letras, &ouvido.letras, teto) else {
            continue;
        };
        let (pior, outra) = match melhor {
            Some((m, x)) if d >= m => (d, x),
            Some((m, x)) => {
                melhor = Some((d, f));
                (m, x)
            }
            None => {
                melhor = Some((d, f));
                continue;
            }
        };
        if outra.pede != f.pede {
            segunda = segunda.min(pior);
        }
    }
    let (d, f) = melhor?;
    let certa = d <= limite
        && segunda.saturating_sub(d) >= MARGEM
        && matches!(f.pede, VoiceRequest::Ask(_))
        && palavra_a_palavra(&f.som, &ouvido, tabela, lingua);
    certa.then_some(Parecida {
        pede: f.pede,
        texto: f.texto,
        sem_ponto: f.sem_ponto,
    })
}

/// Nenhuma palavra importante, da forma ou do que se ouviu, pode estar toda trocada. E o que se ouviu não pode
/// parecer-se mais com uma palavra que se conhece e que não está na forma: "como estão os outos?" é pelos outros,
/// e não pelos pneus.
fn palavra_a_palavra(forma: &Som, ouvido: &Som, tabela: &Tabela, lingua: Lingua) -> bool {
    let (a, b) = (&forma.letras, &ouvido.letras);
    let largo = b.len() + 1;
    let custos = custos(a, b);
    let (mut da_forma, mut do_ouvido) = (vec![0; a.len()], vec![0; b.len()]);
    let (mut i, mut j) = (a.len(), b.len());
    while i > 0 || j > 0 {
        let v = custos[i * largo + j];
        if i > 0 && j > 0 && v == custos[(i - 1) * largo + j - 1] + troca(a[i - 1], b[j - 1]) {
            (i, j) = (i - 1, j - 1);
            da_forma[i] += troca(a[i], b[j]);
            do_ouvido[j] += troca(a[i], b[j]);
        } else if i > 0 && v == custos[(i - 1) * largo + j] + falta(a[i - 1]) {
            i -= 1;
            da_forma[i] += falta(a[i]);
        } else {
            j -= 1;
            do_ouvido[j] += falta(b[j]);
        }
    }
    let fracas = fracas(lingua);
    let importante = |p: &&Lugar| p.fim - p.inicio > 1 && !fracas.contains(&p.w.as_str());
    let trocada =
        |p: &Lugar, custo: &[u32]| milesimas(custo[p.inicio..p.fim].iter().sum(), p.fim - p.inicio);
    let bem = |som: &Som, custo: &[u32]| {
        let mut todas = som.palavras.iter().filter(importante);
        todas.all(|p| trocada(p, custo) <= LIMITE_PALAVRA)
    };
    let e_outra = |p: &Lugar| {
        let teto = trocada(p, &do_ouvido).saturating_sub(MARGEM_OUTRA);
        teto > 0
            && tabela.conhecidas.iter().enumerate().any(|(k, letras)| {
                let som = &ouvido.letras[p.inicio..p.fim];
                forma.sabidas[k / 64] & (1 << (k % 64)) == 0
                    && diferenca(letras, som, teto.min(LIMITE_OUTRA)).is_some()
            })
    };
    bem(forma, &da_forma)
        && bem(ouvido, &do_ouvido)
        && !ouvido.palavras.iter().filter(importante).any(e_outra)
}

fn milesimas(custo: u32, letras: usize) -> u32 {
    let tudo = TROCA * u32::try_from(letras.max(1)).unwrap_or(u32::MAX / TROCA);
    custo * 1_000 / tudo
}

/// A diferença entre dois sons, em milésimas; `None` se passa do `teto`.
fn diferenca(a: &[u8], b: &[u8], teto: u32) -> Option<u32> {
    let maior = a.len().max(b.len());
    // As letras que sobram a uma das frases já custam isto.
    let sobra = u32::try_from(a.len().abs_diff(b.len())).ok()? * FALTA_VOGAL;
    if milesimas(sobra, maior) > teto || b.len() > MAX_LETRAS {
        return None;
    }
    let mut faltas = [0; MAX_LETRAS];
    let mut linha = [0; MAX_LETRAS];
    let (faltas, linha) = (&mut faltas[..b.len()], &mut linha[..b.len()]);
    let mut soma = 0;
    for ((f, l), &y) in faltas.iter_mut().zip(linha.iter_mut()).zip(b) {
        *f = falta(y);
        soma += *f;
        *l = soma;
    }
    // O maior custo que ainda cabe no teto.
    let cabe = (teto + 1) * TROCA * u32::try_from(maior).ok()? / 1_000;
    let mut primeira = 0;
    for &x in a {
        let trocas = &TROCAS[usize::from(x & 127)];
        let falta_x = falta(x);
        let mut diagonal = primeira;
        primeira += falta_x;
        let (mut esquerda, mut menor) = (primeira, primeira);
        for ((c, &y), &falta_y) in linha.iter_mut().zip(b).zip(faltas.iter()) {
            let v = (diagonal + u32::from(trocas[usize::from(y & 127)]))
                .min(*c + falta_x)
                .min(esquerda + falta_y);
            (diagonal, *c, esquerda) = (*c, v, v);
            menor = menor.min(v);
        }
        if menor > cabe {
            return None;
        }
    }
    let d = milesimas(*linha.last()?, maior);
    (d <= teto).then_some(d)
}

/// A mesma conta de [`diferenca`], com a tabela toda, para se saber onde estão as diferenças.
fn custos(a: &[u8], b: &[u8]) -> Vec<u32> {
    let largo = b.len() + 1;
    let mut t = vec![0; (a.len() + 1) * largo];
    for (j, &y) in b.iter().enumerate() {
        t[j + 1] = t[j] + falta(y);
    }
    for (i, &x) in a.iter().enumerate() {
        let (acima, aqui) = (i * largo, (i + 1) * largo);
        t[aqui] = t[acima] + falta(x);
        for (j, &y) in b.iter().enumerate() {
            t[aqui + j + 1] = (t[acima + j] + troca(x, y))
                .min(t[acima + j + 1] + falta(x))
                .min(t[aqui + j] + falta(y));
        }
    }
    t
}

const fn vogal(c: u8) -> bool {
    matches!(c, b'a' | b'e' | b'i' | b'o' | b'u')
}

fn falta(c: u8) -> u32 {
    if vogal(c) { FALTA_VOGAL } else { FALTA }
}

fn troca(a: u8, b: u8) -> u32 {
    u32::from(TROCAS[usize::from(a & 127)][usize::from(b & 127)])
}

/// O custo de cada troca, já feito: usa-se milhares de vezes por frase.
static TROCAS: [[u8; 128]; 128] = {
    let mut t = [[0; 128]; 128];
    let mut i = 0;
    while i < 128 * 128 {
        t[i / 128][i % 128] = custo((i / 128) as u8, (i % 128) as u8);
        i += 1;
    }
    t
};

/// Quanto custa ouvir um som em vez do outro.
const fn custo(a: u8, b: u8) -> u8 {
    let par = if a < b { (a, b) } else { (b, a) };
    match par {
        (x, y) if x == y => 0,
        (x, y) if vogal(x) && vogal(y) => 4,
        (b's', b'x') | (b'j', b'x') | (b'm', b'n') => 3,
        (b'b', b'v') | (b'f', b'v') | (b'd', b't') | (b'g', b'k') => 4,
        (b'b', b'p') | (b'j', b's') => 4,
        (b'l', b'r') | (b'l', b'n') | (b'f', b'p') | (b'p', b't') => 7,
        (b'k', b'p') | (b'k', b't') => 7,
        _ => TROCA as u8,
    }
}

impl Som {
    fn de(normal: &str, lingua: Lingua) -> Som {
        let (mut letras, mut palavras) = (Vec::new(), Vec::new());
        let mut sabidas = [0; SABIDAS];
        for w in normal.split_whitespace() {
            if let Some(k) = conhecidas(lingua).iter().position(|x| *x == w) {
                sabidas[k / 64] |= 1 << (k % 64);
            }
            let inicio = letras.len();
            sons(w, lingua, &mut letras);
            palavras.push(Lugar {
                w: w.into(),
                inicio,
                fim: letras.len(),
            });
        }
        Som {
            letras,
            palavras,
            sabidas,
        }
    }
}

/// As letras que se ouvem numa palavra: "ch" e "x" são o mesmo som, em português o "o" que não é forte soa a
/// "u"…
fn sons(w: &str, lingua: Lingua, out: &mut Vec<u8>) {
    let w: Vec<u8> = w.bytes().filter(u8::is_ascii_alphanumeric).collect();
    let (es, en) = (lingua == Lingua::EsEs, lingua == Lingua::EnGb);
    let pt = !es && !en;
    let inicio = out.len();
    let mut i = 0;
    while let Some(&c) = w.get(i) {
        let a = w.get(i + 1).copied().unwrap_or(0);
        let b = w.get(i + 2).copied().unwrap_or(0);
        let acaba = a == 0;
        let fina = |c| matches!(c, b'e' | b'i' | b'y');
        let (som, letras): (&[u8], usize) = match (c, a) {
            (b'c', b'h') => (b"x", 2),
            (b'c', b'k') => (b"k", 2),
            (b'c', _) if fina(a) => (b"s", 1),
            (b'c' | b'q', _) if !en && c == b'q' && a == b'u' && fina(b) => (b"k", 2),
            (b'c' | b'q', _) => (b"k", 1),
            (b'g', b'h') if en => (b"", 2),
            (b'g', _) if !en && fina(a) => (b"j", 1),
            (b'g', b'u') if !en && fina(b) => (b"g", 2),
            (b'l' | b'n', b'h') => (&w[i..=i], 2),
            (b'l', b'l') if es => (b"i", 2),
            (b'p', b'h') => (b"f", 2),
            (b't' | b'w', b'h') if en => (&w[i..=i], 2),
            (b'h', _) if !en || i > 0 => (b"", 1),
            // "Box", "boxes".
            (b'x', _) if en || acaba || w[i + 1..] == *b"es" => (b"ks", 1),
            (b'z', _) => (b"s", 1),
            (b'y', _) => (b"i", 1),
            (b'w', _) if !en => (b"u", 1),
            (b'v', _) if es => (b"b", 1),
            (b'e', b'e' | b'a') if en => (b"i", 2),
            (b'e', _) if en && acaba && i > 1 => (b"", 1),
            (b'o', b'o' | b'u') if en => (b"u", 2),
            (b'e', _) if pt => (b"i", 1),
            (b'o', _) if pt => (b"u", 1),
            (b'm', _) if !en && acaba => (b"n", 1),
            _ => (&w[i..=i], 1),
        };
        for &s in som {
            // Uma letra dobrada é um som só.
            if out.len() == inicio || out.last() != Some(&s) {
                out.push(s);
            }
        }
        i += letras;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_word_has_its_bit() {
        for l in LINGUAS {
            assert!(conhecidas(l).len() <= SABIDAS * 64, "{l:?}");
            for w in conhecidas(l) {
                assert_eq!(*w, normalize(w), "{l:?}");
            }
        }
    }

    #[test]
    fn a_close_sound_costs_less() {
        let som = |t: &str| Som::de(&normalize(t), Lingua::PtPt).letras;
        let certa = som("Diz-me como está a bateria");
        let perto = diferenca(&certa, &som("Fiz-me como está bateria"), 1_000);
        let longe = diferenca(&certa, &som("Diz-me como está o motor"), 1_000);
        assert!(perto < longe, "{perto:?} {longe:?}");
        assert_eq!(diferenca(&certa, &certa, 0), Some(0));
        assert_eq!(diferenca(&certa, &som("Box"), LIMITE), None);
    }

    /// A conta rápida e a que diz onde estão as diferenças têm de dar o mesmo.
    #[test]
    fn both_ways_of_counting_agree() {
        let frases = [
            "Quantas voltas faltam?",
            "Cuando vamos a la box",
            "a",
            "pneus",
        ];
        for (a, b) in frases
            .iter()
            .flat_map(|a| frases.iter().map(move |b| (a, b)))
        {
            let som = |t: &str| Som::de(&normalize(t), Lingua::PtPt).letras;
            let (a, b) = (som(a), som(b));
            let tudo = custos(&a, &b).last().copied().unwrap();
            let maior = a.len().max(b.len());
            assert_eq!(diferenca(&a, &b, 5_000), Some(milesimas(tudo, maior)));
        }
    }
}
