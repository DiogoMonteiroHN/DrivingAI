#!/usr/bin/env python3
"""Gera agent/app/ui/textos.js a partir das tabelas de docs/localizacao/textos-app.md
(escritas pela Conta B nas 4 línguas). Correr depois de mudar o documento:

    python3 scripts/textos-app.py

A janela da app, os modos de condução e as mensagens da verificação do PC (estas como
pares de modelos PT-PT → língua, com `{x}` no lugar dos valores: a janela traduz o texto
que o código manda em PT-PT). Textos marcados "⚠️ pendente" ficam vazios
(a app não os mostra nessa língua). Falha se faltar uma língua numa chave."""
import json
import pathlib
import re
import sys

RAIZ = pathlib.Path(__file__).resolve().parent.parent
DOC = RAIZ / "docs/localizacao/textos-app.md"
SAIDA = RAIZ / "agent/app/ui/textos.js"
# Ecrã ao vivo (servido pelo agente, sem rede), na língua da voz.
SAIDA_AO_VIVO = RAIZ / "agent/crates/live/assets/textos.js"
LINGUAS = ["pt-PT", "pt-BR", "es-ES", "en-GB"]


def celulas(linha):
    # Divide nos "|" que não estão escapados ("\\|" fica dentro da célula).
    partes = re.split(r"(?<!\\)\|", linha.strip().strip("|"))
    return [c.strip() for c in partes]


def secao(texto, titulo):
    i = texto.index(titulo)
    j = texto.find("\n## ", i + 1)
    return texto[i : j if j > 0 else len(texto)]


def avisos(doc):
    """Os textos da secção "Avisos", iguais na janela e no ecrã ao vivo: {língua: {chave: texto}}."""
    t = {l: {} for l in LINGUAS}
    for linha in secao(doc, "## Avisos").splitlines():
        m = re.match(r"^\|\s*`(aviso\.[a-zA-Z.]+)`\s*\|", linha)
        if not m:
            continue
        c = celulas(linha)
        if len(c) != 5:
            sys.exit(f"linha com {len(c)} colunas: {linha}")
        if any(set(re.findall(r"{(\w+)}", v)) != set(re.findall(r"{(\w+)}", c[1])) for v in c[2:]):
            sys.exit(f"marcadores diferentes: {linha}")
        for l, v in zip(LINGUAS, c[1:]):
            if not limpo(v):
                sys.exit(f"aviso sem texto em {l}: {m.group(1)}")
            t[l][m.group(1)] = limpo(v)
    if not t["pt-PT"]:
        sys.exit("sem avisos")
    return t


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
    comuns = avisos(doc)
    for l in LINGUAS:
        textos[l].update(comuns[l])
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
    # Verificação do PC: | onde | pt | br | es | en |, modelos com {x}.
    pc = []
    pedacos = {}
    for linha in secao(doc, "## Verificação do PC").splitlines():
        if not linha.startswith("| `"):
            continue
        c = celulas(linha)
        if len(c) != 5:
            sys.exit(f"linha com {len(c)} colunas: {linha}")
        pc.append([limpo(v) for v in c[1:]])
        # Pedaço colado dentro de outra frase (ex.: `{memoria}`): guarda-se para montar a
        # frase inteira (dois marcadores juntos não se separam ao traduzir).
        m = re.search(r"· `\{(\w+)\}`", c[0])
        if m:
            espaco = " " if "começa por um espaço" in c[0] else ""
            pedacos[m.group(1)] = [espaco + limpo(v) for v in c[1:]]
    # A verificação do PC diz o mesmo de um jogo noutro formato, ou de um que a app não lê.
    for k in ["aviso.formato", "aviso.jogoAntigo"]:
        pc.append([comuns[l][k] for l in LINGUAS])
    # Estados da verificação ("verde / amarelo / …", na tabela das mensagens do código).
    for linha in secao(doc, "## Mensagens do código da app").splitlines():
        c = celulas(linha)
        if len(c) == 5 and c[0] == "estado da verificação":
            partes = [v.split(" / ") for v in c[1:]]
            if len({len(p) for p in partes}) != 1:
                sys.exit("estados com números diferentes por língua")
            pc.extend([list(t) for t in zip(*partes)])
    # Frases com um pedaço colado logo a seguir a outro marcador ("{placa}{memoria}"):
    # junta-se também a frase inteira, com o pedaço de cada língua.
    # Fica com duas frases: com o pedaço e sem ele (a original sai, para nunca haver dois
    # marcadores juntos).
    for m in list(pc):
        for nome, p in pedacos.items():
            if "}{" + nome + "}" in m[0]:
                pc.remove(m)
                pc.append([v.replace("{" + nome + "}", pl) for v, pl in zip(m, p)])
                pc.append([v.replace("{" + nome + "}", "") for v in m])
    if any(re.search(r"\}\{", m[0]) for m in pc):
        sys.exit("ficou uma frase com dois marcadores juntos")
    vistos = {}
    for m in pc:
        if any(v == "" for v in m):
            sys.exit(f"modelo da verificação com língua vazia: {m[0]}")
        for v in m:
            if set(re.findall(r"{(\w+)}", v)) != set(re.findall(r"{(\w+)}", m[0])):
                sys.exit(f"marcadores diferentes: {m[0]} / {v}")
        if m[0] in vistos and vistos[m[0]] != m:
            sys.exit(f"o mesmo PT-PT com traduções diferentes: {m[0]}")
        vistos[m[0]] = m
    pc = list(vistos.values())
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
        + "// Colunas do documento (a ordem das línguas em LM_PC).\n"
        + "window.LM_PC_LINGUAS = " + json.dumps(LINGUAS) + ";\n"
        + "// Verificação do PC: [PT-PT, PT-BR, ES-ES, EN-GB], com {x} no lugar dos valores.\n"
        + "window.LM_PC = "
        + json.dumps(pc, ensure_ascii=False, indent=1)
        + ";\n"
    )
    SAIDA.write_text(js, encoding="utf-8")
    ao_vivo(doc)
    print(
        f"{SAIDA.relative_to(RAIZ)}: {len(chaves)} textos x {len(LINGUAS)} línguas, "
        f"{len(pc)} modelos da verificação do PC"
    )


