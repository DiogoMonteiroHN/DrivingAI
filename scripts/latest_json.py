#!/usr/bin/env python3
"""Escreve o `latest.json` que o atualizador da app lê nos Releases do GitHub (passo 1.10).

    python3 scripts/latest_json.py --versao 0.2.0 --instalador LapsMate_0.2.0_x64-setup.exe \\
        --assinatura LapsMate_0.2.0_x64-setup.exe.sig --notas notas.txt [--seguranca] \\
        --repo DiogoMonteiroHN/DrivingAI --saida latest.json

O instalador e a assinatura (`.sig`, gerada pelo `cargo tauri build` com a chave privada)
vão para o release `app-v<versão>`; este ficheiro aponta para eles. `seguranca` é nosso (a
app só deixa adiar 1 h o aviso de uma correção de segurança)."""
import argparse
import base64
import binascii
import datetime
import json
import pathlib
import re
import sys

def id_da_chave(caixa_b64):
    """Os 8 bytes que identificam a chave numa chave pública ou assinatura do Tauri (base64
    do texto do minisign: linha de comentário + base64 de algoritmo(2) + id(8) + resto)."""
    try:
        texto = base64.b64decode(caixa_b64.strip(), validate=True).decode("utf-8")
        linhas = [l for l in texto.splitlines() if l.strip()]
        corpo = base64.b64decode(linhas[1].strip(), validate=True)
    except (binascii.Error, UnicodeDecodeError, IndexError) as e:
        raise ValueError(f"chave ou assinatura ilegível: {e}") from None
    if len(corpo) < 10:
        raise ValueError("chave ou assinatura curta demais")
    return corpo[2:10]


SEMVER = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")


def gerar(versao, instalador, assinatura, notas, seguranca, repo, chave_publica=None):
    if not SEMVER.match(versao):
        raise ValueError(f"versão inválida (só MAIOR.MENOR.CORREÇÃO): {versao}")
    if not re.fullmatch(r"[A-Za-z0-9._-]+", instalador):
        raise ValueError(f"nome do instalador estranho: {instalador}")
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo):
        raise ValueError(f"repositório estranho: {repo}")
    assinatura = assinatura.strip()
    if not assinatura:
        raise ValueError("assinatura vazia")
    # O tauri-cli só AVISA quando a chave privada não é a da pública do tauri.conf.json: um
    # release assim seria recusado por todas as apps instaladas. Aqui falha.
    if chave_publica is not None and id_da_chave(assinatura) != id_da_chave(chave_publica):
        raise ValueError("a assinatura não é da chave pública do tauri.conf.json (chave privada trocada?)")
    url = f"https://github.com/{repo}/releases/download/app-v{versao}/{instalador}"
    plataforma = {"signature": assinatura, "url": url}
    return {
        "version": versao,
        "notes": notas.strip()[:2000],
        "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        # O atualizador procura primeiro `windows-x86_64-nsis` e depois `windows-x86_64`.
        "platforms": {"windows-x86_64-nsis": plataforma, "windows-x86_64": plataforma},
        "seguranca": bool(seguranca),
    }


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--versao", required=True)
    p.add_argument("--instalador", required=True)
    p.add_argument("--assinatura", required=True, help="ficheiro .sig")
    p.add_argument("--notas", required=True, help="ficheiro com o que mudou")
    p.add_argument("--seguranca", action="store_true")
    p.add_argument("--repo", required=True)
    p.add_argument("--saida", required=True)
    p.add_argument("--conf", required=True, help="agent/app/tauri.conf.json (chave pública)")
    a = p.parse_args()
    try:
        conf = json.loads(pathlib.Path(a.conf).read_text(encoding="utf-8"))
        chave = (conf.get("plugins", {}).get("updater", {}).get("pubkey") or "").strip()
        if not chave:
            raise ValueError("falta a chave pública em plugins.updater.pubkey")
        dados = gerar(
            a.versao,
            pathlib.Path(a.instalador).name,
            pathlib.Path(a.assinatura).read_text(encoding="utf-8"),
            pathlib.Path(a.notas).read_text(encoding="utf-8"),
            a.seguranca,
            a.repo,
            chave,
        )
    except (OSError, ValueError) as e:
        sys.exit(f"latest.json: {e}")
    pathlib.Path(a.saida).write_text(json.dumps(dados, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
