#!/usr/bin/env python3
"""Prontidão de cada língua (passo 6.7): o que falta para a poder abrir (beta ou ativa).

Lê só o repositório (não usa a rede nem a base de dados) e escreve
web/src/i18n/prontidao.json, que a página Super Admin → Línguas mostra e que a ação de mudar o
estado volta a consultar (só deixa passar a beta/ativa uma língua pronta).

Para cada língua do registo da voz (agent/voice/locales.yaml) e do site (web/src/i18n/linguas.ts):
  - site: dicionário web/src/i18n/dictionaries/<caminho>.json com todas as chaves do pt.json, sem
    textos vazios;
  - legal: páginas legais web/src/legal/<caminho>.ts;
  - app: coluna da língua em todas as tabelas de docs/localizacao/textos-app.md, sem células vazias;
  - motor: o mesmo em docs/localizacao/textos-motor.md;
  - voz: cada pedaço do catálogo agent/voice/catalog/<código>.yaml gravado e atual (mesma regra de
    scripts/voz/verificar_cobertura.py: no manifest com o mesmo hash e o ficheiro em Opus), e o
    catálogo com tantos pedaços como o de pt-PT;
  - suspeitos: pedaços que o Whisper marcou e ainda ninguém regravou nem aprovou ao ouvido
    (agent/voice/<código>/verificacao.json). São só aviso; bloqueia só não haver verificação.
    Limite: o ficheiro não diz que pedaços foram ouvidos, por isso não prova que todos foram.
A voz da conversa (ElevenLabs, tabela voz_config) não está no repositório: a página lê-a da base
de dados.

Uso:  python3 scripts/prontidao-linguas.py            (escreve o ficheiro)
      python3 scripts/prontidao-linguas.py --verificar (sai com 1 se o ficheiro estiver desatualizado)
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

import yaml

RAIZ = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(RAIZ / "scripts" / "voz"))
from gerar_biblioteca import PASTA_VOZ, carregar_catalogo, hash_pedaco  # noqa: E402

SAIDA = RAIZ / "web" / "src" / "i18n" / "prontidao.json"
DICIONARIOS = RAIZ / "web" / "src" / "i18n" / "dictionaries"
LEGAL = RAIZ / "web" / "src" / "legal"
REGISTO_SITE = RAIZ / "web" / "src" / "i18n" / "linguas.ts"
TEXTOS = {"app": RAIZ / "docs/localizacao/textos-app.md", "motor": RAIZ / "docs/localizacao/textos-motor.md"}
REFERENCIA = "pt-PT"
CODIGO = re.compile(r"^[a-z]{2}-[A-Z]{2}$")


def caminhos_do_site() -> dict[str, str]:
    """código → caminho curto, lidos de linguas.ts (pares caminho/código de cada entrada)."""
    t = REGISTO_SITE.read_text(encoding="utf-8")
    pares = re.findall(r'caminho:\s*"([a-z]{2})",[^}]*?codigo:\s*"([a-z]{2}-[A-Z]{2})"', t, re.S)
    return {c: p for p, c in pares}


def chaves(o: object, prefixo: str = "") -> dict[str, object]:
    """Chaves planas (a.b.c), também dentro das listas (a.0.b): cada texto conta."""
    if isinstance(o, dict):
        r: dict[str, object] = {}
        for k, v in o.items():
            r.update(chaves(v, f"{prefixo}{k}."))
        return r
    if isinstance(o, list):
        r = {}
        for i, v in enumerate(o):
            r.update(chaves(v, f"{prefixo}{i}."))
        return r
    return {prefixo[:-1]: o}


def site(caminho: str | None, ref: dict[str, object]) -> int:
    """Chaves do pt.json em falta (ou vazias) no dicionário da língua; todas se não houver."""
    if not caminho or not (DICIONARIOS / f"{caminho}.json").exists():
        return len(ref)
    d = chaves(json.loads((DICIONARIOS / f"{caminho}.json").read_text(encoding="utf-8")))
    return sum(
        1 for k, v in ref.items()
        # Vazio no pt.json de propósito (ex.: um motivo "ok" sem texto) pode ficar vazio nas outras.
        if k not in d or (isinstance(v, str) and v.strip() and not (isinstance(d[k], str) and d[k].strip()))
    )


def tabela(md: Path, codigo: str) -> int:
    """Células vazias (ou coluna em falta) da língua nas tabelas do ficheiro. Sem nenhuma tabela
    com códigos de língua no cabeçalho, falha (senão todas as línguas pareceriam completas)."""
    faltam, col, tabelas = 0, None, 0
    for linha in md.read_text(encoding="utf-8").splitlines():
        if not linha.startswith("|"):
            col = None
            continue
        celulas = [c.strip() for c in linha.strip().strip("|").split("|")]
        if all(re.fullmatch(r":?-{3,}:?", c) for c in celulas):
            continue
        cab = [c.lower() for c in celulas]
        if col is None and any(re.fullmatch(r"[a-z]{2}-[a-z]{2}", c) for c in cab):
            col = cab.index(codigo.lower()) if codigo.lower() in cab else -1
            tabelas += 1
            continue
        if col is None:
            continue
        if col < 0 or col >= len(celulas) or not celulas[col]:
            faltam += 1
    if tabelas == 0:
        raise SystemExit(f"{md.relative_to(RAIZ)}: nenhuma tabela com códigos de língua (pt-PT…) no cabeçalho")
    return faltam


def opus(f: Path) -> bool:
    """Ogg/Opus pelo cabeçalho (o mesmo que o ffprobe dá como "opus", sem o correr 5000 vezes)."""
    try:
        with f.open("rb") as h:
            cab = h.read(64)
    except OSError:
        return False
    return cab.startswith(b"OggS") and b"OpusHead" in cab


def voz(codigo: str, total_ref: int) -> dict[str, int]:
    if not (PASTA_VOZ / "catalog" / f"{codigo}.yaml").exists():
        return {"gravadas": 0, "total": total_ref, "faltam": total_ref}
    cat = carregar_catalogo(codigo)
    fich = PASTA_VOZ / codigo / "manifest.json"
    man = json.loads(fich.read_text(encoding="utf-8"))["frases"] if fich.exists() else {}
    v, scene = dict(cat["voz"]), cat["scene"]
    gravadas = sum(
        1 for f in cat["frases"]
        if (e := man.get(f["id"])) and e.get("hash") == hash_pedaco(f["texto"], v, scene)
        and opus(PASTA_VOZ / codigo / e["ficheiro"])
    )
    total = max(len(cat["frases"]), total_ref)
    return {"gravadas": gravadas, "total": total, "faltam": total - gravadas}


def suspeitos(codigo: str) -> int | None:
    f = PASTA_VOZ / codigo / "verificacao.json"
    if not f.exists():
        return None
    return len(json.loads(f.read_text(encoding="utf-8")).get("suspeitos", {}))


def prontidao() -> dict:
    registo_voz = yaml.safe_load((PASTA_VOZ / "locales.yaml").read_text(encoding="utf-8"))["linguas"]
    cam = caminhos_do_site()
    codigos = sorted({l["codigo"] for l in registo_voz} | set(cam))
    ref = chaves(json.loads((DICIONARIOS / "pt.json").read_text(encoding="utf-8")))
    total_ref = len(carregar_catalogo(REFERENCIA)["frases"])
    linguas = {}
    for c in codigos:
        p = cam.get(c)
        r = {
            "caminho": p,
            "site": {"faltam": site(p, ref)},
            "legal": {"existe": bool(p) and (LEGAL / f"{p}.ts").exists()},
            "app": {"faltam": tabela(TEXTOS["app"], c)},
            "motor": {"faltam": tabela(TEXTOS["motor"], c)},
            "voz": voz(c, total_ref),
            "suspeitos": suspeitos(c),
        }
        # Os suspeitos do Whisper são um aviso (qualidade), não bloqueiam: o pedido é textos e
        # biblioteca completos. Sem verificação nenhuma (ficheiro em falta), bloqueia.
        r["pronta"] = (
            r["site"]["faltam"] == 0 and r["legal"]["existe"] and r["app"]["faltam"] == 0
            and r["motor"]["faltam"] == 0 and r["voz"]["faltam"] == 0 and r["suspeitos"] is not None
        )
        linguas[c] = r
    return {
        "_": "Gerado por scripts/prontidao-linguas.py (não editar à mão). Ver o guia docs/localizacao/NOVA-LINGUA.md.",
        "linguas": linguas,
    }


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--verificar", action="store_true", help="falha se o ficheiro estiver desatualizado")
    a = ap.parse_args()
    texto = json.dumps(prontidao(), ensure_ascii=False, indent=2, sort_keys=True) + "\n"
    if a.verificar:
        atual = SAIDA.read_text(encoding="utf-8") if SAIDA.exists() else ""
        if atual != texto:
            print(f"{SAIDA.relative_to(RAIZ)} desatualizado: corre python3 scripts/prontidao-linguas.py")
            sys.exit(1)
        print("prontidão das línguas: ok")
        return
    SAIDA.write_text(texto, encoding="utf-8")
    print(f"escrito {SAIDA.relative_to(RAIZ)}")


if __name__ == "__main__":
    main()