def ao_vivo(doc):
    """Textos do ecrã ao vivo (secção "Ecrã ao vivo"), os avisos e os nomes dos modos (a etiqueta
    em PT-PT que o agente manda → a língua do ecrã)."""
    t = avisos(doc)
    for linha in secao(doc, "## Ecrã ao vivo").splitlines():
        m = re.match(r"^\|\s*`aoVivo\.([a-zA-Z.]+)`\s*\|", linha)
        if not m:
            continue
        c = celulas(linha)
        if len(c) != 5:
            sys.exit(f"linha com {len(c)} colunas: {linha}")
        for l, v in zip(LINGUAS, c[1:]):
            v = limpo(v)
            t[l][m.group(1)] = v or t["pt-PT"].get(m.group(1), "")
    for linha in secao(doc, "## Modos de condução").splitlines():
        c = celulas(linha)
        if len(c) == 5 and re.match(r"^`[a-z-]+`$", c[0]):
            for l, v in zip(LINGUAS, c[1:]):
                t[l][f"modo:{limpo(c[1])}"] = limpo(v) or limpo(c[1])
    chaves = set(t["pt-PT"])
    if not chaves or any(set(t[l]) != chaves for l in LINGUAS):
        sys.exit("ecrã ao vivo: chaves diferentes entre línguas")
    if any(v == "" for v in t["pt-PT"].values()):
        sys.exit("ecrã ao vivo: PT-PT com texto vazio")
    js = (
        "// Gerado por scripts/textos-app.py a partir de docs/localizacao/textos-app.md.\n"
        "// Não editar à mão: mudar o documento e voltar a gerar.\n"
        "window.LM_AO_VIVO = "
        + json.dumps(t, ensure_ascii=False, indent=1, sort_keys=True)
        + ";\n"
    )
    SAIDA_AO_VIVO.write_text(js, encoding="utf-8")
    print(f"{SAIDA_AO_VIVO.relative_to(RAIZ)}: {len(chaves)} textos x {len(LINGUAS)} línguas")


if __name__ == "__main__":
    main()
