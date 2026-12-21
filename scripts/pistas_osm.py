#!/usr/bin/env python3
"""Prepara o traçado real das pistas a partir do OpenStreetMap (passo 5.4).

Os dados do OpenStreetMap são © contribuidores do OpenStreetMap, sob a licença ODbL 1.0
(https://www.openstreetmap.org/copyright). O resultado é uma base de dados derivada: fica
em `web/public/dados/pistas-osm.json`, público, sob a mesma licença (ver docs/legal/marcas-e-licencas.md, "Dados do OpenStreetMap").

O site nunca pede nada ao OpenStreetMap: este script corre à mão, uma vez por pista (ou
quando o traçado mudar), e o resultado vai para o repositório depois de revisto.

Uso:
  python3 scripts/pistas_osm.py estado                 # que pistas já têm traçado
  python3 scripts/pistas_osm.py procurar "Monza"       # candidatos no OSM (para escolher os ids)
  python3 scripts/pistas_osm.py gerar 11               # descarrega, junta, simplifica e grava
  python3 scripts/pistas_osm.py gerar 11 --de resposta.json   # a partir de uma resposta guardada

Para gerar, a pista tem de ter em PISTAS os ids do OSM (uma relação ou a lista de vias do
traçado de corrida), escolhidos por uma pessoa a olhar para o mapa: o script não adivinha
qual das vias com `highway=raceway` é a pista de Grande Prémio.

Regras (as mesmas de `tracadoValido` em web/src/lib/pista-real.ts): 10 a 2000 pontos, um só
contorno fechado, cabe num quadrado de 20 km; curvas só se o OSM as numerar (nós com nome
"Turn 3", "Curva 3", "Virage 3"…), de 1 a 60, sem números repetidos.
"""

from __future__ import annotations

import argparse
import datetime as dt
import itertools
import json
import math
import re
import sys
import urllib.parse
import urllib.request
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
FICHEIRO = RAIZ / "web" / "public" / "dados" / "pistas-osm.json"
# Cópia que vai dentro da app (ecrã ao vivo sem rede); um teste do agente confirma que é igual.
COPIA_APP = RAIZ / "agent" / "crates" / "live" / "assets" / "pistas-osm.json"
OVERPASS = "https://overpass-api.de/api/interpreter"
AGENTE = "LapsMate-pistas/1.0 (script manual, uma pista de cada vez)"

LICENCA = "ODbL-1.0"
ATRIBUICAO = "© contribuidores do OpenStreetMap"
FONTE = "https://www.openstreetmap.org/copyright"

