#!/usr/bin/env python3
"""Valida as regras em rules/ (YAML) e gera supabase/functions/_shared/regras_dados.ts.

As regras vivem como dados (PLANO §5): rules/<categoria>/<ano>.yaml (regulamento real),
rules/<categoria>/<ano>/<pista>.yaml (cada fim de semana) e rules/games/<jogo>.yaml (o jogo).
O servidor (funções do Supabase) não lê YAML: usa o ficheiro gerado, que entra no git.

Uso:
  python3 scripts/regras.py              # valida e gera
  python3 scripts/regras.py --verificar  # valida e falha se o gerado estiver desatualizado
"""
from __future__ import annotations

import math
import json
import re
import sys
from pathlib import Path

import yaml

RAIZ = Path(__file__).resolve().parent.parent
REGRAS = RAIZ / "rules"
SAIDA = RAIZ / "supabase" / "functions" / "_shared" / "regras_dados.ts"

TIPOS_SESSAO = {"treino", "qualificacao_sprint", "sprint", "qualificacao", "corrida", "contra_relogio"}
ONDE = {"entrada", "saida", "apice"}
CONSEQUENCIAS = {"aviso", "apaga_volta", "apaga_volta_e_seguinte"}
FORMATOS = {"normal", "sprint"}
CLASSES = {"hypercar", "lmp2", "lmgt3"}
ID = re.compile(r"^[a-z0-9_]{1,40}$")
JOGO = re.compile(r"^[a-z0-9-]{1,20}$")
DATA = re.compile(r"^20[0-9]{2}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")


class Erro(Exception):
    pass


def exigir(cond: bool, onde: str, msg: str) -> None:
    if not cond:
        raise Erro(f"{onde}: {msg}")


def chaves(d: object, onde: str, obrig: set[str], opc: set[str] = frozenset()) -> dict:
    exigir(isinstance(d, dict), onde, "devia ser um mapa")
    assert isinstance(d, dict)
    falta = obrig - d.keys()
    exigir(not falta, onde, f"faltam {sorted(falta)}")
    a_mais = d.keys() - obrig - opc
    exigir(not a_mais, onde, f"chaves desconhecidas {sorted(a_mais)}")
    return d


def texto(v: object, onde: str, maximo: int = 300) -> str:
    exigir(isinstance(v, str) and 0 < len(v.strip()) <= maximo, onde, f"texto de 1 a {maximo} caracteres")
    return v  # type: ignore[return-value]


def url(v: object, onde: str) -> str:
    exigir(isinstance(v, str) and v.startswith("https://") and " " not in v, onde, "URL https")
    return v  # type: ignore[return-value]


def booleano(v: object, onde: str) -> bool:
    exigir(isinstance(v, bool), onde, "sim/não (true/false)")
    return v  # type: ignore[return-value]


def inteiro(v: object, onde: str, lo: int, hi: int) -> int:
    exigir(isinstance(v, int) and not isinstance(v, bool) and lo <= v <= hi, onde, f"inteiro entre {lo} e {hi}")
    return v  # type: ignore[return-value]


def lista(v: object, onde: str) -> list:
    exigir(isinstance(v, list), onde, "devia ser uma lista")
    return v  # type: ignore[return-value]


def ler(p: Path) -> object:
    with p.open(encoding="utf-8") as f:
        return yaml.safe_load(f)


