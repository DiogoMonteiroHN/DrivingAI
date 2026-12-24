"""Constrói o catálogo de frases do engenheiro (agent/voice/catalog/<lingua>.yaml).

Uso:  python3 scripts/voz/catalogo.py            (escreve os catálogos de todas as línguas)

Lê as línguas de agent/voice/locales.yaml e as frases de agent/voice/catalog/fontes/<código>.yaml.
Uma língua nova = acrescentar ao locales.yaml + escrever a fonte; não é preciso mudar código.

O catálogo é a lista de PEDAÇOS de áudio que a app junta para formar as mensagens:
- pedaços "meio" acabam em vírgula (entoação suspensa) e vêm antes de outro pedaço;
- pedaços "fim" acabam em ponto (entoação a descer) e fecham a frase.
Os números vão sempre por extenso (ver numeros.py).

Cada id é estável: a app (Rust) vai referir-se aos ficheiros por estes ids.
"""

from __future__ import annotations

import sys
from pathlib import Path

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parent))
from numeros import antes_de_nome, feminino, por_extenso  # noqa: E402

RAIZ = Path(__file__).resolve().parents[2]
PASTA_CATALOGO = RAIZ / "agent" / "voice" / "catalog"

CURVAS = range(1, 31)
PLACAS = (200, 150, 100, 50)
METROS = range(5, 101, 5)  # "trava 15 metros mais tarde"
METROS_LIVRES = range(10, 251, 10)  # sem placa perto: "trava a 120 metros"
MUDANCAS = range(1, 9)
VELOCIDADES = range(40, 341, 5)
SETORES = (1, 2, 3)
DECIMAS = range(1, 10)
SEGUNDOS = range(1, 6)
VOLTAS = range(1, 61)
MINUTOS = (1, 2, 3, 5, 10, 15, 20, 30)
TEMPERATURAS = range(10, 61)
AVISOS_LIMITES = range(1, 6)
# Resumo no fim da sessão (passo 3.10): voltas dadas/válidas e tempos de volta.
TEMPO_MINUTOS = range(1, 10)  # "um minuto e" … "nove minutos e" (abaixo de 1 min: começa em time.sec)
TEMPO_SEGUNDOS = range(60)  # "vinte e três vírgula"
ALGARISMOS = range(10)  # décimas/centésimas/milésimas, um algarismo por pedaço
FALTA_SEGUNDOS = range(1, 11)  # "tens dois segundos para encontrar" (mais: summary.to_find.many)
VOLTAS_RESUMO = range(1, 121)  # sessões longas podem passar das 60 voltas
VARIACAO = range(3, 31)  # cansaço (passo 3.11): 0,3 a 3,0 s, em décimas
DUELO = range(1, 31)  # duelo com colega (3.12): 0,1 a 3,0 s, em décimas
COMBUSTIVEL = range(1, 61)  # pedido por voz (1.8): "tens combustível para mais N voltas"
DIFERENCA = range(1, 101)  # pedido por voz (1.8): 0,1 a 10,0 s para o carro da frente/de trás (mais: .many)

PASTA_FONTES = PASTA_CATALOGO / "fontes"
LOCALES = RAIZ / "agent" / "voice" / "locales.yaml"

