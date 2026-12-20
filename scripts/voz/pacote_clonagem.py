"""Pacote de áudio para clonar a voz do engenheiro noutro serviço (ex.: ElevenLabs).

Junta ~90 s de frases completas e variadas da biblioteca gravada de uma língua
(agent/voice/<lingua>/), com pausas curtas, num só MP3. Só frases fixas que fecham a
frase (tipo "fim", sem séries de números) e com pelo menos 1,2 s, alternando famílias
(bandeiras, chuva, spotter, conselhos…) para a voz ter entoações diferentes.
Não gasta nada nem usa a rede.

Uso:  python3 scripts/voz/pacote_clonagem.py --lingua pt-PT --saida /caminho/pt-PT.mp3 [--segundos 90]

Nota: a biblioteca está em Opus ~24 kbit/s; os originais (MP3 do serviço) estão no
repositório privado drivingai-voz-originais e dariam um clone com mais qualidade.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import tempfile
from collections import defaultdict
from itertools import zip_longest
from pathlib import Path

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalogo import carregar_fonte  # noqa: E402

RAIZ = Path(__file__).resolve().parents[2]
PASTA_VOZ = RAIZ / "agent" / "voice"
PAUSA_S = 0.35


def escolher(lingua: str, segundos: float) -> list[tuple[str, str, float]]:
    fixas = carregar_fonte(lingua).get("fixas", {})
    man = json.loads((PASTA_VOZ / lingua / "manifest.json").read_text(encoding="utf-8"))["frases"]
    por_familia: dict[str, list] = defaultdict(list)
    for i in sorted(fixas):
        e = man.get(i)
        texto = fixas[i]
        if not e or not texto.rstrip().endswith((".", "!", "?")) or e.get("duracao_s", 0) < 1.2:
            continue
        por_familia[i.split(".")[0]].append((i, texto, e["duracao_s"]))
    # Alterna famílias: uma frase de cada vez, até ao tempo pedido.
    out, total = [], 0.0
    for grupo in zip_longest(*por_familia.values()):
        for x in grupo:
            if x is None:
                continue
            if total + x[2] > segundos:
                return out
            out.append(x)
            total += x[2] + PAUSA_S
    return out


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--lingua", required=True)
    p.add_argument("--saida", required=True)
    p.add_argument("--segundos", type=float, default=90.0)
    a = p.parse_args()
    lista = escolher(a.lingua, a.segundos)
    with tempfile.TemporaryDirectory() as tmp:
        sil = Path(tmp) / "pausa.wav"
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i",
                        f"anullsrc=r=24000:cl=mono", "-t", str(PAUSA_S), str(sil)], check=True)
        lst = Path(tmp) / "lista.txt"
        linhas = []
        for n, (i, _, _) in enumerate(lista):
            w = Path(tmp) / f"{n:03d}.wav"
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-i",
                            str(PASTA_VOZ / a.lingua / f"{i}.ogg"), "-ar", "24000", "-ac", "1", str(w)],
                           check=True)
            linhas += [f"file '{w}'", f"file '{sil}'"]
        lst.write_text("\n".join(linhas) + "\n")
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", str(lst),
                        "-c:a", "libmp3lame", "-b:a", "128k", a.saida], check=True)
    total = sum(d for _, _, d in lista) + PAUSA_S * len(lista)
    print(f"{a.lingua}: {len(lista)} frases, {total:.0f} s → {a.saida}")
    for i, t, _ in lista:
        print(f"  {i}: {t}")


if __name__ == "__main__":
    main()
