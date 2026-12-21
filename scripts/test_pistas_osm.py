"""Testes do scripts/pistas_osm.py: python3 -m unittest scripts/test_pistas_osm.py

As respostas do Overpass aqui são SINTÉTICAS (um polígono à volta do ponto 0°, 0°): não são
pistas reais e não vão para o ficheiro do site."""

import json
import math
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pistas_osm as po  # noqa: E402


def resposta_sintetica(n=60, raio_m=500.0, vias=3, curvas=None):
    """Um círculo de `n` nós partido em `vias` vias (a última volta ao primeiro nó)."""
    k = math.pi / 180 * po.R_TERRA
    nos = [
        {"type": "node", "id": 1000 + i, "lon": raio_m * math.cos(2 * math.pi * i / n) / k, "lat": raio_m * math.sin(2 * math.pi * i / n) / k}
        for i in range(n)
    ]
    for num, i in (curvas or {}).items():
        nos[i]["tags"] = {"name": f"Turn {num}"}
    ids = [1000 + i for i in range(n)] + [1000]
    passo = n // vias
    ways = []
    for v in range(vias):
        fim = n if v == vias - 1 else (v + 1) * passo
        ways.append({"type": "way", "id": 10 + v, "nodes": ids[v * passo : fim + 1]})
    return {"osm3s": {"timestamp_osm_base": "2026-12-01T10:00:00Z"}, "elements": nos + ways}