# Modelos com número que todas as línguas têm de ter (as frases fixas vêm das fontes).
MODELOS_OBRIGATORIOS = (
    "corner", "corner.end", "corner.next", "brake.current", "brake.last", "brake.target",
    "brake.near", "brake.later", "brake.earlier", "brief.brake", "brief.brake.m", "gear.brief",
    "gear.do", "speed.apex", "speed.carry", "speed.insteadof", "throttle.earlier", "sector",
    "delta.minus", "delta.minus.pl", "delta.plus", "delta.plus.pl", "delta.minus.s",
    "delta.minus.s.pl", "delta.plus.s", "delta.plus.s.pl", "flag.yellow", "flag.dyellow",
    "lap.end", "rain.in", "rain.in.one", "track.temp", "limits.count", "limits.count.one",
    "summary.laps", "summary.laps.one", "summary.valid", "summary.valid.one",
    "summary.valid.none", "summary.best_lap", "time.min", "time.min.one", "time.sec", "time.dig",
    "time.end", "time.end_m", "summary.to_find", "summary.to_find.one", "summary.to_find.s",
    "summary.to_find.s.one",
    "fatigue.var.d", "fatigue.var.s1", "fatigue.var.s", "fatigue.var.s1d", "fatigue.var.s1d1",
    "fatigue.var.sd", "fatigue.var.sd1",
    "duel.gain.d1", "duel.gain.d", "duel.gain.s1", "duel.gain.s", "duel.gain.s1d1", "duel.gain.s1d",
    "duel.gain.sd1", "duel.gain.sd",
    "fuel.laps", "fuel.laps.one", "gap.ahead", "gap.behind", "gap.num.d1", "gap.num.d",
    "gap.num.s1", "gap.num.s", "gap.num.s1d1", "gap.num.s1d", "gap.num.sd1", "gap.num.sd",
    "gap.num.many",
)


def carregar_locales() -> dict:
    return yaml.safe_load(LOCALES.read_text(encoding="utf-8"))


def locale(codigo: str) -> dict:
    for lg in carregar_locales()["linguas"]:
        if lg["codigo"] == codigo:
            return lg
    raise KeyError(f"língua {codigo} não está em {LOCALES.relative_to(RAIZ)}")


def carregar_fonte(codigo: str) -> dict:
    f = yaml.safe_load((PASTA_FONTES / f"{codigo}.yaml").read_text(encoding="utf-8"))
    falta = [k for k in MODELOS_OBRIGATORIOS if k not in f.get("modelos", {})]
    if falta:
        raise ValueError(f"{codigo}: faltam modelos {falta}")
    return f


class _Lingua:
    """Dados de uma língua: modelos, frases fixas, ordinais e números por extenso."""

    def __init__(self, codigo: str):
        self.codigo = codigo
        f = carregar_fonte(codigo)
        self.modelos: dict[str, str] = f["modelos"]
        self.fixas: dict[str, str] = f.get("fixas", {})
        self.ordinais: list[str] = [""] + list(f.get("ordinais", []))
        # Uma língua nova pode trazer os números escritos na fonte (numeros: {1: ...}).
        self.numeros: dict[int, str] = {int(k): v for k, v in (f.get("numeros") or {}).items()}
        self.placas: dict[int, str] = {int(k): v for k, v in (f.get("placas") or {}).items()}

    def extenso(self, n: int) -> str:
        return self.numeros[n] if n in self.numeros else por_extenso(n, self.codigo)


def _f(tpl: str, lg: _Lingua, n: int | None = None, placa: bool = False) -> str:
    if n is None:
        return tpl
    ext = lg.placas.get(n, lg.extenso(n)) if placa else lg.extenso(n)
    o = lg.ordinais[n] if n < len(lg.ordinais) else ""
    return tpl.format(n=ext, f=feminino(ext, lg.codigo), m=antes_de_nome(ext, lg.codigo), o=o)


