# Preços e margens — proposta (dezembro de 2026)

> **Estado: preços escolhidos a 20/12/2026 (opção C, +40 %); custos ainda por medir.** Os custos de uso são **ESTIMATIVAS** nossas (o PLANO §8 manda medir o custo real por utilizador na Fase 2). As contas estão em [`precos/calculadora.py`](precos/calculadora.py): mudar os pressupostos e correr `python3 docs/pesquisa/precos/calculadora.py`.
> Nada aqui é para usar em marketing até ser confirmado.

## 1. Recomendação (atualizada a 20/12/2026: +40 % para ter mais margem)

| Plano | Mensal (IVA incl.) | Anual (IVA incl.) | Por piloto | Margem bruta típica* |
|---|---|---|---|---|
| **Grátis** | 0 € | — | — | custo ≈ 0,11 €/mês por utilizador |
| **Pro** (1 piloto) | **16,79 €** | **139,99 €** (≈ 11,67 €/mês) | 16,79 € | ~84 % mensal / ~77 % anual |
| **Equipa** (3 pilotos) | **41,99 €** (2,5 × Pro) | **377,99 €** | 14,00 € | ~81 % mensal / ~75 % anual |
| Lugar extra (Equipa) | **11,19 €** | 100,79 € | — | ~76 % mensal / ~69 % anual |

\* Margem bruta = (preço sem IVA − comissões Stripe − custo de IA e dados) ÷ (preço sem IVA − Stripe), para um piloto de uso "típico", com o encaminhamento e os limites da §4. Não inclui custos fixos nem marketing.

**Como se chegou aqui:**
- A proposta de partida era Pro 11,99 € / Equipa 29,99 € (margem típica ~78 % / ~73 %), já acima dos 9,99 € (~73 %).
- Decisão de 20/12/2026: **somar 40 % a todos os preços** para ter mais margem. A margem típica sobe para ~84 % (Pro) e ~81 % (Equipa); mesmo o piloto intenso deixa ~9,50 €/mês no Pro.
- **Atenção à concorrência (§3):** a 16,79 € ficamos **bem acima** do Coach Dave Delta (~11–12 €), do topo do trophi.ai (~12 €) e do Track Titan Plus (~7,5 €). O preço tem de ser justificado pelo que só nós temos (regras reais, setup validado, debrief por voz com memória, PT-PT/PT-BR) e convém medir a conversão na beta antes de fixar.
- **Lançamento (opcional):** "preço de fundador" mais baixo (ex.: 11,99 €/mês, ~78 % de margem) para quem entrar na beta, mantido enquanto a subscrição estiver ativa. Cria urgência sem baixar o preço de tabela.

**Equipa = 2,5 × Pro:** cada piloto paga 14 € em vez de 16,79 € (≈ 17 % de poupança), o que torna a Equipa mais barata do que 3 × Pro mas protege a margem, porque cada piloto da equipa gasta a mesma IA que um Pro.

## 2. Contas (resumo da calculadora)

### 2.1 Do preço ao líquido (Pro mensal 16,79 €)
| | € |
|---|---|
| Preço pago pelo cliente | 16,79 |
| − IVA 23 % (PT; no OSS usa-se a taxa do país do cliente, 17–27 %) | −3,14 |
| − Stripe ~2,7 % + 0,25 € (cartão EEE 1,5 % + Billing 0,7 % + Tax 0,5 %) | −0,70 |
| **= Líquido** | **12,95** |
| − IA e dados, piloto típico (otimizado) | −2,06 |
| **= Margem bruta** | **10,88 (84 %)** |

### 2.2 Custo de IA por piloto/mês (ESTIMATIVA)
| Perfil de uso | Tudo em Sonnet, sem limites | **Otimizado** (Haiku nas perguntas simples + limites) |
|---|---|---|
| Leve (4 debriefs, 5 min de voz) | 0,79 € | 0,63 € |
| Típico (12 debriefs, 8 setups, 15 min de voz) | 2,78 € | **2,06 €** |
| Intenso (30 debriefs, 20 setups, 30 min de voz) | 8,33 € → **prejuízo** a 9,99 € | **3,43 €** |
| Grátis (resumo curto, 7 dias de histórico) | — | 0,11 € |

Onde vai o dinheiro (típico, otimizado): voz do debrief na cloud 1,12 € · debrief em texto 0,47 € · setup 0,37 € · perguntas ao vivo 0,05 € · dados 0,05 €.
**A voz na cloud é o maior custo** → limite de minutos por plano (já previsto no PLANO §6B).

### 2.3 Margem por plano (otimizado)
| Plano | A: Pro 9,99 / Equipa 24,99 | B: Pro 11,99 / Equipa 29,99 | **C (recomendado): B + 40 %** |
|---|---|---|---|
| Pro mensal | 73 % | 78 % | **84 %** (16,79 €) |
| Pro anual | 65 % (89,99 €) | 71 % (107,99 €) | **77 %** (139,99 €) |
| Equipa mensal | 68 % | 73 % | **81 %** (41,99 €) |
| Equipa anual | 58 % | 65 % | **75 %** (377,99 €) |
| Lugar extra | 61 % | 66 % | **76 %** (11,19 €) |

Na opção C, o Pro anual parte de 99,99 € (a proposta B arredondada) + 40 %.