# ---------------------------------------------------------------------------------------
def validar_jogo(p: Path) -> dict:
    o = str(p.relative_to(RAIZ))
    d = chaves(ler(p), o, {"jogo", "nome", "fonte", "confirmado", "parametros", "parc_ferme"}, {"setup_fixo", "diferencas"})
    exigir(JOGO.match(str(d["jogo"])) is not None and p.stem == d["jogo"], o, "jogo = nome do ficheiro")
    texto(d["nome"], o + ".nome")
    url(d["fonte"], o + ".fonte")
    booleano(d["confirmado"], o + ".confirmado")
    ids: set[str] = set()
    grupos: set[str] = set()
    for i, prm in enumerate(lista(d["parametros"], o + ".parametros")):
        w = f"{o}.parametros[{i}]"
        chaves(prm, w, {"id", "grupo"}, {"campo_udp", "min", "max", "passo"})
        exigir(ID.match(str(prm["id"])) is not None, w, "id em minúsculas_com_traço")
        exigir(ID.match(str(prm["grupo"])) is not None, w, "grupo em minúsculas_com_traço")
        exigir(prm["id"] not in ids, w, "id repetido")
        ids.add(prm["id"])
        grupos.add(prm["grupo"])
        lim = [k for k in ("min", "max", "passo") if k in prm]
        exigir(len(lim) in (0, 3), w, "min, max e passo vão juntos (ou nenhum)")
        if lim:
            for k in lim:
                exigir(isinstance(prm[k], (int, float)) and not isinstance(prm[k], bool), w, f"{k} é um número")
                exigir(math.isfinite(prm[k]), w, f"{k} é um número finito")
            exigir(prm["min"] < prm["max"] and prm["passo"] > 0, w, "min < max e passo > 0")
    pf = chaves(d["parc_ferme"], o + ".parc_ferme", {"editavel", "confirmado"}, {"campo_udp", "infracao_udp"})
    for x in lista(pf["editavel"], o + ".parc_ferme.editavel"):
        exigir(x in ids or x in grupos, o + ".parc_ferme.editavel", f"'{x}' não é parâmetro nem grupo")
    booleano(pf["confirmado"], o + ".parc_ferme.confirmado")
    if "setup_fixo" in d:
        sf = chaves(d["setup_fixo"], o + ".setup_fixo", {"texto", "fonte", "confirmado"})
        texto(sf["texto"], o + ".setup_fixo.texto")
        url(sf["fonte"], o + ".setup_fixo.fonte")
        booleano(sf["confirmado"], o + ".setup_fixo.confirmado")
    # O que o jogo faz diferente do regulamento real. Confirmado só com fonte oficial.
    for i, x in enumerate(lista(d.get("diferencas", []), o + ".diferencas")):
        w = f"{o}.diferencas[{i}]"
        chaves(x, w, {"texto", "confirmado"}, {"fonte"})
        texto(x["texto"], w + ".texto")
        booleano(x["confirmado"], w + ".confirmado")
        if "fonte" in x:
            url(x["fonte"], w + ".fonte")
        exigir("fonte" in x or not x["confirmado"], w, "confirmado sem fonte")
    return d


def item_param(x: object, w: str, nomes: set[str], com_artigo: bool = False) -> None:
    chaves(x, w, {"parametro", "confirmado"}, {"artigo", "nota"})
    assert isinstance(x, dict)
    exigir(x["parametro"] in nomes, w, f"'{x['parametro']}' não é parâmetro nem grupo de nenhum jogo")
    booleano(x["confirmado"], w + ".confirmado")
    for k in ("artigo", "nota"):
        if k in x:
            texto(x[k], f"{w}.{k}")