# Pistas do F1 25 por ordem de prioridade: primeiro as que já têm voltas na base de dados de
# testes (supabase/tests). `osm`: None até alguém escolher os ids no mapa ("em preparação").
# Nomes e ids do jogo: web/src/lib/pistas.ts.
PISTAS: dict[int, dict] = {
    # 5: a relação "Circuit de Monaco" (148194) tem 11 vias que não ligam pelas pontas ao resto
    # do traçado (verificado a 21/12 com a recolha do PC do Diogo).
    # Circuito de rua: as ruas da relação continuam para lá do traçado e cruzam-se a meio das
    # vias, por isso junta-se por grafo (`juntar_grafo`) e confere-se o comprimento com o
    # oficial do GP (3337 m, ±1 %).
    # A saída das boxes ("Sortie des stands", via 1388331347) está na relação sem o papel
    # pit_lane e fecha um anel com o traçado: fica de fora (`excluir`).
    5: {"nome": "Monaco", "procurar": "Circuit de Monaco", "osm": {"tipo": "relation", "ids": [148194]},
        "juntar": "grafo", "excluir": [1388331347], "comprimento_m": 3337},
    # 10: relação "Circuit de Spa Francorchamps" (type=circuit), 21/12 (recolha no PC do Diogo).
    10: {"nome": "Spa", "procurar": "Spa-Francorchamps", "osm": {"tipo": "relation", "ids": [284560]}},
    # 7: as vias da relação "Silverstone Grand Prix" (51160), sem repetidas (a relação lista cada
    # via duas vezes) e sem o pit lane, 21/12.
    7: {"nome": "Silverstone", "procurar": "Silverstone", "osm": {"tipo": "way", "ids": [169800225, 169848882, 1588401720, 169800224, 169800222, 169618242, 169618240, 169618241, 169618245, 169609611, 169730588, 3571477, 169730585, 169730587, 169733768, 169730586, 430075118, 169733766, 169733769, 169733770, 169848880, 169848884, 169848881, 55224168, 55224167, 169854842, 169800226, 169800223]}},
    # 11: relação "Autodromo Nazionale di Monza" (type=circuit), 21/12.
    11: {"nome": "Monza", "procurar": "Monza", "osm": {"tipo": "relation", "ids": [284565]}},
    # 6: a via "Circuit Gilles-Villeneuve" (papel main_track na relação 284595), 21/12.
    6: {"nome": "Montreal", "procurar": "Gilles Villeneuve", "osm": {"tipo": "way", "ids": [136717490]}},
    # 12: relação "Marina Bay Street Circuit" (type=circuit), 21/12.
    12: {"nome": "Singapore", "procurar": "Marina Bay", "osm": {"tipo": "relation", "ids": [421263]}},
    # 9: as duas vias "Hungaroring" (highway=raceway, 2 faixas, wikidata Q171356), escolhidas a 21/12
    # pelo Diogo a partir de `procurar` (o pit lane "Bokszutca" e as pistas de karting ficam de fora).
    9: {"nome": "Hungaroring", "procurar": "Hungaroring", "osm": {"tipo": "way", "ids": [231328650, 1333262244]}},
    # Restantes pistas do F1 25 (21/12). comprimento_m: o oficial do GP, em metros, como o publica a
    # F1 (formula1.com, dito de memória: ⚠️ por confirmar numa fonte; esta rede não chega lá).
    # Sem osm: a recolher; `motivo` diz porque é que ainda não há traçado.
    0: {"nome": "Melbourne", "procurar": "Albert Park", "osm": None, "comprimento_m": 5278, "motivo": "a recolher do OpenStreetMap"},
    2: {"nome": "Shanghai", "procurar": "Shanghai International Circuit", "osm": {"tipo": "relation", "ids": [2094941]}, "comprimento_m": 5451},
    3: {"nome": "Sakhir (Bahrain)", "procurar": "Bahrain International Circuit", "osm": None, "comprimento_m": 5412, "motivo": "a recolher do OpenStreetMap"},
    4: {"nome": "Catalunya", "procurar": "Barcelona-Catalunya", "osm": None, "comprimento_m": 4657, "motivo": "a recolher do OpenStreetMap"},
    13: {"nome": "Suzuka", "procurar": "Suzuka", "osm": None, "comprimento_m": 5807, "motivo": "a recolher do OpenStreetMap"},
    14: {"nome": "Abu Dhabi", "procurar": "Yas Marina", "osm": None, "comprimento_m": 5281, "motivo": "a recolher do OpenStreetMap"},
    15: {"nome": "Texas", "procurar": "Circuit of the Americas", "osm": None, "comprimento_m": 5513, "motivo": "a recolher do OpenStreetMap"},
    16: {"nome": "Brazil", "procurar": "Interlagos", "osm": None, "comprimento_m": 4309, "motivo": "a recolher do OpenStreetMap"},
    17: {"nome": "Austria", "procurar": "Red Bull Ring", "osm": None, "comprimento_m": 4318, "motivo": "a recolher do OpenStreetMap"},
    19: {"nome": "Mexico", "procurar": "Hermanos Rodríguez", "osm": {"tipo": "relation", "ids": [16251935]}, "comprimento_m": 4304},
    20: {"nome": "Baku (Azerbaijan)", "procurar": "Baku City Circuit", "osm": None, "comprimento_m": 6003, "motivo": "a recolher do OpenStreetMap"},
    26: {"nome": "Zandvoort", "procurar": "Zandvoort", "osm": None, "comprimento_m": 4259, "motivo": "a recolher do OpenStreetMap"},
    27: {"nome": "Imola", "procurar": "Imola", "osm": None, "comprimento_m": 4909, "motivo": "a recolher do OpenStreetMap"},
    29: {"nome": "Jeddah", "procurar": "Jeddah Corniche", "osm": None, "comprimento_m": 6174, "motivo": "a recolher do OpenStreetMap"},
    30: {"nome": "Miami", "procurar": "Miami International Autodrome", "osm": None, "comprimento_m": 5412, "motivo": "a recolher do OpenStreetMap"},
    31: {"nome": "Las Vegas", "procurar": "Las Vegas Strip", "osm": None, "comprimento_m": 6201, "motivo": "a recolher do OpenStreetMap"},
    32: {"nome": "Losail", "procurar": "Lusail", "osm": None, "comprimento_m": 5419, "motivo": "a recolher do OpenStreetMap"},
    42: {"nome": "Madrid", "procurar": "Madring", "osm": None, "comprimento_m": 5474, "motivo": "a recolher do OpenStreetMap"},
    # Invertidas: o traçado da normal no sentido contrário (`com_inversas`), sem recolha.
    39: {"nome": "Silverstone (Reverse)", "inversa_de": 7, "osm": None},
    40: {"nome": "Austria (Reverse)", "inversa_de": 17, "osm": None},
    41: {"nome": "Zandvoort (Reverse)", "inversa_de": 26, "osm": None},
}

