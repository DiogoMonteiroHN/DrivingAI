# Preços e margens (dezembro de 2026)

> **Estado: preços escolhidos a 20/12/2026 (Pro 11,99 €, o resto derivado dele); custos ainda por medir.** Os custos de uso são **ESTIMATIVAS** nossas (o PLANO §8 manda medir o custo real por utilizador na Fase 2). As contas estão em [`precos/calculadora.py`](precos/calculadora.py): mudar os pressupostos e correr `python3 docs/pesquisa/precos/calculadora.py`.
> Nada aqui é para usar em marketing até ser confirmado.
> **Todos os preços, limites e ofertas deste documento são só valores iniciais.** Ficam na base de dados e mudam-se no Super Admin (PLANO §7E), sem tocar no código; o Super Admin tem a mesma calculadora (§7 abaixo).

## 1. Tabela de preços (decidida a 20/12/2026: Pro a 11,99 €, o resto derivado dele)

| Plano | Mensal (IVA incl.) | Anual (IVA incl.) | Por piloto/mês | Margem bruta típica* |
|---|---|---|---|---|
| **Grátis** | 0 € | — | — | custo ≈ 0,11 €/mês por utilizador |
| **Pro** (1 piloto) | **11,99 €** | **119,99 €** (≈ 10 €/mês) | 11,99 € | ~78 % mensal / ~74 % anual |
| **Equipa** (3 pilotos) | **29,99 €** | **299,99 €** (≈ 25 €/mês) | 10,00 € | ~73 % mensal / ~68 % anual |
| Lugar extra (Equipa) | **7,99 €** | **79,99 €** | — | ~66 % mensal / ~60 % anual |
| Pacote de voz extra (60 min) | **7,99 €** (uma vez) | — | — | ~26 % (ver §4) |
| **Fundador Pro** — só os **primeiros 50 pilotos** | **9,99 €** | **99,99 €** | 9,99 € | ~73 % mensal / ~68 % anual |
| **Fundador Equipa** — só as **primeiras 20 equipas** | **24,99 €** | **249,99 €** | 8,33 € | ~68 % mensal / ~62 % anual |

\* Margem bruta = (preço sem IVA − comissões Stripe − custo de IA e dados) ÷ (preço sem IVA − Stripe), para um piloto de uso "típico", com o encaminhamento e os limites da §4. Não inclui custos fixos nem marketing.

**Regras usadas para derivar os preços a partir do Pro (11,99 €):**
| Regra | Conta | Resultado |
|---|---|---|
| **Anual = 10 × mensal** (2 meses grátis, ≈ 17 % de desconto) | 10 × 11,99 € = 119,90 € | 119,99 € |
| **Equipa = 2,5 × Pro** (3 pilotos pelo preço de 2,5) | 2,5 × 11,99 € = 29,98 € | 29,99 € |
| Equipa anual = 10 × Equipa mensal | 10 × 29,99 € | 299,99 € |
| **Lugar extra ≈ ⅔ do Pro** (mais barato que um Pro, mas sem tornar a Equipa de 4 mais barata que 2 × Pro) | ⅔ × 11,99 € = 7,99 € | 7,99 € / 79,99 € por ano |
| **Fundador Pro ≈ −17 %** do Pro, primeiros 50 lugares | 11,99 € − 2 € | 9,99 € / 99,99 € por ano |
| **Fundador Equipa = 2,5 × Fundador Pro**, primeiras 20 equipas | 2,5 × 9,99 € = 24,98 € | 24,99 € / 249,99 € por ano |
| **Pacote de voz** = custo de 60 min (~4,48 €) + IVA + Stripe + margem pequena | — | 7,99 € |

**Notas:**
- Ficamos no mesmo intervalo dos concorrentes diretos (§3): acima do Track Titan Plus (~7,5 €), ao nível do topo do trophi.ai e do Coach Dave Delta (~11–12 €).
- Pilotos intensos continuam a dar margem: ~5,74 €/mês no Pro mensal e ~4,41 € no anual (com os limites da §4).
- Os planos anuais têm menos margem (mais desconto e o dinheiro entra antes), mas reduzem as desistências; não descer abaixo de "2 meses grátis".
- **Preço de fundador (decidido):** 9,99 €/mês para os **primeiros 50 pilotos Pro** e 24,99 €/mês para as **primeiras 20 equipas**, mantido enquanto a subscrição estiver ativa (se cancelar, perde-o). Lugares extra das equipas fundadoras ao preço normal (7,99 €). No pior caso (50 Pro + 20 Equipas, todos fundadores) deixamos de faturar ~163 €/mês sem IVA face ao preço normal (50 × 2 € + 20 × 5 €, sem IVA) — custo pequeno para ganhar os primeiros clientes e testemunhos reais.
  - No site: mostrar quantos lugares de fundador faltam **só com o número real** (contado no Super Admin), nunca inventado.
