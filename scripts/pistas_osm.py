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
import json
import math
import os
import re
import sys
import urllib.parse
import urllib.request
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
FICHEIRO = RAIZ / "web" / "public" / "dados" / "pistas-osm.json"
# Cópia que vai dentro da app (ecrã ao vivo sem rede); um teste do agente confirma que é igual.
COPIA_APP = RAIZ / "agent" / "crates" / "live" / "assets" / "pistas-osm.json"
# Outro servidor Overpass (com os mesmos dados do OSM): variável OVERPASS_URL.
OVERPASS = os.environ.get("OVERPASS_URL", "https://overpass-api.de/api/interpreter")
AGENTE = "LapsMate-pistas/1.0 (script manual, uma pista de cada vez)"

LICENCA = "ODbL-1.0"
ATRIBUICAO = "© contribuidores do OpenStreetMap"
FONTE = "https://www.openstreetmap.org/copyright"

# Comprimento oficial de cada pista (metros), da página do circuito em formula1.com ("Circuit
# Length"), consultada a 21/12/2026: https://www.formula1.com/en/racing/<época>/<prova> (a época e
# a prova estão em `fonte`). O traçado gerado tem de ficar a ±1 % deste valor; se não ficar, a
# pista fica "em preparação" (não se aceita um traçado que não bate com o oficial).
F1 = "https://www.formula1.com/en/racing/"
TOLERANCIA_COMPRIMENTO = 0.01

