//! Avaliação após 30 dias (passo 4.10, PLANO §4.26): o mesmo pedido do painel do site, num
//! cartão da janela. Pede-se a todos (não "a quem gosta"); "Avaliar" abre a página do site onde
//! se avalia (estrelas, frase e a autorização à parte para o site); "Agora não" adia 3 dias.
//! Nunca bloqueia nada e não há vantagens por avaliar. Sem conta ligada, não aparece.

use std::sync::Arc;

use drivingai_cloud::avaliacao;
use drivingai_cloud::preferencias::Falha;
use drivingai_cloud::{Config, Https, Transport};
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::conta::Conta;

/// A língua do site para cada língua da app (o site tem pt, br, es e en).
pub(crate) fn lingua_site(l: &str) -> Option<&'static str> {
    match l {
        "pt-PT" => Some("pt"),
        "pt-BR" => Some("br"),
        "es-ES" => Some("es"),
        "en-GB" => Some("en"),
        _ => None,
    }
}

/// Página do site onde se avalia, na língua da app (em português se não houver).
pub fn pagina(lingua: &str) -> String {
    format!(
        "{}/{}/conta/avaliacao",
        crate::conta::site(),
        lingua_site(lingua).unwrap_or("pt")
    )
}

type Funcao = fn(&Config, &dyn Transport, &str) -> Result<bool, Falha>;

/// Chama a função da conta com o token do piloto; se expirou, renova e tenta uma vez mais.
/// Sem conta ligada (ou sem configuração): false, sem rede.
fn com_conta(conta: &Conta, f: Funcao) -> Result<bool, String> {
    let Some(cfg) = Config::from_build() else {
        return Ok(false);
    };
    for tentativa in 0..2 {
        let (Some(_), Some(token)) = (conta.piloto(), conta.access_token()) else {
            return Ok(false);
        };
        match f(&cfg, &Https::default(), &token) {
            Ok(b) => return Ok(b),
            Err(Falha::Expirada) if tentativa == 0 => conta.renovar(),
            Err(Falha::Expirada) => return Ok(false),
            Err(Falha::Recusada(c)) => return Err(format!("a conta recusou ({c})")),
            Err(Falha::Passageira(e)) => return Err(e),
        }
    }
    Ok(false)
}

/// É altura de pedir a avaliação a esta conta?
#[tauri::command]
pub async fn avaliacao_pedir(conta: State<'_, Arc<Conta>>) -> Result<bool, String> {
    let c = conta.inner().clone();
    tauri::async_runtime::spawn_blocking(move || com_conta(&c, avaliacao::por_pedir))
        .await
        .map_err(|_| "Erro interno.".to_string())?
}

/// "Agora não": volta a pedir daqui a 3 dias (aqui e no painel do site).
#[tauri::command]
pub async fn avaliacao_adiar(conta: State<'_, Arc<Conta>>) -> Result<bool, String> {
    let c = conta.inner().clone();
    tauri::async_runtime::spawn_blocking(move || com_conta(&c, avaliacao::adiar))
        .await
        .map_err(|_| "Erro interno.".to_string())?
}

/// "Avaliar": abre a página do site (só o endereço do LapsMate, decidido aqui).
#[tauri::command]
pub fn avaliacao_abrir(app: tauri::AppHandle, lingua: String) -> Result<(), String> {
    let url = pagina(&lingua);
    if !url.starts_with("https://") {
        return Err("Endereço inesperado.".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todas_as_linguas_tem_pagina_no_site() {
        for l in drivingai_cloud::linguas::LINGUAS {
            assert!(lingua_site(l).is_some(), "falta a língua do site para {l}");
        }
        assert!(pagina("es-ES").ends_with("/es/conta/avaliacao"));
        // Uma língua desconhecida (vinda da janela) não entra no endereço.
        assert!(pagina("../x").ends_with("/pt/conta/avaliacao"));
    }
}