def validar_categoria(p: Path, nomes: set[str]) -> dict:
    o = str(p.relative_to(RAIZ))
    d = chaves(
        ler(p), o, {"categoria", "ano", "nome", "versao", "data", "fonte", "confirmado", "parc_ferme"},
        {"velocidade_boxes_kmh", "limites_pista", "pneus", "pressao_camber"},
    )
    exigir(d["categoria"] == p.parent.name and str(d["ano"]) == p.stem, o, "categoria/ano = pasta/ficheiro")
    inteiro(d["ano"], o + ".ano", 2020, 2100)
    for k in ("nome", "versao", "data"):
        texto(d[k], f"{o}.{k}")
    url(d["fonte"], o + ".fonte")
    booleano(d["confirmado"], o + ".confirmado")
    pf = chaves(
        d["parc_ferme"], o + ".parc_ferme",
        {"artigo", "confirmado", "sessoes", "avisar_antes_de", "permitido", "ajustavel_pelo_piloto"},
        {"outros_permitidos", "excecoes", "consequencia", "texto", "temporario"},
    )
    if "temporario" in pf:
        booleano(pf["temporario"], o + ".parc_ferme.temporario")
    if "texto" in pf:
        texto(pf["texto"], o + ".parc_ferme.texto", 400)
    for k in ("sessoes", "avisar_antes_de"):
        for s in lista(pf[k], f"{o}.parc_ferme.{k}"):
            exigir(s in TIPOS_SESSAO, f"{o}.parc_ferme.{k}", f"tipo de sessão desconhecido '{s}'")
    for k in ("permitido", "ajustavel_pelo_piloto"):
        for i, x in enumerate(lista(pf[k], f"{o}.parc_ferme.{k}")):
            item_param(x, f"{o}.parc_ferme.{k}[{i}]", nomes)
    for i, x in enumerate(lista(pf.get("outros_permitidos", []), o + ".outros_permitidos")):
        chaves(x, f"{o}.outros_permitidos[{i}]", {"texto"}, {"artigo", "confirmado"})
        texto(x["texto"], f"{o}.outros_permitidos[{i}].texto")
        if "confirmado" in x:
            booleano(x["confirmado"], f"{o}.outros_permitidos[{i}].confirmado")
    ex_ids: set[str] = set()
    for i, x in enumerate(lista(pf.get("excecoes", []), o + ".excecoes")):
        w = f"{o}.excecoes[{i}]"
        chaves(x, w, {"id", "texto", "parametros", "confirmado"}, {"artigo"})
        exigir(ID.match(str(x["id"])) is not None and x["id"] not in ex_ids, w, "id único em minúsculas")
        ex_ids.add(x["id"])
        texto(x["texto"], w + ".texto", 400)
        booleano(x["confirmado"], w + ".confirmado")
        for prm in lista(x["parametros"], w + ".parametros"):
            exigir(prm in nomes, w, f"'{prm}' não é parâmetro nem grupo")
        exigir(x["confirmado"] or not x["parametros"], w, "exceção por confirmar não pode abrir parâmetros")
    if "consequencia" in pf:
        c = chaves(pf["consequencia"], o + ".consequencia", {"texto", "confirmado"}, {"artigo"})
        texto(c["texto"], o + ".consequencia.texto")
        booleano(c["confirmado"], o + ".consequencia.confirmado")
    if "velocidade_boxes_kmh" in d:
        v = chaves(d["velocidade_boxes_kmh"], o + ".velocidade_boxes_kmh", {"valor", "confirmado"}, {"artigo"})
        inteiro(v["valor"], o + ".velocidade_boxes_kmh.valor", 20, 120)
        booleano(v["confirmado"], o + ".velocidade_boxes_kmh.confirmado")
    if "limites_pista" in d:
        lp = chaves(d["limites_pista"], o + ".limites_pista", {"texto", "confirmado"}, {"artigo"})
        texto(lp["texto"], o + ".limites_pista.texto")
        booleano(lp["confirmado"], o + ".limites_pista.confirmado")
    if "pneus" in d:
        validar_pneus(d["pneus"], o + ".pneus")
    if "pressao_camber" in d:
        validar_pressao_camber(d["pressao_camber"], o + ".pressao_camber")
    return d


def regras_texto(v: object, w: str) -> None:
    for i, x in enumerate(lista(v, w)):
        chaves(x, f"{w}[{i}]", {"texto", "confirmado"}, {"artigo"})
        texto(x["texto"], f"{w}[{i}].texto", 400)
        booleano(x["confirmado"], f"{w}[{i}].confirmado")
        if "artigo" in x:
            texto(x["artigo"], f"{w}[{i}].artigo")


def data(v: object, w: str) -> None:
    exigir(isinstance(v, str) and DATA.match(v) is not None, w, "data AAAA-MM-DD (entre aspas)")


