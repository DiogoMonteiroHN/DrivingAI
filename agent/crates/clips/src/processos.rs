//! De que jogo é cada janela, **sem abrir o processo de ninguém**.
//!
//! O número do processo dono de uma janela vem do Windows (`GetWindowThreadProcessId`) e os
//! nomes dos programas a correr vêm da lista do próprio Windows (`CreateToolhelp32Snapshot`
//! só com `SNAPPROCESS`): nenhum dos dois abre o jogo nem lhe lê a memória. Era o que falhava
//! antes: perguntar o nome a cada processo obriga a abri-lo com permissão de leitura da
//! memória, o antitrapaça da EA recusa, e o F1 25 ficava sem nome e sem clips.
//!
//! Só saem daqui nomes da nossa lista de jogos: os outros programas do piloto nunca se
//! guardam nem vão para os registos.

use std::collections::HashSet;

/// Dos processos com janela (`donos`), quais são de um dos `jogos`: o número do processo e o
/// nome **da nossa lista**. Pára assim que souber de todos os donos.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn cruzar(
    processos: impl Iterator<Item = (u32, String)>,
    mut donos: HashSet<u32>,
    jogos: &[&'static str],
) -> Vec<(u32, &'static str)> {
    let mut abertos = Vec::new();
    if donos.is_empty() {
        return abertos;
    }
    for (id, nome) in processos {
        if !donos.remove(&id) {
            continue;
        }
        if let Some(jogo) = crate::janela::qual_jogo(&nome, jogos) {
            abertos.push((id, jogo));
        }
        if donos.is_empty() {
            break;
        }
    }
    abertos
}

/// O mesmo, com a lista de programas a correr neste momento. Uma lista por tentativa (nunca
/// uma por janela).
#[cfg(windows)]
pub(crate) fn jogos_abertos(
    donos: HashSet<u32>,
    jogos: &[&'static str],
) -> Result<Vec<(u32, &'static str)>, String> {
    use winsafe::{HPROCESSLIST, co};
    // Só `SNAPPROCESS`: as listas de módulos e de memória é que abririam o processo.
    let mut lista = HPROCESSLIST::CreateToolhelp32Snapshot(co::TH32CS::SNAPPROCESS, None)
        .map_err(|e| format!("lista de programas: {e}"))?;
    // O `winsafe` 0.0.29 esquece-se de fechar a lista quando a percorre até ao fim (põe o
    // handle a inválido). Como `cruzar` pára no último dono de uma janela, a lista fecha-se
    // aqui; só escapa se um programa fechar entre as duas perguntas.
    Ok(cruzar(
        lista
            .iter_processes()
            .map_while(Result::ok)
            .map(|p| (p.th32ProcessID, p.szExeFile())),
        donos,
        jogos,
    ))
}
