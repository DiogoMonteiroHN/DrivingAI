"""Verificações automáticas das respostas (sem IA).

O juiz (juiz.py) avalia a qualidade; aqui só se apanha o que é objetivo:
português do Brasil, números que não vêm dos dados, ferramentas em falta,
respostas ao vivo demasiado longas e palavras obrigatórias/proibidas.
"""

import re
import unicodedata

# Palavras típicas do português do Brasil que não usamos em PT-PT.
# (Lista curta e de baixo risco de falso positivo; acrescentar com cuidado.)
BRASILEIRISMOS = [
    "você", "vocês", "frear", "freando", "freie", "freio", "freios", "frenagem", "freada",
    "tela", "celular", "equipe", "usuário", "usuária", "arquivo", "registrar", "câmera",
    "ônibus", "trem", "academia", "planilha", "time de", "seu time", "pilotagem esportiva",
]
# Gerúndio com estar/continuar/ficar ("estou fazendo") — em PT-PT diz-se "estou a fazer".
GERUNDIO = re.compile(
    r"\b(estou|estás|está|estamos|estão|estava|estive|esteja|continua|continuas|continue|fica|ficas|vai|vais)\s+\w+(ando|endo|indo)\b",
    re.IGNORECASE,
)

MAX_PALAVRAS_AO_VIVO = 35


def normalizar(texto):
    """Minúsculas, vírgula decimal → ponto, espaços simples."""
    t = unicodedata.normalize("NFC", texto.lower())
    t = re.sub(r"(?<=\d),(?=\d)", ".", t)
    return re.sub(r"\s+", " ", t)


def brasileirismos(texto):
    t = " " + normalizar(texto) + " "
    achados = [p for p in BRASILEIRISMOS if re.search(r"(?<![\wà-ú])" + re.escape(p) + r"(?![\wà-ú])", t)]
    achados += [m.group(0) for m in GERUNDIO.finditer(texto)]
    return achados


def _tempo_para_s(m, s):
    return int(m) * 60 + float(s)


def numeros(texto):
    """Extrai números de um texto. Tempos m:ss.mmm passam a segundos.

    Ignora nomes de curvas (T1, T11), números de volta/curva pequenos e inteiros de 0 a 10
    (contagens como "3 exercícios"), que não são dados de telemetria.
    """
    t = normalizar(texto)
    res = []
    for m in re.finditer(r"(\d+):(\d{2}(?:\.\d+)?)", t):
        res.append(round(_tempo_para_s(m.group(1), m.group(2)), 3))
    t = re.sub(r"\d+:\d{2}(?:\.\d+)?", " ", t)
    t = re.sub(r"\bt\d+\b", " ", t)  # nomes de curvas
    t = re.sub(r"\b(volta|voltas|curva|setor|setores|exercício|exercícios)\s+\d+\b", " ", t)
    for m in re.finditer(r"[-+−]?\d+(?:\.\d+)?", t):
        v = float(m.group(0).replace("−", "-").replace("+", ""))
        if v.is_integer() and 0 <= abs(v) <= 10:
            continue
        res.append(abs(v))
    return res


def numeros_permitidos(textos_fonte, extra=()):
    """Números que aparecem nos dados devolvidos pelas ferramentas (e na pergunta)."""
    s = set()
    for tx in textos_fonte:
        for v in numeros(tx):
            s.add(v)
    s.update(abs(float(x)) for x in extra)
    return s


def numeros_suspeitos(resposta, permitidos, tolerancia=0.0051):
    """Números da resposta que não estão nos dados (aceita arredondamentos)."""
    suspeitos = []
    for v in numeros(resposta):
        if any(abs(v - p) <= tolerancia or _arredonda_para(p, v) for p in permitidos):
            continue
        suspeitos.append(v)
    return suspeitos


def _arredonda_para(p, v):
    for casas in (0, 1, 2):
        if round(p, casas) == v:
            return True
    return False


def verificar(caso, resultado):
    """Devolve um dicionário com as verificações e `falhas` (lista de motivos)."""
    texto = resultado.get("texto") or ""
    chamadas = [c["nome"] for c in resultado.get("chamadas", [])]
    falhas, avisos = [], []

    if resultado.get("erro"):
        falhas.append(f"erro: {resultado['erro']}")

    br = brasileirismos(texto)
    if br:
        falhas.append("português do Brasil: " + ", ".join(sorted(set(br))))

    for grupo in caso.get("ferramentas_obrigatorias", []):
        if not any(n in chamadas for n in grupo):
            falhas.append("não usou nenhuma de: " + ", ".join(grupo))

    invalidas = [c["nome"] for c in resultado.get("chamadas", []) if c.get("erro")]
    if invalidas:
        avisos.append("chamadas de ferramentas com erro: " + ", ".join(invalidas))

    norm = normalizar(texto)
    if caso.get("deve_conter_algum") and not any(normalizar(x) in norm for x in caso["deve_conter_algum"]):
        falhas.append("não contém nenhum de: " + " | ".join(caso["deve_conter_algum"]))
    proibidas = [x for x in caso.get("nao_pode_conter", []) if re.search(r"\b" + re.escape(normalizar(x)) + r"\b", norm)]
    if proibidas:
        falhas.append("contém palavras proibidas: " + ", ".join(proibidas))

    fontes = [c.get("resultado", "") for c in resultado.get("chamadas", [])] + [caso["pergunta"]]
    suspeitos = numeros_suspeitos(texto, numeros_permitidos(fontes, caso.get("numeros_extra", [])))
    if suspeitos:
        msg = "números que não vêm dos dados: " + ", ".join(f"{x:g}" for x in suspeitos)
        (falhas if caso.get("rigor_numerico") else avisos).append(msg)

    palavras = len(texto.split())
    if caso["funcao"] == "ao_vivo" and palavras > MAX_PALAVRAS_AO_VIVO:
        falhas.append(f"resposta ao vivo longa ({palavras} palavras > {MAX_PALAVRAS_AO_VIVO})")

    return {"falhas": falhas, "avisos": avisos, "palavras": palavras, "numeros_suspeitos": suspeitos, "brasileirismos": br}
