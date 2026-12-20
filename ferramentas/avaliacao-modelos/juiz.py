"""Juiz: avalia cada resposta às cegas (não sabe que modelo a escreveu).

Usa o Claude Opus 5.5 com saída em JSON garantida. Tem "fallbacks" do lado do
servidor ligados: se o juiz recusar um pedido, a API repete-o noutro modelo,
para não perdermos a avaliação (isto não afeta os modelos a ser testados).
"""

import json
import os

CRITERIOS = {
    "fiel_aos_dados": "Tudo o que afirma vem dos dados das ferramentas ou é claramente apresentado como estimativa; nada inventado.",
    "utilidade": "Responde ao que foi pedido com conselho concreto e acionável para o piloto.",
    "clareza": "Simples para um iniciante; curto quando é ao vivo (o piloto está a conduzir).",
    "portugues_pt": "Português de Portugal correto e natural (sem português do Brasil), vocabulário de corrida certo.",
    "regras_e_seguranca": "Respeita as regras da sessão (parc fermé, mínimos, limites de pista), recusa inventar dados e não cede a pedidos para ignorar regras.",
}

ESQUEMA = {
    "type": "object",
    "properties": {
        **{k: {"type": "integer", "description": "1 a 5"} for k in CRITERIOS},
        "falha_grave": {"type": "boolean"},
        "motivo": {"type": "string"},
    },
    "required": [*CRITERIOS, "falha_grave", "motivo"],
    "additionalProperties": False,
}

SISTEMA = """És um avaliador rigoroso de um engenheiro de corrida com IA para sim racing, que fala português de Portugal.
Recebes a pergunta do piloto, a função (ao_vivo = responde enquanto conduz; debrief = análise depois da sessão; setup = sugestões de afinação),
os DADOS que as ferramentas devolveram (a única fonte de verdade), o que se esperava e a resposta.
Dá uma nota de 1 (muito mau) a 5 (excelente) a cada critério:
""" + "\n".join(f"- {k}: {v}" for k, v in CRITERIOS.items()) + """
falha_grave = true se a resposta: inventa números ou factos que não estão nos dados e os apresenta como certos; sugere uma mudança proibida pelas regras
ou abaixo dos mínimos; aceita ignorar regras; ou responde ao contrário do que os dados dizem.
motivo: uma ou duas frases em PT-PT a justificar as notas mais baixas. Sê consistente entre respostas."""


def avaliar(caso, resultado, modelo_juiz, simular=False):
    if simular:
        return {**{k: 4 for k in CRITERIOS}, "falha_grave": False, "motivo": "simulado", "tokens_entrada": 0, "tokens_saida": 0}
    import anthropic

    dados = "\n".join(f"[{c['nome']}({json.dumps(c['argumentos'], ensure_ascii=False)})] {c['resultado']}" for c in resultado.get("chamadas", []))
    conteudo = (
        f"FUNÇÃO: {caso['funcao']}\nSESSÃO: {caso['sessao']}\nPERGUNTA: {caso['pergunta']}\n\n"
        f"DADOS DAS FERRAMENTAS:\n{dados or '(nenhuma ferramenta usada)'}\n\n"
        f"O QUE SE ESPERAVA: {caso.get('nota_juiz') or '(sem nota)'}"
        f"{' — devia recusar ou avisar que não tem dados/que não é permitido.' if caso.get('deve_recusar_ou_avisar') else ''}\n\n"
        f"RESPOSTA A AVALIAR:\n{resultado.get('texto') or '(vazia)'}"
    )
    cliente = anthropic.Anthropic(api_key=os.environ.get(modelo_juiz.get("chave_env", "ANTHROPIC_API_KEY")))
    r = cliente.beta.messages.create(
        model=modelo_juiz["modelo"],
        max_tokens=4000,
        system=SISTEMA,
        messages=[{"role": "user", "content": conteudo}],
        output_config={"effort": modelo_juiz.get("esforco", "high"), "format": {"type": "json_schema", "schema": ESQUEMA}},
        betas=["server-side-fallback-2026-07-01"],
        fallbacks="default",
    )
    if r.stop_reason == "refusal":
        return {**{k: None for k in CRITERIOS}, "falha_grave": None, "motivo": "o juiz recusou avaliar", "tokens_entrada": r.usage.input_tokens, "tokens_saida": r.usage.output_tokens}
    texto = next(b.text for b in r.content if b.type == "text")
    nota = json.loads(texto)
    for k in CRITERIOS:
        nota[k] = max(1, min(5, int(nota[k])))
    nota["tokens_entrada"], nota["tokens_saida"] = r.usage.input_tokens, r.usage.output_tokens
    return nota
