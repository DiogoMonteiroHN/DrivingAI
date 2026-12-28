//! "Box", "vou parar na próxima", "afinal não": o que o piloto diz sobre parar nas boxes.
//!
//! A frase lê-se da esquerda para a direita em peças: quer parar, fica em pista, nesta volta, na próxima…
//! Uma palavra que não seja de nenhuma peça, nem das que não mudam um pedido, deita tudo fora: na dúvida
//! não se adivinha. Depois juntam-se as peças ([`decide`]): em "não paro nesta, paro na próxima" cada
//! volta é a do verbo que está ao pé dela, e conta o que ele quer.
//!
//! O motivo não é outro pedido: "os pneus estão gastos, vou às boxes" é um pedido para parar.

use super::super::{StopLap, normalize};
use crate::Lingua;
use crate::para_voz::{extenso, feminino};
use std::sync::LazyLock;

/// O que o piloto disse sobre parar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Paragem {
    /// Já nesta volta.
    Ja,
    /// Na volta a seguir.
    NaSeguinte,
    /// Noutra volta, que ele disse.
    Numa(StopLap),
    /// Quer parar, sem dizer em que volta.
    Quer,
    /// Afinal não para.
    Fica,
    /// Nesta volta não para ("mais uma volta").
    FicaNesta,
    /// "Cancela": só quer dizer alguma coisa se houver um pedido.
    Cancela,
    /// Falou de parar, e não se sabe se para: tanto pode ser uma coisa como a contrária, ou só se acontecer mais
    /// alguma coisa.
    Duvida,
}

impl Paragem {
    /// Não para: nesta volta, ou de todo.
    fn recusa(self) -> bool {
        matches!(self, Self::Fica | Self::FicaNesta | Self::Cancela)
    }
}

/// As palavras de parar nas boxes numa língua (sem acentos, minúsculas).
pub(crate) struct DeParar {
    /// Já nesta volta, sem precisar de mais nada: "box".
    pub(super) caixa: Lista,
    /// Quer parar.
    pub(super) parar: Lista,
    /// "Vou", "quero", "preciso de", antes de [`Self::o_que`].
    pub(super) quero: Lista,
    /// "Parar", "trocar de pneus".
    pub(super) o_que: Lista,
    /// "Ir", "entrar", entre [`Self::quero`] e um dos [`Self::destinos`].
    pub(super) ir: Lista,
    /// "Vou", antes de um dos [`Self::destinos`].
    pub(super) vou: Lista,
    /// "Estou a entrar", antes de um dos [`Self::destinos`]: é já.
    pub(super) a_ir: Lista,
    pub(super) destinos: Lista,
    /// "Entrar" sem dizer onde: só com a volta dita.
    pub(super) entrar: Lista,
    /// Quer parar, mas só com a volta dita: "paro nesta volta", "paro já".
    pub(super) com_volta: Lista,
    /// O mesmo, mas "já" não chega: "stop now" é para o engenheiro se calar.
    pub(super) so_com_volta_dita: Lista,
    /// Só contam depois de uma negação.
    pub(super) so_negado: Lista,
    pub(super) fica: Lista,
    /// "Afinal não", com uma pausa ou uma volta a seguir.
    pub(super) afinal: Lista,
    pub(super) mais_uma: Lista,
    pub(super) cancela: Lista,
    /// Palavras que podem vir entre as de um pedido: "não vou mais parar".
    pub(super) enche: Lista,
    /// Negam o que vem a seguir: "não vou parar".
    pub(super) nega: Lista,
    /// Destes, os que já juntam a negação e o "vou": "won't", "no need to".
    pub(super) nega_o_que: Lista,
    /// "Not boxing" nega; "não box" tanto pode ser isso como "não, box!".
    pub(super) nega_caixa: bool,
    /// "Já não" é o mesmo que "não", e não "nesta volta não".
    pub(super) ja_nao: &'static str,
    /// "Nem vou parar" ouve-se "e vou parar", e em Portugal "já não vou parar" ouve-se "então vou parar": um
    /// pedido que começa assim tanto pode ser um como o outro.
    pub(super) talvez_nao: Lista,
    /// O mesmo em qualquer sítio, logo antes do pedido: "nã vou parar" ouve-se "na vou parar".
    pub(super) talvez_nao_antes: Lista,
    /// "I won't box" ouve-se "I will box", "I want box" e "I'm in box". Quem quer parar diz "I'll box" ou "I want to
    /// box".
    pub(super) talvez_wont: Lista,
    /// Frases que começam assim: "don't box" ouve-se "the box", "I'm not boxing" ouve-se "and a boxing", "I don't
    /// want to pit" ouve-se "and I want to pit", "I'll box" (que não é já) ouve-se "a box", e "boxing now" ouve-se
    /// "boxing no".
    pub(super) talvez_nao_caixa: Lista,
    /// "Si" também é "sí": depois do pedido, com mais alguma coisa a seguir, é uma condição.
    pub(super) condicao: Lista,
    /// Logo a seguir ao pedido, isto não é um motivo: "vou parar de chover" e "vou às boxes chover" eram
    /// "vou parar se chover".
    pub(super) nao_motivo: Lista,
    /// O mesmo, até depois de uma pausa: "vou parar na próxima. Chover." era "se chover".
    pub(super) nunca_motivo: Lista,
    /// O "não" que vale sozinho: "não, fico em pista", "nesta não".
    pub(super) nao_solto: Lista,
    /// Destes, os que não negam ficar em pista: "no staying out" é "no, staying out". Antes de um pedido para
    /// parar, e sem uma pausa, não se sabe: "no pit stop", "no, pit stop".
    pub(super) interjeicao: Lista,
    /// "**Só** paro na próxima com chuva" é uma condição…
    pub(super) so: Lista,
    /// … se o motivo vier ligado por uma destas.
    pub(super) so_com: Lista,
    pub(super) nesta: Lista,
    /// "Já", "agora": é nesta volta, mas também se diz por dizer.
    pub(super) agora: Lista,
    pub(super) seguinte: Lista,
    /// Antes do número da volta: "na volta doze".
    pub(super) na_volta: Lista,
    /// "Daqui a três voltas."
    pub(super) daqui_a: Lista,
    pub(super) voltas: Lista,
    pub(super) fim_da_janela: Lista,
    /// "Vou parar na janela": é o que se faz a quem não diz a volta.
    pub(super) na_janela: Lista,
    /// Falam de uma paragem, e não de uma volta: não é um pedido.
    pub(super) outra_paragem: Lista,
    /// Palavras que não mudam um pedido de paragem.
    pub(super) a_volta: Lista,
    /// Pneus, danos e chuva: porque é que ele para…
    pub(super) porque: Lista,
    /// … e o que se diz deles.
    pub(super) porque_liga: Lista,
    /// Depois de um "não" que é do motivo: "box, não **há** aderência", "box, no **grip**".
    pub(super) nao_ha: Lista,
    /// Porque é que já não é preciso parar, à letra: "nao chove", "os pneus aguentam".
    pub(super) fica_porque: Lista,
    /// O que se diz antes ou depois disso sem mudar nada: "afinal não chove", "já não chove, por favor".
    pub(super) neutras: Lista,
    /// "Já não chove **e** os pneus aguentam."
    pub(super) tambem: Lista,
}

