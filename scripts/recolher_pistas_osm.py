#!/usr/bin/env python3
"""Recolhe do OpenStreetMap os dados em bruto das pistas do F1 25 do passo 5.4 e junta tudo num zip.

Para correr no PC (a cloud não chega ao Overpass). Não precisa do repositório nem de instalar
nada: só Python 3. Corre-se assim, na pasta onde está este ficheiro:

    python3 recolher_pistas_osm.py

Resultado: `pistas-osm.zip` na mesma pasta, com um JSON por pista (todas as vias
`highway=raceway` e os circuitos `type=circuit` à volta da pista, com os nós) e um
`resumo.txt` com o que veio. Envia o zip ao Claude: lá escolhem-se as vias do traçado de GP
e gera-se o traçado com `python3 scripts/pistas_osm.py gerar <pista> --de <ficheiro>`.

Os dados do OpenStreetMap são © contribuidores do OpenStreetMap, sob a licença ODbL 1.0
(https://www.openstreetmap.org/copyright).

Um pedido de cada vez, com pausa entre pedidos e novas tentativas se o Overpass estiver
ocupado (regras de uso do servidor público).
"""

from __future__ import annotations

import datetime as dt
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import zipfile
from pathlib import Path

OVERPASS = "https://overpass-api.de/api/interpreter"
AGENTE = "LapsMate-pistas/1.0 (recolha manual, uma pista de cada vez)"
PAUSA_S = 5
TENTATIVAS = 6

# id da pista no F1 25 → nome e caixa à volta do circuito (sul, oeste, norte, este), em graus.
# As caixas são largas de propósito (o circuito tem de caber inteiro); vêm vias a mais, que
# depois se filtram. Coordenadas aproximadas, a confirmar pelo número de vias no resumo.
PISTAS: dict[int, tuple[str, tuple[float, float, float, float]]] = {
    5: ("Monaco", (43.725, 7.405, 43.745, 7.435)),
    10: ("Spa", (50.415, 5.945, 50.450, 5.995)),
    7: ("Silverstone", (52.055, -1.045, 52.090, -0.995)),
    11: ("Monza", (45.600, 9.265, 45.635, 9.300)),
    6: ("Montreal", (45.490, -73.535, 45.515, -73.515)),
    12: ("Singapore", (1.280, 103.850, 1.300, 103.870)),
    9: ("Hungaroring", (47.570, 19.235, 47.590, 19.260)),
    # As restantes pistas do F1 25 (21/12): caixas de ±0,03° de latitude e ±0,04° de longitude à
    # volta do centro aproximado de cada circuito.
    0: ("Melbourne", (-37.880, 144.928, -37.820, 145.008)),
    2: ("Shanghai", (31.309, 121.180, 31.369, 121.260)),
    3: ("Sakhir", (26.002, 50.471, 26.062, 50.551)),
    4: ("Catalunya", (41.540, 2.221, 41.600, 2.301)),
    13: ("Suzuka", (34.813, 136.501, 34.873, 136.581)),
    14: ("Abu Dhabi", (24.437, 54.563, 24.497, 54.643)),
    15: ("Texas", (30.103, -97.681, 30.163, -97.601)),
    16: ("Brazil", (-23.734, -46.740, -23.674, -46.660)),
    17: ("Austria", (47.190, 14.725, 47.250, 14.805)),
    19: ("Mexico", (19.374, -99.131, 19.434, -99.051)),
    20: ("Baku", (40.343, 49.813, 40.403, 49.893)),
    26: ("Zandvoort", (52.359, 4.501, 52.419, 4.581)),
    27: ("Imola", (44.314, 11.677, 44.374, 11.757)),
    29: ("Jeddah", (21.602, 39.064, 21.662, 39.144)),
    30: ("Miami", (25.928, -80.279, 25.988, -80.199)),
    31: ("Las Vegas", (36.085, -115.213, 36.145, -115.133)),
    32: ("Losail", (25.460, 51.414, 25.520, 51.494)),
    42: ("Madrid", (40.435, -3.655, 40.495, -3.575)),
}


