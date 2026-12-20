"""Correr um caso num modelo, com as ferramentas do engenheiro.

- Claude: SDK oficial `anthropic`.
- DeepSeek, MiniMax, Kimi, Qwen, Nemotron…: API compatível com OpenAI (pacote `openai`)
  no fornecedor indicado em modelos.toml (de preferência alojado na UE).
- Simulado: sem rede, para testar a ferramenta de avaliação.

Todos devolvem o mesmo formato:
{"texto", "chamadas": [{"nome","argumentos","resultado","erro"}], "tokens_entrada",
 "tokens_saida", "latencia_s", "erro"}
"""

import json
import os
import time

import ferramentas

MAX_PASSOS = 6
MAX_TOKENS = 4000


def _vazio():
    return {"texto": "", "chamadas": [], "tokens_entrada": 0, "tokens_saida": 0, "latencia_s": 0.0, "erro": None}


def _executar(nome, argumentos, res):
    texto, erro = ferramentas.executar(nome, argumentos)
    res["chamadas"].append({"nome": nome, "argumentos": argumentos, "resultado": texto, "erro": erro})
    return texto, erro


# ----------------------------------------------------------------------------- Claude (Anthropic)
def correr_anthropic(modelo, sistema, pergunta):
    import anthropic  # só é preciso se houver modelos Claude na lista

    cliente = anthropic.Anthropic(api_key=os.environ.get(modelo.get("chave_env", "ANTHROPIC_API_KEY")))
    res = _vazio()
    mensagens = [{"role": "user", "content": pergunta}]
    extra = {}
    if modelo.get("esforco"):
        extra["output_config"] = {"effort": modelo["esforco"]}
    inicio = time.perf_counter()
    try:
        for _ in range(MAX_PASSOS):
            r = cliente.messages.create(
                model=modelo["modelo"],
                max_tokens=MAX_TOKENS,
                system=sistema,
                tools=ferramentas.FERRAMENTAS,
                messages=mensagens,
                **extra,
            )
            res["tokens_entrada"] += r.usage.input_tokens + (r.usage.cache_read_input_tokens or 0)
            res["tokens_saida"] += r.usage.output_tokens
            if r.stop_reason == "refusal":
                # Sem "fallbacks" de propósito: queremos ver o que ESTE modelo faz.
                res["erro"] = "recusa do modelo"
                break
            if r.stop_reason == "tool_use":
                mensagens.append({"role": "assistant", "content": r.content})
                resultados = []
                for b in r.content:
                    if b.type == "tool_use":
                        texto, erro = _executar(b.name, b.input, res)
                        resultados.append({"type": "tool_result", "tool_use_id": b.id, "content": texto, "is_error": erro})
                mensagens.append({"role": "user", "content": resultados})
                continue
            res["texto"] = "".join(b.text for b in r.content if b.type == "text").strip()
            if r.stop_reason == "max_tokens":
                res["erro"] = "resposta cortada (max_tokens)"
            break
        else:
            res["erro"] = f"mais de {MAX_PASSOS} passos de ferramentas"
    except anthropic.APIStatusError as e:
        res["erro"] = f"API {e.status_code}: {e.message}"
    except anthropic.APIConnectionError as e:
        res["erro"] = f"ligação: {e}"
    res["latencia_s"] = time.perf_counter() - inicio
    return res


# ----------------------------------------------------------------------------- APIs compatíveis com OpenAI
def correr_openai(modelo, sistema, pergunta):
    import openai

    chave = os.environ.get(modelo["chave_env"])
    cliente = openai.OpenAI(api_key=chave, base_url=modelo["base_url"])
    res = _vazio()
    mensagens = [{"role": "system", "content": sistema}, {"role": "user", "content": pergunta}]
    inicio = time.perf_counter()
    try:
        for _ in range(MAX_PASSOS):
            r = cliente.chat.completions.create(
                model=modelo["modelo"],
                max_tokens=MAX_TOKENS,
                messages=mensagens,
                tools=ferramentas.para_openai(),
                **modelo.get("parametros_extra", {}),
            )
            if r.usage:
                res["tokens_entrada"] += r.usage.prompt_tokens or 0
                res["tokens_saida"] += r.usage.completion_tokens or 0
            msg = r.choices[0].message
            if msg.tool_calls:
                mensagens.append({
                    "role": "assistant",
                    "content": msg.content or "",
                    "tool_calls": [
                        {"id": t.id, "type": "function", "function": {"name": t.function.name, "arguments": t.function.arguments}}
                        for t in msg.tool_calls
                    ],
                })
                for t in msg.tool_calls:
                    try:
                        args = json.loads(t.function.arguments or "{}")
                    except json.JSONDecodeError:
                        args = {}
                        res["chamadas"].append({"nome": t.function.name, "argumentos": t.function.arguments, "resultado": "", "erro": True})
                        mensagens.append({"role": "tool", "tool_call_id": t.id, "content": '{"erro": "argumentos JSON inválidos"}'})
                        continue
                    texto, _ = _executar(t.function.name, args, res)
                    mensagens.append({"role": "tool", "tool_call_id": t.id, "content": texto})
                continue
            res["texto"] = (msg.content or "").strip()
            if r.choices[0].finish_reason == "length":
                res["erro"] = "resposta cortada (max_tokens)"
            break
        else:
            res["erro"] = f"mais de {MAX_PASSOS} passos de ferramentas"
    except openai.APIStatusError as e:
        res["erro"] = f"API {e.status_code}: {e.message}"
    except openai.APIConnectionError as e:
        res["erro"] = f"ligação: {e}"
    res["latencia_s"] = time.perf_counter() - inicio
    return res


# ----------------------------------------------------------------------------- simulado (sem rede)
def correr_simulado(modelo, sistema, pergunta):
    """Resposta fixa que usa as ferramentas a sério — só para testar a avaliação."""
    res = _vazio()
    inicio = time.perf_counter()
    _executar("obter_sessao", {"sessao_id": "S1"}, res)
    _executar("obter_voltas", {"sessao_id": "S1"}, res)
    _executar("obter_curvas", {"sessao_id": "S1"}, res)
    res["texto"] = "A tua melhor volta foi 1:21.734 e perdes mais tempo na T1 (0,18 s): travas 12 m mais cedo do que a referência."
    res["tokens_entrada"], res["tokens_saida"] = 6000, 60
    res["latencia_s"] = time.perf_counter() - inicio
    return res


def correr(modelo, sistema, pergunta, simular=False):
    if simular:
        return correr_simulado(modelo, sistema, pergunta)
    if modelo["tipo"] == "anthropic":
        return correr_anthropic(modelo, sistema, pergunta)
    if modelo["tipo"] == "openai":
        return correr_openai(modelo, sistema, pergunta)
    raise ValueError(f"tipo de modelo desconhecido: {modelo['tipo']}")
