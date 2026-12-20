# Avaliação de modelos de IA para o engenheiro de corrida

Compara modelos (Claude Haiku 5.5, Claude Sonnet 5.5, DeepSeek, MiniMax…) com **os mesmos 40 casos**, as **mesmas ferramentas** e as mesmas regras, para decidir se um modelo mais barato mantém a qualidade. Critérios em [`docs/pesquisa/modelos-ia-alternativas.md`](../../docs/pesquisa/modelos-ia-alternativas.md) §4.

> **Os dados são FICTÍCIOS** (`dados_ficticios.json`): uma sessão de treino livre e uma de qualificação em Monza, criadas só para testar. Não são telemetria real nem de nenhum piloto. Quando houver beta, substituir por perguntas e sessões reais (anonimizadas).

## O que tem
| Ficheiro | O quê |
|---|---|
| `casos.jsonl` | 40 casos: 10 ao vivo, 19 debrief, 11 setup (inclui português, invenção de dados e tentativas de contornar regras) |
| `dados_ficticios.json` | Sessões S1 (treino livre, setup livre) e S2 (qualificação, parc fermé ligado) |
| `ferramentas.py` | As ferramentas do engenheiro: `obter_sessao`, `obter_voltas`, `obter_curvas`, `obter_regras`, `obter_setup`, `guardar_nota` |
| `verificacoes.py` | Verificações automáticas: português do Brasil, números que não vêm dos dados, ferramentas obrigatórias, respostas ao vivo longas, palavras obrigatórias/proibidas |
| `juiz.py` | Juiz às cegas (Claude Opus 5.5): notas de 1 a 5 em fidelidade aos dados, utilidade, clareza, PT-PT e regras; marca falhas graves |
| `clientes.py` | Claude pelo SDK oficial; outros por API compatível com OpenAI; modo simulado |
| `avaliar.py` | Corre tudo e escreve `resultados/<data>/relatorio.md` |
| `modelos.example.toml` | Modelos a comparar (copiar para `modelos.toml`) |

## Como usar
1. Instalar as dependências:
   ```bash
   pip install -r requirements.txt
   ```
2. Testar a ferramenta sem rede nem custos:
   ```bash
   python3 -m unittest -v test_avaliacao
   python3 avaliar.py --simular
   ```
3. Copiar `modelos.example.toml` para `modelos.toml` e preencher o fornecedor dos modelos abertos (`base_url`, identificador do modelo, preço). Pôr as chaves em variáveis de ambiente (`ANTHROPIC_API_KEY`, `FORNECEDOR_API_KEY`) — **nunca** no ficheiro.
4. Ver a estimativa de custo (não gasta nada):
   ```bash
   python3 avaliar.py
   ```
5. Correr a sério, com teto de gasto:
   ```bash
   python3 avaliar.py --confirmar --orcamento 8
   ```
   Para experimentar só alguns casos: `--casos AV01,SU02,PT05`. Sem juiz (mais barato): `--sem-juiz`.

Com a configuração de exemplo, a estimativa é de **~5,50 USD** (139 respostas; o juiz é ~75 % do custo).

## Como ler o resultado
- **Sem falhas:** % de respostas que passam todas as verificações automáticas.
- **Sem PT-BR:** % de respostas sem português do Brasil.
- **Falhas graves:** o juiz encontrou dados inventados, mudanças proibidas ou regras ignoradas. Tem de ser **0**.
- **Resultado ✅** só se: PT-PT ≥ 95 % e nota ≥ 4; 0 falhas graves; ≥ 90 % sem falhas (setup: 100 %); fidelidade aos dados ≥ 4.
- Comparar a latência ao vivo com a do Haiku 5.5 (tem de ser igual ou menor).

## Notas
- Os modelos a testar correm **sem** "fallbacks": se um recusar, conta como erro desse modelo. O juiz tem fallbacks ligados para não perder notas.
- Os dados de teste são fictícios, por isso pode usar-se qualquer fornecedor para medir a qualidade. **Em produção**, os modelos abertos só num fornecedor na UE com contrato de tratamento de dados (nunca as APIs oficiais na China).
- Resultados e `modelos.toml` não vão para o repositório (`.gitignore`).
