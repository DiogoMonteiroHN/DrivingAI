//! Além do Tauri, gera a lista das licenças do software que vai no instalador (ecrã "Sobre").
//!
//! Lê o `cargo metadata` deste projeto para a plataforma do build (no instalador, Windows),
//! segue só as dependências normais (as de build e de testes não vão no instalador) e junta,
//! por pacote: nome, versão, licença (SPDX, como o pacote a declara), autores, repositório e os
//! textos dos ficheiros de licença que o pacote traz (LICENSE*, COPYING*, NOTICE*…), sem
//! repetidos. Muda sozinho quando mudam as dependências.
//! Os crates do próprio LapsMate (sem `source`) entram só uma vez, pela app (o mesmo LICENSE.md).
//!
//! À mão só está o que não é código e a app descarrega: o modelo do reconhecimento de voz (ver
//! [`MODELO`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn main() {
    tauri_build::build();
    licencas();
}

/// O modelo do reconhecimento de voz. A CC-BY-4.0 pede que se diga de quem é, a licença, onde está
/// e o que se mudou nele: é o que diz `licencas/parakeet.txt`. Aqui só o que é igual em todas as línguas: a
/// versão é o fim do nome do ficheiro.
const MODELO: (&str, &str, &str, &str, [&str; 2]) = (
    "Parakeet TDT 0.6B v3 (NVIDIA)",
    "GGUF Q4_K_M-leve",
    "CC-BY-4.0",
    "https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3",
    ["parakeet.txt", "CC-BY-4.0.txt"],
);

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
        // As do código que o pacote traz dentro dele (transcribe-cpp-sys: ggml, miniz…).
        "third-party",
    ]
    .iter()
    .any(|p| n.starts_with(p))
}

fn licencas() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-changed=licencas");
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
    let json = lista(&meta, &pasta.join("licencas"));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("licencas.json");
    std::fs::write(out, json).expect("escrever licencas.json");
}

fn texto(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

/// O JSON da lista: `{ "pacotes": [...], "textos": [...] }` (os textos sem repetidos).
fn lista(meta: &Value, referencia: &Path) -> String {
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

    // Só o que vai no executável: dependências normais, a partir da app. Os proc-macros correm
    // só ao compilar (nem eles nem as dependências deles vão no executável).
    let proc_macro = |p: &Value| {
        p["targets"].as_array().into_iter().flatten().any(|t| {
            t["kind"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|k| k == "proc-macro")
        })
    };
    let mut vistos = BTreeSet::new();
    let mut pilha = vec![raiz];
    while let Some(id) = pilha.pop() {
        if proc_macro(pacotes[id]) || !vistos.insert(id) {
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
            if nosso {
                // O LICENSE.md do repositório: mudá-lo volta a gerar a lista.
                println!("cargo:rerun-if-changed={}", dir.join(f).display());
            }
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
            let b = std::fs::read(&c).unwrap_or_else(|e| panic!("ler {}: {e}", c.display()));
            let t = String::from_utf8_lossy(&b).replace("\r\n", "\n");
            let t = t.trim();
            if !t.is_empty() {
                ids.push(guardar(&mut textos, &mut indice, t.to_string()));
            }
        }
        // Sem ficheiro no pacote: o texto de referência de cada licença da expressão SPDX
        // (pasta `licencas/`), com o copyright dos autores declarados quando a licença o pede.
        // Uma licença sem texto de referência faz falhar o build (nunca sai sem o texto).
        if ids.is_empty() {
            let spdx = texto(p, "license");
            let autores: Vec<&str> = p["authors"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|a| a.as_str())
                .collect();
            let copyright = if autores.is_empty() {
                format!("Copyright (c) the {} authors", texto(p, "name"))
            } else {
                format!("Copyright (c) {}", autores.join(", "))
            };
            for id_licenca in licencas_spdx(&spdx) {
                let f = referencia.join(format!("{id_licenca}.txt"));
                let Ok(base) = std::fs::read_to_string(&f) else {
                    continue;
                };
                let base = base.replace("\r\n", "\n").trim().to_string();
                let t = if matches!(id_licenca.as_str(), "MIT" | "BSD-3-Clause") {
                    format!("{copyright}\n\n{base}")
                } else {
                    base
                };
                ids.push(guardar(&mut textos, &mut indice, t));
            }
            assert!(
                !ids.is_empty(),
                "{} {} ({spdx}) não traz o texto da licença e não há texto de referência em \
                 agent/app/licencas/: junta-o lá",
                texto(p, "name"),
                texto(p, "version")
            );
        }
        // O código de outros que o pacote traz dentro dele e que não está nos ficheiros de licença dele.
        if let Ok(t) = std::fs::read_to_string(referencia.join(format!("{}.txt", texto(p, "name"))))
        {
            let t = t.replace("\r\n", "\n").trim().to_string();
            ids.push(guardar(&mut textos, &mut indice, t));
        }
        let mut unicos = Vec::new();
        ids.retain(|i| {
            !unicos.contains(i) && {
                unicos.push(*i);
                true
            }
        });
        lista.push(json!({
            "nome": texto(p, "name"),
            "versao": texto(p, "version"),
            "licenca": texto(p, "license"),
            "autores": p["authors"].clone(),
            "repositorio": texto(p, "repository"),
            "textos": ids,
        }));
    }
    let (nome, versao, licenca, repositorio, ficheiros) = MODELO;
    let ids: Vec<usize> = ficheiros
        .iter()
        .map(|f| {
            let t = std::fs::read_to_string(referencia.join(f))
                .unwrap_or_else(|e| panic!("ler licencas/{f}: {e}"));
            let t = t.replace("\r\n", "\n").trim().to_string();
            guardar(&mut textos, &mut indice, t)
        })
        .collect();
    lista.push(json!({
        "nome": nome,
        "versao": versao,
        "licenca": licenca,
        "autores": ["NVIDIA"],
        "repositorio": repositorio,
        "textos": ids,
    }));
    lista.sort_by(|a, b| {
        let k = |v: &Value| (texto(v, "nome").to_lowercase(), texto(v, "versao"));
        k(a).cmp(&k(b))
    });
    serde_json::to_string(&json!({ "pacotes": lista, "textos": textos })).expect("JSON")
}

/// Guarda um texto sem repetidos e devolve o índice.
fn guardar(textos: &mut Vec<String>, indice: &mut BTreeMap<String, usize>, t: String) -> usize {
    *indice.entry(t.clone()).or_insert_with(|| {
        textos.push(t);
        textos.len() - 1
    })
}

/// Os identificadores de uma expressão SPDX ("MIT OR Apache-2.0", "MIT/Apache-2.0",
/// "(MIT OR Apache-2.0) AND BSD-3-Clause"), sem repetidos e pela ordem.
fn licencas_spdx(expr: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for t in expr.split(|c: char| c.is_whitespace() || "()/".contains(c)) {
        if t.is_empty() || ["OR", "AND", "WITH"].contains(&t) || v.iter().any(|x| x == t) {
            continue;
        }
        v.push(t.to_string());
    }
    v
}
