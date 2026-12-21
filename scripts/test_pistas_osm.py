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
            self.assertIsNotNone(self.antes.get(p["pista"], {}).get("osm"), f"pista {p['pista']} sem ids do OSM no script")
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

    def test_consultas(self):
        self.assertIn("way(id:1,2)", po.consulta_gerar({"tipo": "way", "ids": [1, 2]}))
        self.assertIn("relation(id:7)", po.consulta_gerar({"tipo": "relation", "ids": [7]}))
        self.assertIn('"name"~"Monza",i', po.consulta_procurar('Mon"za\\'))


if __name__ == "__main__":
    unittest.main()
