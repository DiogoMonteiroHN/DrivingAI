"""Gera a biblioteca de voz do engenheiro (Gemini 3.1 Flash TTS via MuAPI).

Lê agent/voice/catalog/<lingua>.yaml, gera o áudio de cada pedaço que ainda não exista
(ou cujo texto/voz mudou), converte para Opus/OGG mono 24 kHz ~24 kbit/s e atualiza
agent/voice/<lingua>/manifest.json.

Uso:
  MUAPI_API_KEY=... python3 scripts/voz/gerar_biblioteca.py --lingua pt-PT
  ... --exemplos                 só os pedaços usados nos exemplos (agent/voice/exemplos/)
  ... --ids corner.1,brake.*     só estes ids (aceita '*' no fim)
  ... --simular                  não gera nada, só conta pedaços, caracteres e custo estimado
  ... --limite-usd 5             pára se o custo desta execução passar este valor
  ... --lote 1                   um pedido por pedaço (por defeito junta até 12 por pedido)

Lotes: cada pedido à API demora ~60 s, por isso juntamos vários pedaços num só texto,
separados por "[long pause]", e cortamos o áudio pelos silêncios (~1,6 s). Se o número
de cortes não bater certo, o lote é repetido e, se falhar outra vez, os pedaços são
pedidos um a um.

Segurança: a chave vem só da variável de ambiente MUAPI_API_KEY e nunca é impressa nem
gravada. Só se descarrega áudio de URLs https em *.muapi.ai.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

import yaml

RAIZ = Path(__file__).resolve().parents[2]
PASTA_VOZ = RAIZ / "agent" / "voice"
PASTA_BRUTO = PASTA_VOZ / ".bruto"  # MP3 originais (fora do git, ver .gitignore)
API = "https://api.muapi.ai/api/v1"
MODELO = "gemini-3-1-flash-tts"
TEMPERATURA = 1.0
MAX_PARALELO = 4
TENTATIVAS = 5
ESPERA_MAX_S = 240
CUSTO_POR_CARACTER_USD = 0.009 / 270  # observado; só para --simular
LOTE = 12  # pedaços por pedido
LOTE_MAX_CARACTERES = 420
SEPARADOR = " [long pause] "
SILENCIO_CORTE_S = 0.8  # pausas internas das frases são mais curtas do que isto

# Conversão: corta o silêncio do início e do fim (deixa 30 ms), normaliza o volume e
# grava em Opus mono 24 kHz ~24 kbit/s.
FILTRO_AUDIO = (
    "silenceremove=start_periods=1:start_threshold=-50dB:start_silence=0.03,"
    "areverse,"
    "silenceremove=start_periods=1:start_threshold=-50dB:start_silence=0.03,"
    "areverse,"
    "loudnorm=I=-18:TP=-1.5:LRA=11"
)


def _chave() -> str:
    k = os.environ.get("MUAPI_API_KEY", "").strip()
    if not k:
        sys.exit("Falta a variável de ambiente MUAPI_API_KEY.")
    return k


def _pedido(url: str, corpo: dict | None, chave: str) -> dict:
    dados = json.dumps(corpo).encode() if corpo is not None else None
    req = urllib.request.Request(
        url,
        data=dados,
        method="POST" if corpo is not None else "GET",
        headers={"x-api-key": chave, "Content-Type": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.load(r)


def _url_segura(url: str) -> bool:
    p = urllib.parse.urlparse(url)
    return p.scheme == "https" and (p.hostname or "").endswith(".muapi.ai")


def hash_pedaco(texto: str, voz: dict, scene: str) -> str:
    base = json.dumps(
        {"modelo": MODELO, "voz": voz, "scene": scene, "temperatura": TEMPERATURA,
         "texto": texto},
        sort_keys=True,
        ensure_ascii=False,
    )
    return hashlib.sha256(base.encode()).hexdigest()[:16]


def gerar_mp3(texto: str, voz: dict, scene: str, chave: str) -> tuple[bytes, float, str]:
    """Pede o áudio à API e devolve (mp3, custo_usd, request_id). Repete em caso de erro."""
    corpo = {
        "speakers": [{"speaker_id": "Speaker 1", **voz}],
        "dialogue_turns": [{"speaker_id": "Speaker 1", "text": texto}],
        "scene": scene,
        "temperature": TEMPERATURA,
    }
    ultimo_erro = ""
    for tentativa in range(TENTATIVAS):
        if tentativa:
            time.sleep(min(2 ** tentativa, 30))
        try:
            r = _pedido(f"{API}/{MODELO}", corpo, chave)
            rid = str(r.get("request_id") or r.get("id") or "")
            if not rid:
                ultimo_erro = "resposta sem request_id"
                continue
            custo = float((r.get("cost") or {}).get("amount_usd") or 0.0)
            inicio = time.monotonic()
            estado = {}
            while time.monotonic() - inicio < ESPERA_MAX_S:
                time.sleep(1.5)
                estado = _pedido(f"{API}/predictions/{urllib.parse.quote(rid)}/result", None, chave)
                if estado.get("status") in ("completed", "failed"):
                    break
            if estado.get("status") != "completed":
                ultimo_erro = f"estado {estado.get('status')!r}"
                continue
            saidas = estado.get("outputs") or []
            if not saidas or not _url_segura(str(saidas[0])):
                ultimo_erro = "sem áudio válido na resposta"
                continue
            with urllib.request.urlopen(saidas[0], timeout=60) as a:
                mp3 = a.read(20 * 1024 * 1024)
            if len(mp3) < 500:
                ultimo_erro = "áudio demasiado pequeno"
                continue
            return mp3, custo, rid
        except urllib.error.HTTPError as e:
            ultimo_erro = f"HTTP {e.code}"
        except (urllib.error.URLError, TimeoutError, ValueError, OSError) as e:
            ultimo_erro = type(e).__name__
    raise RuntimeError(f"falhou depois de {TENTATIVAS} tentativas ({ultimo_erro})")


def converter(mp3: Path, ogg: Path) -> float:
    """MP3 → Opus/OGG mono 24 kHz ~24 kbit/s. Devolve a duração (s)."""
    ogg.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        ["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-i", str(mp3), "-af", FILTRO_AUDIO,
         "-ar", "24000", "-ac", "1", "-c:a", "libopus", "-b:a", "24k", "-application", "voip",
         str(ogg)],
        check=True,
    )
    return duracao(ogg)


def duracao(f: Path) -> float:
    r = subprocess.run(
        ["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of",
         "default=nw=1:nk=1", str(f)],
        check=True, capture_output=True, text=True,
    )
    return round(float(r.stdout.strip()), 3)


def cortar_lote(mp3: Path, n: int, destino_base: Path) -> list[Path] | None:
    """Corta o áudio de um lote em `n` pedaços pelos silêncios longos. None se não bater."""
    r = subprocess.run(
        ["ffmpeg", "-nostdin", "-hide_banner", "-i", str(mp3), "-af",
         f"silencedetect=n=-45dB:d={SILENCIO_CORTE_S}", "-f", "null", "-"],
        check=True, capture_output=True, text=True,
    )
    total = duracao(mp3)
    inicios = [float(x.split("silence_start: ")[1].split()[0])
               for x in r.stderr.splitlines() if "silence_start: " in x]
    fins = [float(x.split("silence_end: ")[1].split()[0])
            for x in r.stderr.splitlines() if "silence_end: " in x]
    # Pausas no meio (ignora silêncio no início e no fim do ficheiro).
    pausas = [(a, b) for a, b in zip(inicios, fins + [total]) if a > 0.05 and b < total - 0.05]
    if len(pausas) != n - 1:
        return None
    limites = [0.0] + [x for p in pausas for x in p] + [total]
    saidas = []
    for k in range(n):
        ini, fim = max(0.0, limites[2 * k] - 0.05), min(total, limites[2 * k + 1] + 0.05)
        if fim - ini < 0.2:
            return None
        out = destino_base.with_name(f"{destino_base.name}-{k}.wav")
        subprocess.run(
            ["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-i", str(mp3), "-ss", f"{ini:.3f}",
             "-to", f"{fim:.3f}", "-ac", "1", "-ar", "24000", str(out)],
            check=True,
        )
        saidas.append(out)
    return saidas


def lotes(itens: list, tamanho: int) -> list[list]:
    grupos, atual, chars = [], [], 0
    for it in itens:
        c = len(it[0]["texto"])
        if atual and (len(atual) >= tamanho or chars + c > LOTE_MAX_CARACTERES):
            grupos.append(atual)
            atual, chars = [], 0
        atual.append(it)
        chars += c
    if atual:
        grupos.append(atual)
    return grupos


def carregar_catalogo(lingua: str) -> dict:
    return yaml.safe_load((PASTA_VOZ / "catalog" / f"{lingua}.yaml").read_text(encoding="utf-8"))


def ids_dos_exemplos(lingua: str) -> set[str]:
    f = PASTA_VOZ / "exemplos" / f"{lingua}.yaml"
    if not f.exists():
        return set()
    return {i for ex in yaml.safe_load(f.read_text(encoding="utf-8")) for i in ex["ids"]}


def _escolhido(i: str, filtros: list[str]) -> bool:
    for f in filtros:
        if f.endswith("*") and i.startswith(f[:-1]):
            return True
        if i == f:
            return True
    return False


def processar(lingua: str, args) -> float:
    cat = carregar_catalogo(lingua)
    voz = dict(cat["voz"])
    scene = cat["scene"]
    pasta = PASTA_VOZ / lingua
    fich_manifesto = pasta / "manifest.json"
    manifesto = (
        json.loads(fich_manifesto.read_text(encoding="utf-8"))
        if fich_manifesto.exists()
        else {"lingua": lingua, "custo_total_usd": 0.0, "frases": {}}
    )
    manifesto.update({"modelo": MODELO, "voz": voz, "scene": scene, "temperatura": TEMPERATURA})

    frases = cat["frases"]
    if args.exemplos:
        usados = ids_dos_exemplos(lingua)
        frases = [f for f in frases if f["id"] in usados]
    if args.ids:
        filtros = [x.strip() for x in args.ids.split(",") if x.strip()]
        frases = [f for f in frases if _escolhido(f["id"], filtros)]

    a_fazer = []
    for f in frases:
        h = hash_pedaco(f["texto"], voz, scene)
        atual = manifesto["frases"].get(f["id"])
        if atual and atual.get("hash") == h and (pasta / atual["ficheiro"]).exists():
            continue
        a_fazer.append((f, h))

    caracteres = sum(len(f["texto"]) for f, _ in a_fazer)
    print(f"{lingua}: {len(frases)} pedaços escolhidos, {len(a_fazer)} por gerar, "
          f"{caracteres} caracteres (~{caracteres * CUSTO_POR_CARACTER_USD:.2f} $ estimados)")
    if args.simular or not a_fazer:
        return 0.0

    chave = _chave()
    trinco = threading.Lock()
    gasto = 0.0
    falhas = []

    def guardar():
        manifesto["frases"] = dict(sorted(manifesto["frases"].items()))
        pasta.mkdir(parents=True, exist_ok=True)
        tmp = fich_manifesto.with_suffix(".tmp")
        tmp.write_text(json.dumps(manifesto, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        tmp.replace(fich_manifesto)

    def bruto_de(h: str) -> Path | None:
        for ext in ("mp3", "wav"):
            b = PASTA_BRUTO / lingua / f"{h}.{ext}"
            if b.exists():
                return b
        return None

    def registar(f, h, bruto, custo, rid, modo):
        nonlocal gasto
        ficheiro = f"{f['id']}.ogg"
        dur = converter(bruto, pasta / ficheiro)
        with trinco:
            gasto += custo
            manifesto["custo_total_usd"] = round(manifesto.get("custo_total_usd", 0.0) + custo, 5)
            manifesto["frases"][f["id"]] = {
                "texto": f["texto"],
                "tipo": f["tipo"],
                "hash": h,
                "ficheiro": ficheiro,
                "duracao_s": dur,
                "modelo": MODELO,
                "voz": voz["voice_name"],
                "modo": modo,
                "data": dt.date.today().isoformat(),
                "custo_usd": round(custo, 5),
                "request_id": rid,
            }
            guardar()

    def um(f, h):
        bruto = bruto_de(h)
        custo, rid = 0.0, None
        if bruto is None:
            mp3, custo, rid = gerar_mp3(f["texto"], voz, scene, chave)
            bruto = PASTA_BRUTO / lingua / f"{h}.mp3"
            bruto.parent.mkdir(parents=True, exist_ok=True)
            bruto.write_bytes(mp3)
        registar(f, h, bruto, custo, rid, "individual")

    def lote(grupo):
        nonlocal gasto
        pendentes = [(f, h) for f, h in grupo if bruto_de(h) is None]
        for f, h in grupo:
            if bruto_de(h) is not None:
                registar(f, h, bruto_de(h), 0.0, None, "cache")
        if len(pendentes) == 1:
            um(*pendentes[0])
            return
        if pendentes:
            texto = SEPARADOR.join(f["texto"] for f, _ in pendentes)
            total_chars = sum(len(f["texto"]) for f, _ in pendentes)
            for _ in range(2):
                mp3, custo, rid = gerar_mp3(texto, voz, scene, chave)
                pasta_lote = PASTA_BRUTO / lingua / "lotes"
                pasta_lote.mkdir(parents=True, exist_ok=True)
                fich_lote = pasta_lote / f"{rid}.mp3"
                fich_lote.write_bytes(mp3)
                partes = cortar_lote(fich_lote, len(pendentes), pasta_lote / rid)
                if partes is None:
                    with trinco:
                        gasto += custo
                        manifesto["custo_total_usd"] = round(
                            manifesto.get("custo_total_usd", 0.0) + custo, 5)
                    continue
                for (f, h), parte in zip(pendentes, partes):
                    destino = PASTA_BRUTO / lingua / f"{h}.wav"
                    parte.replace(destino)
                    registar(f, h, destino, custo * len(f["texto"]) / total_chars, rid, "lote")
                return
            print(f"  lote não cortou bem; a pedir um a um: {[f['id'] for f, _ in pendentes]}",
                  flush=True)
            for f, h in pendentes:
                um(f, h)

    grupos = lotes(a_fazer, max(1, args.lote))
    with ThreadPoolExecutor(max_workers=max(1, min(MAX_PARALELO, args.paralelo))) as ex:
        futuros = {ex.submit(lote, g): [f["id"] for f, _ in g] for g in grupos}
        for n, fut in enumerate(as_completed(futuros), 1):
            try:
                fut.result()
            except Exception as e:  # noqa: BLE001 — regista e continua com os outros
                falhas.extend(futuros[fut])
                print(f"  ✗ {futuros[fut][0]}…: {e}", flush=True)
            if n % 5 == 0 or n == len(grupos):
                print(f"  {n}/{len(grupos)} pedidos, {gasto:.3f} $ nesta execução", flush=True)
            if args.limite_usd and gasto > args.limite_usd:
                print(f"Limite de {args.limite_usd} $ atingido; a parar.", flush=True)
                for outro in futuros:
                    outro.cancel()
                break
    guardar()
    if falhas:
        print(f"  {len(falhas)} falhas (volta a correr para repetir): {', '.join(falhas[:20])}")
    return gasto


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--lingua", action="append", help="pt-PT, pt-BR, es-ES, en-GB (repetível)")
    p.add_argument("--ids", help="ids separados por vírgulas; '*' no fim = prefixo")
    p.add_argument("--exemplos", action="store_true", help="só os pedaços usados nos exemplos")
    p.add_argument("--simular", action="store_true", help="só contar, sem gerar")
    p.add_argument("--limite-usd", type=float, default=0.0)
    p.add_argument("--paralelo", type=int, default=MAX_PARALELO)
    p.add_argument("--lote", type=int, default=LOTE, help="pedaços por pedido (1 = um a um)")
    args = p.parse_args()
    sys.stdout.reconfigure(line_buffering=True)
    linguas = args.lingua or sorted(x.stem for x in (PASTA_VOZ / "catalog").glob("*.yaml"))
    total = sum(processar(lg, args) for lg in linguas)
    print(f"Custo desta execução: {total:.4f} $")


if __name__ == "__main__":
    main()