def validar_pneus(v: object, o: str) -> None:
    """Pneus de piso seco por classe (ex.: WEC Art. 6.5.4). Só números com fonte confirmada;
    o que não se sabe vai para `por_confirmar` (só texto, nunca números)."""
    d = chaves(v, o, {"artigo", "fonte", "data", "confirmado", "classes"}, {"por_confirmar", "regras"})
    texto(d["artigo"], o + ".artigo")
    url(d["fonte"], o + ".fonte")
    data(d["data"], o + ".data")
    booleano(d["confirmado"], o + ".confirmado")
    vistas: set[str] = set()
    for i, c in enumerate(lista(d["classes"], o + ".classes")):
        w = f"{o}.classes[{i}]"
        chaves(c, w, {"classe", "treinos_livres", "hyperpole", "qualificacao_e_corrida", "confirmado"})
        exigir(c["classe"] in CLASSES and c["classe"] not in vistas, w, f"classe única em {sorted(CLASSES)}")
        vistas.add(c["classe"])
        inteiro(c["treinos_livres"], w + ".treinos_livres", 0, 200)
        inteiro(c["hyperpole"], w + ".hyperpole", 0, 200)
        horas: set[int] = set()
        qc = lista(c["qualificacao_e_corrida"], w + ".qualificacao_e_corrida")
        exigir(len(qc) > 0, w + ".qualificacao_e_corrida", "pelo menos uma duração")
        for j, x in enumerate(qc):
            ww = f"{w}.qualificacao_e_corrida[{j}]"
            chaves(x, ww, {"horas", "pneus"})
            h = inteiro(x["horas"], ww + ".horas", 1, 24)
            exigir(h not in horas, ww, "duração repetida")
            horas.add(h)
            inteiro(x["pneus"], ww + ".pneus", 1, 200)
        booleano(c["confirmado"], w + ".confirmado")
        exigir(c["confirmado"] and d["confirmado"], w, "números só com fonte confirmada (o resto vai para por_confirmar)")
    for i, x in enumerate(lista(d.get("por_confirmar", []), o + ".por_confirmar")):
        w = f"{o}.por_confirmar[{i}]"
        chaves(x, w, {"classe", "texto"})
        exigir(x["classe"] in CLASSES, w, f"classe em {sorted(CLASSES)}")
        texto(x["texto"], w + ".texto")
    regras_texto(d.get("regras", []), o + ".regras")


def graus(v: object, w: str) -> None:
    g = chaves(v, w, {"min", "max"})
    for k in ("min", "max"):
        exigir(isinstance(g[k], (int, float)) and not isinstance(g[k], bool) and math.isfinite(g[k])
               and -10 <= g[k] <= 10, f"{w}.{k}", "graus entre -10 e 10")
    exigir(g["min"] < g["max"], w, "min < max")


def validar_pressao_camber(v: object, o: str) -> None:
    """Mínimos de pressão e camber por prova e classe (ex.: WEC Art. 6.5.7, decisões do Comité).
    Uma entrada por confirmar não leva números (só a nota de porquê)."""
    d = chaves(v, o, {"artigo", "confirmado", "provas"}, {"regras"})
    texto(d["artigo"], o + ".artigo")
    booleano(d["confirmado"], o + ".confirmado")
    regras_texto(d.get("regras", []), o + ".regras")
    numeros = {"slick_min_bar", "chuva_min_bar_frio", "camber_frente_graus", "camber_tras_graus"}
    vistas: set[tuple[str, str]] = set()
    for i, x in enumerate(lista(d["provas"], o + ".provas")):
        w = f"{o}.provas[{i}]"
        chaves(x, w, {"prova", "classe", "documento", "data", "confirmado"}, numeros | {"nota"})
        exigir(ID.match(str(x["prova"])) is not None, w + ".prova", "id em minúsculas_com_traço")
        exigir(x["classe"] in CLASSES, w + ".classe", f"classe em {sorted(CLASSES)}")
        exigir((x["prova"], x["classe"]) not in vistas, w, "prova e classe repetidas")
        vistas.add((x["prova"], x["classe"]))
        url(x["documento"], w + ".documento")
        data(x["data"], w + ".data")
        booleano(x["confirmado"], w + ".confirmado")
        if "nota" in x:
            texto(x["nota"], w + ".nota")
        tem = numeros & x.keys()
        exigir(not tem or (x["confirmado"] and d["confirmado"]), w, "números só com fonte confirmada")
        exigir(bool(tem) or "nota" in x, w, "sem números: diga porquê em nota")
        for k in ("slick_min_bar", "chuva_min_bar_frio"):
            if k in x:
                exigir(isinstance(x[k], (int, float)) and not isinstance(x[k], bool) and math.isfinite(x[k])
                       and 0.5 <= x[k] <= 5, f"{w}.{k}", "bar entre 0,5 e 5")
        for k in ("camber_frente_graus", "camber_tras_graus"):
            if k in x:
                graus(x[k], f"{w}.{k}")