# Pistas do F1 25 (todas as da tabela oficial da EA em web/src/lib/pistas.ts, menos as inversas).
# `osm`: None até alguém escolher os ids no mapa ("em preparação"); o comentário diz porquê.
PISTAS: dict[int, dict] = {
    # 0: relação "Albert Park Circuit" (type=circuit), 21/12.
    0: {"nome": "Melbourne", "procurar": "Albert Park", "osm": {"tipo": "relation", "ids": [280443]}, "oficial_m": 5278, "fonte": F1 + "2026/australia"},
    # 2: relação "Shanghai International Circuit" (type=circuit), 21/12.
    2: {"nome": "Shanghai", "procurar": "Shanghai International Circuit", "osm": {"tipo": "relation", "ids": [2094941]}, "oficial_m": 5451, "fonte": F1 + "2026/china"},
    # 3: relação "Bahrain Grand Prix Circuit" (name:en; type=circuit), 21/12. As outras do OSM são o
    # circuito exterior, o "oval" e a de resistência. A página de 2026 do Bahrain na F1 é de outra
    # pista (o título é "Bahrain Grand Prix in Malaysia 2026", 5,543 km); fica a de 2025 (Sakhir).
    3: {"nome": "Sakhir (Bahrain)", "procurar": "Bahrain International Circuit", "osm": {"tipo": "relation", "ids": [284538]}, "oficial_m": 5412, "fonte": F1 + "2025/bahrain"},
    # 4: relação "Grand Prix Circuit Without Chicane" (name:en; type=circuit), 21/12 (a da F1 desde 2023).
    4: {"nome": "Catalunya", "procurar": "Barcelona-Catalunya", "osm": {"tipo": "relation", "ids": [284540]}, "oficial_m": 4657, "fonte": F1 + "2026/barcelona-catalunya"},
    # 5: as vias da relação "Circuit de Monaco" (148194) sem a saída das boxes ("Sortie des stands",
    # 1388331347), mais o bocado da "Avenue Princesse Alice" (35092475) que liga a Avenue d'Ostende à
    # Avenue de Monte-Carlo (a relação não o tem: era o buraco que deixava 11 vias soltas). As vias
    # são ruas inteiras: o contorno sai de `juntar_por_nos`. Dados em bruto: ramo dados/monaco-bruto. 21/12.
    5: {"nome": "Monaco", "procurar": "Circuit de Monaco", "osm": {"tipo": "way", "ids": [39839529, 1081401615, 214636589, 1081401614, 503475642, 485746484, 1081401613, 348019480, 1451501763, 4229536, 161775592, 1082515450, 161752645, 4229658, 4230009, 4230006, 434567309, 166399501, 568187257, 4230007, 1148675745, 1470365906, 1470365907, 1148199871, 41929969, 4230891, 1230247123, 160004393, 1081401617, 168681959, 60767229, 4226740, 1019174508, 166399479, 1453878835, 1081401616, 157719644, 254596486, 1551240830, 1551240829, 35092475], "trechos": {"35092475": [12571844664, 918118157]}}, "oficial_m": 3337, "fonte": F1 + "2026/monaco"},
    # 6: a via "Circuit Gilles-Villeneuve" (papel main_track na relação 284595), 21/12.
    6: {"nome": "Montreal", "procurar": "Gilles Villeneuve", "osm": {"tipo": "way", "ids": [136717490]}, "oficial_m": 4361, "fonte": F1 + "2026/canada"},
    # 7: as vias da relação "Silverstone Grand Prix" (51160), sem repetidas (a relação lista cada
    # via duas vezes) e sem o pit lane, 21/12.
    7: {"nome": "Silverstone", "procurar": "Silverstone", "osm": {"tipo": "way", "ids": [169800225, 169848882, 1588401720, 169800224, 169800222, 169618242, 169618240, 169618241, 169618245, 169609611, 169730588, 3571477, 169730585, 169730587, 169733768, 169730586, 430075118, 169733766, 169733769, 169733770, 169848880, 169848884, 169848881, 55224168, 55224167, 169854842, 169800226, 169800223]}, "oficial_m": 5891, "fonte": F1 + "2026/great-britain"},
    # 9: as duas vias "Hungaroring" (highway=raceway, 2 faixas, wikidata Q171356), escolhidas a 21/12
    # pelo Diogo a partir de `procurar` (o pit lane "Bokszutca" e as pistas de karting ficam de fora).
    9: {"nome": "Hungaroring", "procurar": "Hungaroring", "osm": {"tipo": "way", "ids": [231328650, 1333262244]}, "oficial_m": 4381, "fonte": F1 + "2026/hungary"},
    # 10: relação "Circuit de Spa Francorchamps" (type=circuit), 21/12 (recolha no PC do Diogo).
    10: {"nome": "Spa", "procurar": "Spa-Francorchamps", "osm": {"tipo": "relation", "ids": [284560]}, "oficial_m": 7004, "fonte": F1 + "2026/belgium"},
    # 11: relação "Autodromo Nazionale di Monza" (type=circuit), 21/12.
    11: {"nome": "Monza", "procurar": "Monza", "osm": {"tipo": "relation", "ids": [284565]}, "oficial_m": 5793, "fonte": F1 + "2026/italy"},
    # 12: relação "Marina Bay Street Circuit" (type=circuit), 21/12.
    12: {"nome": "Singapore", "procurar": "Marina Bay", "osm": {"tipo": "relation", "ids": [421263]}, "oficial_m": 4927, "fonte": F1 + "2026/singapore"},
    # 13: relação "Suzuka International Racing Course" (name:en; type=circuit), 21/12.
    13: {"nome": "Suzuka", "procurar": "Suzuka", "osm": {"tipo": "relation", "ids": [284570]}, "oficial_m": 5807, "fonte": F1 + "2026/japan"},
    # 14: relação "Yas Marina Circuit" (11378665; a outra, "Grand Prix Corkscrew", é o traçado antigo), 21/12.
    14: {"nome": "Abu Dhabi", "procurar": "Yas Marina", "osm": {"tipo": "relation", "ids": [11378665]}, "oficial_m": 5281, "fonte": F1 + "2026/united-arab-emirates"},
    # 15: relação "Circuit of the Americas" (6537729; a "COTA Short Track" fica de fora), 21/12.
    15: {"nome": "Texas", "procurar": "Circuit of the Americas", "osm": {"tipo": "relation", "ids": [6537729]}, "oficial_m": 5513, "fonte": F1 + "2026/united-states"},
    # 16: relação "Autódromo José Carlos Pace" (type=circuit), 21/12.
    16: {"nome": "Brazil", "procurar": "Interlagos", "osm": {"tipo": "relation", "ids": [6781071]}, "oficial_m": 4309, "fonte": F1 + "2026/brazil"},
    # 17: as 14 vias de pista da relação "Red Bull Ring" (5309181), sem o pit lane ("Boxenstraße"),
    # o "MotoGP Long Lap Penalty" e a "Moto GP chicane", 21/12.
    17: {"nome": "Austria", "procurar": "Red Bull Ring", "osm": {"tipo": "way", "ids": [347958266, 822592398, 822592399, 822592400, 822592401, 822592402, 822592405, 822592406, 822592407, 822592408, 822592409, 822592410, 822592403, 822592404]}, "oficial_m": 4326, "fonte": F1 + "2026/austria"},
    # 19: relação "Mexican Grand Prix" (16251935; a do "Mexico City E-Prix" fica de fora), 21/12.
    19: {"nome": "Mexico", "procurar": "Hermanos Rodríguez", "osm": {"tipo": "relation", "ids": [16251935]}, "oficial_m": 4304, "fonte": F1 + "2026/mexico"},
    # 20: relação "Baku City Circuit" (type=circuit), 21/12.
    20: {"nome": "Baku (Azerbaijan)", "procurar": "Baku City Circuit", "osm": {"tipo": "relation", "ids": [11266687]}, "oficial_m": 6003, "fonte": F1 + "2026/azerbaijan"},
    # 26: relação "Grand Prix Formule 1 van Nederland" (type=circuit), 21/12.
    26: {"nome": "Zandvoort", "procurar": "Zandvoort", "osm": {"tipo": "relation", "ids": [13545573]}, "oficial_m": 4259, "fonte": F1 + "2026/netherlands"},
    # 27: as vias da relação "Autodromo Internazionale Enzo e Dino Ferrari" (9291096) sem o pit lane e
    # sem as 3 da "Variante Bassa" (a F1 passa a direito). Sem prova em 2026 no site da F1: página de 2025.
    27: {"nome": "Imola", "procurar": "Enzo e Dino Ferrari", "osm": {"tipo": "way", "ids": [1025616649, 1025616648, 1021771404, 1025616650, 1025616651, 1025616652, 1021771401, 1025616654, 1025616653, 1025616655, 1021771402, 1021771399, 1025616656, 1025616657, 1021771400, 1021771393, 7920430, 1025616641, 1025616643, 1021771394, 1025616642, 1021771395, 1021771396, 1021771397, 1025616640, 1021771398, 1021771405, 1025616639, 1025616638, 1025616644, 1025616645, 1021771403]}, "oficial_m": 4909, "fonte": F1 + "2025/emiliaromagna"},
    # 29: as vias "Jeddah Corniche Circuit" (highway=raceway; não há relação) sem as marcadas
    # "fixme=Formula E version" (1359884755, 1359884764, 1359884765). Sem prova em 2026 no site da F1:
    # página de 2025.
    29: {"nome": "Jeddah", "procurar": "Jeddah Corniche", "osm": {"tipo": "way", "ids": [1007989410, 1359884757, 1257884699, 1359884761, 1359884760, 1359884759, 1359884758, 1359884756, 1359884762]}, "oficial_m": 6174, "fonte": F1 + "2025/saudi-arabia"},
    # 30: as vias highway=raceway à volta do estádio (não há relação), sem o pit lane. Há dois pares de
    # ligações alternativas sem etiquetas que as distingam (1233165737 em vez de 1472684485, 1485453201 em
    # vez de 1472686141, e o atalho 1485454063): são as voltas curtas; só esta combinação dá uma volta
    # completa (as outras ficam 12 a 16 % mais curtas). 21/12.
    30: {"nome": "Miami", "procurar": "Miami International Autodrome", "osm": {"tipo": "way", "ids": [1017340351, 1485453204, 1472684485, 1485453202, 1485453200, 1472686141, 1485453197]}, "oficial_m": 5412, "fonte": F1 + "2026/miami"},
    # 31: relação "Las Vegas Strip Circuit" (type=circuit), 21/12.
    31: {"nome": "Las Vegas", "procurar": "Las Vegas Strip Circuit", "osm": {"tipo": "relation", "ids": [16696508]}, "oficial_m": 6201, "fonte": F1 + "2026/las-vegas"},
    # 32: as duas vias de pista da relação "Lusail Grand Prix Circuit" (21297662), sem o pit lane, a
    # entrada das boxes e o "MotoGP Long Lap Penalty", 21/12.
    32: {"nome": "Losail", "procurar": "Lusail", "osm": {"tipo": "way", "ids": [152483595, 1553605580]}, "oficial_m": 5419, "fonte": F1 + "2026/qatar"},
    # 42: as 22 vias da relação "MadRing" (18813472, route=raceway, versão 8 de 16/09/2026),
    # sem o "Madring pit lane" (1552567031): 7 são highway=raceway, as outras ruas e vias de serviço
    # do circuito de rua. Algumas vias ainda têm a etiqueta `construction=raceway`
    # no OSM, mas o traçado fecha e bate com o oficial. 21/12.
    42: {"nome": "Madrid", "procurar": "Madring", "osm": {"tipo": "way", "ids": [1366550168, 23289136, 1378267450, 335668169, 1378267451, 1378267452, 34049751, 1366550166, 87096580, 1366550177, 827423914, 1366550176, 1552313288, 1366550173, 140749280, 517956353, 517956351, 140749278, 517956352, 518393514, 1366550171, 1366550169]}, "oficial_m": 5414, "fonte": F1 + "2026/spain"},
}

