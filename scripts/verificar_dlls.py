#!/usr/bin/env python3
"""Confere que a app não precisa das DLLs do Visual C++, que um Windows acabado de instalar pode não ter.

Uso: python3 scripts/verificar_dlls.py <lapsmate.exe>

Lê as DLLs que o executável pede ao abrir e as que só pede quando precisa delas. Até à 0.2.5 pedia a
VCRUNTIME140, a VCRUNTIME140_1 e a MSVCP140: sem elas o Windows não abre a app, e o instalador não as levava.
Sai com erro (código 1) e diz quais são.
"""
import pathlib
import re
import struct
import sys

# As do Visual C++ (com qualquer número e fim: _1, _atomic_wait, d…). A msvcrt.dll, sem número, é do Windows.
VISUAL_C = re.compile(r"^(vcruntime|msvcp|msvcr\d|concrt|vccorlib|vcomp|vcamp|mfc\d|atl\d|ucrtbased)[\w.-]*\.dll$", re.I)


def dlls(b: bytes) -> list[str]:
    """Os nomes das DLLs que o executável (PE de 64 bits) pede."""
    if b[:2] != b"MZ":
        raise ValueError("não é um executável do Windows")
    pe = struct.unpack_from("<I", b, 0x3C)[0]
    if b[pe:pe + 4] != b"PE\0\0":
        raise ValueError("não é um executável do Windows")
    n, tamanho = struct.unpack_from("<H", b, pe + 6)[0], struct.unpack_from("<H", b, pe + 20)[0]
    opcional = pe + 24
    if struct.unpack_from("<H", b, opcional)[0] != 0x20B:
        raise ValueError("não é de 64 bits")
    seccoes = [struct.unpack_from("<IIII", b, opcional + tamanho + 40 * i + 8) for i in range(n)]

    def onde(rva: int) -> int:
        for _, inicio, bytes_, ficheiro in seccoes:
            if inicio <= rva < inicio + bytes_:
                return rva - inicio + ficheiro
        raise ValueError(f"endereço {rva:#x} fora do ficheiro")

    nomes = []
    # Pasta 1: as que pede ao abrir. Pasta 13: as que pede mais tarde. (tamanho da linha, sítio do nome)
    for pasta, linha, nome in ((1, 20, 12), (13, 32, 4)):
        rva = struct.unpack_from("<I", b, opcional + 112 + 8 * pasta)[0]
        if not rva:
            continue
        i = onde(rva)
        while (r := struct.unpack_from("<I", b, i + nome)[0]):
            k = onde(r)
            nomes.append(b[k:b.index(b"\0", k)].decode("ascii"))
            i += linha
    if not nomes:
        raise ValueError("não encontrei nenhuma DLL: o ficheiro não se leu bem")
    return nomes


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    try:
        todas = dlls(pathlib.Path(sys.argv[1]).read_bytes())
    except (OSError, ValueError, struct.error) as e:
        print(f"ERRO: {sys.argv[1]}: {e}")
        return 1
    faltam = sorted({d for d in todas if VISUAL_C.match(d)}, key=str.lower)
    if faltam:
        print(f"ERRO: a app só abre em PCs que já tenham {', '.join(faltam)} (ver agent/.cargo/config.toml)")
        return 1
    print(f"OK: {len(set(todas))} DLLs, nenhuma do Visual C++")
    return 0


if __name__ == "__main__":
    sys.exit(main())
