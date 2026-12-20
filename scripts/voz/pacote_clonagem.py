"""Pacote de áudio para clonar a voz do engenheiro noutro serviço (ex.: ElevenLabs).

Junta ~90 s de frases variadas da biblioteca gravada de uma língua (agent/voice/<lingua>/),
com pausas curtas, num só MP3. Só pedaços fixos (sem séries de números) que acabam em
ponto, "!" ou "?" e com pelo menos 1,2 s, alternando famílias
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

sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalogo import carregar_fonte, carregar_locales  # noqa: E402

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
        audio = PASTA_VOZ / lingua / e["ficheiro"]
        if not audio.is_file():
            sys.exit(f"falta o áudio de {i}: {audio}")
        por_familia[i.split(".")[0]].append((i, texto, e["duracao_s"], audio))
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
    linguas = [x["codigo"] for x in carregar_locales()["linguas"]]
    if a.lingua not in linguas:
        sys.exit(f"língua desconhecida: {a.lingua} (há: {', '.join(linguas)})")
    lista = escolher(a.lingua, a.segundos)
    if not lista:
        sys.exit("nenhuma frase serve para o pacote")
    saida = Path(a.saida).resolve()  # absoluto: nunca começa por "-" (não vira opção do ffmpeg)
    with tempfile.TemporaryDirectory() as tmp:
        # Nomes relativos dentro da pasta temporária: o concat não precisa de "-safe 0".
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i",
                        "anullsrc=r=24000:cl=mono", "-t", str(PAUSA_S), "pausa.wav"], check=True, cwd=tmp)
        linhas = []
        for n, (_, _, _, audio) in enumerate(lista):
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(audio), "-ar", "24000", "-ac", "1",
                            f"{n:03d}.wav"], check=True, cwd=tmp)
            linhas += [f"file '{n:03d}.wav'", "file 'pausa.wav'"]
        (Path(tmp) / "lista.txt").write_text("\n".join(linhas) + "\n")
        parcial = Path(tmp) / "pacote.mp3"
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-i", "lista.txt",
                        "-c:a", "libmp3lame", "-b:a", "128k", parcial.name], check=True, cwd=tmp)
        saida.write_bytes(parcial.read_bytes())  # só no fim: nunca fica um MP3 a meio
    total = sum(x[2] for x in lista) + PAUSA_S * len(lista)
    print(f"{a.lingua}: {len(lista)} frases, {total:.0f} s → {saida}")
    for i, t, _, _ in lista:
        print(f"  {i}: {t}")


if __name__ == "__main__":
    main()