# Pistas inversas do F1 25 → a pista normal: usam o mesmo traçado (o site e a app alinham o
# sentido sozinhos). Ficam "em preparação" enquanto a normal estiver.
INVERSAS: dict[int, tuple[int, str]] = {
    39: (7, "Silverstone (Reverse)"),
    40: (17, "Austria (Reverse)"),
    41: (26, "Zandvoort (Reverse)"),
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


def comprimento_m(lonlat: list) -> float:
    """Comprimento do contorno fechado (metros), medido no plano local de `projetar`."""
    ll = [tuple(p) for p in lonlat]
    centro = (sum(p[0] for p in ll) / len(ll), sum(p[1] for p in ll) / len(ll))
    m = projetar(ll, centro)
    return sum(math.dist(m[i], m[(i + 1) % len(m)]) for i in range(len(m)))


def desvio_oficial(lonlat: list, pista: int) -> float:
    """(comprimento do traçado − oficial) / oficial; 0,01 = 1 % a mais."""
    oficial = PISTAS[pista]["oficial_m"]
    return (comprimento_m(lonlat) - oficial) / oficial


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


def juntar_por_nos(vias: list[list[int]]) -> list[int]:
    """Plano B de `juntar_vias`, para circuitos de rua: as vias do OSM são ruas inteiras, que
    entram e saem do traçado a meio (o circuito usa só parte delas). Junta todos os troços entre
    nós seguidos, corta as pontas soltas (nós com um só vizinho, de fora para dentro) e aceita o
    resultado só se sobrar um único ciclo simples. Erro se sobrarem ramos (mais de um traçado)."""
    viz: dict[int, set[int]] = {}
    for v in vias:
        for a, b in zip(v, v[1:]):
            if a != b:
                viz.setdefault(a, set()).add(b)
                viz.setdefault(b, set()).add(a)
    soltos = [n for n, s in viz.items() if len(s) < 2]
    while soltos:
        n = soltos.pop()
        for o in viz.pop(n, set()):
            if o in viz:
                viz[o].discard(n)
                if len(viz[o]) < 2:
                    soltos.append(o)
    if len(viz) < 3:
        raise ErroPista("o traçado não fecha (sem nenhum ciclo)")
    if any(len(s) != 2 for s in viz.values()):
        raise ErroPista("o traçado tem ramos (mais de um caminho possível)")
    inicio = vias[0][0] if vias[0][0] in viz else next(iter(viz))
    contorno, antes = [inicio], None
    while True:
        a, b = sorted(viz[contorno[-1]])
        seguinte = a if a != antes else b
        if seguinte == inicio:
            break
        antes = contorno[-1]
        contorno.append(seguinte)
    if len(contorno) != len(viz):
        raise ErroPista("as vias formam mais de um contorno")
    return contorno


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
        ids_vias = [m["ref"] for m in rel.get("members", []) if m.get("type") == "way" and m.get("role", "") in ("", "forward", "backward")]
    else:
        ids_vias = list(osm["ids"])
    falta = [i for i in ids_vias if i not in vias]
    if falta:
        raise ErroPista(f"vias em falta na resposta: {falta[:5]}")
    # `trechos`: vias de que só se usa um bocado, entre dois dos seus nós (ruas que o circuito
    # percorre só em parte, quando a relação do OSM não tem a via certa). Escolhidas por uma pessoa.
    nos_via = {i: vias[i]["nodes"] for i in ids_vias}
    for via, (n1, n2) in osm.get("trechos", {}).items():
        v = nos_via.get(int(via))
        if v is None or n1 not in v or n2 not in v:
            raise ErroPista(f"trecho da via {via}: a via ou os nós {n1}, {n2} não vieram na resposta")
        if n1 == n2 or v[0] == v[-1]:
            raise ErroPista(f"trecho da via {via}: precisa de dois nós diferentes numa via aberta")
        i, j = sorted((v.index(n1), v.index(n2)))
        nos_via[int(via)] = v[i : j + 1]
    try:
        contorno = juntar_vias([nos_via[i] for i in ids_vias])
    except ErroPista as err:
        print(f"aviso: {err}; a juntar pelos nós (circuito de rua)", file=sys.stderr)
        contorno = juntar_por_nos([nos_via[i] for i in ids_vias])
        # Vias que ficaram todas de fora: numa lista escolhida por uma pessoa é um erro de escolha;
        # numa relação do OSM é só aviso (p. ex. o pit lane de Yas Marina vem sem papel na relação).
        troços = {frozenset(t) for t in zip(contorno, contorno[1:] + contorno[:1])}
        fora = [i for i in ids_vias if not any(frozenset(t) in troços for t in zip(nos_via[i], nos_via[i][1:]))]
        if fora and osm["tipo"] == "way":
            raise ErroPista(f"vias que não ficam no traçado: {fora[:5]}") from err
        if fora:
            print(f"aviso: vias da relação que ficam de fora: {fora[:5]}", file=sys.stderr)
    if any(n not in nos for n in contorno):
        raise ErroPista("nós em falta na resposta")
    ll = [(nos[n]["lon"], nos[n]["lat"]) for n in contorno]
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
        "osm": {"tipo": osm["tipo"], "ids": list(osm["ids"]), **({"trechos": osm["trechos"]} if osm.get("trechos") else {})},
        "extraido_em": data,
        "lonlat": lonlat,
        "curvas": sorted(curvas),
    }
    validar(entrada)
    dv = desvio_oficial(lonlat, pista)
    if abs(dv) > TOLERANCIA_COMPRIMENTO:
        raise ErroPista(
            f"comprimento {comprimento_m(lonlat):.0f} m, {dv:+.2%} do oficial ({cfg['oficial_m']} m): "
            f"fora de ±{TOLERANCIA_COMPRIMENTO:.0%} (outra configuração ou vias erradas)"
        )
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
    escrever(ler_dados(dados), ficheiro)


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
    return ler_dados(d)


