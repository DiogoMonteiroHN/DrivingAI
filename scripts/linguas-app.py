#!/usr/bin/env python3
"""Gera as listas de línguas da app a partir de agent/voice/locales.yaml (o registo das
línguas da voz). Correr depois de mudar o registo:

    python3 scripts/linguas-app.py

Escreve:
- agent/crates/cloud/src/linguas.rs: `LINGUAS` e `NOMES` (Rust: app e voz da cloud);
- agent/app/ui/linguas.js: `window.LM_LINGUAS` (janela da app: escolha da língua e números).

Só entram as línguas com `estado: ativa`, pela ordem do registo. Um teste em Rust
(`cloud/src/tests.rs`, `linguas_iguais_ao_registo`) falha se os ficheiros gerados não
corresponderem ao registo."""
import json
import pathlib
import re
import shutil
import subprocess
import sys

import yaml

RAIZ = pathlib.Path(__file__).resolve().parent.parent
REGISTO = RAIZ / "agent/voice/locales.yaml"
RUST = RAIZ / "agent/crates/cloud/src/linguas.rs"
JS = RAIZ / "agent/app/ui/linguas.js"


def decimal(codigo):
    # Separador decimal dos números mostrados na janela: ponto no inglês, vírgula no resto.
    return "." if codigo.split("-")[0] == "en" else ","


def main():
    reg = yaml.safe_load(REGISTO.read_text(encoding="utf-8"))
    linguas = [l for l in reg["linguas"] if l.get("estado") == "ativa"]
    if not linguas:
        sys.exit("nenhuma língua ativa no registo")
    for l in linguas:
        if not isinstance(l.get("codigo"), str) or not re.fullmatch(r"[a-z]{2}-[A-Z]{2}", l["codigo"]) or not l.get("nome"):
            sys.exit(f"língua sem código xx-YY ou sem nome no registo: {l.get('codigo') or l}")
    codigos = [l["codigo"] for l in linguas]
    repetidos = sorted({c for c in codigos if codigos.count(c) > 1})
    if repetidos:
        sys.exit(f"código repetido no registo: {', '.join(repetidos)}")
    n = len(codigos)
    rust = (
        "// Gerado por scripts/linguas-app.py a partir de agent/voice/locales.yaml.\n"
        "// Não editar à mão: mudar o registo e voltar a gerar.\n\n"
        "/// Línguas ativas da app e da voz, pela ordem do registo.\n"
        f"pub const LINGUAS: [&str; {n}] = [{', '.join(json.dumps(c) for c in codigos)}];\n\n"
        "/// Nome de cada língua na própria língua (a mesma ordem de `LINGUAS`).\n"
        f"pub const NOMES: [&str; {n}] = [{', '.join(json.dumps(l['nome'], ensure_ascii=False) for l in linguas)}];\n"
    )
    dados = [{"codigo": l["codigo"], "nome": l["nome"], "decimal": decimal(l["codigo"])} for l in linguas]
    js = (
        "// Gerado por scripts/linguas-app.py a partir de agent/voice/locales.yaml.\n"
        "// Não editar à mão: mudar o registo e voltar a gerar.\n"
        "window.LM_LINGUAS = " + json.dumps(dados, ensure_ascii=False, indent=1) + ";\n"
    )
    RUST.write_text(rust, encoding="utf-8")
    # Formato do resto do código Rust (o CI corre `cargo fmt --check`).
    if shutil.which("rustfmt"):
        subprocess.run(["rustfmt", "--edition", "2024", str(RUST)], check=True)
    JS.write_text(js, encoding="utf-8")
    print(f"{n} línguas ativas: {', '.join(codigos)}")


if __name__ == "__main__":
    main()