PONTOS_MIN, PONTOS_MAX = 10, 2000
EXTENSAO_MAX_M = 20_000.0
TOLERANCIA_M = 1.5
R_TERRA = 6_371_008.8
CURVA_NOME = re.compile(r"^(?:Turn|Curva|Virage|Kurve|Curve|T)\s*(\d{1,2})$", re.IGNORECASE)


class ErroPista(Exception):
    pass


# --- geometria -------------------------------------------------------------------------

def projetar(ll: list[tuple[float, float]], centro: tuple[float, float]) -> list[tuple[float, float]]:
    """Graus → metros num plano local (x leste, z sul), como `projetar` no site."""
    lon0, lat0 = centro
    k = math.pi / 180 * R_TERRA
    c = math.cos(math.radians(lat0))
    return [((lon - lon0) * k * c, -(lat - lat0) * k) for lon, lat in ll]


def _dist_segmento(p, a, b) -> float:
    ax, az = a
    bx, bz = b
    dx, dz = bx - ax, bz - az
    if dx == 0 and dz == 0:
        return math.hypot(p[0] - ax, p[1] - az)
    t = max(0.0, min(1.0, ((p[0] - ax) * dx + (p[1] - az) * dz) / (dx * dx + dz * dz)))
    return math.hypot(p[0] - (ax + t * dx), p[1] - (az + t * dz))


def simplificar(idx: list[int], m: list[tuple[float, float]], tol: float) -> list[int]:
    """Douglas–Peucker (iterativo) sobre os índices `idx`, com os pontos em metros."""
    if len(idx) < 3:
        return idx
    manter = {0, len(idx) - 1}
    pilha = [(0, len(idx) - 1)]
    while pilha:
        i, j = pilha.pop()
        pior, k = 0.0, -1
        for t in range(i + 1, j):
            d = _dist_segmento(m[idx[t]], m[idx[i]], m[idx[j]])
            if d > pior:
                pior, k = d, t
        if k >= 0 and pior > tol:
            manter.add(k)
            pilha += [(i, k), (k, j)]
    return [idx[t] for t in sorted(manter)]


# --- OSM -------------------------------------------------------------------------------

def juntar_vias(vias: list[list[int]]) -> list[int]:
    """Junta as vias (listas de ids de nós) num só contorno fechado. Erro se sobrarem vias,
    se o contorno não fechar ou se houver ramos (um nó de ponta usado por três vias)."""
    if not vias:
        raise ErroPista("sem vias")
    por_fazer = [list(v) for v in vias if len(v) >= 2]
    if len(por_fazer) != len(vias):
        raise ErroPista("via com menos de 2 nós")
    pontas: dict[int, int] = {}
    for v in por_fazer:
        for n in (v[0], v[-1]):
            pontas[n] = pontas.get(n, 0) + 1
    if any(c > 2 for c in pontas.values()):
        raise ErroPista("o traçado tem ramos (mais de duas vias no mesmo nó)")
    contorno = por_fazer.pop(0)
    while por_fazer:
        for i, v in enumerate(por_fazer):
            if v[0] == contorno[-1]:
                contorno += v[1:]
            elif v[-1] == contorno[-1]:
                contorno += v[::-1][1:]
            else:
                continue
            por_fazer.pop(i)
            break
        else:
            raise ErroPista(f"{len(por_fazer)} via(s) não ligam ao resto do traçado")
    if contorno[0] != contorno[-1]:
        raise ErroPista("o traçado não fecha (a última via não volta ao início)")
    return contorno[:-1]


