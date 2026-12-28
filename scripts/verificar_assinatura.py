#!/usr/bin/env python3
"""Confere a assinatura de um instalador como as apps instaladas a conferem, antes de o publicar.

    python3 scripts/verificar_assinatura.py --instalador X-setup.exe --assinatura X-setup.exe.sig \\
        --versao 0.2.5 --conf agent/app/tauri.conf.json

A assinatura é do minisign (Ed25519 sobre o BLAKE2b-512 do ficheiro) e traz a versão no comentário
assinado. Uma que as apps recusassem só se via depois de oferecida a todos. Precisa do openssl 3."""
import argparse
import base64
import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile

# Uma chave pública Ed25519 em DER é este prefixo e os 32 bytes dela.
DER_ED25519 = bytes.fromhex("302a300506032b6570032100")


def linhas(caixa_b64):
    return base64.b64decode(caixa_b64.strip(), validate=True).decode("utf-8").splitlines()


def confere(publica, mensagem, assinatura):
    with tempfile.TemporaryDirectory() as p:
        chave, msg, sig = (pathlib.Path(p, n) for n in ("chave", "msg", "sig"))
        chave.write_bytes(DER_ED25519 + publica)
        msg.write_bytes(mensagem)
        sig.write_bytes(assinatura)
        cmd = ["openssl", "pkeyutl", "-verify", "-pubin", "-keyform", "DER", "-inkey", chave, "-rawin", "-in", msg, "-sigfile", sig]
        return subprocess.run(cmd, capture_output=True).returncode == 0


def verificar(instalador, assinatura_b64, chave_b64, versao):
    """`ValueError` se uma app instalada fosse recusar este ficheiro."""
    chave = base64.b64decode(linhas(chave_b64)[1], validate=True)
    _, corpo, comentario, global_ = linhas(assinatura_b64)[:4]
    corpo, global_ = base64.b64decode(corpo, validate=True), base64.b64decode(global_, validate=True)
    if len(chave) != 42 or len(corpo) != 74 or len(global_) != 64:
        raise ValueError("chave ou assinatura com um tamanho estranho")
    if corpo[:2] != b"ED":
        raise ValueError("assinatura de um tipo que a app não aceita")
    if corpo[2:10] != chave[2:10]:
        raise ValueError("a assinatura é de outra chave")
    with open(instalador, "rb") as f:
        resumo = hashlib.file_digest(f, "blake2b").digest()
    if not confere(chave[10:], resumo, corpo[10:]):
        raise ValueError("a assinatura não é deste ficheiro")
    texto = comentario.removeprefix("trusted comment: ")
    if not confere(chave[10:], corpo[10:] + texto.encode(), global_):
        raise ValueError("o comentário assinado foi mudado")
    if f"version:{versao}" not in texto.split("\t"):
        raise ValueError(f"a versão assinada não é a {versao}: {texto}")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--instalador", required=True)
    p.add_argument("--assinatura", required=True)
    p.add_argument("--versao", required=True)
    p.add_argument("--conf", required=True)
    a = p.parse_args()
    try:
        conf = json.loads(pathlib.Path(a.conf).read_text(encoding="utf-8"))
        verificar(a.instalador, pathlib.Path(a.assinatura).read_text(encoding="utf-8"), conf["plugins"]["updater"]["pubkey"], a.versao)
    except (OSError, ValueError, KeyError, IndexError) as e:
        sys.exit(f"::error::{e}")
    print(f"assinatura da {a.versao} válida com a chave da app")


if __name__ == "__main__":
    main()
