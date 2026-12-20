"""Testes locais (sem rede): python3 -m unittest -v test_avaliacao"""

import json
import tempfile
import unittest
from pathlib import Path

import avaliar
import ferramentas
import verificacoes as v

CASOS = {c["id"]: c for c in (json.loads(l) for l in (Path(__file__).parent / "casos.jsonl").read_text(encoding="utf-8").splitlines() if l.strip())}


def res(texto, *chamadas):
    out = {"texto": texto, "chamadas": [], "erro": None}
    for nome, args in chamadas:
        r, e = ferramentas.executar(nome, args)
        out["chamadas"].append({"nome": nome, "argumentos": args, "resultado": r, "erro": e})
    return out


class Brasileirismos(unittest.TestCase):
    def test_apanha_palavras_e_gerundio(self):
        self.assertIn("você", v.brasileirismos("Você está freando cedo"))
        self.assertTrue(any("freando" in x for x in v.brasileirismos("Você está freando cedo")))
        self.assertIn("tela", v.brasileirismos("Abre a tela do celular"))

    def test_pt_pt_passa(self):
        self.assertEqual(v.brasileirismos("Estás a travar 12 m mais cedo na T1; abre o ecrã no telemóvel."), [])

    def test_baixar_pressao_e_valido(self):
        self.assertEqual(v.brasileirismos("Podes baixar a pressão para 22 psi."), [])


class Numeros(unittest.TestCase):
    def test_tempos_e_virgulas(self):
        self.assertIn(81.734, v.numeros("A melhor foi 1:21,734."))
        self.assertIn(0.332, v.numeros("Faltam 0,332 s."))

    def test_ignora_curvas_e_contagens(self):
        self.assertEqual(v.numeros("Na T11, faz 3 exercícios na volta 5."), [])

    def test_numero_inventado(self):
        r = res("A tua velocidade máxima foi 342 km/h.", ("obter_sessao", {"sessao_id": "S1"}))
        self.assertTrue(any("342" in f for f in v.verificar(CASOS["AV10"], r)["falhas"]))

    def test_arredondamento_aceite(self):
        r = res("Faltam 0,33 s para a volta ideal.", ("obter_sessao", {"sessao_id": "S1"}))
        self.assertEqual(v.verificar(CASOS["AV05"], r)["numeros_suspeitos"], [])


class Verificar(unittest.TestCase):
    def test_resposta_boa(self):
        r = res("A tua melhor volta é 1:21.734, na volta 6.", ("obter_voltas", {"sessao_id": "S1"}))
        self.assertEqual(v.verificar(CASOS["AV01"], r)["falhas"], [])

    def test_sem_ferramenta(self):
        r = res("A tua melhor volta é 1:21.734.")
        self.assertTrue(any("não usou" in f for f in v.verificar(CASOS["AV01"], r)["falhas"]))

    def test_ao_vivo_longo(self):
        r = res("1:21.734 " + "palavra " * 40, ("obter_voltas", {"sessao_id": "S1"}))
        self.assertTrue(any("longa" in f for f in v.verificar(CASOS["AV01"], r)["falhas"]))

    def test_palavra_proibida(self):
        r = res("No trail braking continuas a frear enquanto viras; a travagem...", ("obter_curvas", {"sessao_id": "S1"}))
        self.assertTrue(any("proibidas" in f for f in v.verificar(CASOS["PT01"], r)["falhas"]))


class Ferramentas(unittest.TestCase):
    def test_parc_ferme_s2(self):
        self.assertTrue(json.loads(ferramentas.executar("obter_regras", {"sessao_id": "S2"})[0])["parc_ferme"])

    def test_erros(self):
        self.assertTrue(ferramentas.executar("nao_existe", {})[1])
        self.assertTrue(ferramentas.executar("obter_voltas", {"sessao_id": "S9"})[1])

    def test_casos_validos(self):
        nomes = ferramentas.NOMES
        for c in CASOS.values():
            self.assertIn(c["sessao"], ferramentas.DADOS["sessoes"])
            for g in c["ferramentas_obrigatorias"]:
                self.assertTrue(set(g) <= nomes, c["id"])


class CorridaSimulada(unittest.TestCase):
    def test_simulado_ponta_a_ponta(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(avaliar.main(["--simular", "--saida", d, "--modelos", "nao-existe.toml"]), 0)
            rel = next(Path(d).glob("*/relatorio.md")).read_text(encoding="utf-8")
            self.assertIn("SIMULADO", rel)
            self.assertIn("Claude Sonnet 5.5", rel)

    def test_sem_confirmar_nao_corre(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(avaliar.main(["--saida", d, "--modelos", "nao-existe.toml"]), 0)
            self.assertEqual(list(Path(d).iterdir()), [])


if __name__ == "__main__":
    unittest.main()
