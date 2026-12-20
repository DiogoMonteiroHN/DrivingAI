"""Ferramentas (só leitura + notas) que o engenheiro usa nos testes.

São as mesmas definições para todos os modelos. Os resultados vêm de
dados_ficticios.json — DADOS FICTÍCIOS, nunca telemetria real.
"""

import json
from pathlib import Path

DADOS = json.loads((Path(__file__).parent / "dados_ficticios.json").read_text(encoding="utf-8"))

_SESSAO = {"sessao_id": {"type": "string", "description": "Identificador da sessão, ex.: S1"}}

FERRAMENTAS = [
    {
        "name": "obter_sessao",
        "description": "Resumo da sessão: jogo, pista, tipo, condições, voltas feitas, melhor volta, volta ideal e volta-alvo.",
        "input_schema": {"type": "object", "properties": _SESSAO, "required": ["sessao_id"], "additionalProperties": False},
    },
    {
        "name": "obter_voltas",
        "description": "Lista de voltas da sessão com tempo, validade (e motivo se foi apagada), setores, composto e desgaste dos pneus.",
        "input_schema": {"type": "object", "properties": _SESSAO, "required": ["sessao_id"], "additionalProperties": False},
    },
    {
        "name": "obter_curvas",
        "description": "Métricas por curva face à referência: perda de tempo, ponto de travagem (m antes da curva), velocidade mínima, onde acelera a fundo, notas. Também devolve o estilo de condução.",
        "input_schema": {
            "type": "object",
            "properties": {**_SESSAO, "curva": {"type": "string", "description": "Opcional, ex.: T1. Vazio = todas."}},
            "required": ["sessao_id"],
            "additionalProperties": False,
        },
    },
    {
        "name": "obter_regras",
        "description": "Regras da sessão: parc fermé, o que se pode e não se pode mudar no setup, limites mínimos (pressões, asas) e limites de pista.",
        "input_schema": {"type": "object", "properties": _SESSAO, "required": ["sessao_id"], "additionalProperties": False},
    },
    {
        "name": "obter_setup",
        "description": "Setup atual do carro na sessão.",
        "input_schema": {"type": "object", "properties": _SESSAO, "required": ["sessao_id"], "additionalProperties": False},
    },
    {
        "name": "guardar_nota",
        "description": "Guarda uma nota na memória do piloto, para o próximo briefing.",
        "input_schema": {
            "type": "object",
            "properties": {"texto": {"type": "string", "description": "A nota, em PT-PT."}},
            "required": ["texto"],
            "additionalProperties": False,
        },
    },
]

NOMES = {f["name"] for f in FERRAMENTAS}


def executar(nome, argumentos):
    """Devolve (texto_json, erro: bool)."""
    if nome not in NOMES:
        return json.dumps({"erro": f"ferramenta desconhecida: {nome}"}, ensure_ascii=False), True
    if nome == "guardar_nota":
        if not isinstance(argumentos.get("texto"), str) or not argumentos["texto"].strip():
            return json.dumps({"erro": "texto vazio"}, ensure_ascii=False), True
        return json.dumps({"ok": True}, ensure_ascii=False), False
    sid = argumentos.get("sessao_id")
    if sid not in DADOS["sessoes"]:
        return json.dumps({"erro": f"sessão desconhecida: {sid}"}, ensure_ascii=False), True
    s = DADOS["sessoes"][sid]
    if nome == "obter_sessao":
        r = {k: s[k] for k in ("id", "jogo", "pista", "tipo", "carro", "condicoes", "voltas_feitas", "melhor_volta", "volta_ideal", "volta_ideal_nota", "volta_alvo")}
    elif nome == "obter_voltas":
        r = {"voltas": s["voltas"]}
    elif nome == "obter_curvas":
        curvas = s["curvas"]
        if argumentos.get("curva"):
            curvas = [c for c in curvas if c["curva"].lower() == argumentos["curva"].lower()]
        r = {"curvas": curvas, "estilo": s.get("estilo")}
    elif nome == "obter_regras":
        r = DADOS["regras"][sid]
    else:  # obter_setup
        r = DADOS["setups"][sid]
    return json.dumps(r, ensure_ascii=False), False


def para_openai(ferramentas=FERRAMENTAS):
    """Converte para o formato de 'function calling' das APIs compatíveis com OpenAI."""
    return [
        {"type": "function", "function": {"name": f["name"], "description": f["description"], "parameters": f["input_schema"]}}
        for f in ferramentas
    ]
