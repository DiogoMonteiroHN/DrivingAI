//! WebView2: o motor que desenha a janela da app (Tauri). Vem com o Windows 11 e o
//! instalador do LapsMate instala-o se faltar; isto confirma que está lá e em que versão.
//!
//! Lê só o registo (sem PowerShell, sem `unsafe`): a versão está no valor `pv` da chave do
//! WebView2 Runtime no EdgeUpdate (máquina a 64 bits, a 32 bits, ou só para o utilizador).
//! A decisão é uma função pura, testada em qualquer sistema.

use crate::{Check, Status};

/// Id do WebView2 Runtime (Evergreen) no EdgeUpdate.
#[cfg(windows)]
const RUNTIME_ID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

/// Versão do WebView2 instalada, se houver.
#[cfg(windows)]
pub fn read_version() -> Option<String> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    let sitios = [
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients",
        ),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\EdgeUpdate\Clients"),
        (HKEY_CURRENT_USER, r"Software\Microsoft\EdgeUpdate\Clients"),
    ];
    sitios.iter().find_map(|(raiz, caminho)| {
        let chave = RegKey::predef(*raiz)
            .open_subkey_with_flags(format!(r"{caminho}\{RUNTIME_ID}"), KEY_READ)
            .ok()?;
        let pv: String = chave.get_value("pv").ok()?;
        installed(&pv).then_some(pv)
    })
}

/// Fora do Windows não há WebView2 (a app só corre no Windows).
#[cfg(not(windows))]
pub fn read_version() -> Option<String> {
    None
}

/// "0.0.0.0", vazio ou lixo = não instalado (o EdgeUpdate deixa a chave ao desinstalar).
fn installed(pv: &str) -> bool {
    let partes: Vec<&str> = pv.trim().split('.').collect();
    partes.len() == 4
        && partes
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit()))
        && partes.iter().any(|p| !p.trim_start_matches('0').is_empty())
}

/// O resultado para a verificação do PC.
pub fn webview2_check(version: Option<&str>) -> Check {
    let title = "WebView2 (janela da app)";
    match version.filter(|v| installed(v)) {
        Some(v) => Check::new("webview2", title, Status::Ok, format!("instalado (versão {v})")),
        None => Check::new("webview2", title, Status::Fail, "não encontrado: a janela da app pode não abrir")
            .fix("Instala o \"Microsoft Edge WebView2 Runtime\" (gratuito, da Microsoft) ou volta a correr o instalador do LapsMate."),
    }
}
