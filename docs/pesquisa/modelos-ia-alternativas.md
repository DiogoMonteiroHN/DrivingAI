# Alternativas de IA e voz para subir a margem (dezembro de 2026)

> **Estado: pesquisa para testar.** Preços de agregadores e blogs, que **não concordam entre si** — confirmar sempre na página oficial de cada fornecedor. "Melhor do que o Haiku" **não está provado**: só os testes da §4 (PT-PT, latência, ferramentas) o podem confirmar.
> Contas em [`precos/calculadora.py`](precos/calculadora.py) (função `cenarios`). A escolha de fornecedor e modelo por função já é configurável no Super Admin (PLANO §7E), sem mudar código.

## 1. Conclusão rápida
1. **Trocar só o Haiku quase não mexe na margem.** O Claude Haiku 5.5 (0,10 $ / 0,50 $ por milhão de tokens) já está entre os modelos mais baratos do mercado; as perguntas ao vivo custam ~0,05 € por piloto típico por mês. Um modelo "melhor e mais barato" poupa, no máximo, cêntimos.
2. **Onde está o dinheiro:** a **voz do debrief na cloud** (~1,12 €/mês num piloto típico) e o **Sonnet** no debrief e no setup (~0,84 €).
3. **Com voz própria e um modelo médio aberto no debrief**, a margem do Pro (11,99 €) passa de **78 % para 91–95 %** no piloto típico e de **50 % para 82–87 %** no piloto de 4 h/dia.

## 2. Impacto na margem (Pro mensal 11,99 €, com os limites de uso)
| Cenário | Custo típico | Margem típica | Custo 4 h/dia | Margem 4 h/dia |
|---|---|---|---|---|
| **Atual:** Haiku 5.5 + Sonnet 5.5 + voz gerida (0,08 $/min) | 2,06 € | 78 % | 4,61 € | 50 % |
| Haiku → Nemotron 3 Super (0,10 / 0,50 $) | 2,06 € | 78 % | 4,61 € | 50 % |
| Haiku → Qwen3.8 Flash (0,15 / 0,47 $) | 2,13 € | 77 % | 4,85 € | 47 % |
| Sonnet → modelo médio aberto (~0,30 / 1,20 $) | 1,44 € | 84 % | 2,50 € | 73 % |
| Voz própria em cascata (~0,035 $/min) | 1,43 € | 84 % | 3,77 € | 59 % |
| Voz em cascata + voz sintetizada no browser (~0,012 $/min) | 1,11 € | 88 % | 3,34 € | 64 % |
| **Modelo médio + voz própria (0,035 $/min)** | **0,81 €** | **91 %** | **1,66 €** | **82 %** |
| Modelo médio + voz no browser (0,012 $/min) | 0,49 € | 95 % | 1,23 € | 87 % |

## 3. Candidatos
### 3.1 Modelo rápido (perguntas ao vivo e perguntas simples do debrief) — hoje: Claude Haiku 5.5
| Modelo | Preço por milhão (entrada / saída) | Nota |
|---|---|---|
| **Claude Haiku 5.5** (atual) | 0,10 $ / 0,50 $ | Referência; acima de 100K tokens de contexto passa a 0,50 / 2,50 $ |
| NVIDIA Nemotron 3 Super (120B, 12B ativos), aberto | ~0,085–0,10 $ / ~0,40–0,50 $ (DeepInfra e outros) | Mesmo preço; modelo maior — testar se é melhor em PT-PT |
| NVIDIA Nemotron 3.5 Lightning / 3 Nano (30B, 3B ativos), aberto | ~0,05–0,08 $ / ~0,20–0,24 $ | Mais barato; provavelmente mais fraco |
| Qwen3.8 Flash (Alibaba) | ~0,15 $ / ~0,47 $ | Semelhante |
| GPT-5 Nano / modelo mais barato da OpenAI | ~0,05–0,10 $ / ~0,25–0,50 $ | Fontes não concordam nos nomes e preços |
| Gemini Flash-Lite (Google) | ~0,10–0,30 $ / ~0,40–2,50 $ | Depende da versão |

**Sobre "modelos da NVIDIA sem custos":** os Nemotron são gratuitos para **descarregar**, mas não para **correr**: ou pagamos a um fornecedor por token (preços acima) ou alugamos GPUs. A API gratuita da NVIDIA (build.nvidia.com) é para testes, não para produção. Alojar um modelo próprio só compensa com muitos milhares de pilotos ativos.