PONTE_MAX_M = 30.0
COMPRIMENTO_TOL = 0.01


def _dist_m(a: tuple[float, float], b: tuple[float, float]) -> float:
    """Distância em metros entre dois pontos (lon, lat), no plano local à volta de `a`."""
    (x, z), = projetar([b], a)
    return math.hypot(x, z)


def juntar_grafo(vias: list[list[int]], lonlat: dict[int, tuple[float, float]], ponte_max_m: float = PONTE_MAX_M) -> list[int]:
    """Junta vias que não ligam pelas pontas (circuitos de rua): as ruas cruzam-se a meio das
    vias e continuam para lá do traçado. Faz um grafo com todos os troços das vias (os
    cruzamentos são os nós partilhados), liga as pontas soltas que estejam a menos de
    `ponte_max_m` uma da outra (falhas no desenho do OSM, das mais curtas para as mais
    compridas, cada ponta uma vez), tira as pontas soltas que sobram (ruas que continuam para
    fora do circuito) e exige que fique um só contorno fechado, sem ramos. Nunca escolhe entre
    dois caminhos possíveis: se sobrar um ramo, é erro (escolhem-se as vias à mão)."""
    if not vias:
        raise ErroPista("sem vias")
    viz: dict[int, set[int]] = {}
    for v in vias:
        if len(v) < 2:
            raise ErroPista("via com menos de 2 nós")
        for a, b in itertools.pairwise(v):
            if a != b:
                viz.setdefault(a, set()).add(b)
                viz.setdefault(b, set()).add(a)
    if any(n not in lonlat for n in viz):
        raise ErroPista("nós em falta na resposta")
    # Falhas pequenas entre pontas soltas. Duas pontas que já estão perto uma da outra no
    # grafo (até 3 troços: dois bocados de rua a sair do mesmo cruzamento) não são uma falha.
    soltas = [n for n, s in viz.items() if len(s) == 1]

    def perto_no_grafo(a: int, b: int, saltos: int = 3) -> bool:
        fronteira, vistos = {a}, {a}
        for _ in range(saltos):
            fronteira = {m for n in fronteira for m in viz[n]} - vistos
            if b in fronteira:
                return True
            vistos |= fronteira
        return False

    pares = sorted(
        (d, a, b)
        for i, a in enumerate(soltas)
        for b in soltas[i + 1 :]
        if (d := _dist_m(lonlat[a], lonlat[b])) <= ponte_max_m and not perto_no_grafo(a, b)
    )
    usadas: set[int] = set()
    for _, a, b in pares:
        if a not in usadas and b not in usadas:
            viz[a].add(b)
            viz[b].add(a)
            usadas |= {a, b}
    # Tira as pontas soltas até não haver nenhuma.
    folhas = [n for n, s in viz.items() if len(s) <= 1]
    while folhas:
        n = folhas.pop()
        if n not in viz:
            continue
        for m in viz.pop(n):
            viz[m].discard(n)
            if len(viz[m]) <= 1:
                folhas.append(m)
    if not viz:
        raise ErroPista("as vias não formam nenhum contorno fechado")
    if any(len(s) != 2 for s in viz.values()):
        raise ErroPista("o traçado tem ramos (há mais de um caminho possível): escolher as vias à mão")
    inicio = min(viz)
    contorno = [inicio]
    ant, atual = inicio, min(viz[inicio])
    while atual != inicio:
        contorno.append(atual)
        ant, atual = atual, next(m for m in viz[atual] if m != ant)
    if len(contorno) != len(viz):
        raise ErroPista("as vias formam mais de um contorno fechado")
    return contorno


def perimetro_m(ll: list[tuple[float, float]]) -> float:
    """Comprimento do contorno fechado, em metros."""
    centro = (sum(p[0] for p in ll) / len(ll), sum(p[1] for p in ll) / len(ll))
    m = projetar(ll, centro)
    return sum(math.hypot(m[i][0] - m[i - 1][0], m[i][1] - m[i - 1][1]) for i in range(len(m)))