type Lista = &'static [&'static str];

/// Os números das voltas por extenso, em português, espanhol e inglês. Fazem-se uma vez: são centenas.
static NUMEROS: [LazyLock<Vec<(u8, String)>>; 3] = [
    // Quem fala com a voz de um lado do Atlântico pode dizer os números do outro.
    LazyLock::new(|| por_extenso(&[Lingua::PtPt, Lingua::PtBr])),
    LazyLock::new(|| por_extenso(&[Lingua::EsEs])),
    LazyLock::new(|| por_extenso(&[Lingua::EnGb])),
];

fn por_extenso(linguas: &[Lingua]) -> Vec<(u8, String)> {
    let mut out = Vec::new();
    for n in 1..=MAX_VOLTA {
        for l in linguas {
            for t in [extenso(n.into(), *l), feminino(n.into(), *l)] {
                out.push((n, normalize(&t)));
            }
        }
    }
    out
}

impl DeParar {
    pub(super) fn enche_o_pedido(&self, w: &str) -> bool {
        self.a_volta.contains(&w)
    }
}

/// Uma palavra da frase.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Palavra<'a> {
    pub(crate) w: &'a str,
    /// Havia uma pausa escrita antes dela (vírgula, ponto…).
    pub(crate) pausa: bool,
}

/// Uma frase com mais palavras do que isto é conversa.
const MAX_PALAVRAS: usize = 20;
/// A volta mais alta que se percebe.
const MAX_VOLTA: u8 = 99;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verbo {
    Quer,
    Caixa,
    ComVolta,
    SoComVoltaDita,
    Fica,
    MaisUma,
    Cancela,
    Nao,
}

/// Por esta ordem: "agora vou parar na próxima" é na próxima.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Volta {
    Agora,
    Nesta,
    Seguinte,
    Numa(StopLap),
}