- Uma Equipa com 4 pilotos custa 29,99 € + 7,99 € = 37,98 €/mês (9,50 € por piloto).
- O teste de +40 % (Pro 16,79 €) dava ~84 % de margem mas ficava bem acima da concorrência; foi posto de parte. A comparação continua na calculadora.

## 2. Contas (resumo da calculadora)

### 2.1 Do preço ao líquido (Pro mensal 11,99 €)
| | € |
|---|---|
| Preço pago pelo cliente | 11,99 |
| − IVA 23 % (PT; no OSS usa-se a taxa do país do cliente, 17–27 %) | −2,24 |
| − Stripe ~2,7 % + 0,25 € (cartão EEE 1,5 % + Billing 0,7 % + Tax 0,5 %) | −0,57 |
| **= Líquido** | **9,17** |
| − IA e dados, piloto típico (otimizado) | −2,06 |
| **= Margem bruta** | **7,11 (78 %)** |

### 2.2 Custo de IA por piloto/mês (ESTIMATIVA)
| Perfil de uso | Tudo em Sonnet, sem limites | **Otimizado** (Haiku nas perguntas simples + limites) |
|---|---|---|
| Leve (4 debriefs, 5 min de voz) | 0,79 € | 0,63 € |
| Típico (12 debriefs, 8 setups, 15 min de voz) | 2,78 € | **2,06 €** |
| Intenso (30 debriefs, 20 setups, 30 min de voz) | 8,33 € → **prejuízo** a 9,99 € | **3,43 €** |
| Grátis (resumo curto, 7 dias de histórico) | — | 0,11 € |

Onde vai o dinheiro (típico, otimizado): voz do debrief na cloud 1,12 € · debrief em texto 0,47 € · setup 0,37 € · perguntas ao vivo 0,05 € · dados 0,05 €.
**A voz na cloud é o maior custo** → limite de minutos por plano (já previsto no PLANO §6B).

### 2.3 Margem por plano (IA otimizada, €/mês por conta)
| Plano | Preço | Líquido | Margem (leve) | Margem (típico) | Margem (intenso) | % típico |
|---|---|---|---|---|---|---|
| Pro mensal | 11,99 | 9,17 | 8,54 | 7,11 | 5,74 | 78 % |
| Pro anual | 119,99 | 7,84 | 7,21 | 5,78 | 4,41 | 74 % |
| Equipa mensal | 29,99 | 23,32 | 21,43 | 17,14 | 13,03 | 73 % |
| Equipa anual | 299,99 | 19,63 | 17,73 | 13,44 | 9,34 | 68 % |
| Lugar extra (mês) | 7,99 | 6,03 | 5,40 | 3,97 | 2,60 | 66 % |
| Lugar extra (ano) | 79,99 | 5,22 | 4,59 | 3,16 | 1,79 | 60 % |
| Fundador Pro (mês) | 9,99 | 7,60 | 6,97 | 5,54 | 4,17 | 73 % |
| Fundador Pro (ano) | 99,99 | 6,53 | 5,90 | 4,47 | 3,10 | 68 % |
| Fundador Equipa (mês) | 24,99 | 19,39 | 17,50 | 13,21 | 9,10 | 68 % |
| Fundador Equipa (ano) | 249,99 | 16,35 | 14,46 | 10,17 | 6,06 | 62 % |

Sem o encaminhamento para o Haiku e sem limites, o piloto intenso custa ~8,33 €/mês e dá **prejuízo** em quase todos os planos — os limites da §4 são obrigatórios.

### 2.4 Ponto de equilíbrio (custos fixos ≈ 101 €/mês)
Supabase Pro (~35 $), Vercel Pro (~20 $), assinatura de código (~300 €/ano), domínio/email, faturação certificada — **todos a confirmar**.

| Utilizadores grátis por cada pagante | Pro a 9,99 € (fundador) | **Pro a 11,99 €** |
|---|---|---|
| 5 | 20 subscritores | **15 subscritores** |
| 10 | 23 | **17** |
| 20 | 31 | **21** |

Os custos fixos são pequenos: o que decide a rentabilidade é o **custo de aquisição** (anúncios) e a **retenção**, ainda por medir. Regra prática: o custo de aquisição de um pagante deve ficar abaixo de ~3 meses de margem (≈ 21 € a 11,99 €).

