#!/usr/bin/env python3
"""Falas do vídeo de lançamento (Gemini 3.1 Flash TTS via MuAPI), uma faixa por frase.

Engenheiro = Charon (mesmos parâmetros de agent/voice/locales.yaml, branch passo/voz-biblioteca).
Piloto = Fenrir (escolhida pelo Diogo, 19/12).
A chave vem SÓ da variável de ambiente MUAPI_API_KEY (nunca impressa nem gravada).
Pede o orçamento de todas as frases antes de gerar; se passar --max-custo, não gera nada.
Uso: vozes_video.py <lingua: pt-PT|es-ES|en-GB> <pasta_saida> [--simular] [--max-custo 0.05]
"""
import json, os, sys, time, urllib.parse, urllib.request

API = "https://api.muapi.ai/api/v1"
MODELO = "gemini-3-1-flash-tts"
KEY = os.environ["MUAPI_API_KEY"]

# Texto para a voz: números por extenso (glossário docs/localizacao/glossario-corrida.md).
FALAS = {
    "pt-PT": [
        ("01-piloto", "P", "Rádio, ouves-me?"),
        ("02-eng", "E", "Alto e bom som. Estou contigo."),
        ("03-eng", "E", "Curva um. Trava na placa dos cem."),
        ("04-piloto", "P", "Entendido."),
        ("05-eng", "E", "Boa saída. Mantém assim."),
        ("06-piloto", "P", "Esta foi boa."),
        ("07-eng", "E", "LapsMate. O teu engenheiro de corrida, por voz. Junta-te à lista de espera."),
    ],
    "es-ES": [
        ("01-piloto", "P", "Radio, ¿me oyes?"),
        ("02-eng", "E", "Alto y claro. Estoy contigo."),
        ("03-eng", "E", "Curva uno. Frena en el cartel de cien."),
        ("04-piloto", "P", "Entendido."),
        ("05-eng", "E", "Buena salida. Sigue así."),
        ("06-piloto", "P", "Esa ha sido buena."),
        ("07-eng", "E", "LapsMate. Tu ingeniero de carrera, por voz. Únete a la lista de espera."),
    ],
    "en-GB": [
        ("01-piloto", "P", "Radio check. Do you copy?"),
        ("02-eng", "E", "Loud and clear. I'm with you."),
        ("03-eng", "E", "Turn one. Brake at the hundred board."),
        ("04-piloto", "P", "Copy."),
        ("05-eng", "E", "Good exit. Keep it up."),
        ("06-piloto", "P", "That was a good one."),
        ("07-eng", "E", "LapsMate. Your race engineer, by voice. Join the waitlist."),
    ],
}

SOTAQUE = {
    "pt-PT": "European Portuguese from Portugal (Lisbon accent), not Brazilian Portuguese",
    "es-ES": "Castilian Spanish from Spain (Madrid accent), not Latin American Spanish",
    "en-GB": "British English",
}

# Engenheiro: igual a agent/voice/locales.yaml (pt-PT/es-ES: accent Neutral; en-GB: British (RP)).
def voz(lingua, quem):
    if quem == "E":
        return {"voice_name": "Charon", "accent": "British (RP)" if lingua == "en-GB" else "Neutral",
                "style": "Newscaster", "pace": "Natural"}
    return {"voice_name": "Fenrir", "accent": "British (RP)" if lingua == "en-GB" else "Neutral",
            "pace": "Natural"}


def cena(lingua, quem):
    if quem == "E":
        return (f"Formula 1 team radio, calm race engineer speaking to the driver in {SOTAQUE[lingua]}.")
    return (f"A sim racing driver at home, mid-lap, talking on team radio to his race engineer in "
            f"{SOTAQUE[lingua]}. Focused, slightly out of breath, short phrases.")


def call(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(API + path, data=data, method=method,
                                 headers={"x-api-key": KEY, "Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=120) as r:
        return json.loads(r.read())


def corpo(lingua, quem, texto):
    return {"speakers": [{"speaker_id": "Speaker 1", **voz(lingua, quem)}],
            "dialogue_turns": [{"speaker_id": "Speaker 1", "text": texto}],
            "scene": cena(lingua, quem), "temperature": 1.0}


def main():
    lingua, out = sys.argv[1], sys.argv[2]
    max_cost = float(sys.argv[sys.argv.index("--max-custo") + 1]) if "--max-custo" in sys.argv else 0.05
    falas = FALAS[lingua]
    est = {n: call("POST", f"/models/{MODELO}/estimate-cost", corpo(lingua, q, t))["cost"] for n, q, t in falas}
    total = sum(est.values())
    print(f"{lingua}: {len(falas)} frases, orçamento {total:.4f} $")
    if total > max_cost:
        sys.exit(f"total {total} $ > máximo {max_cost} $: nada gerado")
    if "--simular" in sys.argv:
        return
    os.makedirs(out, exist_ok=True)
    antes = call("GET", "/account/balance")["balance"]
    for n, q, t in falas:
        rid = call("POST", f"/{MODELO}", corpo(lingua, q, t)).get("request_id")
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
        f.write(json.dumps({"modelo": MODELO, "lingua": lingua, "frases": [t for _, _, t in falas],
                            "estimado": round(total, 5), "saldo_antes": antes, "saldo_depois": depois,
                            "gasto": round(antes - depois, 5)}, ensure_ascii=False) + "\n")
    print(f"gasto: {antes - depois:.4f} $")


if __name__ == "__main__":
    main()