def ler_dados(d: dict) -> dict:
    """O ficheiro completo a partir das pistas normais: junta as inversas (cópia da normal, com
    `inversa_de`) e a lista das pistas em preparação."""
    normais = [p for p in d.get("pistas", []) if not (p.get("jogo") == "f1-25" and p.get("pista") in INVERSAS)]
    por_id = {p.get("pista"): p for p in normais if p.get("jogo") == "f1-25"}
    inversas = [
        {**por_id[base], "pista": inv, "nome": nome, "inversa_de": base}
        for inv, (base, nome) in INVERSAS.items()
        if base in por_id
    ]
    pistas = sorted(normais + inversas, key=lambda p: (p["jogo"], p["pista"]))
    feitas = {p.get("pista") for p in pistas if p.get("jogo") == "f1-25"}
    return {
        "licenca": LICENCA,
        "atribuicao": ATRIBUICAO,
        "fonte": FONTE,
        # Só estas dizem "em preparação" no site (todas as do F1 25 ainda sem traçado).
        "em_preparacao": [{"jogo": "f1-25", "pista": pid} for pid in sorted({*PISTAS, *INVERSAS}) if pid not in feitas],
        "pistas": pistas,
    }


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
        por_id = {p["pista"]: p for p in ler_ficheiro()["pistas"] if p.get("jogo") == "f1-25"}
        for pid, cfg in PISTAS.items():
            estado = "em preparação"
            if pid in feitas:
                ll = por_id[pid]["lonlat"]
                estado = f"traçado real, {comprimento_m(ll):.0f} m ({desvio_oficial(ll, pid):+.2%} do oficial)"
            print(f"{pid:>3} {cfg['nome']:<18} {estado}")
        for inv, (base, nome) in INVERSAS.items():
            print(f"{inv:>3} {nome:<18} {'traçado real' if inv in feitas else 'em preparação'} (o da pista {base})")
        return 0
    if a.cmd == "atualizar":
        d = ler_ficheiro()
        for e in d["pistas"]:
            validar(e)
            pid = e["pista"]
            if e.get("jogo") == "f1-25" and pid in PISTAS and abs(desvio_oficial(e["lonlat"], pid)) > TOLERANCIA_COMPRIMENTO:
                print(f"erro: pista {pid} fora de ±{TOLERANCIA_COMPRIMENTO:.0%} do oficial: tirar do ficheiro (fica em preparação)", file=sys.stderr)
                return 1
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