### 2.5 Convites (PLANO §7C)
Cada convidado Pro deixa ~7,11 € de margem por mês (a 11,99 €); 1 € de desconto a quem convidou custa ~0,81 € sem IVA. **Compensa**, mesmo que seja mensal enquanto o convidado pagar. Limite natural: o desconto nunca passa do valor da subscrição de quem convidou.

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
- Minutos extra de voz (opcional): 60 min custam ~4,48 € (60 × 0,08 $). Um pacote a **7,99 €** (6,50 € sem IVA) deixa ~1,55 € depois do Stripe (~26 %): serve para não perder dinheiro, não para lucrar. Decidir depois de medir; com um pipeline de voz próprio o custo pode descer bastante.
- Alternativas mais baratas (outros modelos e voz própria): [`modelos-ia-alternativas.md`](modelos-ia-alternativas.md).
- Encaminhamento: perguntas simples ("qual foi a minha melhor volta?") → **Claude Haiku 5.5**; debrief a sério e setup → **Claude Sonnet 5.5** com cache do contexto da sessão.
- Tudo configurável no Super Admin (PLANO §7E) e revisto com os custos reais da Fase 2. Valor inicial sugerido para os setups com IA: uso justo de ~30 por mês.

## 4A. Piloto de 4 horas por dia (pior caso realista)
~120 h de condução por mês: 1 200 perguntas ao vivo, 60 debriefs, 40 setups, 60 min de voz pedidos (ESTIMATIVA).

| Custo por mês | Sem limites | Com limites (§4) |
|---|---|---|
| Perguntas ao vivo (Haiku) | 0,42 € | 0,42 € |
| Debrief em texto | 5,92 € | 0,78 € |
| Setups com IA | 1,87 € | 1,87 € (≈ 1,40 € com limite de 30) |
| Voz na cloud | 4,48 € | 1,49 € (20 min) |
| Telemetria (~1 GB/mês, acumula) | ~0,10 € | ~0,30 € ao fim de um ano |
| **Total** | **~12,80 €** | **~4,90 €** |

O tempo a conduzir quase não custa (avisos e voz locais); o custo vem do debrief, dos setups e da voz na cloud. Com limites, este piloto ainda deixa ~4,30 € no Pro mensal, ~2,90 € no anual e ~2,70 € no fundador; sem limites dá prejuízo em todos os planos. Para a telemetria antiga: guardar mais comprimida ou só os resumos ao fim de X meses (X configurável no Super Admin).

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
1. ~~Decidir os preços~~ → Pro 11,99 € e restantes derivados (§1), decididos a 20/12/2026. Fundador: primeiros 50 pilotos Pro e primeiras 20 equipas. Falta confirmar a conversão na beta; as ofertas de fundador (50 + 20 lugares) são criadas no Super Admin, que as sincroniza com o Stripe.
2. Na beta fechada, registar tokens e minutos por piloto (Super Admin → Métricas) e voltar a correr a calculadora com valores reais.
3. Confirmar Stripe, Vercel e assinatura de código; escolher a voz cloud (ElevenLabs vs pipeline próprio) — é o maior custo variável.
4. Atualizar PLANO §7 e §12 (ponto 4) com a decisão.

## 7. O que o Super Admin tem de permitir configurar (resumo)
| Área | Parâmetros | Valor inicial |
|---|---|---|
| Planos | nome, pilotos incluídos, visível, ordem, dias de teste | Grátis · Pro (1) · Equipa (3) |
| Preços | mensal, anual **ou** meses oferecidos no anual, lugar extra | Pro 11,99 € · Equipa 29,99 € · lugar 7,99 € · anual = 2 meses oferecidos |
| Limites por plano | jogos, histórico (dias), min de voz cloud, turnos de debrief, setups, perguntas ao vivo | §4 |
| Ofertas | preço, plano, nº de lugares, datas, mantém-se enquanto ativo | Fundador Pro 9,99 € (50) · Fundador Equipa 24,99 € (20) |
| Pacotes | minutos de voz extra, preço | 60 min · 7,99 € |
| Convites | desconto por convidado, uma vez/mensal, limites | 1 € por convidado pagante |
| Calculadora | câmbio, IVA, comissões, preço por token/minuto, custos fixos, perfis de uso, margem mínima | §5 · perfis leve/típico/intenso/4 h por dia · margem mínima 60 % |
| Dados | meses até comprimir a telemetria antiga | a definir |

O ficheiro [`precos/calculadora.py`](precos/calculadora.py) é o protótipo destas contas; no produto, a calculadora do Super Admin lê os pressupostos de `pricing_assumptions` e, depois da beta, os custos reais de `usage_counters`.
