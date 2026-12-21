//! Escolher a janela do jogo a capturar (só essa: nunca o ecrã inteiro).
//!
//! ⚠️ Os nomes dos executáveis estão por confirmar no PC com cada jogo instalado.

/// Executáveis dos jogos suportados (comparação sem maiúsculas). Só se captura uma janela
/// destes programas.
pub const JOGOS: &[&str] = &[
    // F1 25 (EA). ⚠️ por confirmar no PC.
    "f1_25.exe",
    "f1_25_dx12.exe",
    // iRacing. ⚠️ por confirmar no PC.
    "iracingsim64dx11.exe",
    // Assetto Corsa Competizione. ⚠️ por confirmar no PC.
    "ac2-win64-shipping.exe",
];

/// O que se sabe de uma janela aberta (vindo do Windows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JanelaInfo {
    pub processo: String,
    pub largura: i32,
    pub altura: i32,
}

/// É um dos jogos?
pub fn e_jogo(processo: &str) -> bool {
    // O Windows pode dar o caminho inteiro; conta só o nome do ficheiro.
    let nome = processo.rsplit(['\\', '/']).next().unwrap_or(processo);
    JOGOS.iter().any(|j| j.eq_ignore_ascii_case(nome))
}

/// A janela do jogo a capturar: a maior janela de um dos jogos (o jogo pode ter janelas
/// pequenas escondidas, como a de arranque). Janelas com menos de 640×360 não contam.
pub fn escolher(janelas: &[JanelaInfo]) -> Option<usize> {
    janelas
        .iter()
        .enumerate()
        .filter(|(_, j)| e_jogo(&j.processo) && j.largura >= 640 && j.altura >= 360)
        .max_by_key(|(_, j)| i64::from(j.largura) * i64::from(j.altura))
        .map(|(i, _)| i)
}
