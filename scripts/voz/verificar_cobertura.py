"""Cobertura da biblioteca de voz: que frases de cada catálogo têm áudio gravado e atual.

Uma frase conta como gravada quando está no manifest com o mesmo hash (texto, voz e cena
iguais aos do catálogo) e o ficheiro existe no formato atual (Vorbis). Não gasta nada nem usa a rede.

Uso:  python3 scripts/voz/verificar_cobertura.py [--lingua pt-PT] [--json]
Sai com código 1 se faltar áudio em alguma língua.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gerar_biblioteca import (
    CODEC_NOME,
    PASTA_VOZ,
    carregar_catalogo,
    codec,
    hash_pedaco,
)


def cobertura(lingua: str) -> dict:
    cat = carregar_catalogo(lingua)
    fich = PASTA_VOZ / lingua / "manifest.json"
    man = json.loads(fich.read_text(encoding="utf-8"))["frases"] if fich.exists() else {}
    voz, scene = dict(cat["voz"]), cat["scene"]
    em_falta = [
        f["id"] for f in cat["frases"]
        if not (
            (e := man.get(f["id"]))
            and e.get("hash") == hash_pedaco(f["texto"], voz, scene)
            and (PASTA_VOZ / lingua / e["ficheiro"]).exists()
            and codec(PASTA_VOZ / lingua / e["ficheiro"]) == CODEC_NOME
        )
    ]
    total = len(cat["frases"])
    return {"lingua": lingua, "total": total, "gravadas": total - len(em_falta),
            "percentagem": round(100 * (total - len(em_falta)) / total, 1) if total else 100.0,
            "em_falta": em_falta}


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--lingua", action="append")
    p.add_argument("--json", action="store_true")
    a = p.parse_args()
    linguas = a.lingua or sorted(x.stem for x in (PASTA_VOZ / "catalog").glob("*.yaml"))
    res = [cobertura(lg) for lg in linguas]
    if a.json:
        print(json.dumps(res, ensure_ascii=False, indent=1))
    else:
        for r in res:
            print(f"{r['lingua']}: {r['gravadas']}/{r['total']} ({r['percentagem']} %)")
    sys.exit(1 if any(r["em_falta"] for r in res) else 0)


if __name__ == "__main__":
    main()
