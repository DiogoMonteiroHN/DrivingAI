#!/usr/bin/env python3
"""Confere que a app sai com as 4 bibliotecas de voz (passo 1.7).

Uso: python3 scripts/verificar-voz-instalador.py <pasta do executável> [instalador.exe]

Para cada língua, `<pasta>/voice/<língua>/manifest.json` tem de existir, ser dessa língua e
ter cada ficheiro das suas frases na mesma pasta. Ficheiros que não são para o piloto
(`verificacao.json`, a pasta `.bruto/`) não podem ir. Com o instalador, confere também que
o tamanho chega para levar as bibliotecas (medido no CI a 21/12: sem vozes ≈ 4 MB, com as 4
línguas 30,9 MB, ≈ 6,7 MB por língua depois de comprimido).
Sai com erro (código 1) e diz o que falta.
"""
import json
import pathlib
import sys

LINGUAS = ["pt-PT", "pt-BR", "es-ES", "en-GB"]
# Abaixo disto o instalador não leva as vozes (sem elas tem ≈ 4 MB). A falta de uma só
# língua apanha-se acima, ficheiro a ficheiro; este limite só apanha o instalador sem vozes.
MIN_INSTALADOR_MB = 20


def main() -> int:
    if len(sys.argv) not in (2, 3):
        print(__doc__)
        return 2
    base = pathlib.Path(sys.argv[1]) / "voice"
    erros = []
    for l in LINGUAS:
        antes = len(erros)
        pasta = base / l
        manifesto = pasta / "manifest.json"
        if not manifesto.is_file():
            erros.append(f"{l}: falta {manifesto}")
            continue
        try:
            m = json.loads(manifesto.read_text(encoding="utf-8"))
        except (OSError, ValueError) as e:
            erros.append(f"{l}: manifest.json ilegível ({e})")
            continue
        if not isinstance(m, dict):
            erros.append(f"{l}: manifest.json não é um objeto")
            continue
        if m.get("lingua") != l:
            erros.append(f"{l}: o manifest.json diz que é {m.get('lingua')!r}")
        frases = m.get("frases") if isinstance(m.get("frases"), dict) else {}
        if not frases:
            erros.append(f"{l}: manifest.json sem frases")
        nomes = []
        for chave, f in frases.items():
            nome = f.get("ficheiro") if isinstance(f, dict) else None
            # Só um nome de ficheiro na pasta da língua (nada de caminhos).
            if not isinstance(nome, str) or not nome or any(c in nome for c in "/\\") or ".." in nome:
                erros.append(f"{l}: frase {chave!r} com ficheiro inválido: {nome!r}")
            else:
                nomes.append(nome)
        falta = [n for n in nomes if not (pasta / n).is_file()]
        if falta:
            erros.append(f"{l}: faltam {len(falta)} ficheiros de som (ex.: {falta[0]})")
        for proibido in ("verificacao.json", ".bruto"):
            if (pasta / proibido).exists():
                erros.append(f"{l}: {proibido} não é para ir no instalador")
        if len(erros) == antes:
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