def validar_pista(p: Path, track_ids: dict[str, dict[int, str]]) -> dict:
    o = str(p.relative_to(RAIZ))
    d = chaves(
        ler(p), o, {"categoria", "ano", "pista", "nome", "jogos", "fontes"},
        {"fim_de_semana", "velocidade_boxes_kmh", "limites_pista", "regresso_pista", "alteracoes_circuito"},
    )
    exigir(d["categoria"] == p.parent.parent.name and str(d["ano"]) == p.parent.name, o, "categoria/ano = pastas")
    exigir(d["pista"] == p.stem and ID.match(p.stem) is not None, o, "pista = nome do ficheiro")
    texto(d["nome"], o + ".nome", 80)
    jogos = d["jogos"]
    exigir(isinstance(jogos, dict) and jogos, o + ".jogos", "pelo menos um jogo")
    for j, v in jogos.items():
        chaves(v, f"{o}.jogos.{j}", {"track_id"})
        tid = inteiro(v["track_id"], f"{o}.jogos.{j}.track_id", 0, 255)
        ja = track_ids.setdefault(f"{d['categoria']}/{d['ano']}/{j}", {})
        exigir(tid not in ja, o, f"track_id {tid} já usado em {ja.get(tid)}")
        ja[tid] = d["pista"]
    fontes = lista(d["fontes"], o + ".fontes")
    exigir(len(fontes) > 0, o + ".fontes", "pelo menos uma fonte")
    for i, f in enumerate(fontes):
        chaves(f, f"{o}.fontes[{i}]", {"titulo", "url"}, {"versao", "data"})
        texto(f["titulo"], f"{o}.fontes[{i}].titulo")
        url(f["url"], f"{o}.fontes[{i}].url")
        if "versao" in f:
            texto(f["versao"], f"{o}.fontes[{i}].versao", 40)
        if "data" in f:
            exigir(isinstance(f["data"], str) and DATA.match(f["data"]) is not None, f"{o}.fontes[{i}].data", "data AAAA-MM-DD (entre aspas)")
    if "fim_de_semana" in d:
        fs = chaves(d["fim_de_semana"], o + ".fim_de_semana", {"formato", "confirmado"})
        exigir(fs["formato"] in FORMATOS, o + ".fim_de_semana", f"formato não é {sorted(FORMATOS)}")
        booleano(fs["confirmado"], o + ".fim_de_semana.confirmado")
    if "velocidade_boxes_kmh" in d:
        v = chaves(d["velocidade_boxes_kmh"], o + ".velocidade_boxes_kmh", {"valor", "confirmado"})
        inteiro(v["valor"], o + ".velocidade_boxes_kmh.valor", 20, 120)
        booleano(v["confirmado"], o + ".velocidade_boxes_kmh.confirmado")
    for i, x in enumerate(lista(d.get("limites_pista", []), o + ".limites_pista")):
        w = f"{o}.limites_pista[{i}]"
        chaves(x, w, {"curva", "onde", "consequencia", "texto", "confirmado"}, {"sessoes"})
        inteiro(x["curva"], w + ".curva", 1, 40)
        # Lista vazia: a fonte não diz se é na entrada, no ápice ou na saída (vale a curva toda).
        onde = lista(x["onde"], w + ".onde")
        for s in onde:
            exigir(s in ONDE, w + ".onde", f"'{s}' não é {sorted(ONDE)}")
        exigir(len(set(onde)) == len(onde), w + ".onde", "repetido")
        # Sem `sessoes`: vale em todas. Com elas: só nesses tipos de sessão (ex.: "During any
        # LTCS" = treinos e qualificações, Secção B, Apêndice B1).
        if "sessoes" in x:
            ss = lista(x["sessoes"], w + ".sessoes")
            exigir(len(ss) > 0, w + ".sessoes", "pelo menos uma (ou tirar a chave)")
            exigir(len(set(map(str, ss))) == len(ss), w + ".sessoes", "repetido")
            for s in ss:
                exigir(s in TIPOS_SESSAO, w + ".sessoes", f"tipo de sessão desconhecido '{s}'")
        exigir(x["consequencia"] in CONSEQUENCIAS, w, f"consequência não é {sorted(CONSEQUENCIAS)}")
        texto(x["texto"], w + ".texto")
        booleano(x["confirmado"], w + ".confirmado")
    for k in ("regresso_pista", "alteracoes_circuito"):
        for i, x in enumerate(lista(d.get(k, []), f"{o}.{k}")):
            w = f"{o}.{k}[{i}]"
            chaves(x, w, {"texto", "confirmado"}, {"curvas"})
            texto(x["texto"], w + ".texto")
            booleano(x["confirmado"], w + ".confirmado")
            for c in lista(x.get("curvas", []), w + ".curvas"):
                inteiro(c, w + ".curvas", 1, 40)
    return d


