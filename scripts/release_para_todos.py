#!/usr/bin/env python3
"""Decide se uma versão da app pode passar a ser a de todos (workflow `release-app-para-todos`).

    python3 scripts/release_para_todos.py --versao 0.2.5 --releases releases.json --atual app-v0.2.4 [--voltar-atras]

`releases.json` é a resposta de `repos/<repo>/releases` e `--atual` a etiqueta de `releases/latest`,
a que as apps instaladas leem. Só decide, não muda nada: escreve `tirar=`, com as etiquetas das versões
que deixam de se oferecer quando se volta atrás (vazio nos outros casos), ou sai com erro e a razão.
Pode repetir-se: se o workflow parar a meio, a segunda vez acaba o que faltou."""
import argparse
import json
import pathlib
import re
import sys

SEMVER = re.compile(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)")
PREFIXO = "app-v"
# O que o workflow acrescenta ao nome de uma versão retirada. Essa não se volta a oferecer.
RETIRADA = "(retirada)"


def numeros(versao):
    m = SEMVER.fullmatch(versao)
    if not m:
        raise ValueError(f"versão inválida (só MAIOR.MENOR.CORREÇÃO): {versao}")
    return tuple(map(int, m.groups()))


def decidir(versao, releases, atual, voltar_atras):
    """As etiquetas a retirar. `ValueError` se não se pode."""
    nova = numeros(versao)
    if not atual.startswith(PREFIXO):
        raise ValueError(f"a versão de todos devia ser uma da app, e é {atual}")
    velha = numeros(atual.removeprefix(PREFIXO))
    etiqueta = PREFIXO + versao
    r = next((r for r in releases if r["tag_name"] == etiqueta), None)
    if r is None or r["draft"]:
        raise ValueError(f"não há nenhum release {etiqueta}: corre primeiro o release-app")
    if RETIRADA in (r["name"] or ""):
        raise ValueError(f"a {versao} foi retirada: publica uma versão mais nova")
    nomes = [a["name"] for a in r["assets"] if a.get("state", "uploaded") == "uploaded"]
    exe = [n for n in nomes if n.endswith("-setup.exe")]
    if len(exe) != 1 or f"{exe[0]}.sig" not in nomes or "latest.json" not in nomes:
        raise ValueError(f"{etiqueta} está incompleto: tem {', '.join(nomes) or 'nada'}")
    if nova < velha and not voltar_atras:
        raise ValueError(f"a {versao} é mais antiga do que a de todos ({atual}): para voltar atrás, marca essa opção")
    if nova > velha and voltar_atras:
        raise ValueError(f"a {versao} é mais nova do que a de todos ({atual}): não é voltar atrás")
    if not voltar_atras:
        return []
    # Todas as que já foram de todos e são mais novas do que esta. As que estão em ensaio ficam.
    da_app = [r for r in releases if r["tag_name"].startswith(PREFIXO) and not r["draft"] and not r["prerelease"]]
    return [r["tag_name"] for r in da_app if numeros(r["tag_name"].removeprefix(PREFIXO)) > nova]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--versao", required=True)
    p.add_argument("--releases", required=True)
    p.add_argument("--atual", required=True)
    p.add_argument("--voltar-atras", action="store_true")
    a = p.parse_args()
    try:
        releases = json.loads(pathlib.Path(a.releases).read_text(encoding="utf-8"))
        print("tirar=" + " ".join(decidir(a.versao, releases, a.atual, a.voltar_atras)))
    except (OSError, ValueError, KeyError) as e:
        sys.exit(f"::error::{e}")


if __name__ == "__main__":
    main()
