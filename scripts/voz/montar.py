"""Protótipo: monta uma mensagem do engenheiro juntando pedaços gravados.

É o que a app no PC vai fazer (em Rust): recebe uma lista de ids, junta os áudios com
pausas curtas e toca. Aqui serve para testes e para gerar os exemplos.

Uso:
  python3 scripts/voz/montar.py --lingua pt-PT corner.1 brake.current.100 brake.target.50
  python3 scripts/voz/montar.py --lingua pt-PT --exemplos   (gera agent/voice/exemplos/<lingua>/)
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

import yaml

RAIZ = Path(__file__).resolve().parents[2]
PASTA_VOZ = RAIZ / "agent" / "voice"
TAXA = 24000  # Hz, mono, s16le

# Pausa depois de cada pedaço, conforme a pontuação com que acaba.
PAUSA_MS = {",": 90, ":": 160, ".": 260, "!": 260, "?": 260}
PAUSA_SEM_PONTUACAO_MS = 40


def _manifesto(lingua: str) -> dict:
    return json.loads((PASTA_VOZ / lingua / "manifest.json").read_text(encoding="utf-8"))


def pausa_ms(texto: str) -> int:
    return PAUSA_MS.get(texto.rstrip()[-1:], PAUSA_SEM_PONTUACAO_MS)


def texto_da_mensagem(lingua: str, ids: list[str], manifesto: dict | None = None) -> str:
    """Texto escrito da mensagem montada (com maiúscula depois de ponto)."""
    m = (manifesto or _manifesto(lingua))["frases"]
    partes: list[str] = []
    for i in ids:
        t = m[i]["texto"]
        if not partes or partes[-1].endswith((".", "!", "?")):
            t = t[:1].upper() + t[1:]
        partes.append(t)
    return " ".join(partes)


def _pcm(ogg: Path) -> bytes:
    return subprocess.run(
        ["ffmpeg", "-nostdin", "-loglevel", "error", "-i", str(ogg), "-f", "s16le", "-ac", "1",
         "-ar", str(TAXA), "-"],
        check=True, capture_output=True,
    ).stdout


def montar(lingua: str, ids: list[str], destino: Path, manifesto: dict | None = None) -> float:
    """Junta os pedaços `ids` num ficheiro OGG/Opus. Devolve a duração (s)."""
    m = (manifesto or _manifesto(lingua))["frases"]
    em_falta = [i for i in ids if i not in m]
    if em_falta:
        raise KeyError(f"pedaços em falta em {lingua}: {', '.join(em_falta)}")
    pcm = bytearray()
    for n, i in enumerate(ids):
        pcm += _pcm(PASTA_VOZ / lingua / m[i]["ficheiro"])
        if n < len(ids) - 1:
            pcm += bytes(2 * TAXA * pausa_ms(m[i]["texto"]) // 1000)
    destino.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        ["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-f", "s16le", "-ar", str(TAXA),
         "-ac", "1", "-i", "-", "-c:a", "libopus", "-b:a", "24k", "-application", "voip",
         str(destino)],
        input=bytes(pcm), check=True,
    )
    return round(len(pcm) / 2 / TAXA, 2)


def exemplos(lingua: str) -> None:
    lista = yaml.safe_load((PASTA_VOZ / "exemplos" / f"{lingua}.yaml").read_text(encoding="utf-8"))
    man = _manifesto(lingua)
    pasta = PASTA_VOZ / "exemplos" / lingua
    linhas = [f"# Exemplos montados — {lingua}", "", "| Ficheiro | Frase | Duração |", "|---|---|---|"]
    for ex in lista:
        d = montar(lingua, ex["ids"], pasta / f"{ex['nome']}.ogg", man)
        linhas.append(f"| `{ex['nome']}.ogg` | {texto_da_mensagem(lingua, ex['ids'], man)} | {d} s |")
    (pasta / "LEIA-ME.md").write_text("\n".join(linhas) + "\n", encoding="utf-8")
    print(f"{len(lista)} exemplos em {pasta.relative_to(RAIZ)}")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--lingua", required=True)
    p.add_argument("--exemplos", action="store_true")
    p.add_argument("--saida", type=Path, default=Path("mensagem.ogg"))
    p.add_argument("ids", nargs="*")
    a = p.parse_args()
    if a.exemplos:
        exemplos(a.lingua)
    elif a.ids:
        d = montar(a.lingua, a.ids, a.saida)
        print(f"{texto_da_mensagem(a.lingua, a.ids)}  ({d} s) → {a.saida}")
    else:
        sys.exit("Indica ids ou --exemplos.")


if __name__ == "__main__":
    main()
