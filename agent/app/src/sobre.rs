//! Ecrã "Sobre" da janela: nome, versão (a do `tauri.conf.json`), ligação para o site e os
//! avisos de terceiros. A lista das licenças do software incluído é gerada no build
//! (`build.rs`, a partir do `cargo metadata`); aqui só se serve à janela.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use tauri_plugin_opener::OpenerExt;

/// Gerado pelo `build.rs` (nunca escrito à mão).
const LICENCAS_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/licencas.json"));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pacote {
    pub nome: String,
    pub versao: String,
    /// Expressão SPDX como o pacote a declara (vazia se só traz um ficheiro).
    pub licenca: String,
    #[serde(default)]
    pub autores: Vec<String>,
    pub repositorio: String,
    /// Índices em [`Licencas::textos`].
    pub textos: Vec<usize>,
}

#[derive(Debug, Deserialize)]
struct Licencas {
    pacotes: Vec<Pacote>,
    textos: Vec<String>,
}

fn licencas() -> &'static Licencas {
    static L: OnceLock<Licencas> = OnceLock::new();
    L.get_or_init(|| serde_json::from_str(LICENCAS_JSON).expect("licencas.json do build"))
}

#[derive(Debug, Serialize)]
pub struct Sobre {
    pub nome: String,
    pub versao: String,
    /// Endereço do site, como se mostra (sem `https://`).
    pub site: String,
}

/// Nome e versão da app (os do `tauri.conf.json`) e o site.
#[tauri::command]
pub fn sobre(app: tauri::AppHandle) -> Sobre {
    let info = app.package_info();
    Sobre {
        nome: info.name.clone(),
        versao: info.version.to_string(),
        site: crate::conta::site()
            .trim_start_matches("https://")
            .to_string(),
    }
}

/// A lista das licenças (sem os textos, que se pedem um a um).
#[tauri::command]
pub fn licencas_lista() -> Vec<Pacote> {
    licencas().pacotes.clone()
}

/// O texto de uma licença da lista.
#[tauri::command]
pub fn licenca_texto(i: usize) -> Result<String, String> {
    licencas()
        .textos
        .get(i)
        .cloned()
        .ok_or_else(|| "Texto inexistente.".into())
}

/// Página inicial do site na língua da janela (o endereço é decidido aqui, não na janela).
pub fn pagina(lingua: &str) -> String {
    format!(
        "{}/{}",
        crate::conta::site(),
        crate::avaliacao::lingua_site(lingua).unwrap_or("pt")
    )
}

/// "Abrir o site".
#[tauri::command]
pub fn abrir_site(app: tauri::AppHandle, lingua: String) -> Result<(), String> {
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
    fn a_lista_gerada_tem_a_app_e_dependencias_com_licenca() {
        let l = licencas();
        // A própria app, com o texto da licença do repositório.
        let app = l
            .pacotes
            .iter()
            .find(|p| p.nome == "lapsmate")
            .expect("lapsmate");
        assert!(!app.textos.is_empty());
        assert!(l.textos[app.textos[0]].contains("Functional Source License"));
        // Dependências que vão no executável (normais), não as de build.
        assert!(l.pacotes.iter().any(|p| p.nome == "tauri"));
        assert!(l.pacotes.iter().any(|p| p.nome == "serde_json"));
        assert!(!l.pacotes.iter().any(|p| p.nome == "tauri-build"));
        // Os proc-macros correm só ao compilar: não vão no executável.
        assert!(!l.pacotes.iter().any(|p| p.nome == "serde_derive"));
        // Os outros crates do LapsMate não se repetem (mesma licença da app).
        assert!(!l.pacotes.iter().any(|p| p.nome.starts_with("drivingai-")));
        for p in &l.pacotes {
            // Todos com o texto da licença (do pacote ou o de referência em `licencas/`).
            assert!(!p.textos.is_empty(), "{} sem o texto da licença", p.nome);
            assert!(p.textos.iter().all(|&i| i < l.textos.len()));
        }
        assert!(licenca_texto(l.textos.len()).is_err());
        // O modelo da voz, com quem o fez e o que se mudou (CC-BY-4.0), e o que a biblioteca que o
        // lê traz dentro dela.
        let textos = |nome: &str| -> String {
            let p = l.pacotes.iter().find(|p| p.nome.starts_with(nome));
            let p = p.unwrap_or_else(|| panic!("falta {nome}"));
            p.textos.iter().map(|&i| l.textos[i].as_str()).collect()
        };
        let modelo = textos("Parakeet");
        for t in [
            "NVIDIA Corporation",
            // As duas mudanças: a de quem o pôs em GGUF e a nossa.
            "Foi alterado",
            "handy-computer",
            "alterado por nós, LapsMate",
            "modified by us, LapsMate",
            "Attribution 4.0 International",
        ] {
            assert!(modelo.contains(t), "{t}");
        }
        // A lista é a mesma em todas as línguas: o campo da versão identifica o ficheiro, sem frases.
        let p = l.pacotes.iter().find(|p| p.nome.starts_with("Parakeet"));
        let tipo = p.unwrap().versao.strip_prefix("GGUF ").unwrap();
        let ficheiro = format!("-{tipo}.gguf");
        assert!(drivingai_stt::model::MODEL.file_name.ends_with(&ficheiro));
        let motor = textos("transcribe-cpp-sys");
        for t in [
            "The transcribe.cpp authors",
            "The ggml authors",
            "miniz",
            // Só estão nos próprios ficheiros do código (ver `licencas/transcribe-cpp-sys.txt`).
            "Copyright 2024 Mozilla Foundation",
            "Jeffrey Quesnelle and Bowen Peng",
        ] {
            assert!(motor.contains(t), "{t}");
        }
    }

    #[test]
    fn site_na_lingua_da_janela() {
        assert!(pagina("en-GB").ends_with("/en"));
        // Uma língua desconhecida (vinda da janela) não entra no endereço.
        assert!(pagina("../x").ends_with("/pt"));
    }
}
