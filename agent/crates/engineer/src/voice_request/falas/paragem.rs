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
    /// "Won't" junta a negação e o "vou".
    pub(super) nega_o_que: Lista,
    /// "Not boxing" nega; "não box" tanto pode ser isso como "não, box!".
    pub(super) nega_caixa: bool,
    /// "Já não" é o mesmo que "não", e não "nesta volta não".
    pub(super) ja_nao: &'static str,
    /// "Já não vou parar" ouve-se "então vou parar": um pedido que começa assim tanto pode ser um como o outro.
    pub(super) talvez_nao: Lista,
    /// O "não" que vale sozinho: "não, fico em pista", "nesta não".
    pub(super) nao_solto: Lista,
    /// Destes, os que nunca negam o que vem a seguir: "no, staying out".
    pub(super) interjeicao: Lista,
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
    /// Um "não" que nunca nega o que vem a seguir.
    interjeicao: bool,
}

/// O que se leu a partir de uma palavra, e quantas ocupa.
type Lido = (Option<Verbo>, Option<Volta>, usize);

struct Frase<'a> {
    f: &'a DeParar,
    w: &'a [Palavra<'a>],
    lingua: Lingua,
}

/// O piloto quer parar nas boxes, ou já não quer?
pub(crate) fn paragem(palavras: &[Palavra], f: &DeParar, lingua: Lingua) -> Option<Paragem> {
    let mut w = palavras.to_vec();
    // "Box, box, box!"
    w.dedup_by(|b, a| a.w == b.w);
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
    if talvez_nao(&w, f, lingua) {
        return None;
    }
    let le = |w: &[Palavra]| decide(&Frase { f, w, lingua }.pecas()?);
    let dos_pneus = |w: &[Palavra]| w.iter().any(|p| f.porque.contains(&p.w));
    let porque = |w: &[Palavra]| {
        dos_pneus(w)
            && w.iter()
                .all(|p| f.porque.contains(&p.w) || f.porque_liga.contains(&p.w))
            // "Os pneus estão bem, não vou…": a negação é do que vem a seguir.
            && !w.last().is_some_and(nega)
    };
    // O pedido mais comprido primeiro, para não lhe cortar um "não".
    let meio = 1..w.len();
    let depois = |k: usize| porque(&w[..k]).then(|| le(&w[k..])).flatten();
    let antes = |k: usize| porque(&w[k..]).then(|| le(&w[..k])).flatten();
    le(&w)
        .or_else(|| meio.clone().find_map(depois))
        .or_else(|| meio.clone().rev().find_map(antes))
        // "Esquece os pneus" não é sobre a paragem.
        .filter(|p| *p != Paragem::Cancela || !dos_pneus(&w))
}

/// "Então (eu) vou parar": nas gravações de teste em português de Portugal foi quase sempre "já não vou parar"
/// mal ouvido. Na dúvida não se combina uma paragem ao contrário: pede-se para repetir. "Então, box" vale.
fn talvez_nao(w: &[Palavra], f: &DeParar, lingua: Lingua) -> bool {
    if !w.first().is_some_and(|p| f.talvez_nao.contains(&p.w)) {
        return false;
    }
    let i = 1 + usize::from(w.get(1).is_some_and(|p| p.w == "eu"));
    Frase { f, w, lingua }.quer(i).is_some()
}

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
        let junta = f.nega_o_que.contains(&self.w[i].w);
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

    /// A frase toda em peças; `None` se há nela mais alguma coisa.
    fn pecas(&self) -> Option<Vec<Peca>> {
        let mut out = Vec::new();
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
                }
                None if self.f.a_volta.contains(&p.w) => i += 1,
                None => return None,
            }
        }
        Some(out)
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
                if depois.is_some() && !p.interjeicao {
                    // "Não fico em pista": não se sabe se havia uma vírgula.
                    return None;
                }
                // "Não vou parar não."
                if antes.is_some_and(|a| a.verbo == Some(Fica) && !p.pausa) {
                    continue;
                }
                (pedido, fica) = (None, Some(Paragem::Fica));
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
