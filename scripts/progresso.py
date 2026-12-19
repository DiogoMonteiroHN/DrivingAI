#!/usr/bin/env python3
"""Gera docs/PROGRESSO.md (a página de progresso no GitHub) a partir de
docs/artefactos/progresso/progresso.csv e do histórico de PRs juntados ao main.

Uso (na raiz do repositório):  python3 scripts/progresso.py
Atualizar o CSV quando um passo muda de estado e voltar a correr isto no mesmo PR.
"""
import csv
import re
import subprocess
from collections import OrderedDict
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
CSV = RAIZ / "docs/artefactos/progresso/progresso.csv"
SAIDA = RAIZ / "docs/PROGRESSO.md"
REPO = "https://github.com/DiogoMonteiroHN/DrivingAI"
ICONE = {"Feito": "✅", "Em curso": "🔄", "Por fazer": "⬜"}


def barra(pct: float, largura: int = 20) -> str:
    cheio = round(pct / 100 * largura)
    return "█" * cheio + "░" * (largura - cheio)


def celula(texto: str) -> str:
    return texto.replace("|", "\\|").replace("\n", " ").strip()


def historico(limite: int = 40) -> list[tuple[str, str]]:
    """PRs juntados ao main (primeiro pai), do mais recente para o mais antigo."""
    try:
        out = subprocess.run(
            ["git", "log", "--first-parent", "--format=%ad|%s", "--date=short", "origin/main"],
            cwd=RAIZ, capture_output=True, text=True, check=True,
        ).stdout
    except (subprocess.CalledProcessError, FileNotFoundError):
        return []
    linhas = []
    for linha in out.splitlines():
        data, _, titulo = linha.partition("|")
        m = re.search(r"\(#(\d+)\)\s*$", titulo) or re.match(r"Merge pull request #(\d+)", titulo)
        if not m:
            continue
        n = m.group(1)
        titulo = re.sub(r"\s*\(#\d+\)\s*$", "", titulo)
        titulo = re.sub(r"^Merge pull request #\d+ from [^/\s]+/(\S+)", r"branch \1", titulo)
        linhas.append((data, f"[#{n}]({REPO}/pull/{n}) — {celula(titulo)}"))
    return linhas[:limite]


def main() -> None:
    with CSV.open(encoding="utf-8") as f:
        passos = list(csv.DictReader(f))
    fases: "OrderedDict[str, list[dict]]" = OrderedDict()
    for p in sorted(passos, key=lambda p: (float(p["fase"].split("·")[0]), float(p["passo"]))):
        fases.setdefault(p["fase"], []).append(p)

    total = len(passos)
    conta = {e: sum(p["estado"] == e for p in passos) for e in ICONE}
    media = sum(int(p["progresso"]) for p in passos) / total if total else 0
    a_seguir = []
    for fase, ps in fases.items():
        if fase.startswith("1 "):
            a_seguir = [p for p in ps if p["estado"] != "Feito"]

    o = []
    o.append("# Progresso do DrivingAI / LapsMate\n")
    o.append("> Página gerada por `scripts/progresso.py` a partir de "
             "[`docs/artefactos/progresso/progresso.csv`](artefactos/progresso/progresso.csv) "
             "e dos PRs juntados ao `main`. Não editar à mão: mudar o CSV e correr o script. "
             "As percentagens de cada passo são estimativas de quem o fez.\n")
    o.append(f"**{conta['Feito']} de {total} passos feitos** · {conta['Em curso']} em curso · "
             f"{conta['Por fazer']} por fazer · progresso médio **{media:.0f}%** "
             "(média simples: todos os passos pesam o mesmo).\n")
    o.append(f"`{barra(media)}` {media:.0f}%\n")
    if a_seguir:
        p = a_seguir[0]
        o.append(f"**A seguir na fase 1:** passo {p['passo']} — {celula(p['titulo'])}.\n")
    o.append("Estado detalhado e como continuar: [`ESTADO.md`](ESTADO.md) · "
             "forma de trabalhar: [`COMO-TRABALHAMOS.md`](COMO-TRABALHAMOS.md) · "
             "alterações por parte do produto: [`CHANGELOG.md`](../CHANGELOG.md).\n")

    o.append("## Por fase\n")
    o.append("| Fase | Feitos | Progresso |")
    o.append("|---|---|---|")
    for fase, ps in fases.items():
        m = sum(int(p["progresso"]) for p in ps) / len(ps)
        feitos = sum(p["estado"] == "Feito" for p in ps)
        o.append(f"| {celula(fase)} | {feitos}/{len(ps)} | `{barra(m, 10)}` {m:.0f}% |")
    o.append("")

    curso = [p for p in passos if p["estado"] == "Em curso"]
    if curso:
        o.append("## Em curso\n")
        for p in curso:
            o.append(f"- 🔄 **{celula(p['titulo'])}** ({p['progresso']}%) — {celula(p['falta'] or '')}")
        o.append("")

    for fase, ps in fases.items():
        o.append(f"## {celula(fase)}\n")
        o.append("| | Passo | O quê | % | Notas / o que falta |")
        o.append("|---|---|---|---|---|")
        for p in ps:
            o.append(f"| {ICONE.get(p['estado'], '')} | {p['passo']} | {celula(p['titulo'])} | "
                     f"{p['progresso']} | {celula(p['falta'] or '')} |")
        o.append("")

    hist = historico()
    if hist:
        o.append("## Histórico (PRs juntados ao `main`, mais recentes primeiro)\n")
        for data, texto in hist:
            o.append(f"- {data} · {texto}")
        o.append("")

    SAIDA.write_text("\n".join(o), encoding="utf-8")
    print(f"Escrito {SAIDA.relative_to(RAIZ)}: {total} passos, {conta['Feito']} feitos.")


if __name__ == "__main__":
    main()