def ler_resposta(resposta: dict, pista: int) -> dict:
    """Resposta do Overpass (`out body; >; out skel qt;` com os nós numerados por tags) →
    uma entrada do ficheiro, com o contorno simplificado."""
    cfg = PISTAS[pista]
    osm = cfg["osm"]
    if not osm:
        raise ErroPista(f"pista {pista} sem ids do OSM em PISTAS (em preparação)")
    elementos = resposta.get("elements", [])
    nos = {e["id"]: e for e in elementos if e.get("type") == "node"}
    vias = {e["id"]: e for e in elementos if e.get("type") == "way"}
    if osm["tipo"] == "relation":
        if len(osm["ids"]) != 1:
            raise ErroPista("uma pista = uma relação (osm.ids com um só id)")
        rel = next((e for e in elementos if e.get("type") == "relation" and e["id"] == osm["ids"][0]), None)
        if rel is None:
            raise ErroPista("a relação não veio na resposta")
        excluir = set(cfg.get("excluir", []))
        ids_vias = [m["ref"] for m in rel.get("members", [])
                    if m.get("type") == "way" and m.get("role", "") in ("", "forward", "backward") and m["ref"] not in excluir]
    else:
        ids_vias = list(osm["ids"])
    falta = [i for i in ids_vias if i not in vias]
    if falta:
        raise ErroPista(f"vias em falta na resposta: {falta[:5]}")
    listas = [vias[i]["nodes"] for i in ids_vias]
    if cfg.get("juntar") == "grafo":
        contorno = juntar_grafo(listas, {k: (v["lon"], v["lat"]) for k, v in nos.items() if "lon" in v and "lat" in v})
    else:
        contorno = juntar_vias(listas)
    if any(n not in nos for n in contorno):
        raise ErroPista("nós em falta na resposta")
    ll = [(nos[n]["lon"], nos[n]["lat"]) for n in contorno]
    oficial = cfg.get("comprimento_m")
    if oficial:
        comp = perimetro_m(ll)
        if abs(comp - oficial) > COMPRIMENTO_TOL * oficial:
            raise ErroPista(f"o contorno mede {comp:.0f} m e o oficial é {oficial} m (mais de 1 % de diferença)")
    centro = (sum(p[0] for p in ll) / len(ll), sum(p[1] for p in ll) / len(ll))
    m = projetar(ll, centro)
    # Fecha para simplificar (o primeiro ponto fica sempre) e tira o repetido no fim.
    idx = simplificar(list(range(len(ll))) + [0], m, TOLERANCIA_M)[:-1]
    tol = TOLERANCIA_M
    while len(idx) > PONTOS_MAX:
        tol *= 1.5
        idx = simplificar(list(range(len(ll))) + [0], m, tol)[:-1]
    lonlat = [[round(ll[i][0], 6), round(ll[i][1], 6)] for i in idx]
    curvas = []
    vistos = set()
    for n in dict.fromkeys(contorno):
        nome = nos[n].get("tags", {}).get("name", "").strip()
        mt = CURVA_NOME.match(nome)
        if mt:
            num = int(mt.group(1))
            if 1 <= num <= 60 and num not in vistos:
                vistos.add(num)
                curvas.append([num, round(nos[n]["lon"], 6), round(nos[n]["lat"], 6)])
    base = resposta.get("osm3s", {}).get("timestamp_osm_base", "")
    data = base[:10] if re.match(r"^\d{4}-\d{2}-\d{2}", base) else dt.date.today().isoformat()
    entrada = {
        "jogo": "f1-25",
        "pista": pista,
        "nome": cfg["nome"],
        "osm": {"tipo": osm["tipo"], "ids": list(osm["ids"])},
        "extraido_em": data,
        "lonlat": lonlat,
        "curvas": sorted(curvas),
    }
    validar(entrada)
    return entrada


def _mundo(lon, lat) -> bool:
    return all(isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v) for v in (lon, lat)) and abs(lon) <= 180 and abs(lat) <= 85