def carregar() -> dict:
    # Só .yaml: um .yml ficaria de fora sem ninguém dar por isso.
    yml = sorted(str(p.relative_to(RAIZ)) for p in REGRAS.rglob("*.yml"))
    exigir(not yml, "rules", f"use a extensão .yaml: {', '.join(yml)}")
    jogos = {p.stem: validar_jogo(p) for p in sorted((REGRAS / "games").glob("*.yaml"))}
    exigir(bool(jogos), "rules/games", "nenhum jogo")
    nomes = {prm["id"] for j in jogos.values() for prm in j["parametros"]}
    nomes |= {prm["grupo"] for j in jogos.values() for prm in j["parametros"]}
    categorias: dict[str, dict] = {}
    pistas: dict[str, dict] = {}
    track_ids: dict[str, dict[int, str]] = {}
    for pasta in sorted(p for p in REGRAS.iterdir() if p.is_dir() and p.name != "games"):
        for f in sorted(pasta.glob("*.yaml")):
            categorias[f"{pasta.name}/{f.stem}"] = validar_categoria(f, nomes)
        for sub in sorted(p for p in pasta.iterdir() if p.is_dir()):
            exigir(f"{pasta.name}/{sub.name}" in categorias, str(sub.relative_to(RAIZ)), "falta o ficheiro do ano")
            for f in sorted(sub.glob("*.yaml")):
                pistas[f"{pasta.name}/{sub.name}/{f.stem}"] = validar_pista(f, track_ids)
    return {"jogos": jogos, "categorias": categorias, "pistas": pistas}


def gerar(dados: dict) -> str:
    corpo = json.dumps(dados, ensure_ascii=False, indent=2, sort_keys=True)
    return (
        "// GERADO por scripts/regras.py a partir de rules/*.yaml — não editar à mão.\n"
        "// Para mudar uma regra: editar o YAML e correr `python3 scripts/regras.py`.\n"
        "import type { DadosRegras } from \"./regras.ts\";\n\n"
        f"export const REGRAS: DadosRegras = {corpo};\n"
    )


def main() -> int:
    try:
        texto_ts = gerar(carregar())
    except Erro as e:
        print(f"regras inválidas — {e}", file=sys.stderr)
        return 1
    if "--verificar" in sys.argv:
        atual = SAIDA.read_text(encoding="utf-8") if SAIDA.exists() else ""
        if atual != texto_ts:
            print("regras_dados.ts desatualizado: correr python3 scripts/regras.py", file=sys.stderr)
            return 1
        print("regras: ok")
        return 0
    SAIDA.write_text(texto_ts, encoding="utf-8")
    print(f"regras: escrito {SAIDA.relative_to(RAIZ)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