/// Um verbo, uma volta, ou os dois juntos.
#[derive(Debug, Clone, Copy)]
struct Peca {
    verbo: Option<Verbo>,
    volta: Option<Volta>,
    /// Havia uma pausa entre a peça anterior e esta.
    pausa: bool,
    /// Ver [`DeParar::interjeicao`].
    interjeicao: bool,
}

/// O que se leu a partir de uma palavra, e quantas ocupa.
type Lido = (Option<Verbo>, Option<Volta>, usize);

struct Frase<'a> {
    f: &'a DeParar,
    w: &'a [Palavra<'a>],
    lingua: Lingua,
}

/// O número escrito em `i`, em algarismos ou por extenso.
pub(super) fn numero(palavras: &[Palavra], i: usize, f: &DeParar, lingua: Lingua) -> Option<u8> {
    let w = palavras;
    Frase { f, w, lingua }.numero(i).map(|(n, _)| n)
}

/// O piloto quer parar nas boxes, ou já não quer?
pub(crate) fn paragem(palavras: &[Palavra], f: &DeParar, lingua: Lingua) -> Option<Paragem> {
    let ouvida = Frase {
        f,
        w: palavras,
        lingua,
    };
    let mut w: Vec<Palavra> = Vec::new();
    let mut talvez_dois = false;
    for (i, p) in palavras.iter().enumerate() {
        // "Box, box, box!" e "vou, vou às boxes" são um pedido só…
        if w.last().is_some_and(|a| a.w == p.w) {
            let segue = p.pausa && ouvida.segue(i + 1);
            // … em "no need to box, box next lap" são dois ("I won't box, box now" é quem hesita)…
            let outra_volta = |(v, _)| v > Volta::Nesta;
            let outro = [f.caixa, f.com_volta].iter().any(|l| l.contains(&p.w))
                && ouvida.volta(i + 1).is_some_and(outra_volta);
            // … e em "nesta volta não, não está a chover" o segundo "não" é do motivo.
            let fica = f.nao_solto.contains(&p.w) && ouvida.motivo_de_ficar(i);
            // Em "box, já não… não chove" a pausa está antes do "já".
            let ja = w.iter().rev().nth(1).filter(|a| a.w == f.ja_nao);
            let colado = !w.last().into_iter().chain(ja).any(|a| a.pausa);
            // "Box, não, não chove": tanto pode ser "não, porque não chove" como "box, porque não chove".
            talvez_dois |= fica && !colado;
            if !(segue && (outro || fica && colado)) {
                continue;
            }
        }
        w.push(*p);
    }
    if w.len() > MAX_PALAVRAS {
        return None;
    }
    let nega = |p: &Palavra| f.nega.contains(&p.w);
    for i in (1..w.len()).rev() {
        if nega(&w[i]) && w[i - 1].w == f.ja_nao {
            w[i].pausa = w[i - 1].pausa;
            w.remove(i - 1);
        }
    }
    let toda = Frase { f, w: &w, lingua };
    if toda.talvez_nao() || toda.com_condicao() {
        return Some(Paragem::Duvida);
    }
    if toda.cancela_porque() {
        return Some(Paragem::Cancela);
    }
    let le = |w: &[Palavra]| decide(&Frase { f, w, lingua }.pecas()?.0);
    let dos_pneus = |w: &[Palavra]| w.iter().any(|p| f.porque.contains(&p.w));
    let porque = |w: &[Palavra]| {
        dos_pneus(w)
            && w.iter()
                .all(|p| f.porque.contains(&p.w) || f.porque_liga.contains(&p.w))
            // "Os pneus estão bem, não vou…": a negação é do que vem a seguir.
            && !w.last().is_some_and(|p| nega(p) || f.nao_solto.contains(&p.w))
    };
    let depois = |k: usize| porque(&w[..k]).then(|| le(&w[k..])).flatten();
    // O pedido até `k`, e o resto é o motivo.
    let antes = |k: usize| {
        let ha_motivo = k < w.len();
        if ha_motivo && !porque(&w[k..]) {
            return None;
        }
        let w = &w[..k];
        let (pecas, fim) = Frase { f, w, lingua }.pecas()?;
        let pede = decide(&pecas)?;
        let nao = fim - 1;
        if toda.segue(fim) && f.nao_solto.contains(&toda.w[nao].w) {
            // Em "vou às boxes, não tenho aderência" o "não" é do motivo: procura-se um pedido mais curto. Sem a
            // pausa tanto pode ser isso como "vou às boxes não, tenho aderência".
            // "Cancela, a box, já não chove": cancela e pede na mesma frase, com um motivo para ficar. Não se sabe.
            let cancela = (0..nao).any(|i| toda.uma(i, f.cancela).is_some());
            let do_motivo = w[nao].pausa
                && toda.uma(fim, f.nao_ha).is_some()
                && !talvez_dois
                && !(cancela && toda.nao_de_ficar(nao));
            return match le(&w[..nao]) {
                Some(sem) if sem == pede => Some(pede),
                // "Mais uma volta, já não chove": com o "não" ou sem ele, não para. Em "mais uma volta não aguentam
                // os pneus" não se sabe.
                Some(sem) if sem.recusa() && pede.recusa() && toda.nao_de_ficar(nao) => Some(sem),
                None if !ha_motivo => Some(pede),
                _ => (!do_motivo).then_some(Paragem::Duvida),
            };
        }
        let colado = toda.segue(fim) && toda.uma(fim, f.nao_motivo).is_some();
        if ha_motivo && (colado || toda.uma(fim, f.nunca_motivo).is_some()) {
            return None;
        }
        let so_se = ha_motivo && toda.so_se(fim);
        Some(if so_se { Paragem::Duvida } else { pede })
    };
    // O pedido mais comprido primeiro, para não lhe cortar um "não".
    let meio = 1..w.len();
    antes(w.len())
        .or_else(|| meio.clone().find_map(depois))
        .or_else(|| meio.rev().find_map(antes))
        // "Esquece os pneus" não é sobre a paragem.
        .filter(|p| *p != Paragem::Cancela || !dos_pneus(&w))
}

