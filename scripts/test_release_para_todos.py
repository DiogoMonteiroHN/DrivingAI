"""Testes do scripts/release_para_todos.py:  python3 -m unittest scripts/test_release_para_todos.py"""
import importlib.util
import pathlib
import unittest

spec = importlib.util.spec_from_file_location("release_para_todos", pathlib.Path(__file__).with_name("release_para_todos.py"))
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


def release(versao, ensaio=False, **muda):
    exe = f"LapsMate_{versao}_x64-setup.exe"
    return {
        "tag_name": f"app-v{versao}",
        "name": f"LapsMate {versao}",
        "draft": False,
        "prerelease": ensaio,
        "assets": [{"name": n, "state": "uploaded"} for n in (exe, exe + ".sig", "latest.json")],
    } | muda


TODOS = [release("0.2.9"), release("0.2.10", ensaio=True), release("0.2.8"), {"tag_name": "modelo-voz-1", "name": "Ficheiro da voz 1", "draft": False, "prerelease": True, "assets": []}]


class Testes(unittest.TestCase):
    def test_um_ensaio_passa_a_ser_o_de_todos(self):
        # A 0.2.10 é mais nova do que a 0.2.9 (números, e não letras).
        self.assertEqual(m.decidir("0.2.10", TODOS, "app-v0.2.9", False), [])

    def test_voltar_atras_so_a_pedido_e_retira_a_que_falhou(self):
        with self.assertRaisesRegex(ValueError, "mais antiga"):
            m.decidir("0.2.8", TODOS, "app-v0.2.9", False)
        # A 0.2.10, em ensaio, fica como está.
        self.assertEqual(m.decidir("0.2.8", TODOS, "app-v0.2.9", True), ["app-v0.2.9"])
        duas = [release(v) for v in ("0.3.1", "0.3.0", "0.2.8")]
        self.assertEqual(m.decidir("0.2.8", duas, "app-v0.3.1", True), ["app-v0.3.1", "app-v0.3.0"])
        with self.assertRaisesRegex(ValueError, "não é voltar atrás"):
            m.decidir("0.2.10", TODOS, "app-v0.2.9", True)

    def test_pode_repetir_se_o_que_ficou_a_meio(self):
        self.assertEqual(m.decidir("0.2.9", TODOS, "app-v0.2.9", False), [])
        # Já se voltou à 0.2.8, mas a 0.2.9 ainda não se retirou.
        self.assertEqual(m.decidir("0.2.8", TODOS, "app-v0.2.8", True), ["app-v0.2.9"])

    def test_recusa_o_que_nao_serve(self):
        so_exe = [{"name": "LapsMate_0.3.0_x64-setup.exe", "state": "uploaded"}]
        a_meio = [a | {"state": "starter"} for a in release("0.3.0")["assets"]]
        for versao, releases, atual, porque in [
            ("0.2.10", [release("0.2.10", ensaio=True, name="LapsMate 0.2.10 (retirada)")], "app-v0.2.9", "foi retirada"),
            ("0.3.0", TODOS, "app-v0.2.9", "não há nenhum release"),
            ("0.3.0", [release("0.3.0", draft=True)], "app-v0.2.9", "não há nenhum release"),
            ("0.3.0", [release("0.3.0", assets=so_exe)], "app-v0.2.9", "incompleto"),
            ("0.3.0", [release("0.3.0", assets=a_meio)], "app-v0.2.9", "incompleto"),
            ("0.2.10", TODOS, "modelo-voz-1", "devia ser uma da app"),
            ("v0.2.10", TODOS, "app-v0.2.9", "versão inválida"),
            ("0.2.10; rm", TODOS, "app-v0.2.9", "versão inválida"),
        ]:
            for voltar in (False, True):
                with self.assertRaisesRegex(ValueError, porque, msg=(versao, voltar)):
                    m.decidir(versao, releases, atual, voltar)


if __name__ == "__main__":
    unittest.main()
