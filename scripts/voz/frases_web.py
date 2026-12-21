#!/usr/bin/env python3
"""Gera web/src/lib/frases-voz/<código>.json (id do pedaço → texto) a partir de
agent/voice/catalog/<código>.yaml, para o site mostrar "A tua equipa" (passo 3.5) na
língua de quem lê. A app guarda os ids dos pedaços; o site traduz com estes ficheiros.

Correr depois de mudar os catálogos:  python3 scripts/voz/frases_web.py
O teste web/src/lib/equipa-sessao.test.ts falha se ficarem diferentes."""
import json
import pathlib
import re

RAIZ = pathlib.Path(__file__).resolve().parents[2]
CATALOGOS = RAIZ / "agent" / "voice" / "catalog"
SAIDA = RAIZ / "web" / "src" / "lib" / "frases-voz"
LINHA = re.compile(r'^  - \{id: ([a-z0-9._]+), tipo: [a-z]+, texto: "(.*)"\}$')


def ler(caminho: pathlib.Path) -> dict[str, str]:
    frases: dict[str, str] = {}
    for linha in caminho.read_text(encoding="utf-8").splitlines():
        m = LINHA.match(linha)
        if m:
            frases[m.group(1)] = m.group(2)
        elif linha.startswith("  - "):
            raise SystemExit(f"{caminho.name}: linha que não percebo: {linha}")
    return dict(sorted(frases.items()))


def main() -> None:
    SAIDA.mkdir(parents=True, exist_ok=True)
    for cat in sorted(CATALOGOS.glob("*.yaml")):
        destino = SAIDA / f"{cat.stem}.json"
        destino.write_text(json.dumps(ler(cat), ensure_ascii=False, indent=0) + "\n", encoding="utf-8")
        print(destino.relative_to(RAIZ))


if __name__ == "__main__":
    main()