def frases(lingua: str) -> list[tuple[str, str]]:
    """Lista ordenada (id, texto) de todos os pedaços de uma língua."""
    lg = _Lingua(lingua)
    t = lg.modelos
    out: list[tuple[str, str]] = []

    def serie(chave: str, valores, placa: bool = False) -> None:
        for v in valores:
            out.append((f"{chave}.{v}", _f(t[chave], lg, v, placa)))

    serie("corner", CURVAS)
    serie("corner.end", CURVAS)
    serie("corner.next", CURVAS)
    for chave in ("brake.current", "brake.last", "brake.target", "brake.near", "brief.brake"):
        serie(chave, PLACAS, placa=True)
    serie("brake.later", METROS)
    serie("brake.earlier", METROS)
    serie("brief.brake.m", METROS_LIVRES)
    serie("throttle.earlier", METROS)
    serie("gear.brief", MUDANCAS)
    serie("gear.do", MUDANCAS)
    for chave in ("speed.apex", "speed.carry", "speed.insteadof"):
        serie(chave, VELOCIDADES)
    serie("sector", SETORES)
    for sinal in ("minus", "plus"):
        for d in DECIMAS:
            chave = f"delta.{sinal}" + ("" if d == 1 else ".pl")
            out.append((f"delta.{sinal}.{d}", _f(t[chave], lg, d)))
        for s in SEGUNDOS:
            chave = f"delta.{sinal}.s" + ("" if s == 1 else ".pl")
            out.append((f"delta.{sinal}.s.{s}", _f(t[chave], lg, s)))
    serie("flag.yellow", SETORES)
    serie("flag.dyellow", SETORES)
    serie("lap.end", VOLTAS)
    for m in MINUTOS:
        if m == 1:
            out.append(("rain.in.1", t["rain.in.one"]))
        else:
            out.append((f"rain.in.{m}", _f(t["rain.in"], lg, m)))
    serie("track.temp", TEMPERATURAS)
    for a in AVISOS_LIMITES:
        if a == 1:
            out.append(("limits.count.1", t["limits.count.one"]))
        else:
            out.append((f"limits.count.{a}", _f(t["limits.count"], lg, a)))

    # Resumo no fim da sessão. Ex.: "Sessão terminada:" + summary.laps.14 + summary.valid.12;
    # tempo 1:23,456 = time.min.1 + time.sec.23 + time.end.5: a app diz só a décima mais próxima
    # (time.dig, para os três algarismos, já não se usa; time.end_m.5 quando a frase continua:
    # "A volta ideal seria … nove, tens …").
    def plural(chave: str, v: int, um: str, zero: str | None = None) -> None:
        if v == 0 and zero:
            out.append((f"{chave}.{v}", t[zero]))
        elif v == 1:
            out.append((f"{chave}.{v}", t[um]))
        else:
            out.append((f"{chave}.{v}", _f(t[chave], lg, v)))

    for v in VOLTAS_RESUMO:
        plural("summary.laps", v, "summary.laps.one")
    for v in range(VOLTAS_RESUMO.stop):
        plural("summary.valid", v, "summary.valid.one", "summary.valid.none")
    serie("summary.best_lap", VOLTAS_RESUMO)
    for m in TEMPO_MINUTOS:
        plural("time.min", m, "time.min.one")
    serie("time.sec", TEMPO_SEGUNDOS)
    serie("time.dig", ALGARISMOS)
    serie("time.end", ALGARISMOS)
    serie("time.end_m", ALGARISMOS)
    for d in DECIMAS:
        plural("summary.to_find", d, "summary.to_find.one")
    for s_ in FALTA_SEGUNDOS:
        plural("summary.to_find.s", s_, "summary.to_find.s.one")
    # Cansaço: fatigue.last5 + fatigue.var.N (N em décimas) + fatigue.break.
    for n in VARIACAO:
        s_, d_ = divmod(n, 10)
        if s_ == 0:
            chave = "fatigue.var.d"
        elif d_ == 0:
            chave = "fatigue.var.s1" if s_ == 1 else "fatigue.var.s"
        else:
            chave = "fatigue.var." + ("s1" if s_ == 1 else "s") + ("d1" if d_ == 1 else "d")
        sn, dn = lg.extenso(s_), lg.extenso(d_)
        out.append((f"fatigue.var.{n}", t[chave].format(
            sn=sn, sm=antes_de_nome(sn, lg.codigo), dn=dn, df=feminino(dn, lg.codigo))))
    # Duelo: corner.N + duel.mate_gains + duel.gain.N (N em décimas).
    for n in DUELO:
        s_, d_ = divmod(n, 10)
        if s_ == 0:
            chave = "duel.gain.d1" if d_ == 1 else "duel.gain.d"
        elif d_ == 0:
            chave = "duel.gain.s1" if s_ == 1 else "duel.gain.s"
        else:
            chave = "duel.gain." + ("s1" if s_ == 1 else "s") + ("d1" if d_ == 1 else "d")
        sn, dn = lg.extenso(s_), lg.extenso(d_)
        out.append((f"duel.gain.{n}", t[chave].format(
            sn=sn, sm=antes_de_nome(sn, lg.codigo), dn=dn, df=feminino(dn, lg.codigo))))
    # Pedidos por voz (1.8): fuel.laps.N; gap.start + gap.ahead.N / gap.behind.N (N em
    # décimas, 1 a 100) ou gap.ahead.many / gap.behind.many (mais de 10 s).
    for v in COMBUSTIVEL:
        plural("fuel.laps", v, "fuel.laps.one")
    for lado in ("ahead", "behind"):
        cauda = t[f"gap.{lado}"]
        for n in DIFERENCA:
            s_, d_ = divmod(n, 10)
            if s_ == 0:
                chave = "gap.num.d1" if d_ == 1 else "gap.num.d"
            elif d_ == 0:
                chave = "gap.num.s1" if s_ == 1 else "gap.num.s"
            else:
                chave = "gap.num." + ("s1" if s_ == 1 else "s") + ("d1" if d_ == 1 else "d")
            sn, dn = lg.extenso(s_), lg.extenso(d_)
            x = t[chave].format(sn=sn, sm=antes_de_nome(sn, lg.codigo), dn=dn,
                                df=feminino(dn, lg.codigo))
            out.append((f"gap.{lado}.{n}", cauda.format(x=x)))
        out.append((f"gap.{lado}.many", cauda.format(x=t["gap.num.many"])))
    out.extend(lg.fixas.items())

    ids = [i for i, _ in out]
    assert len(ids) == len(set(ids)), "ids repetidos no catálogo"
    return out


