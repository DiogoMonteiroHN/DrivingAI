#!/usr/bin/env python3
"""Numeração oficial das curvas de cada pista do F1 25 (número e metros desde a meta).

O jogo não publica as curvas na telemetria: a app encontra as zonas de travagem e este script
dá-lhes o número oficial. Gera, a partir do nosso traçado (`web/public/dados/pistas-osm.json`):

  - `web/public/dados/curvas-oficiais.json`              (público, ODbL, ver abaixo)
  - `agent/crates/engineer/src/official/table.rs`         (a mesma tabela, dentro da app)

Uso:
  python3 scripts/curvas_oficiais.py            # gera os dois ficheiros
  python3 scripts/curvas_oficiais.py --ver 3    # mostra as contas de uma pista

PROVENIÊNCIA
  - A POSIÇÃO de cada curva é calculada aqui, da curvatura do nosso traçado do OpenStreetMap
    (© contribuidores do OpenStreetMap, ODbL 1.0). A tabela é por isso uma base de dados
    derivada do OSM, publicada sob a mesma licença (docs/legal/marcas-e-licencas.md).
  - O NÚMERO, a ORDEM, o LADO e a CONTAGEM vêm do mapa oficial do circuito em formula1.com
    (`fonte` de cada pista), lido por uma pessoa/agente ao lado do nosso traçado a 24/12/2026.
    São factos; o desenho não se guarda nem se copia.
  - Segunda conferência, a 24/12/2026: contagem, ordem e posição contra os marcadores da
    MultiViewer (api.multiviewer.app), alinhados ao nosso traçado (desvio médio 1 a 6 m). Os
    dados deles não têm licença publicada e por isso NÃO estão aqui: serviram só para conferir.
  - A META vem do mesmo alinhamento (24 pistas) e, nas 16 que também existem na base de dados
    de circuitos da TUM (TUMFTM/racetrack-database), da média das duas (diferença até 44 m; no
    México usa-se só a primeira, porque a da TUM é a linha de partida). Incerteza: ±25 m.

POR CONFIRMAR
  - Se a linha de meta do jogo é a da pista real. Em Sakhir foi conferido com uma volta real
    (oito travagens, ver o teste do agente); nas outras falta uma volta em cada pista.
  - Sem tabela (a app fica como estava, a numerar as travagens por ordem): Madrid (42), porque
    só temos uma fonte com números e a meta não está confirmada (e tem as curvas 5A e 20A, que
    não são números); e as inversas (39, 40, 41), que não têm numeração oficial publicada.
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
TRACADOS = RAIZ / "web" / "public" / "dados" / "pistas-osm.json"
SAIDA_JSON = RAIZ / "web" / "public" / "dados" / "curvas-oficiais.json"
SAIDA_RUST = RAIZ / "agent" / "crates" / "engineer" / "src" / "official" / "table.rs"

F1 = "https://www.formula1.com/en/racing/"
R_TERRA = 6_371_008.8
PASSO_M = 2.0  # contorno reamostrado de 2 em 2 m
ALISA_M = 15.0  # meia janela para alisar o contorno (o OSM tem cantos vivos)
JANELA_M = 40.0  # quanto a curva pode andar à volta do sítio indicado
MIN_VIRA = 3.0  # graus, para o lado certo, que a pista tem de virar nessa janela
MIN_ENTRE_M = 15  # duas curvas seguidas nunca mais juntas do que isto

# Cada curva: metros desde a meta (aproximados, lidos no nosso traçado ao lado do mapa oficial)
# e o lado para onde vira (E = esquerda, D = direita). O script afina a posição na curvatura do
# traçado e recusa-se a gerar se ela virar para o lado contrário.
# `meta`: [lon, lat] da linha de meta. `sentido`: horário ("h") ou anti-horário ("a"), para dar
# a direção da volta (em Suzuka, que é um 8, é o do laço maior).
# "?" = o nosso traçado não tem o desvio (chicane lenta desenhada como uma diagonal no OSM).
PISTAS: dict[int, dict] = {
    0: {"nome": "Melbourne", "meta": [144.96889, -37.84998], "sentido": "h", "curvas": "365D 480E 1100D 1245E 1460D 1895D 1970E 2200D 3330E 3450D 4165D 4430D 4675E 4830D", "fonte": F1 + "2026/australia"},
    2: {"nome": "Shanghai", "meta": [121.22252, 31.3377], "sentido": "h", "curvas": "590D 775D 910E 1025E 1350D 1600D 2040E 2365D 2560E 2670E 3150E 3245D 3445D 4810D 4890D 5185E", "fonte": F1 + "2026/china"},
    3: {"nome": "Sakhir (Bahrain)", "meta": [50.5104, 26.03039], "sentido": "h", "curvas": "725D 830E 940D 1525D 1795E 1890D 2015E 2260D 2635E 2735E 3460E 3835D 4130D 4925D 5005D", "fonte": F1 + "2025/bahrain"},
    4: {"nome": "Catalunya", "meta": [2.26192, 41.57086], "sentido": "h", "curvas": "830D 925E 1175D 1730D 2115E 2375E 2540E 2625D 2895D 3485E 3620E 3785D 4060D 4340D", "fonte": F1 + "2026/barcelona-catalunya"},
    5: {"nome": "Monaco", "meta": [7.42126, 43.7351], "sentido": "h", "curvas": "210D 625D 740E 890D 1125D 1255E 1335D 1425D 1775D 2070E 2110D 2360E 2515E 2560D 2680D 2715E 2800E 2900D 2990D", "fonte": F1 + "2026/monaco"},
    6: {"nome": "Montreal", "meta": [-73.5227, 45.50003], "sentido": "h", "curvas": "250E 340D 720D 780E 1020D 1250E 1330D 2010D 2075E 2695D 2820E 3205D 3895D 3935E", "fonte": F1 + "2026/canada"},
    7: {"nome": "Silverstone", "meta": [-1.02334, 52.06838], "sentido": "h", "curvas": "415D 625E 895D 1045E 1245E 1970E 2185D 2550D 3080D 3615E 3710D 3870E 4015D 4180E 5055D 5505E 5580D 5755D", "fonte": F1 + "2026/great-britain"},
    9: {"nome": "Hungaroring", "meta": [19.24872, 47.57871], "sentido": "h", "curvas": "635D 1145E 1340D 1815E 2060D 2380D 2425E 2595E 2725D 2935E 3110D 3525D 3790E 4075D", "fonte": F1 + "2026/hungary"},
    10: {"nome": "Spa", "meta": [5.96601, 50.44314], "sentido": "h", "curvas": "395D 1055E 1175D 1290E 2425D 2505E 2660D 3065D 3300E 3840E 4040E 4510D 4665E 4950D 5170D 5895E 6185E 6735D 6795E", "fonte": F1 + "2026/belgium"},
    11: {"nome": "Monza", "meta": [9.28078, 45.61626], "sentido": "h", "curvas": "925D 965E 1500D 2140E 2190D 2555D 2875D 3945E 4050D 4140E 5185D", "fonte": F1 + "2026/italy"},
    12: {"nome": "Singapore", "meta": [103.86433, 1.29062], "sentido": "a", "curvas": "415E 485D 570E 690E 960D 1430D 1800E 2015D 2215E 2670E 2805D 2865E 3065E 3620D 3875E 4375D 4440E 4730E 4830E", "fonte": F1 + "2026/singapore"},
    13: {"nome": "Suzuka", "meta": [136.53872, 34.8449], "sentido": "h", "curvas": "685D 840D 1100E 1215D 1375E 1545D 1800E 2285D 2440D 2765D 2910E 3180D 3805E 3970E 4980E 5375D 5440E 5600D", "fonte": F1 + "2026/japan"},
    14: {"nome": "Abu Dhabi", "meta": [54.60417, 24.4698], "sentido": "a", "curvas": "400E 645E 870D 1080E 1455E 2665E 2730D 2945E 3765E 4110D 4250D 4385D 4500E 4615E 4910D 5135D", "fonte": F1 + "2026/united-arab-emirates"},
    15: {"nome": "Texas", "meta": [-97.64223, 30.13352], "sentido": "a", "curvas": "650E 895D 1165E 1255D 1345E 1460D 1715E 1880D 1975E 2175E 2575E 3770E 3995D 4090D 4280E 4490D 4590D 4755D 5035E 5335E", "fonte": F1 + "2026/united-states"},
    16: {"nome": "Brazil", "meta": [-46.70004, -23.70354], "sentido": "a", "curvas": "350E 450D 645E 1415E 1590E 2035D 2150D 2340D 2470E 2755D 2970E 3255E 3385E 3665E 4050E", "fonte": F1 + "2026/brazil"},
    17: {"nome": "Austria", "meta": [14.76654, 47.22026], "sentido": "h", "curvas": "435D 1050E 1375D 2185D 2400D 2710E 3015E 3240D 3755D 3965D", "fonte": F1 + "2026/austria"},
    19: {"nome": "Mexico", "meta": [-99.0949, 19.40628], "sentido": "h", "curvas": "1215D 1300E 1355D 2055E 2130D 2280D 2615E 2715D 2810E 3000D 3090E 3660D 3845E 3905D 3950E 4030D 4160D", "fonte": F1 + "2026/mexico"},
    20: {"nome": "Baku (Azerbaijan)", "meta": [49.85182, 40.37222], "sentido": "a", "curvas": "310E 650E 1515E 1740D 2065E 2125D 2520D 2715E 2745D 2775E 2825D 2890E 3285E 3500E 3735E 4085E 4290D 4525E 4675D 5030D", "fonte": F1 + "2026/azerbaijan"},
    26: {"nome": "Zandvoort", "meta": [4.54082, 52.38891], "sentido": "h", "curvas": "390D 710D 860E 1075D 1255E 1430D 1705D 2035D 2265D 2525E 3100D 3190E 3515D 3775D", "fonte": F1 + "2026/netherlands"},
    27: {"nome": "Imola", "meta": [11.71944, 44.34402], "sentido": "a", "curvas": "245D 905E 975D 1105E 1540E 1630D 1930E 2305D 2545E 2705E 2945D 3060D 3125E 3560D 3600E 4160D 4345E 4475E 4805D", "fonte": F1 + "2025/emiliaromagna"},
    29: {"nome": "Jeddah", "meta": [39.10527, 21.63054], "sentido": "a", "curvas": "505E 565D 690E 1020E 1135D 1300E 1405E 1480D 1635D 1735E 1830D 1920E 2460E 2790D 3020E 3115D 3210E 3410E 3600D 3840E 4110D 4325E 4420D 4545D 4840E 5175E 5590E", "fonte": F1 + "2025/saudi-arabia"},
    30: {"nome": "Miami", "meta": [-80.23866, 25.95978], "sentido": "a", "curvas": "405D 505E 600D 1160E 1300D 1445E 1580E 1665E 2195D 2490E 3140E 3260D 3385E 3465E 3495D 3590E 4910E 5060E 5260D", "fonte": F1 + "2026/miami"},
    31: {"nome": "Las Vegas", "meta": [-115.16235, 36.10886], "sentido": "a", "curvas": "295E 370E 555D 685D 1580D 1835E 2045E 2115D 2250E 2715D 3000E 3235E 4005E 5170E 5240? 5300E 6055E", "fonte": F1 + "2026/las-vegas"},
    32: {"nome": "Losail", "meta": [51.45098, 25.48702], "sentido": "h", "curvas": "785D 1090E 1325D 1730D 1900D 2200E 2610D 2805E 2945D 3170E 3440E 3795D 3990D 4200D 4520E 4985D", "fonte": F1 + "2026/qatar"},
}

# Quantas curvas o circuito tem, segundo o mapa oficial (conta-se à parte, para apanhar um
# número esquecido na lista de cima).
CONTAGEM: dict[int, int] = {
    0: 14, 2: 16, 3: 15, 4: 14, 5: 19, 6: 14, 7: 18, 9: 14, 10: 19, 11: 11, 12: 19, 13: 18,
    14: 16, 15: 20, 16: 15, 17: 10, 19: 17, 20: 20, 26: 14, 27: 19, 29: 27, 30: 19, 31: 17, 32: 16,
}

# Pistas do F1 25 que ficam sem tabela, e porquê.
SEM_TABELA: dict[int, str] = {
    39: "Silverstone invertida: sem numeração oficial publicada",
    40: "Áustria invertida: sem numeração oficial publicada",
    41: "Zandvoort invertida: sem numeração oficial publicada",
    42: "Madrid: uma só fonte com números, meta por confirmar e curvas com letra (5A e 20A)",
}

Ponto = tuple[float, float]


def ler_curvas(texto: str) -> list[tuple[float, str]]:
    """"365D 480E" -> [(365.0, "D"), (480.0, "E")]"""
    out = []
    for item in texto.split():
        lado = item[-1]
        if lado not in "ED?":
            raise ValueError(f"lado desconhecido em {item!r}")
        out.append((float(item[:-1]), lado))
    return out


def plano(lonlat: list[list[float]]) -> tuple[list[Ponto], Ponto, float]:
    """Contorno em metros (x para leste, y para norte), à volta do centro do traçado."""
    lon0 = sum(p[0] for p in lonlat) / len(lonlat)
    lat0 = sum(p[1] for p in lonlat) / len(lonlat)
    k = math.pi / 180 * R_TERRA
    kx = k * math.cos(math.radians(lat0))
    return [((lon - lon0) * kx, (lat - lat0) * k) for lon, lat in lonlat], (lon0, lat0), kx


def desde_a_meta(pista: dict, meta: list[float], sentido: str) -> tuple[list[Ponto], float]:
    """O traçado reamostrado, a começar na meta e no sentido da volta. Devolve também o
    comprimento do contorno (m)."""
    pts, (lon0, lat0), kx = plano(pista["lonlat"])
    if pts[0] == pts[-1]:
        pts = pts[:-1]
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(pts, pts[1:] + pts[:1]))
    if (area < 0) != (sentido == "h"):  # área positiva = anti-horário
        pts.reverse()
    mx, my = (meta[0] - lon0) * kx, (meta[1] - lat0) * math.pi / 180 * R_TERRA
    # Projeta a meta no segmento mais próximo e começa aí.
    melhor = (math.inf, 0, 0.0)
    for i, (a, b) in enumerate(zip(pts, pts[1:] + pts[:1])):
        vx, vy = b[0] - a[0], b[1] - a[1]
        l2 = vx * vx + vy * vy
        t = 0.0 if l2 == 0 else max(0.0, min(1.0, ((mx - a[0]) * vx + (my - a[1]) * vy) / l2))
        d = math.hypot(mx - a[0] - t * vx, my - a[1] - t * vy)
        if d < melhor[0]:
            melhor = (d, i, t)
    d, i, t = melhor
    if d > 25:
        raise ValueError(f"{pista['nome']}: a meta fica a {d:.0f} m do traçado")
    a, b = pts[i], pts[(i + 1) % len(pts)]
    inicio = (a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]))
    volta = [inicio, *pts[i + 1 :], *pts[: i + 1], inicio]
    acumulado = [0.0]
    for p, q in zip(volta, volta[1:]):
        acumulado.append(acumulado[-1] + math.dist(p, q))
    total = acumulado[-1]
    n = round(total / PASSO_M)
    out, j = [], 0
    for k in range(n):
        s = k * total / n
        while acumulado[j + 1] < s:
            j += 1
        vao = acumulado[j + 1] - acumulado[j]
        f = 0.0 if vao == 0 else (s - acumulado[j]) / vao
        p, q = volta[j], volta[j + 1]
        out.append((p[0] + f * (q[0] - p[0]), p[1] + f * (q[1] - p[1])))
    return out, total


def viragem(pts: list[Ponto], passo: float) -> list[float]:
    """Quantos graus o traçado vira em cada ponto (positivo = esquerda), já alisado."""
    n, h = len(pts), max(1, round(ALISA_M / passo))
    alisado = []
    for i in range(n):
        viz = [pts[(i + k) % n] for k in range(-h, h + 1)]
        alisado.append((sum(p[0] for p in viz) / len(viz), sum(p[1] for p in viz) / len(viz)))
    out = []
    for i in range(n):
        a, b, c = alisado[i - h], alisado[i], alisado[(i + h) % n]
        ux, uy, vx, vy = b[0] - a[0], b[1] - a[1], c[0] - b[0], c[1] - b[1]
        out.append(math.degrees(math.atan2(ux * vy - uy * vx, ux * vx + uy * vy)) / h)
    return out


def posicoes(pista: int, tracado: dict, conf: dict) -> tuple[list[int], int]:
    """Metros desde a meta de cada curva (a 1 é a primeira) e o comprimento do traçado."""
    pts, total = desde_a_meta(tracado, conf["meta"], conf["sentido"])
    passo = total / len(pts)
    vira = viragem(pts, passo)
    dicas = ler_curvas(conf["curvas"])
    out: list[int] = []
    for k, (m, lado) in enumerate(dicas):
        if lado == "?":
            out.append(round(m))
            continue
        # A janela não entra na curva do lado: vai no máximo até meio caminho.
        ini = max(m - JANELA_M, (dicas[k - 1][0] + m) / 2 if k else 0.0)
        fim = min(m + JANELA_M, (m + dicas[k + 1][0]) / 2 if k + 1 < len(dicas) else total)
        s = 1 if lado == "E" else -1
        idx = range(math.ceil(ini / passo), math.floor(fim / passo) + 1)
        pesos = [(i * passo, max(0.0, s * vira[i % len(vira)])) for i in idx]
        graus = sum(p for _, p in pesos)
        if graus < MIN_VIRA:
            raise ValueError(f"pista {pista}, curva {k + 1}: o traçado não vira para {lado} perto dos {m:.0f} m ({graus:.1f}°)")
        out.append(round(sum(d * p for d, p in pesos) / graus))
    return out, round(total)


def gerar() -> list[dict]:
    """A tabela toda, já conferida."""
    tracados = {p["pista"]: p for p in json.loads(TRACADOS.read_text(encoding="utf-8"))["pistas"] if p["jogo"] == "f1-25"}
    out = []
    for pista, conf in sorted(PISTAS.items()):
        metros, total = posicoes(pista, tracados[pista], conf)
        verificar(pista, metros, total)
        out.append({"pista": pista, "nome": conf["nome"], "comprimento_m": total, "fonte": conf["fonte"], "curvas_m": metros})
    return out


def verificar(pista: int, metros: list[int], total: int) -> None:
    """Contagem oficial, ordem crescente e tudo dentro da volta."""
    if len(metros) != CONTAGEM[pista]:
        raise ValueError(f"pista {pista}: {len(metros)} curvas, o mapa oficial tem {CONTAGEM[pista]}")
    if not 0 < metros[0] or not metros[-1] < total:
        raise ValueError(f"pista {pista}: curva fora da volta")
    for a, b in zip(metros, metros[1:]):
        if b - a < MIN_ENTRE_M:
            raise ValueError(f"pista {pista}: curvas a {a} m e {b} m fora de ordem ou juntas de mais")


def em_json(tabela: list[dict]) -> str:
    cabeca = {
        "licenca": "ODbL-1.0",
        "atribuicao": "© contribuidores do OpenStreetMap",
        "nota": "Número da curva = posição na lista (a primeira é a curva 1). Metros desde a meta ao longo do traçado de pistas-osm.json, aproximados (±40 m). Gerado por scripts/curvas_oficiais.py.",
        "jogo": "f1-25",
    }
    linhas = ",\n".join("  " + json.dumps(p, ensure_ascii=False, separators=(",", ":")) for p in tabela)
    return json.dumps(cabeca, ensure_ascii=False, separators=(",", ":"))[:-1] + ',"pistas":[\n' + linhas + "\n]}\n"


def em_rust(tabela: list[dict]) -> str:
    linhas = "".join(
        f"    // {p['nome']}\n    OfficialTrack {{ track_id: {p['pista']}, length_m: {p['comprimento_m']}.0, corners_m: &[{', '.join(str(m) for m in p['curvas_m'])}] }},\n"
        for p in tabela
    )
    return (
        "// Gerado por scripts/curvas_oficiais.py. NÃO editar à mão.\n"
        "//\n"
        "// Posições derivadas do OpenStreetMap: © contribuidores do OpenStreetMap, ODbL 1.0. A mesma\n"
        "// tabela é pública em web/public/dados/curvas-oficiais.json. Proveniência e o que falta\n"
        "// confirmar: cabeçalho do script.\n\n"
        "use super::OfficialTrack;\n\n"
        "/// Pistas do F1 25 com numeração oficial confirmada. A curva 1 é a primeira da lista.\n"
        "#[rustfmt::skip]\n"
        "pub(super) const TRACKS: &[OfficialTrack] = &[\n" + linhas + "];\n"
    )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    ap.add_argument("--ver", type=int, metavar="PISTA", help="mostra as contas de uma pista, sem gravar")
    args = ap.parse_args(argv)
    tabela = gerar()
    if args.ver is not None:
        p = next((x for x in tabela if x["pista"] == args.ver), None)
        if p is None:
            print(SEM_TABELA.get(args.ver, "pista desconhecida"))
            return 1
        print(f"{p['nome']}: {len(p['curvas_m'])} curvas, {p['comprimento_m']} m ({p['fonte']})")
        for n, (m, (dica, lado)) in enumerate(zip(p["curvas_m"], ler_curvas(PISTAS[args.ver]["curvas"])), 1):
            print(f"  {n:2d} {lado} {m:5d} m  (indicada {dica:.0f})")
        return 0
    SAIDA_JSON.write_text(em_json(tabela), encoding="utf-8")
    SAIDA_RUST.parent.mkdir(parents=True, exist_ok=True)
    SAIDA_RUST.write_text(em_rust(tabela), encoding="utf-8")
    print(f"{len(tabela)} pistas, {sum(len(p['curvas_m']) for p in tabela)} curvas")
    return 0


if __name__ == "__main__":
    sys.exit(main())