def consulta(caixa: tuple[float, float, float, float]) -> str:
    s, w, n, e = caixa
    b = f"({s},{w},{n},{e})"
    return (
        "[out:json][timeout:120];"
        f'(way["highway"="raceway"]{b};'
        f'relation["type"="circuit"]{b};'
        f'relation["type"="route"]["sport"="motor"]{b};);'
        "(._;way(r););"
        "out body;>;out body qt;"
    )


def pedir(q: str) -> dict:
    corpo = urllib.parse.urlencode({"data": q}).encode()
    espera = 15
    for tentativa in range(1, TENTATIVAS + 1):
        req = urllib.request.Request(OVERPASS, data=corpo, headers={"User-Agent": AGENTE})
        try:
            with urllib.request.urlopen(req, timeout=180) as r:  # noqa: S310 (endereço fixo)
                return json.load(r)
        except urllib.error.HTTPError as err:
            if err.code not in (429, 502, 503, 504) or tentativa == TENTATIVAS:
                raise
            print(f"   o Overpass está ocupado ({err.code}); nova tentativa daqui a {espera} s…")
        except (urllib.error.URLError, TimeoutError) as err:
            if tentativa == TENTATIVAS:
                raise
            print(f"   sem resposta ({err}); nova tentativa daqui a {espera} s…")
        time.sleep(espera)
        espera *= 2
    raise RuntimeError("inalcançável")


def resumir(pid: int, nome: str, r: dict) -> list[str]:
    els = r.get("elements", [])
    vias = [e for e in els if e.get("type") == "way" and e.get("tags", {}).get("highway") == "raceway"]
    rels = [e for e in els if e.get("type") == "relation"]
    nos = sum(1 for e in els if e.get("type") == "node")
    linhas = [f"pista {pid} {nome}: {len(vias)} vias raceway, {len(rels)} relações, {nos} nós"]
    for e in rels:
        t = e.get("tags", {})
        linhas.append(f"  relation {e['id']} {t.get('name', '')!r} type={t.get('type', '')} membros={len(e.get('members', []))}")
    for e in vias:
        t = e.get("tags", {})
        linhas.append(f"  way {e['id']} {t.get('name', '')!r} sport={t.get('sport', '')} lanes={t.get('lanes', '')} nós={len(e.get('nodes', []))}")
    return linhas


def main() -> int:
    pasta = Path(__file__).resolve().parent
    destino = pasta / "pistas-osm.zip"
    resumo = [f"Recolhido em {dt.datetime.now().isoformat(timespec='seconds')} de {OVERPASS}",
              "© contribuidores do OpenStreetMap, ODbL 1.0", ""]
    falhas = 0
    with zipfile.ZipFile(destino, "w", compression=zipfile.ZIP_DEFLATED) as z:
        for i, (pid, (nome, caixa)) in enumerate(PISTAS.items()):
            if i:
                time.sleep(PAUSA_S)
            print(f"[{i + 1}/{len(PISTAS)}] {nome} (pista {pid})…")
            try:
                r = pedir(consulta(caixa))
            except Exception as err:  # noqa: BLE001 (segue para a pista seguinte e regista)
                falhas += 1
                print(f"   FALHOU: {err}")
                resumo.append(f"pista {pid} {nome}: FALHOU ({err})")
                continue
            z.writestr(f"pista-{pid}-{nome.lower()}.json", json.dumps(r, ensure_ascii=False))
            linhas = resumir(pid, nome, r)
            print("   " + linhas[0])
            resumo += linhas + [""]
        z.writestr("resumo.txt", "\n".join(resumo) + "\n")
    print(f"\nPronto: {destino}")
    if falhas:
        print(f"{falhas} pista(s) falharam: volta a correr mais tarde (o zip é refeito de raiz).")
    return 1 if falhas == len(PISTAS) else 0


if __name__ == "__main__":
    sys.exit(main())
