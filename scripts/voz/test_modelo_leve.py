"""Testes do scripts/voz/modelo_leve.py:  python3 -m unittest scripts/voz/test_modelo_leve.py"""
import importlib.util
import pathlib
import struct
import tempfile
import unittest

import numpy as np

spec = importlib.util.spec_from_file_location("modelo_leve", pathlib.Path(__file__).with_name("modelo_leve.py"))
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


def texto(t):
    return struct.pack("<Q", len(t)) + t


def gguf(tabelas, meta=((b"nome", 8, texto(b"inventado")), (b"lista", 9, struct.pack("<IQ", 8, 2) + texto(b"a") + texto(b"bc")))):
    """Um GGUF pequeno, com valores inventados. `tabelas`: (nome, dimensões, tipo, bytes)."""
    cab = b"GGUF" + struct.pack("<IQQ", 3, len(tabelas), len(meta))
    cab += b"".join(texto(k) + struct.pack("<I", t) + v for k, t, v in meta)
    dados = b""
    for nome, dims, tipo, corpo in tabelas:
        dados += b"\0" * (-len(dados) % 32)
        cab += texto(nome) + struct.pack(f"<I{len(dims)}QIQ", len(dims), *dims, tipo, len(dados))
        dados += corpo
    return cab + b"\0" * (-len(cab) % 32) + dados


class Testes(unittest.TestCase):
    def converte(self, conteudo):
        with tempfile.TemporaryDirectory() as p:
            de, para = pathlib.Path(p, "de"), pathlib.Path(p, "para")
            de.write_bytes(conteudo)
            mudadas = m.converter(de, para)
            with open(para, "rb") as f:
                return mudadas, m.ler(f), para.read_bytes()

    def test_so_mudam_as_tabelas_certas(self):
        x = np.linspace(-1, 1, 128, dtype="<f2")
        x[:32] = 0  # um bloco só de zeros
        outra = np.arange(7, dtype="<f4").tobytes()
        nomes = [b"enc.0.conv.pointwise1.weight", b"enc.0.conv.depthwise.weight", b"enc.0.conv.pointwise1.bias"]
        tabelas = [
            (nomes[0], [1, 64, 2], m.F16, x.tobytes()),
            (nomes[1], [128], m.F16, x.tobytes()),
            (nomes[2], [7], m.F32, outra),
        ]
        mudadas, (versao, n_meta, meta, lidas, base), tudo = self.converte(gguf(tabelas))
        self.assertEqual((mudadas, versao, n_meta), (1, 3, 2))
        self.assertIn(b"inventado", meta)
        self.assertEqual([(n, d, t) for n, d, t, _ in lidas], [(nomes[0], [64, 2], m.Q8_0), (nomes[1], [128], m.F16), (nomes[2], [7], m.F32)])
        self.assertTrue(all(ini % 32 == 0 for *_, ini in lidas))
        corpo = lambda i, n: tudo[base + lidas[i][3] :][:n]
        self.assertEqual(corpo(1, 256), x.tobytes())
        self.assertEqual(corpo(2, 28), outra)
        # Desfeito o Q8_0, cada valor fica a menos de um passo do que era.
        b = np.frombuffer(corpo(0, 4 * 34), np.uint8).reshape(-1, 34)
        escala = b[:, :2].copy().view("<f2").astype(np.float32)
        volta = (b[:, 2:].copy().view(np.int8) * escala).ravel()
        self.assertLess(np.abs(volta - x.astype(np.float32)).max(), 1 / 127)
        self.assertTrue((volta[:32] == 0).all())

    def test_recusa_o_que_nao_conhece(self):
        nome = b"enc.0.conv.pointwise2.weight"
        x = np.zeros(64, "<f2").tobytes()
        for conteudo in [
            b"nada disto",
            gguf([(nome, [64, 1], m.F16, x)]),
            gguf([(nome, [1, 16], m.F16, x[:32])]),
            gguf([], ((b"general.alignment", 4, struct.pack("<I", 64)),)),
        ]:
            with self.assertRaises(ValueError):
                self.converte(conteudo)


if __name__ == "__main__":
    unittest.main()
