//! Escolher a janela do jogo a capturar (só essa: nunca o ecrã inteiro).

/// Executáveis dos jogos suportados (comparação sem maiúsculas). Só se captura uma janela
/// destes programas.
pub const JOGOS: &[&str] = &[
    // F1 25 (EA): `F1_25.exe` aparece assim em registos de jogadores no fórum da EA.
    "f1_25.exe",
    // ⚠️ por confirmar no PC (pode não existir).
    "f1_25_dx12.exe",
    // iRacing. ⚠️ por confirmar no PC.
    "iracingsim64dx11.exe",
    // Assetto Corsa Competizione. ⚠️ por confirmar no PC.
    "ac2-win64-shipping.exe",
    // Le Mans Ultimate. ⚠️ por confirmar no PC.
    "le mans ultimate.exe",
];

/// Largura e altura mínimas de uma janela que se grava (uma janela minimizada é minúscula).
pub const MIN_LARGURA: u32 = 640;
pub const MIN_ALTURA: u32 = 360;

/// O que se sabe de uma janela aberta (vindo do Windows, sem abrir o programa dela).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JanelaInfo {
    /// Número do processo dono da janela.
    pub dono: u32,
    pub largura: i32,
    pub altura: i32,
}

/// Nenhuma janela que se possa gravar. Só leva nomes da nossa lista de jogos.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SemJanela {
    /// Janelas de jogos conhecidos que não servem (pequenas ou minimizadas): jogo e tamanho.
    /// Vazio: nenhum jogo conhecido tem janela neste PC.
    pub pequenas: Vec<(&'static str, i32, i32)>,
}

impl std::fmt::Display for SemJanela {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "não encontrei a janela do jogo")?;
        if self.pequenas.is_empty() {
            return write!(f, " (nenhum destes está aberto: {})", JOGOS.join(", "));
        }
        write!(f, " (pequena ou minimizada:")?;
        for (jogo, l, a) in &self.pequenas {
            write!(f, " {jogo} {l}×{a}")?;
        }
        write!(f, ")")
    }
}

/// O nome da nossa lista a que este executável corresponde, se for um dos `jogos`.
pub fn qual_jogo(executavel: &str, jogos: &[&'static str]) -> Option<&'static str> {
    // O Windows pode dar o caminho inteiro; conta só o nome do ficheiro.
    let nome = executavel.rsplit(['\\', '/']).next().unwrap_or(executavel);
    jogos.iter().copied().find(|j| j.eq_ignore_ascii_case(nome))
}

/// A janela do jogo a capturar: a maior janela de um dos jogos `abertos` (número do processo
/// e nome). O jogo pode ter janelas pequenas escondidas, como a de arranque: as de menos de
/// 640×360 não contam.
pub fn escolher(
    janelas: &[JanelaInfo],
    abertos: &[(u32, &'static str)],
) -> Result<usize, SemJanela> {
    let mut melhor: Option<(i64, usize)> = None;
    let mut falta = SemJanela::default();
    for (i, j) in janelas.iter().enumerate() {
        let Some((_, jogo)) = abertos.iter().find(|(id, _)| *id == j.dono) else {
            continue;
        };
        if j.largura < MIN_LARGURA as i32 || j.altura < MIN_ALTURA as i32 {
            falta.pequenas.push((jogo, j.largura, j.altura));
            continue;
        }
        let area = i64::from(j.largura) * i64::from(j.altura);
        if melhor.is_none_or(|(a, _)| area > a) {
            melhor = Some((area, i));
        }
    }
    melhor.map(|(_, i)| i).ok_or(falta)
}
