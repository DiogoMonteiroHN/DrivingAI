//! Ler as voltas guardadas numa pasta. **Só leitura:** não escreve nada e não segue atalhos. O que está nos
//! ficheiros é tratado como dados de fora: tamanho e número limitados, e quem diz o que é um ficheiro é o que está
//! lá dentro.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::analise::{Volta, mesma_volta};
use drivingai_core::Lap;
use drivingai_extras::formato::{self, Ficheiro};
use drivingai_telemetry_f1::Formula;
use serde_json::Value;

const MAX_FUNDO: usize = 6;
const MAX_FICHEIROS: usize = 20_000;
/// O que a app escreve da sessão, na pasta da fila, e o tamanho máximo que se lê.
const SESSAO: &str = "sessao.json";
const MAX_SESSAO: u64 = 65_536;

/// Uma volta e os extras dela, enquanto se procura o par.
type Par = (Option<Lap>, Option<Ficheiro>);

/// Que sessão foi. A regra só vale em corrida e com os carros de 2026: num treino ou na qualificação gasta-se a
/// bateria de propósito.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Tipo {
    Corrida2026,
    /// O tipo de sessão e o carro.
    Outra(String),
    /// As cópias do servidor não o dizem.
    #[default]
    Desconhecida,
}

impl Tipo {
    /// O `sessao.json` da fila da app.
    fn de_json(b: &[u8]) -> Option<Self> {
        let doc: Value = serde_json::from_slice(b).ok()?;
        let s = doc.get("sessao")?;
        let campo = |k: &str| s.get(k)?.as_str();
        let (jogo, tipo, carro) = (campo("jogo")?, campo("tipo_sessao")?, campo("carro")?);
        let de_2026 = carro == Formula::F1_2026.car_key() && s.get("ano_regras")? == 2026;
        if jogo == "f1-25" && tipo == "corrida" && de_2026 {
            return Some(Self::Corrida2026);
        }
        let outra = format!("{jogo}, {tipo}, carro {carro}");
        let visiveis = outra.chars().filter(|c| !c.is_control());
        Some(Self::Outra(visiveis.take(80).collect()))
    }
}

/// As voltas de uma sessão: quantas havia, e as que têm os canais da bateria, por ordem.
pub struct Sessao {
    pub tipo: Tipo,
    pub guardadas: usize,
    pub voltas: Vec<Volta>,
}

pub struct Lido {
    pub ficheiros: usize,
    /// Os que não são voltas nem extras.
    pub estranhos: usize,
    /// Voltas com os extras de outra: o número, a pista ou o tempo não são os mesmos.
    pub trocados: usize,
    pub sessoes: Vec<Sessao>,
}

/// Os `.zst` e os `sessao.json` da pasta e das que estão dentro dela.
fn procura(pasta: &Path, fundo: usize, out: &mut Vec<PathBuf>) {
    let Ok(dentro) = fs::read_dir(pasta) else {
        return;
    };
    for e in dentro.flatten() {
        // Num atalho, o tipo é o do atalho: nem ficheiro nem pasta.
        let Ok(tipo) = e.file_type() else { continue };
        let p = e.path();
        if tipo.is_dir() && fundo < MAX_FUNDO {
            procura(&p, fundo + 1, out);
        } else if tipo.is_file()
            && (p.extension().is_some_and(|x| x == "zst") || e.file_name() == SESSAO)
            && out.len() < MAX_FICHEIROS
        {
            out.push(p);
        }
    }
}

/// A sessão: o nome da pasta.
fn sessao(p: &Path) -> Option<String> {
    Some(p.parent()?.file_name()?.to_str()?.into())
}

/// O número da volta: `volta-12.zst`, `extras-12.zst` ou `12.zst`.
fn numero(p: &Path) -> Option<u8> {
    let nome = p.file_stem()?.to_str()?;
    nome.rsplit('-').next()?.parse().ok()
}

fn bytes(p: &Path, max: u64) -> Option<Vec<u8>> {
    let cabe = fs::metadata(p).ok()?.len() <= max;
    cabe.then(|| fs::read(p).ok())?
}

/// Lê a pasta da fila da app (uma pasta por sessão, com `volta-<n>.zst` e `extras-<n>.zst`) ou uma cópia dos
/// ficheiros do servidor (`laps/<id>/<sessão>/<n>.zst` e `telemetria/<id>/<sessão>/<n>.zst`).
pub fn le(pasta: &Path) -> Lido {
    let mut ficheiros = Vec::new();
    procura(pasta, 0, &mut ficheiros);
    ficheiros.sort();
    let e_sessao = |p: &PathBuf| p.file_name().is_some_and(|n| n == SESSAO);
    let (fichas, ficheiros): (Vec<PathBuf>, Vec<PathBuf>) =
        ficheiros.into_iter().partition(e_sessao);
    let tipo = |p: &PathBuf| Some((sessao(p)?, Tipo::de_json(&bytes(p, MAX_SESSAO)?)?));
    let mut tipos: BTreeMap<String, Tipo> = fichas.iter().filter_map(tipo).collect();
    let mut sessoes: BTreeMap<String, BTreeMap<u8, Par>> = BTreeMap::new();
    let (mut estranhos, mut trocados) = (0, 0);
    for p in &ficheiros {
        let b = bytes(p, drivingai_lapfile::MAX_FILE_BYTES as u64);
        let (Some(b), Some(sessao), Some(n)) = (b, sessao(p), numero(p)) else {
            estranhos += 1;
            continue;
        };
        let (lap, extras) = (drivingai_lapfile::decode(&b).ok(), formato::ler(&b).ok());
        if lap.is_none() && extras.is_none() {
            estranhos += 1;
            continue;
        }
        let par = sessoes.entry(sessao).or_default().entry(n).or_default();
        (par.0, par.1) = (lap.or(par.0.take()), extras.or(par.1.take()));
    }
    let troca = |p: &&Par| matches!(p, (Some(l), Some(x)) if !mesma_volta(l, x));
    let sessoes = sessoes.into_iter().map(|(nome, v)| {
        trocados += v.values().filter(troca).count();
        Sessao {
            tipo: tipos.remove(&nome).unwrap_or_default(),
            guardadas: v.values().filter(|p| p.0.is_some()).count(),
            voltas: v
                .into_values()
                .filter_map(|(l, x)| Volta::nova(l?, x?))
                .collect(),
        }
    });
    let sessoes = sessoes.collect();
    Lido {
        ficheiros: ficheiros.len(),
        estranhos,
        trocados,
        sessoes,
    }
}
