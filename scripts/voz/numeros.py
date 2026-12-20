"""Números por extenso (0–999) nas 4 línguas da voz do engenheiro.

Escritos à mão (sem dependências) para controlar a variante: PT-PT diz "dezasseis",
PT-BR diz "dezesseis". O TTS recebe sempre o número por extenso, para não escolher
a forma errada.
"""

_PT_UNIDADES = [
    "zero", "um", "dois", "três", "quatro", "cinco", "seis", "sete", "oito", "nove",
    "dez", "onze", "doze", "treze", "catorze", "quinze",
]
_PT_PT_TEENS = ["dezasseis", "dezassete", "dezoito", "dezanove"]
_PT_BR_TEENS = ["dezesseis", "dezessete", "dezoito", "dezenove"]
_PT_DEZENAS = ["", "", "vinte", "trinta", "quarenta", "cinquenta", "sessenta", "setenta",
               "oitenta", "noventa"]
_PT_CENTENAS = ["", "cento", "duzentos", "trezentos", "quatrocentos", "quinhentos",
                "seiscentos", "setecentos", "oitocentos", "novecentos"]


def _pt(n: int, teens: list[str]) -> str:
    if n == 14 and teens is _PT_BR_TEENS:
        return "quatorze"  # forma mais comum no Brasil
    if n < 16:
        return _PT_UNIDADES[n]
    if n < 20:
        return teens[n - 16]
    if n < 100:
        d, u = divmod(n, 10)
        return _PT_DEZENAS[d] + ("" if u == 0 else " e " + _PT_UNIDADES[u])
    if n == 100:
        return "cem"
    c, r = divmod(n, 100)
    return _PT_CENTENAS[c] + ("" if r == 0 else " e " + _pt(r, teens))


_ES_0_29 = [
    "cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez",
    "once", "doce", "trece", "catorce", "quince", "dieciséis", "diecisiete", "dieciocho",
    "diecinueve", "veinte", "veintiuno", "veintidós", "veintitrés", "veinticuatro",
    "veinticinco", "veintiséis", "veintisiete", "veintiocho", "veintinueve",
]
_ES_DECENAS = ["", "", "", "treinta", "cuarenta", "cincuenta", "sesenta", "setenta",
               "ochenta", "noventa"]
_ES_CENTENAS = ["", "ciento", "doscientos", "trescientos", "cuatrocientos", "quinientos",
                "seiscientos", "setecientos", "ochocientos", "novecientos"]


def _es(n: int) -> str:
    if n < 30:
        return _ES_0_29[n]
    if n < 100:
        d, u = divmod(n, 10)
        return _ES_DECENAS[d] + ("" if u == 0 else " y " + _ES_0_29[u])
    if n == 100:
        return "cien"
    c, r = divmod(n, 100)
    return _ES_CENTENAS[c] + ("" if r == 0 else " " + _es(r))


_EN_0_19 = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen",
    "nineteen",
]
_EN_TENS = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty",
            "ninety"]


def _en(n: int) -> str:
    if n < 20:
        return _EN_0_19[n]
    if n < 100:
        d, u = divmod(n, 10)
        return _EN_TENS[d] + ("" if u == 0 else "-" + _EN_0_19[u])
    c, r = divmod(n, 100)
    # Inglês britânico: "one hundred and twenty".
    return _EN_0_19[c] + " hundred" + ("" if r == 0 else " and " + _en(r))


def por_extenso(n: int, lingua: str) -> str:
    if not 0 <= n <= 999:
        raise ValueError(f"número fora do intervalo: {n}")
    if lingua == "pt-PT":
        return _pt(n, _PT_PT_TEENS)
    if lingua == "pt-BR":
        return _pt(n, _PT_BR_TEENS)
    if lingua == "es-ES":
        return _es(n)
    if lingua == "en-GB":
        return _en(n)
    raise ValueError(f"língua desconhecida: {lingua}")


def antes_de_nome(texto: str, lingua: str) -> str:
    """ES: 'uno' → 'un' antes de um substantivo masculino ("un segundo", "treinta y un
    grados"). Nas outras línguas fica igual."""
    if lingua == "es-ES":
        if texto == "uno" or texto.endswith(" uno"):
            return texto[:-3] + "un"
        if texto.endswith("veintiuno"):
            return texto[:-9] + "veintiún"
    return texto


def feminino(texto: str, lingua: str) -> str:
    """'um'/'dois' → 'uma'/'duas' (ex.: "duas décimas"). Só PT; ES 'una' para 'uno'."""
    if lingua in ("pt-PT", "pt-BR"):
        palavras = texto.split(" ")
        if palavras[-1] == "um":
            palavras[-1] = "uma"
        elif palavras[-1] == "dois":
            palavras[-1] = "duas"
        return " ".join(palavras)
    if lingua == "es-ES" and texto.endswith("uno"):
        return texto[:-3] + "una"
    return texto