def circuito_de_rua(lado_m=800.0, sobra_m=120.0, falha_m=0.0, passo_m=40.0):
    """Um quadrado feito de 4 ruas que se cruzam nos cantos a MEIO das vias (cada rua
    continua `sobra_m` para lá do canto, como num circuito de rua) e, se `falha_m` > 0, com
    um buraco no meio da rua de baixo (o desenho do OSM não liga). Nós em graus à volta de 0°, 0°."""
    k = math.pi / 180 * po.R_TERRA
    nos, ids = [], {}

    def no(x, z):
        chave = (round(x, 3), round(z, 3))
        if chave not in ids:
            ids[chave] = 5000 + len(ids)
            nos.append({"type": "node", "id": ids[chave], "lon": x / k, "lat": -z / k})
        return ids[chave]

    def rua(a, b):
        n = max(2, int(math.hypot(b[0] - a[0], b[1] - a[1]) // passo_m) + 1)
        return [no(a[0] + (b[0] - a[0]) * i / (n - 1), a[1] + (b[1] - a[1]) * i / (n - 1)) for i in range(n)]

    L, S = lado_m, sobra_m
    # Os cantos (0,0), (L,0), (L,L), (0,L) são nós a meio de duas ruas.
    def rua_com_cantos(a, c1, c2, b):
        return rua(a, c1) + rua(c1, c2)[1:] + rua(c2, b)[1:]

    ways = [
        rua_com_cantos((0, -S), (0, 0), (0, L), (0, L + S)),
        rua_com_cantos((L, -S), (L, 0), (L, L), (L, L + S)),
        rua_com_cantos((L + S, L), (L, L), (0, L), (-S, L)),
    ]
    baixo = rua_com_cantos((-S, 0), (0, 0), (L, 0), (L + S, 0))
    if falha_m:
        # Parte a rua de baixo em duas, com um buraco de `falha_m` metros no meio.
        meio = L / 2
        ways.append(rua_com_cantos((-S, 0), (0, 0), (meio - falha_m / 2, 0), (meio - falha_m / 2, 0))[:-1])
        ways.append(rua((meio + falha_m / 2, 0), (L, 0)) + rua((L, 0), (L + S, 0))[1:])
    else:
        ways.append(baixo)
    return nos, [w for w in ways]


class Testes(unittest.TestCase):
    def setUp(self):
        self.antes = dict(po.PISTAS)
        po.PISTAS[99] = {"nome": "Sintética", "procurar": "x", "osm": {"tipo": "way", "ids": [10, 11, 12]}}

    def tearDown(self):
        po.PISTAS.clear()
        po.PISTAS.update(self.antes)

    def test_juntar_vias_em_qualquer_sentido(self):
        self.assertEqual(po.juntar_vias([[1, 2, 3], [5, 4, 3], [5, 6, 1]]), [1, 2, 3, 4, 5, 6])

    def test_juntar_vias_recusa_aberto_soltas_e_ramos(self):
        with self.assertRaisesRegex(po.ErroPista, "não fecha"):
            po.juntar_vias([[1, 2, 3], [3, 4]])
        with self.assertRaisesRegex(po.ErroPista, "não ligam"):
            po.juntar_vias([[1, 2, 1], [7, 8]])
        with self.assertRaisesRegex(po.ErroPista, "ramos"):
            po.juntar_vias([[1, 2], [2, 3], [2, 4], [3, 1]])
        with self.assertRaises(po.ErroPista):
            po.juntar_vias([])

    def test_simplificar_tira_pontos_numa_reta(self):
        m = [(float(i), 0.0) for i in range(11)]
        self.assertEqual(po.simplificar(list(range(11)), m, 0.5), [0, 10])
        m[5] = (5.0, 3.0)
        # Um pico: ficam o pico e os dois vizinhos (que já saem da reta 0–5 e 5–10).
        self.assertEqual(po.simplificar(list(range(11)), m, 0.5), [0, 4, 5, 6, 10])

    def test_ler_resposta_gera_entrada_valida(self):
        e = po.ler_resposta(resposta_sintetica(curvas={1: 5, 2: 30}), 99)
        self.assertEqual(e["pista"], 99)
        self.assertEqual(e["extraido_em"], "2026-12-01")
        self.assertEqual(e["osm"], {"tipo": "way", "ids": [10, 11, 12]})
        self.assertTrue(po.PONTOS_MIN <= len(e["lonlat"]) <= 60)
        self.assertEqual([c[0] for c in e["curvas"]], [1, 2])
        # Sem o último ponto repetido (o contorno fecha implicitamente).
        self.assertNotEqual(e["lonlat"][0], e["lonlat"][-1])

    def test_ler_resposta_pela_relacao(self):
        r = resposta_sintetica()
        r["elements"].append({"type": "relation", "id": 7, "members": [{"type": "way", "ref": i, "role": ""} for i in (10, 11, 12)]})
        po.PISTAS[99]["osm"] = {"tipo": "relation", "ids": [7]}
        self.assertEqual(len(po.ler_resposta(r, 99)["lonlat"]) > 0, True)

    def test_ler_resposta_recusa_dados_em_falta(self):
        r = resposta_sintetica()
        r["elements"] = [e for e in r["elements"] if e.get("id") != 11]
        with self.assertRaisesRegex(po.ErroPista, "vias em falta"):
            po.ler_resposta(r, 99)
        po.PISTAS[99]["osm"] = None
        with self.assertRaisesRegex(po.ErroPista, "em preparação"):
            po.ler_resposta(resposta_sintetica(), 99)

    def test_validar_recusa_traçado_espalhado(self):
        e = po.ler_resposta(resposta_sintetica(), 99)
        e["lonlat"].append([1.0, 0.0])  # ~111 km
        with self.assertRaisesRegex(po.ErroPista, "20 km"):
            po.validar(e)

    def test_gravar_substitui_a_mesma_pista(self):
        with tempfile.TemporaryDirectory() as d:
            f = Path(d) / "pistas.json"
            e = po.ler_resposta(resposta_sintetica(), 99)
            po.gravar(e, f)
            po.gravar(e, f)
            dados = json.loads(f.read_text(encoding="utf-8"))
            self.assertEqual(dados["licenca"], "ODbL-1.0")
            self.assertEqual(len(dados["pistas"]), 1)
            self.assertNotIn({"jogo": "f1-25", "pista": 99}, dados["em_preparacao"])
            self.assertIn({"jogo": "f1-25", "pista": 5}, dados["em_preparacao"])

    def test_ficheiro_do_site_so_tem_pistas_validas(self):
        dados = po.ler_ficheiro()
        for p in dados["pistas"]:
            po.validar(p)
            cfg = self.antes.get(p["pista"], {})
            base = self.antes.get(cfg.get("inversa_de"), {}) if cfg.get("inversa_de") is not None else cfg
            self.assertIsNotNone(base.get("osm"), f"pista {p['pista']} sem ids do OSM no script")
        bruto = json.loads(po.FICHEIRO.read_text(encoding="utf-8"))
        self.assertEqual(bruto["licenca"], "ODbL-1.0")
        self.assertIn("OpenStreetMap", bruto["atribuicao"])

    def test_validar_igual_ao_site(self):
        e = po.ler_resposta(resposta_sintetica(), 99)
        for campo, mau in [("pista", "5"), ("pista", True), ("nome", None), ("osm", {"tipo": "node", "ids": [1]}),
                           ("osm", {"tipo": "way", "ids": []}), ("curvas", [[1, 999, 0]]), ("curvas", [[1, 0, 0], [1, 0, 0]])]:
            with self.assertRaises(po.ErroPista, msg=f"{campo}={mau}"):
                po.validar({**e, campo: mau})
        with self.assertRaises(po.ErroPista):
            po.validar({**e, "lonlat": e["lonlat"] + [[float("nan"), 0.0]]})

    def test_relacao_com_um_so_id(self):
        po.PISTAS[99]["osm"] = {"tipo": "relation", "ids": [7, 8]}
        with self.assertRaisesRegex(po.ErroPista, "um só id"):
            po.ler_resposta(resposta_sintetica(), 99)

    def test_ficheiro_lista_as_pistas_em_preparacao(self):
        bruto = json.loads(po.FICHEIRO.read_text(encoding="utf-8"))
        del po.PISTAS[99]  # a pista sintética do setUp não conta
        self.assertEqual(bruto, po.ler_ficheiro(), "correr: python3 scripts/pistas_osm.py atualizar")

    def test_circuito_de_rua_junta_por_grafo(self):
        nos, vias = circuito_de_rua()
        ll = {n["id"]: (n["lon"], n["lat"]) for n in nos}
        with self.assertRaises(po.ErroPista):
            po.juntar_vias(vias)  # pelas pontas não liga
        c = po.juntar_grafo(vias, ll)
        self.assertEqual(len(set(c)), len(c))
        self.assertAlmostEqual(po.perimetro_m([ll[n] for n in c]), 3200.0, delta=1.0)  # sem as ruas de fora

    def test_circuito_de_rua_com_falha_pequena(self):
        nos, vias = circuito_de_rua(falha_m=12.0)
        ll = {n["id"]: (n["lon"], n["lat"]) for n in nos}
        c = po.juntar_grafo(vias, ll)
        self.assertAlmostEqual(po.perimetro_m([ll[n] for n in c]), 3200.0, delta=1.0)
        # Uma falha maior do que a ponte: não inventa a ligação.
        nos, vias = circuito_de_rua(falha_m=80.0)
        ll = {n["id"]: (n["lon"], n["lat"]) for n in nos}
        with self.assertRaisesRegex(po.ErroPista, "nenhum contorno"):
            po.juntar_grafo(vias, ll)

    def test_grafo_com_ramo_nao_escolhe(self):
        nos, vias = circuito_de_rua()
        ll = {n["id"]: (n["lon"], n["lat"]) for n in nos}
        # Uma rua em diagonal entre os cantos (0, 0) e (800, 800): dois caminhos possíveis.
        k = math.pi / 180 * po.R_TERRA
        perto = lambda x, z: min(ll, key=lambda n: math.hypot(ll[n][0] * k - x, -ll[n][1] * k - z))
        vias.append([perto(0, 0), perto(800, 800)])
        with self.assertRaisesRegex(po.ErroPista, "ramos"):
            po.juntar_grafo(vias, ll)

    def test_comprimento_oficial(self):
        nos, vias = circuito_de_rua()
        el = nos + [{"type": "way", "id": 70 + i, "nodes": v} for i, v in enumerate(vias)]
        el.append({"type": "relation", "id": 7, "members": [{"type": "way", "ref": 70 + i, "role": ""} for i in range(len(vias))]})
        r = {"osm3s": {"timestamp_osm_base": "2026-12-01T10:00:00Z"}, "elements": el}
        po.PISTAS[99] = {"nome": "Rua", "procurar": "x", "osm": {"tipo": "relation", "ids": [7]}, "juntar": "grafo", "comprimento_m": 3200}
        # Passa o comprimento (3200 m) e só pára depois, na validação: um quadrado simplificado
        # fica com 4 pontos, menos do que os 10 que o site exige.
        with self.assertRaisesRegex(po.ErroPista, "4 pontos"):
            po.ler_resposta(r, 99)
        po.PISTAS[99]["comprimento_m"] = 3337  # mais de 1 % de diferença
        with self.assertRaisesRegex(po.ErroPista, "1 %"):
            po.ler_resposta(r, 99)

    def test_inversas_sao_a_normal_ao_contrario(self):
        e = po.ler_resposta(resposta_sintetica(curvas={3: 10}), 99)
        po.PISTAS[98] = {"nome": "Sintética (Reverse)", "inversa_de": 99, "osm": None}
        ps = po.com_inversas([e])
        inv = next(p for p in ps if p["pista"] == 98)
        self.assertEqual(inv["lonlat"], e["lonlat"][::-1])
        self.assertEqual(inv["curvas"], [], "a numeração do OSM é a do sentido normal")
        self.assertEqual(inv["osm"], e["osm"])
        po.validar(inv)
        # Sem a normal, não há invertida; e uma invertida antiga é refeita, nunca copiada.
        self.assertEqual([p["pista"] for p in po.com_inversas([])], [])
        velha = {**inv, "lonlat": e["lonlat"]}
        self.assertEqual(next(p for p in po.com_inversas([e, velha]) if p["pista"] == 98)["lonlat"], e["lonlat"][::-1])
        del po.PISTAS[98]

    def test_consultas(self):
        self.assertIn("way(id:1,2)", po.consulta_gerar({"tipo": "way", "ids": [1, 2]}))
        self.assertIn("relation(id:7)", po.consulta_gerar({"tipo": "relation", "ids": [7]}))
        self.assertIn('"name"~"Monza",i', po.consulta_procurar('Mon"za\\'))


if __name__ == "__main__":
    unittest.main()