/// O que se diz logo a seguir a uma palavra, sem pausa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Segue {
    Nada,
    /// Só a volta: "nesta volta", "na próxima".
    Volta,
    Mais,
}

/// O que vem no princípio de `w`, até à primeira pausa.
pub(super) fn a_seguir(w: &[Palavra], f: &DeParar, lingua: Lingua) -> Segue {
    let fim = w.iter().position(|p| p.pausa).unwrap_or(w.len());
    let w = &w[..fim];
    match (Frase { f, w, lingua }).volta(0) {
        _ if w.is_empty() => Segue::Nada,
        Some((_, k)) if w[k..].iter().all(|p| f.enche_o_pedido(p.w)) => Segue::Volta,
        _ => Segue::Mais,
    }
}

/// Nomes, e não quem diz que vai parar: "então, paragem na próxima", "I want new tyres".
const NOMES: Lista = &[
    "paragem",
    "parada",
    "pit stop",
    "tyres",
    "new tyres",
    "fresh tyres",
];

impl Frase<'_> {
    /// As palavras a partir de `i` são estas, sem pausas pelo meio? Quantas são.
    fn bate(&self, i: usize, frase: &str) -> Option<usize> {
        let k = self.iguais(i, frase)?;
        (1..k).all(|x| self.segue(i + x)).then_some(k)
    }

    /// Como [`Self::bate`], com ou sem pausas: "actually, no".
    fn iguais(&self, i: usize, frase: &str) -> Option<usize> {
        let k = frase.split(' ').count();
        let w = self.w.get(i..i + k)?;
        w.iter().map(|p| p.w).eq(frase.split(' ')).then_some(k)
    }

    /// A mais comprida destas frases que começa em `i`.
    fn uma(&self, i: usize, frases: Lista) -> Option<usize> {
        frases.iter().filter_map(|f| self.bate(i, f)).max()
    }

    /// Um pedido que tanto pode ser um "não" mal ouvido, medido em gravações de teste. Na dúvida não se combina
    /// uma paragem ao contrário: pede-se para repetir. "Então, box" vale.
    fn talvez_nao(&self) -> bool {
        let f = self.f;
        let verbo = |i: usize| self.uma(i, NOMES).is_none();
        let quer = |i: usize| verbo(i) && self.quer(i).is_some();
        let comeca = |i: usize, l: Lista| self.w.get(i).is_some_and(|p| l.contains(&p.w));
        // "Então vou pro box" diz-se no Brasil, e lá "já não vou parar" é "não vou mais parar".
        let entao = self.lingua == Lingua::PtPt && comeca(0, &["entao"]);
        // "Nã vou parar" também se escreve "não, vou parar".
        let nao = self.lingua == Lingua::PtPt && comeca(0, &["nao"]) && !self.segue(1);
        let inicio = entao || nao || comeca(0, f.talvez_nao);
        let antes = |i: usize| comeca(i, f.talvez_nao_antes) && quer(i + 1);
        let wont = |i: usize| {
            let j = i + self.uma(i, f.talvez_wont)?;
            self.uma(j, f.o_que).filter(|_| self.segue(j) && verbo(j))
        };
        inicio && quer(1 + usize::from(comeca(1, &["eu"])))
            || self.uma(0, f.talvez_nao_caixa).is_some()
            || (0..self.w.len()).any(|i| antes(i) || wont(i).is_some())
    }

    /// "Voy a parar si llueve": só para se chover, e isso não se sabe combinar.
    fn com_condicao(&self) -> bool {
        let pede = |i: usize| self.quer(i).is_some() || self.uma(i, self.f.caixa).is_some();
        let se = |i: usize| self.f.condicao.contains(&self.w[i].w);
        (1..self.w.len()).any(|i| {
            se(i)
                && a_seguir(&self.w[i + 1..], self.f, self.lingua) == Segue::Mais
                && (0..i).any(pede)
        })
    }

    /// "Só vou parar **com** chuva", com o pedido a acabar em `fim`: sem chuva não para. (Em "pitting in the rain"
    /// o "in" ficou no pedido.) "Só mais uma volta com chuva" não é uma condição.
    fn so_se(&self, fim: usize) -> bool {
        let f = self.f;
        let so = |i: usize| f.so.contains(&self.w[i].w) && self.uma(i + 1, f.mais_uma).is_none();
        let motivo = |p: &Palavra| f.porque.contains(&p.w);
        let k = fim + self.w[fim..].iter().take_while(|p| !motivo(p)).count();
        let ha = |de: usize, l: Lista| self.w[de..k].iter().any(|p| l.contains(&p.w));
        (0..k).any(so) && (ha(fim - 1, f.so_com) || k == fim && self.segue(k))
    }

    /// "Cancela, já não chove": cancela, e o resto é um motivo para ficar em pista. "Esquece os macios, está a chover"
    /// e "esquece, tenho um furo" não são isto.
    fn cancela_porque(&self) -> bool {
        let f = self.f;
        // "Ok, então cancela, …", "não, cancela, …". Em "não cancela, …" é o contrário.
        let salta = |(i, p): &(usize, &Palavra)| {
            f.neutras.contains(&p.w) || f.nao_solto.contains(&p.w) && !self.segue(i + 1)
        };
        let i = self.w.iter().enumerate().take_while(salta).count();
        self.uma(i, f.cancela)
            .is_some_and(|k| self.motivo_de_ficar(i + k))
    }

    /// O "não" em `nao` vem depois de uma pausa, e é de um motivo para ficar: "…, afinal não chove".
    fn nao_de_ficar(&self, nao: usize) -> bool {
        let neutra = |j: &usize| *j > 0 && self.f.neutras.contains(&self.w[j - 1].w);
        let mut i = nao;
        while self.segue(i) && neutra(&i) {
            i -= 1;
        }
        !self.segue(i) && self.motivo_de_ficar(i)
    }

    /// De `i` até ao fim só se diz porque é que já não é preciso parar, à letra ([`DeParar::fica_porque`]). Pelas
    /// palavras soltas não se sabe: "com esta chuva não aguentam" é para parar.
    fn motivo_de_ficar(&self, i: usize) -> bool {
        let f = self.f;
        let neutra = |p: &&Palavra| f.neutras.contains(&p.w);
        let mut ha = false;
        let bocados = self.w.get(i..).unwrap_or_default();
        bocados
            .split(|p| f.tambem.contains(&p.w))
            .flat_map(|b| b.chunk_by(|_, b| !b.pausa))
            .all(|b| {
                let de = b.iter().take_while(neutra).count();
                let ate = b.len() - b[de..].iter().rev().take_while(neutra).count();
                let b = b[de..ate].iter().map(|p| p.w);
                let motivo = f.fica_porque.iter().any(|m| b.clone().eq(m.split(' ')));
                ha |= motivo;
                motivo || b.len() == 0
            })
            && ha
    }

    /// Continua a frase em `i`, sem uma pausa?
    fn segue(&self, i: usize) -> bool {
        self.w.get(i).is_some_and(|p| !p.pausa)
    }

    /// O número escrito em `i`, em algarismos ou por extenso.
    fn numero(&self, i: usize) -> Option<(u8, usize)> {
        let p = self.w.get(i).filter(|_| self.segue(i))?;
        if let Ok(n) = p.w.parse::<u8>() {
            return (1..=MAX_VOLTA).contains(&n).then_some((n, 1));
        }
        let numeros = match self.lingua {
            Lingua::PtPt | Lingua::PtBr => &NUMEROS[0],
            Lingua::EsEs => &NUMEROS[1],
            Lingua::EnGb => &NUMEROS[2],
        };
        numeros
            .iter()
            .filter(|(_, t)| t.starts_with(p.w))
            .filter_map(|(n, t)| Some((*n, self.bate(i, t)?)))
            .max_by_key(|x| x.1)
    }

    fn volta(&self, i: usize) -> Option<(Volta, usize)> {
        let f = self.f;
        let fixas = [
            (f.agora, Volta::Agora),
            (f.nesta, Volta::Nesta),
            (f.seguinte, Volta::Seguinte),
            (f.fim_da_janela, Volta::Numa(StopLap::WindowEnd)),
        ];
        let fixas = fixas
            .into_iter()
            .filter_map(|(l, v)| Some((v, self.uma(i, l)?)));
        let na_volta = || {
            let a = self.uma(i, f.na_volta)?;
            let (n, k) = self.numero(i + a)?;
            Some((Volta::Numa(StopLap::Lap(n)), a + k))
        };
        let daqui_a = || {
            let a = self.uma(i, f.daqui_a)?;
            let (n, k) = self.numero(i + a)?;
            let fim = i + a + k;
            let v = self.uma(fim, f.voltas).filter(|_| self.segue(fim))?;
            let volta = match n {
                1 => Volta::Seguinte,
                n => Volta::Numa(StopLap::In(n)),
            };
            Some((volta, a + k + v))
        };
        fixas.chain(na_volta()).chain(daqui_a()).max_by_key(|x| x.1)
    }

    /// Quer parar, a partir de `i`: "vou parar", "vou já às boxes", "paro".
    fn quer(&self, i: usize) -> Option<Lido> {
        let f = self.f;
        let mut melhor: Option<Lido> = None;
        let mut ve = |verbo, volta, k: Option<usize>| {
            if let Some(k) = k
                && melhor.is_none_or(|m| k > m.2)
            {
                melhor = Some((Some(verbo), volta, k));
            }
        };
        ve(Verbo::Quer, None, self.uma(i, f.parar));
        ve(Verbo::ComVolta, None, self.uma(i, f.com_volta));
        ve(
            Verbo::SoComVoltaDita,
            None,
            self.uma(i, f.so_com_volta_dita),
        );
        // Onde continua o pedido: logo a seguir, ou depois de "mesmo" ou da volta.
        let depois = |a: usize| {
            let enche = self.uma(i + a, f.enche).map(|k| (a + k, None));
            let volta = self.volta(i + a).map(|(v, k)| (a + k, Some(v)));
            [Some((a, None)), enche, volta]
                .into_iter()
                .flatten()
                .filter(move |x| (a..=x.0).all(|k| self.segue(i + k)))
        };
        let com = |lista: Lista| lista.iter().filter_map(|x| self.bate(i, x));
        for (a, volta) in com(f.quero).flat_map(&depois) {
            let fim = |l: Lista| self.uma(i + a, l).map(|k| a + k);
            ve(Verbo::Quer, volta, fim(f.o_que));
            ve(Verbo::ComVolta, volta, fim(f.entrar));
            let ir = fim(f.ir).filter(|&b| self.segue(i + b));
            let destino = ir.and_then(|b| Some(b + self.uma(i + b, f.destinos)?));
            ve(Verbo::Quer, volta, destino);
        }
        for (a, volta) in com(f.vou).flat_map(&depois) {
            let destino = self.uma(i + a, f.destinos).map(|k| a + k);
            ve(Verbo::Quer, volta, destino);
        }
        for (a, volta) in com(f.a_ir).flat_map(&depois) {
            let destino = self.uma(i + a, f.destinos).map(|k| a + k);
            ve(Verbo::Caixa, volta, destino);
        }
        melhor
    }

    /// "Não vou parar", "não paro mais", "won't box".
    fn nao_quer(&self, i: usize) -> Option<Lido> {
        let f = self.f;
        let a = self.uma(i, f.nega).filter(|&a| self.segue(i + a))?;
        let j = i + a;
        let verbo = |l: &Lido| f.nega_caixa || l.0 != Some(Verbo::Caixa);
        let quer = self.quer(j).filter(verbo).map(|(_, v, k)| (v, k));
        let so = |l: Lista, vale: bool| self.uma(j, l).filter(|_| vale).map(|k| (None, k));
        let junta = self.uma(i, f.nega_o_que) == Some(a);
        let (volta, k) = [
            quer,
            so(f.so_negado, true),
            so(f.caixa, f.nega_caixa),
            so(f.o_que, junta),
        ]
        .into_iter()
        .flatten()
        .max_by_key(|x| x.1)?;
        let fim = a + k;
        // "Não vou parar mais."
        let mais = self.uma(i + fim, f.enche).filter(|_| self.segue(i + fim));
        Some((Some(Verbo::Fica), volta, fim + mais.unwrap_or(0)))
    }

    /// A peça mais comprida que começa em `i`; sem nada, uma expressão que não muda o pedido.
    fn peca(&self, i: usize) -> Option<Lido> {
        let f = self.f;
        let fixas = [
            (f.fica, Some(Verbo::Fica)),
            (f.mais_uma, Some(Verbo::MaisUma)),
            (f.cancela, Some(Verbo::Cancela)),
            (f.caixa, Some(Verbo::Caixa)),
            (f.na_janela, None),
            (f.nao_solto, Some(Verbo::Nao)),
        ];
        let fixas = fixas
            .into_iter()
            .filter_map(|(l, v)| Some((v, None, self.uma(i, l)?)));
        // "Afinal não vou parar" não acaba no "não".
        let afinal = f.afinal.iter().filter_map(|x| self.iguais(i, x)).max();
        let afinal = afinal.filter(|k| {
            let j = i + k;
            !self.segue(j) || self.volta(j).is_some()
        });
        fixas
            .chain(afinal.map(|k| (Some(Verbo::Fica), None, k)))
            .chain(self.quer(i))
            .chain(self.nao_quer(i))
            .chain(self.volta(i).map(|(v, k)| (None, Some(v), k)))
            .max_by_key(|x| x.2)
    }

    /// A frase toda em peças, e onde acaba a última; `None` se há nela mais alguma coisa.
    fn pecas(&self) -> Option<(Vec<Peca>, usize)> {
        let (mut out, mut fim) = (Vec::new(), 0);
        let (mut i, mut pausa) = (0, false);
        while let Some(p) = self.w.get(i) {
            pausa |= p.pausa;
            let peca = self.peca(i);
            let outra = self.uma(i, self.f.outra_paragem);
            if outra.is_some_and(|k| peca.is_none_or(|x| x.2 <= k)) {
                return None;
            }
            match peca {
                Some((verbo, volta, k)) => {
                    if verbo.is_some() || volta.is_some() {
                        out.push(Peca {
                            verbo,
                            volta,
                            pausa,
                            interjeicao: self.f.interjeicao.contains(&p.w),
                        });
                        pausa = false;
                    }
                    i += k;
                    fim = i;
                }
                None if self.f.a_volta.contains(&p.w) => i += 1,
                None => return None,
            }
        }
        Some((out, fim))
    }
}

