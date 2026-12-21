"""Testes do scripts/latest_json.py:  python3 -m unittest scripts/test_latest_json.py"""
import base64
import importlib.util
import pathlib
import unittest

spec = importlib.util.spec_from_file_location("latest_json", pathlib.Path(__file__).with_name("latest_json.py"))
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


def caixa(id8, resto=32):
    """Uma chave/assinatura no formato do Tauri (base64 do texto do minisign)."""
    corpo = base64.b64encode(b"Ed" + id8 + b"\0" * resto).decode()
    return base64.b64encode(f"untrusted comment: x\n{corpo}\n".encode()).decode()


class Testes(unittest.TestCase):
    def test_assinatura_tem_de_ser_da_chave_publica(self):
        pub = caixa(b"12345678")
        m.gerar("1.0.0", "a.exe", caixa(b"12345678", 64), "", False, "D/R", pub)
        with self.assertRaises(ValueError):
            m.gerar("1.0.0", "a.exe", caixa(b"87654321", 64), "", False, "D/R", pub)
        with self.assertRaises(ValueError):
            m.gerar("1.0.0", "a.exe", "isto-nao-e-base64!", "", False, "D/R", pub)

    def test_formato_do_atualizador(self):
        d = m.gerar("0.2.0", "LapsMate_0.2.0_x64-setup.exe", "assin\n", " Mais rápido. ", True, "Dono/Repo")
        self.assertEqual(d["version"], "0.2.0")
        self.assertEqual(d["notes"], "Mais rápido.")
        self.assertTrue(d["seguranca"])
        p = d["platforms"]["windows-x86_64-nsis"]
        self.assertEqual(p["signature"], "assin")
        self.assertEqual(p["url"], "https://github.com/Dono/Repo/releases/download/app-v0.2.0/LapsMate_0.2.0_x64-setup.exe")
        self.assertEqual(d["platforms"]["windows-x86_64"], p)
        self.assertRegex(d["pub_date"], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$")

    def test_recusa_o_que_e_estranho(self):
        for args in [
            ("v0.2.0", "a.exe", "s", "", False, "D/R"),
            ("0.2.0-beta.1", "a.exe", "s", "", False, "D/R"),
            ("0.02.0", "a.exe", "s", "", False, "D/R"),
            ("0.2.0", "a b.exe", "s", "", False, "D/R"),
            ("0.2.0", "a.exe", "  ", "", False, "D/R"),
            ("0.2.0", "a.exe", "s", "", False, "D/R/x"),
        ]:
            with self.assertRaises(ValueError, msg=args):
                m.gerar(*args)

    def test_notas_cortadas(self):
        self.assertEqual(len(m.gerar("1.0.0", "a.exe", "s", "x" * 5000, False, "D/R")["notes"]), 2000)


if __name__ == "__main__":
    unittest.main()
