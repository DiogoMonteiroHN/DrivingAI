#!/usr/bin/env python3
"""Gera agent/app/ui/textos.js a partir das tabelas de docs/localizacao/textos-app.md
(escritas pela Conta B nas 4 línguas). Correr depois de mudar o documento:

    python3 scripts/textos-app.py

Só a janela da app e os modos de condução. Textos marcados "⚠️ pendente" ficam vazios
(a app não os mostra nessa língua). Falha se faltar uma língua numa chave."""
import json
import pathlib
import re
import sys

RAIZ = pathlib.Path(__file__).resolve().parent.parent
DOC = RAIZ / "docs/localizacao/textos-app.md"
SAIDA = RAIZ / "agent/app/ui/textos.js"
LINGUAS = ["pt-PT", "pt-BR", "es-ES", "en-GB"]


def celulas(linha):
    # Divide nos "|" que não estão escapados ("\\|" fica dentro da célula).
    partes = re.split(r"(?<!\\)\|", linha.strip().strip("|"))
    return [c.strip() for c in partes]


def secao(texto, titulo):
    i = texto.index(titulo)
    j = texto.find("\n## ", i + 1)
    return texto[i : j if j > 0 else len(texto)]


def limpo(t):
    if t.startswith("⚠️"):
        return ""
    return t.replace("\\|", "|")


def main():
    doc = DOC.read_text(encoding="utf-8")
    textos = {l: {} for l in LINGUAS}
    # Janela: | `chave` | pt | br | es | en |
    for linha in secao(doc, "## Janela da app").splitlines():
        m = re.match(r"^\|\s*`([a-zA-Z.]+)`\s*\|", linha)
        if not m:
            continue
        c = celulas(linha)
        if len(c) != 5:
            sys.exit(f"linha com {len(c)} colunas: {linha}")
        for l, v in zip(LINGUAS, c[1:]):
            textos[l][m.group(1)] = limpo(v)
    # Modos: pares de linhas (nome, ajuda).
    modo = None
    for linha in secao(doc, "## Modos de condução").splitlines():
        if not linha.startswith("|") or linha.startswith("|---") or linha.startswith("| Modo"):
            continue
        c = celulas(linha)
        if len(c) != 5:
            sys.exit(f"linha com {len(c)} colunas: {linha}")
        m = re.match(r"^`([a-z-]+)`(?: \(nome\))?$", c[0])
        if m:
            modo = m.group(1)
            for l, v in zip(LINGUAS, c[1:]):
                textos[l][f"modo.{modo}"] = limpo(v)
        elif modo and (c[0] == "ajuda" or c[0].endswith("(ajuda)")):
            for l, v in zip(LINGUAS, c[1:]):
                textos[l][f"modo.{modo}.ajuda"] = limpo(v)
    chaves = set(textos["pt-PT"])
    for l in LINGUAS:
        if set(textos[l]) != chaves:
            sys.exit(f"{l}: chaves diferentes")
        if any(v == "" for k, v in textos["pt-PT"].items()):
            sys.exit("PT-PT com texto vazio")
    js = (
        "// Gerado por scripts/textos-app.py a partir de docs/localizacao/textos-app.md.\n"
        "// Não editar à mão: mudar o documento e voltar a gerar.\n"
        "window.LM_TEXTOS = "
        + json.dumps(textos, ensure_ascii=False, indent=1, sort_keys=True)
        + ";\n"
    )
    SAIDA.write_text(js, encoding="utf-8")
    print(f"{SAIDA.relative_to(RAIZ)}: {len(chaves)} textos x {len(LINGUAS)} línguas")


if __name__ == "__main__":
    main()
