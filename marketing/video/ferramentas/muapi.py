#!/usr/bin/env python3
"""Cliente mínimo do MuAPI: estima o custo, submete, espera e descarrega.

A chave vem SEMPRE da variável de ambiente MUAPI_API_KEY (nunca em ficheiros).
Uso: muapi.py <modelo> <pedido.json> <pasta_saida> <nome> [--max-custo 1.0]
Acrescenta uma linha a custos.jsonl com o custo estimado e o saldo antes/depois.
"""
import json, os, sys, time, urllib.request

API = "https://api.muapi.ai/api/v1"
KEY = os.environ["MUAPI_API_KEY"]


def call(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(API + path, data=data, method=method,
                                 headers={"x-api-key": KEY, "Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=120) as r:
        return json.loads(r.read())


def balance():
    return call("GET", "/account/balance")["balance"]


def main():
    model, req_file, out_dir, name = sys.argv[1:5]
    max_cost = float(sys.argv[sys.argv.index("--max-custo") + 1]) if "--max-custo" in sys.argv else 1.0
    body = json.load(open(req_file))
    est = call("POST", f"/models/{model}/estimate-cost", body)["cost"]
    if est > max_cost:
        sys.exit(f"custo estimado {est} $ > máximo {max_cost} $: não submetido")
    before = balance()
    sub = call("POST", f"/{model}", body)
    rid = sub.get("request_id") or sub.get("id")
    print(f"{name}: submetido {rid} (estimado {est} $)", flush=True)
    for _ in range(240):
        time.sleep(5)
        res = call("GET", f"/predictions/{rid}/result")
        st = res.get("status")
        if st in ("completed", "succeeded", "success"):
            break
        if st in ("failed", "error"):
            print(json.dumps(res)[:800]); sys.exit(1)
    else:
        sys.exit("tempo esgotado")
    outs = res.get("outputs") or [res.get("output")]
    os.makedirs(out_dir, exist_ok=True)
    files = []
    for i, url in enumerate(o for o in outs if o):
        ext = os.path.splitext(url.split("?")[0])[1] or ".bin"
        path = os.path.join(out_dir, f"{name}{'' if i == 0 else '-' + str(i)}{ext}")
        urllib.request.urlretrieve(url, path)
        files.append(path)
    after = balance()
    rec = {"nome": name, "modelo": model, "id": rid, "estimado": est,
           "saldo_antes": round(before, 4), "saldo_depois": round(after, 4),
           "gasto_real": round(before - after, 4), "url": outs[0], "ficheiros": files}
    with open(os.path.join(out_dir, "custos.jsonl"), "a") as f:
        f.write(json.dumps(rec, ensure_ascii=False) + "\n")
    print(json.dumps(rec, ensure_ascii=False))


if __name__ == "__main__":
    main()