def tipo(texto: str) -> str:
    """'fim' se fecha a frase (., !, ?), senão 'meio'."""
    return "fim" if texto.rstrip().endswith((".", "!", "?")) else "meio"


def _yaml_str(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def escrever(lingua: str) -> Path:
    reg = carregar_locales()
    lg = locale(lingua)
    voz = dict(lg["voz"], scene=" ".join(lg["scene"].split()))
    linhas = [
        f"# Catálogo de pedaços de voz do engenheiro — {lingua} ({lg['nome']}).",
        "# GERADO por scripts/voz/catalogo.py a partir de agent/voice/locales.yaml e",
        f"# agent/voice/catalog/fontes/{lingua}.yaml (editar lá, não aqui).",
        f"lingua: {lingua}",
        f"modelo: {reg['modelo']}",
        f"temperatura: {reg.get('temperatura', 1.0)}",
        "voz:",
    ]
    for k in ("voice_name", "accent", "style", "pace"):
        linhas.append(f"  {k}: {_yaml_str(str(voz[k]))}")
    linhas.append(f"scene: {_yaml_str(voz['scene'])}")
    linhas.append("frases:")
    for i, texto in frases(lingua):
        linhas.append(f"  - {{id: {i}, tipo: {tipo(texto)}, texto: {_yaml_str(texto)}}}")
    PASTA_CATALOGO.mkdir(parents=True, exist_ok=True)
    destino = PASTA_CATALOGO / f"{lingua}.yaml"
    destino.write_text("\n".join(linhas) + "\n", encoding="utf-8")
    return destino


if __name__ == "__main__":
    for lingua in [x["codigo"] for x in carregar_locales()["linguas"]]:
        d = escrever(lingua)
        print(f"{d.relative_to(RAIZ)}: {len(frases(lingua))} pedaços")
