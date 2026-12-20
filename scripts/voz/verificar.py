"""Verificação automática: transcreve cada pedaço (Whisper local) e compara com o texto.

Não avalia o sotaque (isso é ao ouvido); apanha palavras trocadas, cortes mal feitos
nos lotes e pedaços vazios. Os números são verificados à parte, palavra a palavra: uma
frase longa pode ter boa semelhança geral com o número trocado ("placa dos cem" ouvido
como "placa do som").

Uso:  pip install faster-whisper
      python3 scripts/voz/verificar.py --lingua pt-PT [--ids corner.*] [--modelo large-v3]
      (o modelo "small" dá falsos alarmes em pedaços com menos de 1 s; usar large-v3.)
Escreve agent/voice/<lingua>/verificacao.json com os pedaços suspeitos.
Os pedaços em "aprovados_ao_ouvido" (ouvidos e aprovados pelo Diogo) mantêm-se sempre e
não voltam a "suspeitos" enquanto o áudio for o mesmo que foi ouvido (mesmo request_id).
"""

from __future__ import annotations

import argparse
import difflib
import json
import re
import subprocess
import sys
import unicodedata
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalogo import locale  # noqa: E402
from numeros import feminino, por_extenso  # noqa: E402

RAIZ = Path(__file__).resolve().parents[2]
PASTA_VOZ = RAIZ / "agent" / "voice"
LIMIAR = 0.75
SEPARADORES = {"virgula", "virgulas", "coma", "comas", "point"}


def normalizar(t: str, lingua: str) -> str:
    # Whisper escreve números em algarismos: passa-os a extenso para comparar
    # ("200m" → "200 m" → "duzentos m").
    if lingua == "en-GB":
        t = re.sub(r"\b(\d)\.(\d{2})\b", r"\1\2", t)  # Whisper escreve 305 como "3.05"
    t = re.sub(r"(\d)([^\W\d_])", r"\1 \2", t)
    t = re.sub(r"([^\W\d_])(\d)", r"\1 \2", t)  # "P2" → "P 2"
    t = re.sub(r"\d+", lambda m: por_extenso(int(m.group()), lingua) if int(m.group()) < 1000
               else m.group(), t)
    t = unicodedata.normalize("NFKD", t.lower())
    t = "".join(c for c in t if not unicodedata.combining(c))
    t = re.sub(r"[^a-z0-9 ]+", " ", t.replace("-", " "))
    # O Whisper escreve a vírgula/ponto decimal como sinal ("doce coma" → "12,"): as
    # palavras de separação não contam para a semelhança (os números verificam-se à parte).
    return " ".join(w for w in t.split() if w not in SEPARADORES)


def palavras_numero(lingua: str) -> dict[str, str]:
    """Palavras que formam números (0–999) nesta língua → forma canónica (masculino)."""
    ligacao = {"e", "y", "and"}
    mapa: dict[str, str] = {}
    for n in range(1000):
        m = normalizar(por_extenso(n, lingua), lingua).split()
        f = normalizar(feminino(por_extenso(n, lingua), lingua), lingua).split()
        for a, b in zip(m, f):
            if a not in ligacao:
                mapa[a] = a
                mapa[b] = a
    # Grafias equivalentes (ex.: pt-BR aceita "catorze" e "quatorze").
    for a, b in (("quatorze", "catorze"), ("un", "uno"), ("veintiun", "veintiuno")):
        if a in mapa or b in mapa:
            mapa[a] = mapa[b] = mapa.get(a) or mapa[b]
    return mapa


def numeros_em_falta(texto: str, ouvido: str, lingua: str, mapa: dict[str, str]) -> list[str]:
    """Palavras de número do texto que o Whisper não ouviu (contando repetições)."""
    def contar(t: str) -> Counter:
        return Counter(mapa[w] for w in normalizar(t, lingua).split() if w in mapa)

    return sorted((contar(texto) - contar(ouvido)).elements())


