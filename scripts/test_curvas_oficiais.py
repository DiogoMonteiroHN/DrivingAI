"""Testes do scripts/curvas_oficiais.py: python3 -m unittest scripts/test_curvas_oficiais.py

Conferem a tabela que vai no repositório (número, ordem, contagem e posição), não só o script."""

import json
import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curvas_oficiais as co  # noqa: E402


class Testes(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tabela = json.loads(co.SAIDA_JSON.read_text(encoding="utf-8"))
        cls.pistas = {p["pista"]: p for p in cls.tabela["pistas"]}

    def test_ordem_contagem_e_dentro_da_volta(self):
        self.assertEqual(set(self.pistas), set(co.CONTAGEM))
        for n, p in self.pistas.items():
            with self.subTest(pista=n):
                m = p["curvas_m"]
                self.assertEqual(len(m), co.CONTAGEM[n])
                self.assertEqual(m, sorted(set(m)))
                self.assertGreater(m[0], 0)
                self.assertLess(m[-1], p["comprimento_m"])
                self.assertLessEqual(len(m), 60)  # o limite da base de dados

    def test_cada_pista_do_f1_25_tem_tabela_ou_uma_razao(self):
        ts = (co.RAIZ / "web" / "src" / "lib" / "pistas.ts").read_text(encoding="utf-8")
        ids = {int(x) for x in re.findall(r"^\s+(\d+): ", ts, re.M)}
        self.assertGreater(len(ids), 20)
        self.assertEqual(ids, set(co.PISTAS) | set(co.SEM_TABELA))
        self.assertFalse(set(co.PISTAS) & set(co.SEM_TABELA))

    def test_os_ficheiros_gerados_estao_em_dia(self):
        tabela = co.gerar()
        self.assertEqual(co.SAIDA_JSON.read_text(encoding="utf-8"), co.em_json(tabela))
        self.assertEqual(co.SAIDA_RUST.read_text(encoding="utf-8"), co.em_rust(tabela))

    def test_comprimento_bate_com_o_oficial(self):
        import pistas_osm as po

        for n, p in self.pistas.items():
            oficial = po.PISTAS[n]["oficial_m"]
            self.assertLessEqual(abs(p["comprimento_m"] / oficial - 1), po.TOLERANCIA_COMPRIMENTO, n)
            self.assertEqual(p["fonte"], po.PISTAS[n]["fonte"])

    def test_sakhir_bate_com_a_volta_real(self):
        # Onde o piloto travou numa volta real de F1 25 em Sakhir (metros desde a meta), e a
        # curva oficial para que travou. A 6 e a 7 são a mesma travagem.
        travagens = {584: 1, 1403: 4, 1826: 6, 2161: 8, 2678: 10, 3346: 11, 4001: 13, 4793: 14}
        curvas = self.pistas[3]["curvas_m"]
        for m, n in travagens.items():
            seguinte = next(i for i, c in enumerate(curvas, 1) if c > m)
            self.assertEqual(seguinte, n, f"travagem aos {m} m")

    def test_lado_errado_ou_curva_a_menos_e_recusado(self):
        tracado = next(p for p in json.loads(co.TRACADOS.read_text(encoding="utf-8"))["pistas"] if p["pista"] == 3)
        conf = dict(co.PISTAS[3])
        conf["curvas"] = conf["curvas"].replace("725D", "725E")
        with self.assertRaisesRegex(ValueError, "curva 1: o traçado não vira"):
            co.posicoes(3, tracado, conf)
        with self.assertRaisesRegex(ValueError, "o mapa oficial tem 15"):
            co.verificar(3, list(range(100, 1500, 100)), 5414)
        with self.assertRaisesRegex(ValueError, "fora de ordem"):
            co.verificar(11, [923, 910, *range(1500, 2400, 100)], 5790)


if __name__ == "__main__":
    unittest.main()
