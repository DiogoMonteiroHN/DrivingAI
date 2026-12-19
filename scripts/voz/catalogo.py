"""Constrói o catálogo de frases do engenheiro (agent/voice/catalog/<lingua>.yaml).

Uso:  python3 scripts/voz/catalogo.py            (escreve os catálogos de todas as línguas)

O catálogo é a lista de PEDAÇOS de áudio que a app junta para formar as mensagens:
- pedaços "meio" acabam em vírgula (entoação suspensa) e vêm antes de outro pedaço;
- pedaços "fim" acabam em ponto (entoação a descer) e fecham a frase.
Os números vão sempre por extenso (ver numeros.py).

Cada id é estável: a app (Rust) vai referir-se aos ficheiros por estes ids.
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from numeros import feminino, por_extenso  # noqa: E402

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

LINGUAS = ("pt-PT",)

# Voz e cena por língua (Gemini 3.1 Flash TTS via MuAPI).
VOZ = {
    "pt-PT": {
        "voice_name": "Charon",
        "accent": "Neutral",
        "style": "Newscaster",
        "pace": "Natural",
        "scene": (
            "Formula 1 team radio, calm race engineer speaking to the driver in European "
            "Portuguese from Portugal (Lisbon accent), not Brazilian Portuguese."
        ),
    },
}

ORDINAIS = {
    "pt-PT": ["", "primeira", "segunda", "terceira", "quarta", "quinta", "sexta", "sétima",
              "oitava"],
}

# Modelos por língua. {n} = número por extenso, {o} = ordinal, {f} = número no feminino.
T: dict[str, dict[str, str]] = {
    "pt-PT": {
        # Curvas
        "corner": "Curva {n},",
        "corner.end": "curva {n}.",
        "corner.next": "A seguir, curva {n},",
        # Travagem pelas placas
        "brake.current": "estás a travar na placa dos {n}.",
        "brake.last": "da última vez travaste na placa dos {n}.",
        "brake.target": "Trava nos {n}.",
        "brake.near": "Perto da placa dos {n}.",
        "brake.later": "trava {n} metros mais tarde.",
        "brake.earlier": "trava {n} metros mais cedo.",
        "brief.brake": "trava nos {n},",
        "brief.brake.m": "trava a {n} metros,",
        # Mudanças
        "gear.brief": "em {o},",
        "gear.do": "faz a curva em {o}.",
        # Velocidade no meio da curva
        "speed.apex": "{n} quilómetros por hora no meio.",
        "speed.carry": "leva mais velocidade, {n} no meio,",
        "speed.insteadof": "em vez de {n}.",
        # Aceleração
        "throttle.earlier": "acelera a fundo {n} metros mais cedo.",
        # Setores e diferenças
        "sector": "Setor {n},",
        "delta.minus": "menos {f} décima.",
        "delta.minus.pl": "menos {f} décimas.",
        "delta.plus": "mais {f} décima.",
        "delta.plus.pl": "mais {f} décimas.",
        "delta.minus.s": "menos {n} segundo.",
        "delta.minus.s.pl": "menos {n} segundos.",
        "delta.plus.s": "mais {n} segundo.",
        "delta.plus.s.pl": "mais {n} segundos.",
        # Bandeiras por setor
        "flag.yellow": "Bandeira amarela no setor {n}.",
        "flag.dyellow": "Dupla bandeira amarela no setor {n}.",
        # Voltas, minutos, temperaturas, limites
        "lap.end": "volta {n}.",
        "rain.in": "Chuva dentro de {n} minutos.",
        "rain.in.one": "Chuva dentro de um minuto.",
        "track.temp": "Pista a {n} graus.",
        "limits.count": "Já tens {n} avisos de limites de pista.",
        "limits.count.one": "Primeiro aviso de limites de pista.",
    },
}

# Frases fixas (completas ou pedaços sem número). id → texto, por língua.
FIXAS: dict[str, dict[str, str]] = {
    "pt-PT": {
        # Curva
        "corner.lose_time": "perdes tempo aqui, segue a linha da referência.",
        "corner.good": "muito bem, igual à referência.",
        "delta.same": "igual à tua melhor volta.",
        # Energia / Overtake
        "energy.max_from": "Modo de energia máximo a partir da",
        "energy.medium": "Volta ao modo de energia médio.",
        "energy.harvest_before": "Levanta o pé antes da",
        "energy.save_for": "Guarda energia na reta para a saída da",
        "energy.overtake_available": "Overtake disponível.",
        "energy.overtake_use_exit": "Usa-o à saída da",
        "energy.overtake_unavailable": "Overtake indisponível.",
        "energy.battery_low": "Bateria baixa, recupera energia.",
        "energy.battery_full": "Bateria cheia, podes gastar.",
        # Limites de pista
        "limits.four_wheels": "Saíste com as quatro rodas na",
        "limits.real_f1": "Na F1 real, a volta seria apagada.",
        "limits.next_penalty": "Mais uma saída e há penalização.",
        "limits.tip_less_steer": "Menos volante na entrada.",
        "limits.tip_half_kerb": "Usa só metade do corretor.",
        "limits.tip_wall": "Imagina que ali há um muro.",
        "limits.tip_throttle_later": "Acelera um pouco mais tarde.",
        # Segurança (spotter)
        "spot.left": "Carro do lado esquerdo.",
        "spot.right": "Carro do lado direito.",
        "spot.both": "Carros dos dois lados.",
        "spot.three_wide": "Três lado a lado.",
        "spot.still_there": "Ainda lá está.",
        "spot.clear": "Livre.",
        "spot.clear_left": "Livre à esquerda.",
        "spot.clear_right": "Livre à direita.",
        "spot.car_stopped": "Carro parado na pista, cuidado.",
        "spot.slow_car": "Carro lento à frente.",
        # Bandeiras e regras
        "flag.green": "Bandeira verde.",
        "flag.track_clear": "Pista livre.",
        "flag.blue": "Bandeira azul, deixa passar.",
        "flag.red": "Bandeira vermelha, volta às boxes.",
        "flag.chequered": "Bandeira de xadrez.",
        "flag.black_white": "Bandeira preta e branca, aviso de comportamento.",
        "flag.safety_car": "Safety Car.",
        "flag.safety_car_in": "Safety Car a recolher nesta volta.",
        "flag.vsc": "Virtual Safety Car.",
        "flag.vsc_ending": "Virtual Safety Car a terminar.",
        "penalty.5s": "Penalização de cinco segundos.",
        "penalty.10s": "Penalização de dez segundos.",
        "penalty.drive_through": "Penalização de passagem pelas boxes.",
        # Chuva e pneus
        "rain.starting": "Começa a chover.",
        "rain.heavy": "Chuva forte.",
        "rain.brake_earlier": "Com esta chuva, trava mais cedo.",
        "rain.avoid_kerbs": "Evita as zebras e a linha pintada.",
        "rain.smooth_throttle": "Acelera com suavidade à saída.",
        "rain.wet_line": "Linha de chuva, vai por fora.",
        "rain.drying": "A pista está a secar.",
        "rain.dry_line": "Há uma linha seca a formar-se.",
        "tyres.to_inters": "Boa altura para mudar para intermédios.",
        "tyres.to_wets": "Boa altura para mudar para pneus de chuva.",
        "tyres.to_slicks": "Boa altura para mudar para secos.",
        "tyres.cold": "Pneus frios, primeira volta com cuidado.",
        "tyres.hot": "Pneus quentes, cuidado com a patinagem.",
        "tyres.rear_exit": "Cuidado com a traseira na saída das curvas lentas.",
        "tyres.worn": "Pneus gastos, estamos a perder aderência.",
        "tyres.puncture": "Furo. Volta às boxes com calma.",
        "damage.front_wing": "Dano na asa da frente.",
        "pit.box": "Box, box.",
        "pit.box_this_lap": "Box nesta volta.",
        "pit.stay_out": "Fica fora.",
        "pit.on_lap": "Paramos na",
        # Plano de corrida
        "plan.one_stop": "Plano de corrida: uma paragem.",
        "plan.two_stops": "Plano de corrida: duas paragens.",
        "plan.no_stop": "Plano de corrida: sem paragens.",
        "plan.start_soft": "Começamos com macios.",
        "plan.start_medium": "Começamos com médios.",
        "plan.start_hard": "Começamos com duros.",
        "plan.b_rain": "Plano B: se chover, paramos para intermédios.",
        "plan.sc_pit": "Safety Car: boa altura para parar.",
        # Modos
        "mode.quali": "Modo qualificação.",
        "mode.race": "Modo corrida.",
        "mode.save_tyres": "Poupa os pneus, saídas suaves.",
        "mode.save_fuel": "Poupa combustível, levanta o pé antes das travagens.",
        "mode.attack": "Ataca agora.",
        "mode.defend": "Defende o interior.",
        # Confirmações das preferências (prefs.rs)
        "prefs.before_corner": "Entendido, digo-te antes de cada curva.",
        "prefs.after_corner": "Entendido, digo-te à saída da curva.",
        "prefs.slower": "Falo mais devagar.",
        "prefs.faster": "Falo mais depressa.",
        "prefs.louder": "Volume mais alto.",
        "prefs.quieter": "Volume mais baixo.",
        "prefs.essential": "Só o essencial a partir de agora.",
        "prefs.more_detail": "Dou-te mais detalhe.",
        "prefs.muted": "Combinado, deixo de falar disso.",
        "prefs.muted_safety_kept": (
            "Combinado, deixo de falar disso. Bandeiras, segurança e limites de pista "
            "continuo a avisar."
        ),
        "prefs.unmuted": "Combinado, volto a falar disso.",
        "prefs.cant_mute_safety": "Isso não posso desligar: é segurança e regras. Digo só o essencial.",
        "prefs.not_understood": "Não percebi, podes repetir?",
        "prefs.one_moment": "Um momento.",
        "prefs.ok": "Entendido.",
        # Cansaço
        "fatigue.irregular": "As últimas voltas estão mais irregulares.",
        "fatigue.break": "Que tal cinco minutos de pausa e água?",
        "fatigue.in_rhythm": "Estás em ritmo, continua assim.",
        # Elogios
        "praise.good_lap": "Boa volta!",
        "praise.personal_best": "Melhor volta pessoal!",
        "praise.well_done": "Muito bem.",
        "praise.good_braking": "Boa travagem.",
        "praise.thats_it": "Isso mesmo.",
        "praise.ideal_improved": "Melhoraste a tua volta ideal.",
        "praise.more_in_braking": "Mas ainda há tempo na travagem da",
        # Resumo do fim da sessão
        "summary.end": "Sessão terminada. Bom trabalho.",
        "summary.went_well": "O que correu bem:",
        "summary.three_things": "Três coisas a melhorar.",
        "summary.first": "Primeiro,",
        "summary.second": "Segundo,",
        "summary.third": "Terceiro,",
        "summary.goal": "Objetivo para a próxima sessão:",
        "summary.best_lap_on": "A tua melhor volta foi na",
        "summary.see_panel": "Tens os detalhes no painel.",
        # Geral
        "radio.check": "Rádio a funcionar, boa sessão.",
        "session.out_lap": "Volta de saída, aquece os pneus.",
        "session.push": "Volta rápida, vai.",
        "session.cool_down": "Volta de arrefecimento.",
    },
}


def _f(tpl: str, lingua: str, n: int | None = None) -> str:
    if n is None:
        return tpl
    ext = por_extenso(n, lingua)
    o = ORDINAIS[lingua][n] if n < len(ORDINAIS[lingua]) else ""
    return tpl.format(n=ext, f=feminino(ext, lingua), o=o)


def frases(lingua: str) -> list[tuple[str, str]]:
    """Lista ordenada (id, texto) de todos os pedaços de uma língua."""
    t = T[lingua]
    out: list[tuple[str, str]] = []

    def serie(chave: str, valores) -> None:
        for v in valores:
            out.append((f"{chave}.{v}", _f(t[chave], lingua, v)))

    serie("corner", CURVAS)
    serie("corner.end", CURVAS)
    serie("corner.next", CURVAS)
    for chave in ("brake.current", "brake.last", "brake.target", "brake.near", "brief.brake"):
        serie(chave, PLACAS)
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
            out.append((f"delta.{sinal}.{d}", _f(t[chave], lingua, d)))
        for s in SEGUNDOS:
            chave = f"delta.{sinal}.s" + ("" if s == 1 else ".pl")
            out.append((f"delta.{sinal}.s.{s}", _f(t[chave], lingua, s)))
    serie("flag.yellow", SETORES)
    serie("flag.dyellow", SETORES)
    serie("lap.end", VOLTAS)
    for m in MINUTOS:
        if m == 1:
            out.append(("rain.in.1", t["rain.in.one"]))
        else:
            out.append((f"rain.in.{m}", _f(t["rain.in"], lingua, m)))
    serie("track.temp", TEMPERATURAS)
    for a in AVISOS_LIMITES:
        if a == 1:
            out.append(("limits.count.1", t["limits.count.one"]))
        else:
            out.append((f"limits.count.{a}", _f(t["limits.count"], lingua, a)))
    out.extend(FIXAS[lingua].items())

    ids = [i for i, _ in out]
    assert len(ids) == len(set(ids)), "ids repetidos no catálogo"
    return out


def tipo(texto: str) -> str:
    """'fim' se fecha a frase (., !, ?), senão 'meio'."""
    return "fim" if texto.rstrip().endswith((".", "!", "?")) else "meio"


def _yaml_str(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def escrever(lingua: str) -> Path:
    voz = VOZ[lingua]
    linhas = [
        f"# Catálogo de pedaços de voz do engenheiro — {lingua}.",
        "# Gerado por scripts/voz/catalogo.py (editar lá, não aqui).",
        f"lingua: {lingua}",
        "modelo: gemini-3-1-flash-tts",
        "voz:",
    ]
    for k in ("voice_name", "accent", "style", "pace"):
        linhas.append(f"  {k}: {voz[k]}")
    linhas.append(f"scene: {_yaml_str(voz['scene'])}")
    linhas.append("frases:")
    for i, texto in frases(lingua):
        linhas.append(f"  - {{id: {i}, tipo: {tipo(texto)}, texto: {_yaml_str(texto)}}}")
    PASTA_CATALOGO.mkdir(parents=True, exist_ok=True)
    destino = PASTA_CATALOGO / f"{lingua}.yaml"
    destino.write_text("\n".join(linhas) + "\n", encoding="utf-8")
    return destino


if __name__ == "__main__":
    for lingua in LINGUAS:
        d = escrever(lingua)
        print(f"{d.relative_to(RAIZ)}: {len(frases(lingua))} pedaços")