def validar(e: dict) -> None:
    """As mesmas regras de `tracadoValido` (web/src/lib/pista-real.ts)."""
    if not isinstance(e.get("jogo"), str) or not isinstance(e.get("nome"), str):
        raise ErroPista("jogo ou nome em falta")
    if not isinstance(e.get("pista"), int) or isinstance(e.get("pista"), bool):
        raise ErroPista("pista tem de ser um número inteiro")
    osm = e.get("osm") or {}
    ids = osm.get("ids")
    if osm.get("tipo") not in ("relation", "way") or not isinstance(ids, list) or not ids:
        raise ErroPista("osm.tipo/osm.ids inválidos")
    if not all(isinstance(i, int) and not isinstance(i, bool) and i > 0 for i in ids):
        raise ErroPista("osm.ids inválidos")
    ll = e.get("lonlat") or []
    if not PONTOS_MIN <= len(ll) <= PONTOS_MAX:
        raise ErroPista(f"{len(ll)} pontos (tem de ter {PONTOS_MIN} a {PONTOS_MAX})")
    if not all(isinstance(p, list) and len(p) == 2 and _mundo(*p) for p in ll):
        raise ErroPista("coordenadas fora do mundo")
    if not re.match(r"^\d{4}-\d{2}-\d{2}$", e.get("extraido_em", "")):
        raise ErroPista("data de extração inválida")
    centro = (sum(p[0] for p in ll) / len(ll), sum(p[1] for p in ll) / len(ll))
    m = projetar([tuple(p) for p in ll], centro)
    for eixo in (0, 1):
        v = [p[eixo] for p in m]
        if max(v) - min(v) > EXTENSAO_MAX_M:
            raise ErroPista("o traçado não cabe num quadrado de 20 km")
    cs = e.get("curvas")
    if not isinstance(cs, list) or len(cs) > 60:
        raise ErroPista("curvas inválidas")
    if not all(isinstance(c, list) and len(c) == 3 and isinstance(c[0], int) and not isinstance(c[0], bool) and 1 <= c[0] <= 60 and _mundo(c[1], c[2]) for c in cs):
        raise ErroPista("curvas inválidas")
    if len({c[0] for c in cs}) != len(cs):
        raise ErroPista("curvas com números repetidos")


def gravar(entrada: dict, ficheiro: Path = FICHEIRO) -> None:
    dados = ler_ficheiro(ficheiro)
    dados["pistas"] = sorted(
        [p for p in dados["pistas"] if not (p["jogo"] == entrada["jogo"] and p["pista"] == entrada["pista"])] + [entrada],
        key=lambda p: (p["jogo"], p["pista"]),
    )
    dados["pistas"] = com_inversas(dados["pistas"])
    feitas = {p["pista"] for p in dados["pistas"] if p["jogo"] == "f1-25"}
    dados["em_preparacao"] = [x for x in dados["em_preparacao"] if x["pista"] not in feitas]
    escrever(dados, ficheiro)


def escrever(dados: dict, ficheiro: Path = FICHEIRO) -> None:
    """Grava o ficheiro do site e, se for esse, a cópia da app (iguais byte a byte)."""
    texto = json.dumps(dados, ensure_ascii=False, separators=(",", ":")) + "\n"
    destinos = [ficheiro] + ([COPIA_APP] if ficheiro == FICHEIRO else [])
    for f in destinos:
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_bytes(texto.encode("utf-8"))  # sem \r\n no Windows: as cópias ficam iguais


def ler_ficheiro(ficheiro: Path = FICHEIRO) -> dict:
    if ficheiro.exists():
        d = json.loads(ficheiro.read_text(encoding="utf-8"))
    else:
        d = {"pistas": []}
    pistas = com_inversas(d.get("pistas", []))
    feitas = {p.get("pista") for p in pistas if p.get("jogo") == "f1-25"}
    # Só estas dizem "em preparação" no site (as outras não têm plano por agora), com o motivo
    # quando se sabe porque é que ainda não há traçado.
    em_prep = []
    for pid in sorted(PISTAS):
        if pid in feitas:
            continue
        x = {"jogo": "f1-25", "pista": pid}
        if PISTAS[pid].get("motivo"):
            x["motivo"] = PISTAS[pid]["motivo"]
        em_prep.append(x)
    return {
        "licenca": LICENCA,
        "atribuicao": ATRIBUICAO,
        "fonte": FONTE,
        "em_preparacao": em_prep,
        "pistas": pistas,
    }