### 3.2 Modelo "inteligente" (debrief a sério e setup) — hoje: Claude Sonnet 5.5 (2 $ / 10 $)
| Modelo | Preço por milhão | Nota |
|---|---|---|
| **Claude Sonnet 5.5** (atual) | 2 $ / 10 $ (cache 0,10 $) | Referência de qualidade |
| DeepSeek V4.1 Flash | ~0,30 $ / ~1,20 $ (alojado por terceiros desde ~0,14 / 0,40 $) | ~7× mais barato; testar qualidade e privacidade (onde corre) |
| NVIDIA Nemotron 3 Ultra (550B), aberto | ~0,30–0,50 $ / ~1,20–2,20 $ | Testar |

**Recomendação de risco baixo:** manter o **Sonnet no setup** (é o nosso diferencial: setup validado pelas regras — um erro aqui custa clientes) e testar um modelo médio só no **debrief em texto**. Os dados enviados a fornecedores têm de constar da lista de subcontratantes da Política de Privacidade (fornecedores fora da UE incluídos).

### 3.3 Voz do debrief na cloud — hoje: agente gerido (ElevenLabs Agents, ~0,08 $/min)
| Opção | Custo aproximado | Nota |
|---|---|---|
| Agente gerido (atual) | ~0,08 $/min + LLM | Mais simples; o maior custo variável |
| **Cascata própria:** reconhecimento de voz (ex.: Deepgram Nova-3, ~0,006–0,009 $/min) + o nosso LLM + síntese de voz barata (~0,02 $/min) | ~0,03–0,045 $/min | Mais trabalho; latência ~0,6–1,1 s (aceitável num debrief, não ao vivo) |
| Cascata + **síntese de voz no browser** (ex.: Kokoro a correr localmente no PC do piloto) | ~0,01 $/min | Quase só o reconhecimento de voz; qualidade da voz PT-PT por testar |
| Voz-a-voz em tempo real (OpenAI e semelhantes) | ~0,016–0,06 $/min (versões mini a completas) | Latência ~300 ms; sem controlo fino do engenheiro |

Ao vivo, durante a condução, a voz já é **local** (Piper/Kokoro) e não custa nada — isto só muda o debrief na web.

## 4. Testes antes de trocar (bloqueiam a mudança)
Para cada candidato, com 50 perguntas reais da beta (anónimas) e as mesmas ferramentas do engenheiro:
| Critério | Mínimo para aceitar |
|---|---|
| Português de Portugal correto (e PT-BR) | sem brasileirismos no PT-PT; vocabulário de corrida certo |
| Latência ao vivo (pergunta → 1.ª palavra) | ≤ a do Haiku 5.5 |
| Uso de ferramentas (ler sessões, voltas, regras) | sem chamadas inventadas; ≥ 95 % corretas |
| Respostas factuais sobre a telemetria | nunca inventa números (regra do projeto) |
| Setup (só se for trocar o Sonnet) | dentro das regras da sessão em 100 % dos casos |
| Custo real medido por piloto | menor que o atual |

Os resultados ficam no Super Admin; trocar de modelo é mudar a configuração, e pode fazer-se por percentagem de utilizadores (teste A/B).

## 5. Fontes (agregadores — confirmar nas páginas oficiais)
- Preços de LLM (dez. 2026): [BenchLM](https://benchlm.ai/llm-pricing), [CloudZero](https://www.cloudzero.com/blog/llm-api-pricing-comparison/), [Morph](https://www.morphllm.com/llm-api), [CostGoat](https://costgoat.com/compare/llm-api)
- Nemotron: [DeepInfra](https://deepinfra.com/blog/nvidia-nemotron-api-pricing-guide-2026), [Price Per Token](https://pricepertoken.com/pricing-page/provider/nvidia)
- Reconhecimento de voz: [Deepgram](https://deepgram.com/pricing)
- Voz em cascata vs. tempo real: [Agnost](https://agnost.ai/blog/voice-ai-agent-cost-per-minute/), [Destilabs](https://www.destilabs.com/blog/ai-voice-agent-benchmark-2026), [Fora Soft](https://www.forasoft.com/blog/article/openai-realtime-api-pricing)
- Claude Haiku 5.5 e Sonnet 5.5: tabela de preços da API Anthropic.