### 2.4 Ponto de equilíbrio (custos fixos ≈ 101 €/mês)
Supabase Pro (~35 $), Vercel Pro (~20 $), assinatura de código (~300 €/ano), domínio/email, faturação certificada — **todos a confirmar**.

| Utilizadores grátis por cada pagante | Pro a 9,99 € | Pro a 11,99 € | **Pro a 16,79 €** |
|---|---|---|---|
| 5 | 20 subscritores | 15 subscritores | **10 subscritores** |
| 10 | 23 | 17 | **10** |
| 20 | 31 | 21 | **12** |

Os custos fixos são pequenos: o que decide a rentabilidade é o **custo de aquisição** (anúncios) e a **retenção**, ainda por medir. Regra prática: o custo de aquisição de um pagante deve ficar abaixo de ~3 meses de margem (≈ 33 € a 16,79 €).

### 2.5 Convites (PLANO §7C)
Cada convidado Pro deixa ~10,90 € de margem por mês (a 16,79 €); 1 € de desconto a quem convidou custa ~0,81 € sem IVA. **Compensa**, mesmo que seja mensal enquanto o convidado pagar. Limite natural: o desconto nunca passa do valor da subscrição de quem convidou.

## 3. Concorrência (preços aproximados, de `jogos-e-concorrencia.md` — confirmar)
| App | Preço | Em € (1 $ = 0,934 €) |
|---|---|---|
| Track Titan Plus | ~7,99 $/mês | ~7,46 € |
| trophi.ai | ~7,50–12,99 $/mês | ~7–12 € |
| Coach Dave Delta | ~11,99–12,99 $/mês ou 109 $/ano | ~11–12 € / ~102 €/ano |
| CrewChief | grátis | — |

Nota: os preços em dólares dos concorrentes normalmente **não incluem IVA**; os nossos em euros incluem. Ao mesmo valor visível, o cliente europeu paga menos connosco do que parece.

## 4. Regras de uso que protegem a margem (para o Super Admin)
| | Grátis | Pro | Equipa (por piloto) |
|---|---|---|---|
| Voz ao vivo (regras locais, Piper) | ✅ sem custo | ✅ | ✅ |
| Perguntas por voz ao vivo (modelo rápido) | — | uso justo | uso justo |
| Debrief em **texto** | resumo da sessão | uso justo (~120 turnos/mês) | igual |
| Debrief por **voz** na cloud | — | **20 min/mês** | **20 min/mês** |
| Setup com IA | — | uso justo | igual + setups partilhados |
| Histórico | 7 dias | ilimitado | ilimitado |
- Minutos extra de voz (opcional): 60 min custam ~4,48 € (60 × 0,08 $). Um pacote a **11,19 €** (7,99 € + 40 %; 9,10 € sem IVA) deixa ~4,1 € depois do Stripe (~48 %). Decidir depois de medir; com um pipeline de voz próprio o custo pode descer bastante.
- Encaminhamento: perguntas simples ("qual foi a minha melhor volta?") → **Claude Haiku 5.5**; debrief a sério e setup → **Claude Sonnet 5.5** com cache do contexto da sessão.
- Tudo configurável no Super Admin (PLANO §7E) e revisto com os custos reais da Fase 2.

## 5. Pressupostos e fontes
| Pressuposto | Valor usado | Estado |
|---|---|---|
| Câmbio | 1 USD = 0,93423 EUR | BCE via [Frankfurter](https://www.frankfurter.dev/docs/), 18/12/2026 |
| IVA | 23 % (PT) | No OSS aplica-se a taxa do país do cliente |
| Stripe | 1,5 % + 0,25 € (cartão EEE) + Billing 0,7 % + Tax 0,5 % | **Confirmar**: páginas regionais do Stripe dão 1,4 % + 0,10 € ou 1,5 % + 0,25 € ([stripe.com/pricing](https://stripe.com/en-DE/pricing)) |
| Claude Haiku 5.5 | 0,10 $ / 0,50 $ por milhão de tokens (entrada/saída) | Tabela de preços da API Anthropic |
| Claude Sonnet 5.5 | 2 $ / 10 $ por milhão; leitura de cache 0,10 $ | Tabela de preços da API Anthropic |
| Voz cloud (agente gerido) | 0,08 $/min | ElevenLabs Agents ([preços](https://elevenlabs.io/pricing/agents)) — **confirmar**; um pipeline próprio (STT + LLM + TTS) pode sair mais barato |
| Supabase Pro | ~25 $ + computação | [supabase.com/pricing](https://supabase.com/pricing) — confirmar |
| Vercel Pro | ~20 $/lugar | [vercel.com/pricing](https://vercel.com/pricing) — **não confirmado** |
| Uso por piloto (debriefs, minutos, tokens por pedido) | ver calculadora | **ESTIMATIVA — medir na beta** |

## 6. Próximos passos
1. ~~Decidir os preços~~ → opção C (+40 %), decidida a 20/12/2026. Falta decidir se há "preço de fundador" e confirmar a conversão na beta.
2. Na beta fechada, registar tokens e minutos por piloto (Super Admin → Métricas) e voltar a correr a calculadora com valores reais.
3. Confirmar Stripe, Vercel e assinatura de código; escolher a voz cloud (ElevenLabs vs pipeline próprio) — é o maior custo variável.
4. Atualizar PLANO §7 e §12 (ponto 4) com a decisão.