def com_inversas(pistas: list[dict]) -> list[dict]:
    """As pistas invertidas do jogo (`inversa_de` em PISTAS) usam o traçado da normal no
    sentido contrário, sem nova recolha: refazem-se sempre a partir da normal (sem curvas
    numeradas, porque a numeração do OSM é a do sentido normal)."""
    inversas = {pid for pid, cfg in PISTAS.items() if cfg.get("inversa_de") is not None}
    base = [p for p in pistas if not (p.get("jogo") == "f1-25" and p.get("pista") in inversas)]
    novas = []
    for pid in sorted(inversas):
        cfg = PISTAS[pid]
        normal = next((p for p in base if p.get("jogo") == "f1-25" and p.get("pista") == cfg["inversa_de"]), None)
        if normal:
            novas.append({
                "jogo": "f1-25", "pista": pid, "nome": cfg["nome"], "osm": dict(normal["osm"]),
                "extraido_em": normal["extraido_em"], "lonlat": [list(q) for q in reversed(normal["lonlat"])], "curvas": [],
            })
    return sorted(base + novas, key=lambda p: (p["jogo"], p["pista"]))


def pedir(consulta: str) -> dict:
    corpo = urllib.parse.urlencode({"data": consulta}).encode()
    req = urllib.request.Request(OVERPASS, data=corpo, headers={"User-Agent": AGENTE})
    with urllib.request.urlopen(req, timeout=120) as r:  # noqa: S310 (endereço fixo)
        return json.load(r)


def consulta_gerar(osm: dict) -> str:
    ids = ",".join(str(i) for i in osm["ids"])
    sel = f"relation(id:{ids});(._;way(r);)" if osm["tipo"] == "relation" else f"way(id:{ids})"
    return f"[out:json][timeout:90];{sel};out body;>;out body qt;"


def consulta_procurar(nome: str) -> str:
    n = nome.replace('"', "").replace("\\", "")
    return (
        "[out:json][timeout:60];"
        f'area["name"~"{n}",i]->.a;'
        '(way(area.a)["highway"="raceway"];relation(area.a)["type"~"circuit|route"]["sport"="motor"];);'
        "out tags center qt;"
    )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("estado")
    sub.add_parser("atualizar", help="regrava o ficheiro (lista em preparação) sem descarregar nada")
    p = sub.add_parser("procurar")
    p.add_argument("nome")
    g = sub.add_parser("gerar")
    g.add_argument("pista", type=int)
    g.add_argument("--de", type=Path, help="resposta do Overpass já guardada (JSON)")
    a = ap.parse_args(argv)
    if a.cmd == "estado":
        feitas = {p["pista"] for p in ler_ficheiro()["pistas"] if p.get("jogo") == "f1-25"}
        for pid, cfg in PISTAS.items():
            print(f"{pid:>3} {cfg['nome']:<14} {'traçado real' if pid in feitas else 'em preparação'}")
        return 0
    if a.cmd == "atualizar":
        d = ler_ficheiro()
        for e in d["pistas"]:
            validar(e)
        escrever(d)
        return 0
    if a.cmd == "procurar":
        r = pedir(consulta_procurar(a.nome))
        for e in r.get("elements", []):
            print(e["type"], e["id"], json.dumps(e.get("tags", {}), ensure_ascii=False))
        return 0
    if a.pista not in PISTAS:
        print(f"pista {a.pista} não está em PISTAS", file=sys.stderr)
        return 2
    try:
        osm = PISTAS[a.pista]["osm"]
        if not osm:
            raise ErroPista(f"pista {a.pista} sem ids do OSM em PISTAS (em preparação)")
        r = json.loads(a.de.read_text(encoding="utf-8")) if a.de else pedir(consulta_gerar(osm))
        e = ler_resposta(r, a.pista)
    except ErroPista as err:
        print(f"erro: {err}", file=sys.stderr)
        return 1
    gravar(e)
    print(f"pista {a.pista}: {len(e['lonlat'])} pontos, {len(e['curvas'])} curvas numeradas no OSM")
    return 0


if __name__ == "__main__":
    sys.exit(main())
