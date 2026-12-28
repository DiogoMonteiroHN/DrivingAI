#!/usr/bin/env python3
"""Regrava o modelo do reconhecimento de voz para gastar menos memória no PC do piloto.

    python3 scripts/voz/modelo_leve.py parakeet-tdt-0.6b-v3-Q4_K_M.gguf parakeet-tdt-0.6b-v3-Q4_K_M-leve.gguf

O ficheiro de origem é o Parakeet TDT 0.6b v3 da NVIDIA em GGUF e quantizado (Q4_K_M), de
`handy-computer/parakeet-tdt-0.6b-v3-gguf` no Hugging Face (CC-BY-4.0, que obriga a dizer que o
ficheiro foi alterado). 48 tabelas dele (`conv.pointwise1/2`) estão em F16, e a biblioteca
transcribe-cpp 0.6 copia-as para F32 ao abrir: 151 MB no ficheiro passam a 302 MB de memória.
Regravadas em Q8_0, usa-as como estão. Só mudam essas 48; o resto copia-se byte a byte.

Medido em Linux, com uma thread: a memória própria desce de cerca de 410 para cerca de 110 MB, com
o mesmo tempo por frase e a mesma percentagem de frases percebidas. Sai sempre o mesmo ficheiro:
confere-se o SHA-256 da entrada e o da saída. Precisa do numpy."""
import hashlib
import math
import pathlib
import re
import struct
import sys

import numpy as np

ORIGEM_SHA256 = "b68557be1e3c40207fd7c4bd9d63f1d3316b963f15325bfb0cc16a8bb0ffd181"
LEVE_SHA256 = "20e09a817a8bbffdb24acf75595a7634227e8860ff5b4716df139c72940de3ea"
TABELAS = 48

ALINHAMENTO = 32  # o do formato, quando o ficheiro não diz outro (este não diz)
F32, F16, Q8_0, Q4_K = 0, 1, 8, 12
# Tipo da tabela: (valores por bloco, bytes por bloco).
BLOCO = {F32: (1, 4), F16: (1, 2), Q8_0: (32, 34), Q4_K: (256, 144)}
PARA_Q8 = re.compile(rb"conv\.pointwise[12]\.weight$")
# Bytes de cada tipo de valor dos metadados do GGUF; 8 é texto e 9 é lista.
VALOR = {0: 1, 1: 1, 2: 2, 3: 2, 4: 4, 5: 4, 6: 4, 7: 1, 10: 8, 11: 8, 12: 8}


def alinhado(n):
    return (n + ALINHAMENTO - 1) // ALINHAMENTO * ALINHAMENTO


class Leitor:
    def __init__(self, f):
        self.f = f

    def num(self, formato):
        return struct.unpack("<" + formato, self.f.read(struct.calcsize("<" + formato)))[0]

    def texto(self):
        return self.f.read(self.num("Q"))

    def salta(self, tipo):
        if tipo == 8:
            self.texto()
        elif tipo == 9:
            de, quantos = self.num("I"), self.num("Q")
            for _ in range(quantos):
                self.salta(de)
        else:
            self.f.seek(VALOR[tipo], 1)


def ler(f):
    """(versão, n.º de metadados, os bytes deles, [(nome, dimensões, tipo, início)], início dos dados)."""
    r = Leitor(f)
    if f.read(4) != b"GGUF":
        raise ValueError("não é um ficheiro GGUF")
    versao, n_tabelas, n_meta = r.num("I"), r.num("Q"), r.num("Q")
    ini = f.tell()
    for _ in range(n_meta):
        if r.texto() == b"general.alignment":
            raise ValueError("alinhamento próprio: este programa só sabe o de omissão")
        r.salta(r.num("I"))
    fim = f.tell()
    f.seek(ini)
    meta = f.read(fim - ini)
    tabelas = []
    for _ in range(n_tabelas):
        nome = r.texto()
        dims = [r.num("Q") for _ in range(r.num("I"))]
        tipo = r.num("I")
        tabelas.append((nome, dims, tipo, r.num("Q")))
    return versao, n_meta, meta, tabelas, alinhado(f.tell())


def bytes_de(dims, tipo):
    por_bloco, tamanho = BLOCO[tipo]
    return math.prod(dims) // por_bloco * tamanho


def q8_0(valores):
    """Blocos de 32 valores: a escala em F16 e 32 inteiros de 8 bits, como o ggml faz."""
    x = valores.astype(np.float32).reshape(-1, 32)
    escala = np.abs(x).max(1) / 127
    inverso = np.where(escala > 0, 1 / np.where(escala > 0, escala, 1), 0)
    y = x * inverso[:, None]
    b = np.empty((len(x), 34), np.uint8)
    b[:, :2] = escala.astype("<f2").view(np.uint8).reshape(-1, 2)
    b[:, 2:] = (np.sign(y) * np.floor(np.abs(y) + 0.5)).astype(np.int8).view(np.uint8)
    return b.tobytes()


def converter(origem, destino):
    """Escreve o ficheiro leve e devolve quantas tabelas mudaram."""
    with open(origem, "rb") as f:
        versao, n_meta, meta, tabelas, dados = ler(f)
    velho = np.memmap(origem, np.uint8, "r")
    novas, pos = [], 0
    for nome, dims, tipo, ini in tabelas:
        muda = PARA_Q8.search(nome) is not None
        if muda and (tipo != F16 or dims[0] != 1 or math.prod(dims) % 32):
            raise ValueError(f"tabela inesperada: {nome.decode()} {dims} tipo {tipo}")
        # A dimensão 1 à frente é da convolução: sem ela é uma multiplicação de matrizes, que o Q8_0 aceita.
        dims_novas, tipo_novo = (dims[1:], Q8_0) if muda else (dims, tipo)
        tamanho = bytes_de(dims_novas, tipo_novo)
        novas.append((nome, dims_novas, tipo_novo, pos, tamanho, dados + ini, bytes_de(dims, tipo), muda))
        pos = alinhado(pos + tamanho)
    with open(destino, "wb") as g:
        g.write(b"GGUF" + struct.pack("<IQQ", versao, len(tabelas), n_meta) + meta)
        for nome, dims, tipo, pos, *_ in novas:
            g.write(struct.pack("<Q", len(nome)) + nome + struct.pack("<I", len(dims)))
            g.write(struct.pack(f"<{len(dims)}Q", *dims) + struct.pack("<IQ", tipo, pos))
        g.write(b"\0" * (-g.tell() % ALINHAMENTO))
        base = g.tell()
        for _, _, _, pos, tamanho, onde, velhos, muda in novas:
            g.write(b"\0" * (base + pos - g.tell()))
            corpo = velho[onde : onde + velhos].tobytes()
            corpo = q8_0(np.frombuffer(corpo, "<f2")) if muda else corpo
            assert len(corpo) == tamanho
            g.write(corpo)
    return sum(n[-1] for n in novas)


def sha256(caminho):
    with open(caminho, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    origem, destino = map(pathlib.Path, sys.argv[1:])
    if sha256(origem) != ORIGEM_SHA256:
        sys.exit(f"{origem}: não é o ficheiro de origem esperado")
    mudadas = converter(origem, destino)
    if mudadas != TABELAS or sha256(destino) != LEVE_SHA256:
        destino.unlink()
        sys.exit(f"saiu um ficheiro diferente do esperado ({mudadas} tabelas mudadas): apaguei-o")
    print(f"{destino}: {destino.stat().st_size} bytes, SHA-256 {LEVE_SHA256}")


if __name__ == "__main__":
    main()
