#!/usr/bin/env python3
"""Falas do teaser 2027 (Gemini 3.1 Flash TTS via MuAPI), uma faixa por frase, em PT-PT.

Engenheiro = Charon, piloto = Fenrir (as mesmas vozes do vídeo de lançamento).
A chave vem SÓ da variável de ambiente MUAPI_API_KEY (nunca impressa nem gravada).
Pede o orçamento de todas as frases antes de gerar; acima de --max-custo não gera nada.
Uso: vozes_teaser.py <pasta_saida> [--simular] [--max-custo 0.05] [--so 08-eng,09-eng]
"""
import json, os, sys, time, urllib.parse, urllib.request

API = "https://api.muapi.ai/api/v1"
MODELO = "gemini-3-1-flash-tts"
KEY = os.environ["MUAPI_API_KEY"]

# Fragmentos de rádio: sem números de desempenho inventados; números por extenso.
FALAS = [
    ("01-eng", "E", "Rádio. Ouves-me?"),
    ("02-piloto", "P", "Alto e bom som."),
    ("03-eng", "E", "Pneus a entrar na janela."),
    ("04-piloto", "P", "O carro está a pedir mais."),
    ("05-eng", "E", "Calma. Trava na placa dos cem."),
    ("06-piloto", "P", "Entendido."),
    ("07-eng", "E", "Setor dois. Verde."),
    ("08-eng", "E", "Prepara-te."),
    ("09-eng", "E", "Dois mil e vinte e sete."),
]

SOTAQUE = "European Portuguese from Portugal (Lisbon accent), not Brazilian Portuguese"


def voz(quem):
    if quem == "E":
        return {"voice_name": "Charon", "accent": "Neutral", "style": "Newscaster", "pace": "Natural"}
    return {"voice_name": "Fenrir", "accent": "Neutral", "pace": "Natural"}


def cena(quem, nome):
    if nome in ("08-eng", "09-eng"):
        return (f"A calm race engineer speaking slowly in a low, deep, clearly articulated voice, close to "
                f"the microphone, building suspense for a teaser; not whispering, every word clear, in {SOTAQUE}.")
    if quem == "E":
        return f"Team radio during a race, calm and focused race engineer talking to the driver in {SOTAQUE}."
    return (f"A racing driver mid-lap on team radio, focused, slightly out of breath, short phrases, "
            f"in {SOTAQUE}.")


def call(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(API + path, data=data, method=method,
                                 headers={"x-api-key": KEY, "Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=120) as r:
        return json.loads(r.read())


def corpo(quem, nome, texto):
    return {"speakers": [{"speaker_id": "Speaker 1", **voz(quem)}],
            "dialogue_turns": [{"speaker_id": "Speaker 1", "text": texto}],
            "scene": cena(quem, nome), "temperature": 1.0}


def main():
    out = sys.argv[1]
    global FALAS
    if "--so" in sys.argv:  # regerar só algumas frases: --so 08-eng,09-eng
        so = sys.argv[sys.argv.index("--so") + 1].split(",")
        FALAS = [f for f in FALAS if f[0] in so]
    max_cost = float(sys.argv[sys.argv.index("--max-custo") + 1]) if "--max-custo" in sys.argv else 0.05
    total = sum(call("POST", f"/models/{MODELO}/estimate-cost", corpo(q, n, t))["cost"] for n, q, t in FALAS)
    print(f"{len(FALAS)} frases, orçamento {total:.4f} $")
    if total > max_cost:
        sys.exit(f"total {total} $ > máximo {max_cost} $: nada gerado")
    if "--simular" in sys.argv:
        return
    os.makedirs(out, exist_ok=True)
    antes = call("GET", "/account/balance")["balance"]
    for n, q, t in FALAS:
        rid = call("POST", f"/{MODELO}", corpo(q, n, t)).get("request_id")
        res = {}
        for _ in range(80):
            time.sleep(3)
            res = call("GET", f"/predictions/{urllib.parse.quote(str(rid))}/result")
            if res.get("status") in ("completed", "failed"):
                break
        url = (res.get("outputs") or [""])[0]
        p = urllib.parse.urlparse(url)
        if res.get("status") != "completed" or p.scheme != "https" or not (p.hostname or "").endswith(".muapi.ai"):
            print(f"{n}: falhou ({res.get('status')})")
            continue
        with urllib.request.urlopen(url, timeout=60) as a:
            open(os.path.join(out, f"{n}.mp3"), "wb").write(a.read(20 * 1024 * 1024))
        print(f"{n}: ok")
    depois = call("GET", "/account/balance")["balance"]
    with open(os.path.join(out, "custos.jsonl"), "a") as f:
        f.write(json.dumps({"modelo": MODELO, "frases": [t for _, _, t in FALAS], "estimado": round(total, 5),
                            "saldo_antes": antes, "saldo_depois": depois, "gasto": round(antes - depois, 5)},
                           ensure_ascii=False) + "\n")
    print(f"gasto (saldo; pode incluir o vídeo a gerar em paralelo): {antes - depois:.4f} $")


if __name__ == "__main__":
    main()