/// Junta a cada verbo a volta que está ao pé dele, sem pausa.
fn junta(pecas: &[Peca]) -> Vec<Peca> {
    let mut out: Vec<Peca> = Vec::new();
    let mut i = 0;
    while let Some(&a) = pecas.get(i) {
        let perto = |k: usize| pecas.get(k).filter(|p| !p.pausa);
        let so_volta = |p: &&Peca| p.verbo.is_none();
        let par = perto(i + 1).filter(|b| {
            let falta = |x: &Peca, y: &Peca| x.verbo.is_some() && x.volta.is_none() && so_volta(&y);
            // "Agora não paro na próxima": a volta é a que vem depois.
            let por_dizer =
                a.volta == Some(Volta::Agora) && perto(i + 2).is_some_and(|c| so_volta(&c));
            falta(&a, b) || falta(b, &a) && !por_dizer
        });
        out.push(match par {
            Some(b) => Peca {
                verbo: a.verbo.or(b.verbo),
                volta: a.volta.or(b.volta),
                ..a
            },
            None => a,
        });
        i += 1 + usize::from(par.is_some());
    }
    out
}

/// O que ele pediu até aqui.
#[derive(Debug, Clone, Copy)]
struct Pedido {
    /// Vale sem a volta dita ("vou parar"), e é já ("box").
    chega: bool,
    ja: bool,
    /// "Stop": "agora" não chega.
    so_dita: bool,
    /// Disse-o depois de dizer que nesta volta não.
    depois: bool,
    volta: Option<Volta>,
}

