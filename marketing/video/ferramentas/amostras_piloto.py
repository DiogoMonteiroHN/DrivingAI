#!/usr/bin/env python3
"""Amostras da voz do piloto (Gemini 3.1 Flash TTS via MuAPI), para o Diogo escolher.

A chave vem SÓ da variável de ambiente MUAPI_API_KEY (nunca impressa nem gravada).
Pede primeiro o orçamento de cada amostra; se o total passar --max-custo, não gera nada.
Uso: amostras_piloto.py <pasta_saida> [--simular] [--max-custo 0.05]
"""
import json, os, sys, time, urllib.parse, urllib.request

API = "https://api.muapi.ai/api/v1"
MODELO = "gemini-3-1-flash-tts"
KEY = os.environ["MUAPI_API_KEY"]

VOZES = ["Fenrir", "Enceladus", "Puck"]
TEXTO = "Rádio, ouves-me? [pause] Entendido. [long pause] Esta foi boa."
SCENE = ("A sim racing driver at home, mid-lap, talking on team radio to his race engineer "
         "in European Portuguese from Portugal (Lisbon accent), not Brazilian Portuguese. "
         "Focused, slightly out of breath, short phrases.")


def call(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(API + path, data=data, method=method,
                                 headers={"x-api-key": KEY, "Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=120) as r:
        return json.loads(r.read())


def corpo(voz):
    return {
        "speakers": [{"speaker_id": "Speaker 1", "voice_name": voz, "accent": "Neutral",
                      "pace": "Natural"}],
        "dialogue_turns": [{"speaker_id": "Speaker 1", "text": TEXTO}],
        "scene": SCENE,
        "temperature": 1.0,
    }


def main():
    out = sys.argv[1]
    max_cost = float(sys.argv[sys.argv.index("--max-custo") + 1]) if "--max-custo" in sys.argv else 0.05
    os.makedirs(out, exist_ok=True)
    estimativas = {v: call("POST", f"/models/{MODELO}/estimate-cost", corpo(v))["cost"] for v in VOZES}
    total = sum(estimativas.values())
    print(f"orçamento: {estimativas} · total {total:.4f} $")
    if total > max_cost:
        sys.exit(f"total {total} $ > máximo {max_cost} $: nada gerado")
    if "--simular" in sys.argv:
        return
    antes = call("GET", "/account/balance")["balance"]
    for v in VOZES:
        rid = call("POST", f"/{MODELO}", corpo(v)).get("request_id")
        res = {}
        for _ in range(80):
            time.sleep(3)
            res = call("GET", f"/predictions/{urllib.parse.quote(str(rid))}/result")
            if res.get("status") in ("completed", "failed"):
                break
        url = (res.get("outputs") or [""])[0]
        p = urllib.parse.urlparse(url)
        if res.get("status") != "completed" or p.scheme != "https" or not (p.hostname or "").endswith(".muapi.ai"):
            print(f"{v}: falhou ({res.get('status')})")
            continue
        with urllib.request.urlopen(url, timeout=60) as a:
            open(os.path.join(out, f"piloto-{v.lower()}.mp3"), "wb").write(a.read(20 * 1024 * 1024))
        print(f"{v}: ok")
    depois = call("GET", "/account/balance")["balance"]
    with open(os.path.join(out, "custos.jsonl"), "a") as f:
        f.write(json.dumps({"modelo": MODELO, "vozes": VOZES, "texto": TEXTO,
                            "estimado": round(total, 5), "saldo_antes": antes,
                            "saldo_depois": depois, "gasto": round(antes - depois, 5)},
                           ensure_ascii=False) + "\n")
    print(f"gasto real: {antes - depois:.4f} $")


if __name__ == "__main__":
    main()
