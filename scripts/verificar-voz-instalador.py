#!/usr/bin/env python3
"""Confere que a app sai com as 4 bibliotecas de voz (passo 1.7).

Uso: python3 scripts/verificar-voz-instalador.py <pasta do executável> [instalador.exe]

Para cada língua, `<pasta>/voice/<língua>/manifest.json` tem de existir, ser dessa língua e
ter cada ficheiro das suas frases na mesma pasta. Ficheiros que não são para o piloto
(`verificacao.json`, a pasta `.bruto/`) não podem ir. Com o instalador, confere também que
o tamanho chega para levar as bibliotecas (≈ 9 MB cada; o Ogg/Opus quase não comprime).
Sai com erro (código 1) e diz o que falta.
"""
import json
import pathlib
import sys

LINGUAS = ["pt-PT", "pt-BR", "es-ES", "en-GB"]
# 4 bibliotecas de ≈ 9 MB: um instalador mais pequeno do que isto não as leva.
MIN_INSTALADOR_MB = 30


def main() -> int:
    if len(sys.argv) not in (2, 3):
        print(__doc__)
        return 2
    base = pathlib.Path(sys.argv[1]) / "voice"
    erros = []
    for l in LINGUAS:
        pasta = base / l
        manifesto = pasta / "manifest.json"
        if not manifesto.is_file():
            erros.append(f"{l}: falta {manifesto}")
            continue
        m = json.loads(manifesto.read_text(encoding="utf-8"))
        if m.get("lingua") != l:
            erros.append(f"{l}: o manifest.json diz que é {m.get('lingua')!r}")
        frases = m.get("frases") or {}
        if not frases:
            erros.append(f"{l}: manifest.json sem frases")
        falta = [f["ficheiro"] for f in frases.values() if not (pasta / f["ficheiro"]).is_file()]
        if falta:
            erros.append(f"{l}: faltam {len(falta)} ficheiros de som (ex.: {falta[0]})")
        for proibido in ("verificacao.json", ".bruto"):
            if (pasta / proibido).exists():
                erros.append(f"{l}: {proibido} não é para ir no instalador")
        if not falta and frases:
            print(f"{l}: {len(frases)} frases, todas presentes")
    if len(sys.argv) == 3:
        exe = pathlib.Path(sys.argv[2])
        mb = exe.stat().st_size / 1e6 if exe.is_file() else 0
        if mb < MIN_INSTALADOR_MB:
            erros.append(f"instalador com {mb:.1f} MB (mínimo {MIN_INSTALADOR_MB}): {exe}")
        else:
            print(f"instalador: {mb:.1f} MB")
    for e in erros:
        print("ERRO:", e)
    return 1 if erros else 0


if __name__ == "__main__":
    sys.exit(main())
