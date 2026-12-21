//! Além do Tauri, gera a lista das licenças do software que vai no instalador (ecrã "Sobre").
//!
//! Lê o `cargo metadata` deste projeto para a plataforma do build (no instalador, Windows),
//! segue só as dependências normais (as de build e de testes não vão no instalador) e junta,
//! por pacote: nome, versão, licença (SPDX, como o pacote a declara), autores, repositório e os
//! textos dos ficheiros de licença que o pacote traz (LICENSE*, COPYING*, NOTICE*…), sem
//! repetidos. Nada aqui é escrito à mão: muda sozinho quando mudam as dependências.
//! Os crates do próprio LapsMate (sem `source`) entram só uma vez, pela app (o mesmo LICENSE.md).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn main() {
    tauri_build::build();
    licencas();
}

/// Ficheiros com o texto da licença na pasta do pacote.
fn ficheiro_de_licenca(nome: &str) -> bool {
    let n = nome.to_ascii_lowercase();
    [
        "license",
        "licence",
        "copying",
        "notice",
        "copyright",
        "unlicense",
    ]
    .iter()
    .any(|p| n.starts_with(p))
}

fn licencas() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=Cargo.lock");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let pasta = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let alvo = std::env::var("TARGET").expect("TARGET");
    // Sem rede: quando o build chega aqui, as dependências já foram descarregadas.
    let saida = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--offline"])
        .arg("--filter-platform")
        .arg(&alvo)
        .arg("--manifest-path")
        .arg(pasta.join("Cargo.toml"))
        .output()
        .expect("não consegui correr o cargo metadata (lista das licenças)");
    assert!(
        saida.status.success(),
        "cargo metadata falhou (lista das licenças): {}",
        String::from_utf8_lossy(&saida.stderr)
    );
    let meta: Value = serde_json::from_slice(&saida.stdout).expect("cargo metadata: JSON");
    let json = lista(&meta);
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("licencas.json");
    std::fs::write(out, json).expect("escrever licencas.json");
}

fn texto(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

/// O JSON da lista: `{ "pacotes": [...], "textos": [...] }` (os textos sem repetidos).
fn lista(meta: &Value) -> String {
    let pacotes: HashMap<&str, &Value> = meta["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .map(|p| (p["id"].as_str().unwrap_or(""), p))
        .collect();
    let nos: HashMap<&str, &Value> = meta["resolve"]["nodes"]
        .as_array()
        .expect("resolve.nodes")
        .iter()
        .map(|n| (n["id"].as_str().unwrap_or(""), n))
        .collect();
    let raiz = meta["resolve"]["root"].as_str().expect("resolve.root");

    // Só o que vai no executável: dependências normais, a partir da app.
    let mut vistos = BTreeSet::new();
    let mut pilha = vec![raiz];
    while let Some(id) = pilha.pop() {
        if !vistos.insert(id) {
            continue;
        }
        for d in nos[id]["deps"].as_array().into_iter().flatten() {
            let normal = d["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|k| k["kind"].is_null());
            if normal {
                pilha.push(d["pkg"].as_str().unwrap_or(""));
            }
        }
    }

    let mut textos: Vec<String> = Vec::new();
    let mut indice: BTreeMap<String, usize> = BTreeMap::new();
    let mut lista = Vec::new();
    for id in vistos {
        let p = pacotes[id];
        let nosso = p["source"].is_null();
        if nosso && id != raiz {
            continue;
        }
        let manifesto = PathBuf::from(texto(p, "manifest_path"));
        let dir = manifesto.parent().unwrap_or(Path::new("."));
        let mut caminhos = BTreeSet::new();
        if let Some(f) = p["license_file"].as_str() {
            caminhos.insert(dir.join(f));
        }
        if !nosso {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let nome = e.file_name().to_string_lossy().into_owned();
                if ficheiro_de_licenca(&nome) && e.path().is_file() {
                    caminhos.insert(e.path());
                }
            }
        }
        let mut ids = Vec::new();
        for c in caminhos {
            let Ok(t) = std::fs::read_to_string(&c) else {
                continue;
            };
            let t = t.replace("\r\n", "\n").trim().to_string();
            if t.is_empty() {
                continue;
            }
            let i = *indice.entry(t.clone()).or_insert_with(|| {
                textos.push(t);
                textos.len() - 1
            });
            if !ids.contains(&i) {
                ids.push(i);
            }
        }
        lista.push(json!({
            "nome": texto(p, "name"),
            "versao": texto(p, "version"),
            "licenca": texto(p, "license"),
            "autores": p["authors"].clone(),
            "repositorio": texto(p, "repository"),
            "textos": ids,
        }));
    }
    lista.sort_by(|a, b| {
        let k = |v: &Value| (texto(v, "nome").to_lowercase(), texto(v, "versao"));
        k(a).cmp(&k(b))
    });
    serde_json::to_string(&json!({ "pacotes": lista, "textos": textos })).expect("JSON")
}