/// O que ele quer, com as peças todas. Uma negação sem volta apaga o que ele disse antes; com volta, só
/// diz que não é nessa.
fn decide(pecas: &[Peca]) -> Option<Paragem> {
    use Verbo::{Caixa, Cancela, ComVolta, Fica, MaisUma, Nao, Quer, SoComVoltaDita};
    let pecas = junta(pecas);
    let mut pedido: Option<Pedido> = None;
    // Não para: nesta volta, ou até dizer outra coisa.
    let mut fica: Option<Paragem> = None;
    let mut solta: Option<Volta> = None;
    // "Não" e "agora não" sozinhos podem ser de outra conversa.
    let mut certo = false;
    let nesta = |v: Volta| v <= Volta::Nesta;
    let mesma = |a: Volta, b: Volta| a == b || nesta(a) && nesta(b);
    for (i, p) in pecas.iter().enumerate() {
        certo |= !matches!(p.verbo, None | Some(Nao)) || p.volta.is_some_and(|v| v != Volta::Agora);
        let Some(verbo) = p.verbo else {
            let v = p.volta?;
            match &mut pedido {
                Some(q) => q.volta = q.volta.max(Some(v)),
                // "Afinal não, na próxima."
                None if fica.is_some() && !nesta(v) => {
                    pedido = Some(Pedido {
                        chega: false,
                        ja: false,
                        so_dita: false,
                        depois: true,
                        volta: Some(v),
                    });
                }
                None if fica.is_some() => fica = Some(Paragem::FicaNesta),
                None => solta = solta.max(Some(v)),
            }
            continue;
        };
        match verbo {
            Nao if p.volta.is_none() => {
                let antes = i.checked_sub(1).map(|k| pecas[k]);
                let depois = pecas.get(i + 1).filter(|b| !b.pausa);
                let para =
                    |b: &Peca| matches!(b.verbo, Some(Quer | Caixa | ComVolta | SoComVoltaDita));
                if depois.is_some_and(|b| !p.interjeicao || para(b)) {
                    // "Não fico em pista", "no going to box": não se sabe se havia uma vírgula.
                    return Some(Paragem::Duvida);
                }
                // "Não vou parar não."
                if antes.is_some_and(|a| a.verbo == Some(Fica) && !p.pausa) {
                    continue;
                }
                // "Mais uma volta não": não quer ficar mais uma, ou não para? No Brasil, "cancela não" é "não
                // cancela".
                let desdiz = antes.is_some_and(|a| matches!(a.verbo, Some(MaisUma | Cancela)));
                fica = Some(match desdiz && !p.pausa {
                    true => Paragem::Duvida,
                    false => Paragem::Fica,
                });
                pedido = None;
            }
            Nao | Fica | Cancela | MaisUma => {
                let v = match verbo {
                    MaisUma => Some(Volta::Nesta),
                    _ => p.volta.or(solta.take()),
                };
                pedido = pedido.filter(|q| match (v, q.volta) {
                    (Some(v), Some(dele)) => !mesma(v, dele),
                    (v, _) => v.is_some(),
                });
                fica = Some(match v {
                    Some(v) if nesta(v) => Paragem::FicaNesta,
                    _ if verbo == Cancela => Paragem::Cancela,
                    _ => Paragem::Fica,
                });
            }
            Quer | Caixa | ComVolta | SoComVoltaDita => {
                // "Cancel the pit", "deixa estar a box": é a paragem que ele cancela, ou é um pedido novo?
                if !p.pausa && i > 0 && pecas[i - 1].verbo == Some(Cancela) {
                    return Some(Paragem::Duvida);
                }
                let q = pedido.get_or_insert(Pedido {
                    chega: false,
                    ja: false,
                    so_dita: true,
                    depois: fica.is_some(),
                    volta: None,
                });
                q.chega |= matches!(verbo, Quer | Caixa);
                q.ja |= verbo == Caixa;
                q.so_dita &= verbo == SoComVoltaDita;
                q.volta = q.volta.max(p.volta).max(solta.take());
            }
        }
    }
    let Some(q) = pedido else {
        return fica.filter(|_| certo);
    };
    // "Mais uma volta e paro", "nesta volta não, box": é na próxima. Em "vou parar, mas não nesta volta"
    // não disse quando.
    let nesta_nao = fica == Some(Paragem::FicaNesta);
    match q.volta {
        Some(Volta::Numa(l)) => Some(Paragem::Numa(l)),
        Some(Volta::Seguinte) => Some(Paragem::NaSeguinte),
        Some(Volta::Agora) if q.so_dita => None,
        Some(Volta::Agora | Volta::Nesta) => Some(Paragem::Ja),
        None if nesta_nao && (q.ja || q.depois) => Some(Paragem::NaSeguinte),
        None if nesta_nao => fica,
        None if q.ja => Some(Paragem::Ja),
        None => q.chega.then_some(Paragem::Quer),
    }
}