def _audio16k(f: Path):
    import numpy as np

    pcm = subprocess.run(
        ["ffmpeg", "-nostdin", "-loglevel", "error", "-i", str(f), "-f", "s16le", "-ac", "1",
         "-ar", "16000", "-"],
        check=True, capture_output=True,
    ).stdout
    return np.frombuffer(pcm, dtype=np.int16).astype(np.float32) / 32768.0


def aprovado_ao_ouvido(i: str, entrada: dict, aprovados: dict) -> bool:
    """O pedaço foi ouvido e aprovado, e o áudio ainda é a gravação que foi ouvida."""
    ap = aprovados.get(i)
    rid = ap.get("request_id") if ap else None
    return bool(rid) and rid == entrada.get("request_id")


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--lingua", required=True)
    p.add_argument("--ids", default="")
    p.add_argument("--modelo", default="large-v3")
    a = p.parse_args()
    lingua_whisper = locale(a.lingua)["whisper"]  # antes do modelo: língua em falta dá erro já
    from faster_whisper import WhisperModel

    man = json.loads((PASTA_VOZ / a.lingua / "manifest.json").read_text(encoding="utf-8"))
    filtros = [x.strip() for x in a.ids.split(",") if x.strip()]
    modelo = WhisperModel(a.modelo, device="cpu", compute_type="int8")
    mapa = palavras_numero(a.lingua)
    fich = PASTA_VOZ / a.lingua / "verificacao.json"
    anterior = json.loads(fich.read_text(encoding="utf-8")) if fich.exists() else {}
    aprovados = anterior.get("aprovados_ao_ouvido", {})
    suspeitos, total = {}, 0
    for i, e in sorted(man["frases"].items()):
        if filtros and not any(i == f or (f.endswith("*") and i.startswith(f[:-1]))
                               for f in filtros):
            continue
        total += 1
        segs, _ = modelo.transcribe(
            _audio16k(PASTA_VOZ / a.lingua / e["ficheiro"]), language=lingua_whisper,
            beam_size=5, vad_filter=False, condition_on_previous_text=False,
        )
        ouvido = " ".join(s.text for s in segs).strip()
        r = difflib.SequenceMatcher(None, normalizar(e["texto"], a.lingua),
                                    normalizar(ouvido, a.lingua)).ratio()
        faltam = numeros_em_falta(e["texto"], ouvido, a.lingua, mapa)
        if (r < LIMIAR or faltam) and aprovado_ao_ouvido(i, e, aprovados):
            print(f"✓ {i}: marcado pelo Whisper, mas aprovado ao ouvido", flush=True)
        elif r < LIMIAR or faltam:
            suspeitos[i] = {"texto": e["texto"], "ouvido": ouvido, "semelhanca": round(r, 2)}
            if faltam:
                suspeitos[i]["numeros_em_falta"] = faltam
            print(f"⚠ {i}: {e['texto']!r} → {ouvido!r} ({r:.2f}) {faltam or ''}", flush=True)
    resultado = {"modelo_whisper": a.modelo, "verificados": total, "suspeitos": suspeitos}
    if filtros and anterior:
        # Verificação parcial: atualiza só os ids verificados agora, mantém o resto.
        verificados_agora = {i for i in man["frases"]
                             if any(i == f or (f.endswith("*") and i.startswith(f[:-1]))
                                    for f in filtros)}
        juntos = {i: v for i, v in anterior.get("suspeitos", {}).items()
                  if i not in verificados_agora}
        juntos.update(suspeitos)
        resultado = {**anterior, "suspeitos": dict(sorted(juntos.items())),
                     "ultima_parcial": {"ids": a.ids, "verificados": total,
                                        "modelo_whisper": a.modelo}}
    if aprovados:
        # Nunca perder o que o Diogo aprovou ao ouvido, nem numa verificação completa.
        resultado["aprovados_ao_ouvido"] = aprovados
    fich.write_text(json.dumps(resultado, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"{a.lingua}: {total} verificados, {len(suspeitos)} suspeitos")


if __name__ == "__main__":
    main()
