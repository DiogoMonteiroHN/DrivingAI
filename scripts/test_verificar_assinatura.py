"""Testes do scripts/verificar_assinatura.py:  python3 -m unittest scripts/test_verificar_assinatura.py"""
import base64
import hashlib
import importlib.util
import pathlib
import subprocess
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("verificar_assinatura", pathlib.Path(__file__).with_name("verificar_assinatura.py"))
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

ID = b"12345678"


def b64(b):
    return base64.b64encode(b).decode()


class Testes(unittest.TestCase):
    """Com uma chave feita na hora, que não serve para mais nada."""

    def setUp(self):
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.p = pathlib.Path(pasta.name)
        self.pem = self.p / "k.pem"
        self.openssl("genpkey", "-algorithm", "ed25519", "-out", self.pem)
        publica = self.openssl("pkey", "-in", self.pem, "-pubout", "-outform", "DER")[-32:]
        self.chave = b64(f"untrusted comment: x\n{b64(b'Ed' + ID + publica)}\n".encode())
        self.exe = self.p / "a-setup.exe"
        self.exe.write_bytes(b"instalador inventado")

    def openssl(self, *args):
        return subprocess.run(["openssl", *args], check=True, capture_output=True).stdout

    def assina(self, b):
        (self.p / "m").write_bytes(b)
        return self.openssl("pkeyutl", "-sign", "-inkey", self.pem, "-rawin", "-in", self.p / "m")

    def assinatura(self, comentario="timestamp:1\tfile:a-setup.exe\tversion:0.2.5", trocado=None, id8=ID):
        s = self.assina(hashlib.blake2b(self.exe.read_bytes()).digest())
        g = self.assina(s + comentario.encode())
        return b64(f"untrusted comment: x\n{b64(b'ED' + id8 + s)}\ntrusted comment: {trocado or comentario}\n{b64(g)}\n".encode())

    def test_aceita_a_certa(self):
        m.verificar(self.exe, self.assinatura(), self.chave, "0.2.5")

    def test_recusa_o_que_a_app_recusaria(self):
        certa = self.assinatura()
        for sig, versao, porque in [
            (certa, "0.2.6", "versão assinada"),
            (certa, "0.2", "versão assinada"),
            (self.assinatura("timestamp:1\tfile:a"), "0.2.5", "versão assinada"),
            (self.assinatura(trocado="timestamp:1\tfile:a-setup.exe\tversion:0.2.6"), "0.2.6", "comentário"),
            (self.assinatura(id8=b"87654321"), "0.2.5", "outra chave"),
        ]:
            with self.assertRaisesRegex(ValueError, porque):
                m.verificar(self.exe, sig, self.chave, versao)
        self.exe.write_bytes(b"outro instalador")
        with self.assertRaisesRegex(ValueError, "não é deste ficheiro"):
            m.verificar(self.exe, certa, self.chave, "0.2.5")


if __name__ == "__main__":
    unittest.main()
