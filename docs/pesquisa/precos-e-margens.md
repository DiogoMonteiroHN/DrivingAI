# Preços e margens (dezembro de 2026)

> **Estado: preços decididos a 20/12/2026, com IVA incluído — Pro 14,99 €, Max 36,90 €, Equipa 37,90 €, anual = 10 meses; piloto típico 80–95 % de margem; pior caso (8 h/dia) ≥ 39 %; custos ainda por medir.** Valores para a página pública: §1 e [`precos/planos-iniciais.json`](precos/planos-iniciais.json). Os custos de uso são **ESTIMATIVAS** nossas (o PLANO §8 manda medir o custo real por utilizador na Fase 2). As contas estão em [`precos/calculadora.py`](precos/calculadora.py): mudar os pressupostos e correr `python3 docs/pesquisa/precos/calculadora.py`.
> Nada aqui é para usar em marketing até ser confirmado.
> **Todos os preços, limites e ofertas deste documento são só valores iniciais.** Ficam na base de dados e mudam-se no Super Admin (PLANO §7E), sem tocar no código; o Super Admin tem a mesma calculadora (§7 abaixo).

## 1. Tabela de preços (decidida a 20/12/2026)

**Como se chegou aqui:** os preços foram primeiro fixados para deixar 50 % de margem mesmo no pior caso (um piloto que corre **8 horas por dia** e gasta todos os limites, com a voz própria ainda sem cache, 0,044 $/min). Depois, a 20/12/2026: dobraram-se as mensagens de debrief em texto (Pro 240, Max 800), acertaram-se o Max (29,90 €) e a Equipa (30,90 €) e, por fim, **todos os preços subiram 23 % (o valor do IVA) e foram arredondados**, para ter mais margem. **Todos os preços abaixo já incluem IVA.** Resultado: piloto típico **80–95 %** de margem; pior caso **39–59 %**. Verificado com `verificar_precos_finais()` na calculadora.

| Plano | Mensal (IVA incl.) | Anual (IVA incl., 2 meses oferecidos) | Margem: típico / 4 h por dia / 8 h por dia |
|---|---|---|---|
| **Grátis** | 0 € | — | custo ≈ 0,11 €/mês por utilizador |
| **Pro** (1 piloto) | **14,99 €** | **149,90 €** | 86 / 63 / 59 % (anual 84 / 57 / 52 %) |
| **Max** (1 piloto) | **36,90 €** | **369,00 €** | 95 / 75 / 50 % (anual 94 / 70 / 41 %) |
| **Equipa** (3 pilotos Pro) | **37,90 €** (12,63 € por piloto) | **379,00 €** | 84 / 57 / 53 % (anual 81 / 49 / 43 %) |
| Lugar extra Pro (Equipa) | **13,90 €** | **139,00 €** | 85 / 60 / 56 % (anual 83 / 53 / 49 %) |
| Passar um lugar da Equipa a Max | **+24,90 €** | **+249,00 €** | lugar Max: 95 / 76 / 51 % (anual 94 / 71 / 42 %) |
| Pacote de voz extra (60 min no debrief) | **9,90 €** (uma vez) | — | 67 % |
| **Fundador Pro** — **primeiros 50 pilotos** | **13,99 €** | **139,90 €** | 86 / 60 / 57 % (anual 83 / 54 / 49 %) |
| **Fundador Equipa** — **primeiras 20 equipas** | **34,90 €** (11,63 € por piloto) | **349,00 €** | 83 / 53 / 48 % (anual 80 / 44 / 39 %) |

Margem bruta = (preço sem IVA − comissões Stripe − custo de IA, voz e dados) ÷ (preço sem IVA − Stripe). Não inclui custos fixos nem marketing.

**Limites de cada plano (os que dão estas margens):**
| | Grátis | Pro | Max |
|---|---|---|---|
| Voz ao vivo durante a condução | ✅ sem limite | ✅ sem limite | ✅ sem limite |
| Debrief por voz | — | **20 min/mês** | **120 min/mês** |
| Debrief em texto | resumo da sessão | **~240 mensagens/mês** | **~800 mensagens/mês** |
| Setups com IA | — | **30/mês** | **100/mês** |
| Jogos · histórico | 1 jogo · 7 dias | todos · ilimitado | todos · ilimitado |
Na Equipa, cada lugar tem os limites do seu plano (Pro ou Max).

**Notas:**
- **Todos os preços incluem IVA** (23 % em Portugal; noutros países da UE aplica-se a taxa do país do cliente pelo regime OSS, por isso o líquido varia um pouco).
- **Pro a 14,99 €** (anual 149,90 €): fica **acima** do Coach Dave Delta e do topo do trophi.ai (~11–12 €, e os deles em dólares normalmente sem IVA). O valor tem de se justificar pelo que só nós temos (regras reais, setup validado, debrief por voz com memória, PT-PT/PT-BR) — medir a conversão na beta.
- **Max a 36,90 €** (anual 369,00 €) e **Equipa a 37,90 €** (anual 379,00 €; 12,63 € por piloto). Uma Equipa de 4 custa 37,90 € + 13,90 € = 51,80 €/mês.
- **Fundador:** 1 € a menos por piloto — Pro **13,99 €**, Equipa **34,90 €** — com **preço garantido** enquanto a subscrição estiver ativa.
- **Max e pacote de voz só com a voz própria** (ver `voz-cache-e-consistencia.md`); com o agente de voz gerido (0,08 $/min) o Max a 8 h/dia perde muita margem.
- **Convites** (1 € por convidado pagante): baixam a margem de quem convida; rever o valor no Super Admin depois da beta.
- O Super Admin avisa se algum preço descer abaixo da margem mínima definida (hoje 25 % no pior caso; com estes preços o mínimo real é 39 %).

## 1A. Texto pronto para a página pública de preços (PT-PT)
> Os valores vêm de `planos-iniciais.json` (no produto, do Super Admin). Nada de testemunhos nem números de resultados até serem reais e medidos.

**Escolhe o teu engenheiro**
*Preços com IVA incluído. Cancela quando quiseres.*

| | **Grátis** | **Pro** | **Max** | **Equipa** |
|---|---|---|---|---|
| Preço | 0 € | 14,99 €/mês · 149,90 €/ano (2 meses oferecidos) | 36,90 €/mês · 369,00 €/ano (2 meses oferecidos) | 37,90 €/mês · 379,00 €/ano, 3 pilotos |
| Para quem | Experimentar | Piloto que quer evoluir | Quem corre muitas horas e quer o engenheiro sempre por perto | Equipas de liga, endurance e treinadores |
| Engenheiro por voz enquanto conduzes | Avisos básicos | ✅ Completo, com perguntas por voz | ✅ Completo, com perguntas por voz | ✅ Para cada piloto |
| Ecrã ao vivo (2.º monitor, tablet, telemóvel) | ✅ | ✅ | ✅ | ✅ |
| Debrief depois da sessão | Resumo | Texto (~240 mensagens) + **20 min de voz por mês** | Texto (~800 mensagens) + **120 min de voz por mês** | Como o plano de cada lugar |
| Setup com IA, dentro das regras | — | **30 por mês** | **100 por mês** | Como o plano de cada lugar + setups partilhados |
| Jogos · histórico | 1 jogo · 7 dias | Todos · ilimitado | Todos · ilimitado | Todos · ilimitado |
| Extra | — | — | — | Comparação e dicas entre colegas, estratégia de stints, conta de treinador |
| Botão | Começar grátis | Experimentar 7 dias grátis | Escolher Max | Criar equipa |

- **Equipa:** lugar extra 13,90 €/mês (139,00 €/ano); passar um lugar a Max +24,90 €/mês (+249,00 €/ano).
- **Precisas de mais voz num mês?** Pacote de 60 minutos de debrief por voz: 9,90 €.
- **Fundadores (lugares limitados):** os primeiros 50 pilotos Pro pagam **13,99 €/mês** (139,90 €/ano) e as primeiras 20 equipas pagam **34,90 €/mês** (349,00 €/ano), com o preço **garantido enquanto a subscrição estiver ativa**. Mostrar "Faltam N lugares" **só com o número real** do Super Admin.
- **Noutras moedas:** valor aproximado com as taxas do BCE do dia ("≈ R$ …"); o valor exato é o do pagamento (PLANO §7F).
- **Por confirmar antes de publicar:** jogos realmente suportados no lançamento (hoje só F1 25), dias de teste grátis, validade do pacote de voz, e que "Cancela quando quiseres" está nos Termos.

## 2. Contas (resumo da calculadora)

### 2.1 Do preço ao líquido (Pro mensal 14,99 €)
| | € |
|---|---|
| Preço pago pelo cliente (IVA incluído) | 14,99 |
| − IVA 23 % (PT; no OSS usa-se a taxa do país do cliente, 17–27 %) | −2,80 |
| − Stripe ~2,7 % + 0,25 € (cartão EEE 1,5 % + Billing 0,7 % + Tax 0,5 %) | −0,65 |
| **= Líquido** | **11,53** |
| − IA e dados, piloto típico (otimizado, voz gerida 0,08 $/min) | −2,06 |
| **= Margem bruta** | **9,47 (82 %)** |

### 2.2 Custo de IA por piloto/mês (ESTIMATIVA)
| Perfil de uso | Tudo em Sonnet, sem limites | **Otimizado** (Haiku nas perguntas simples + limites) |
|---|---|---|
| Leve (4 debriefs, 5 min de voz) | 0,79 € | 0,63 € |
| Típico (12 debriefs, 8 setups, 15 min de voz) | 2,78 € | **2,06 €** |
| Intenso (30 debriefs, 20 setups, 30 min de voz) | 8,33 € → **prejuízo** a 9,99 € | **3,43 €** |
| Grátis (resumo curto, 7 dias de histórico) | — | 0,11 € |

Onde vai o dinheiro (típico, otimizado): voz do debrief na cloud 1,12 € · debrief em texto 0,47 € · setup 0,37 € · perguntas ao vivo 0,05 € · dados 0,05 €.
**A voz na cloud é o maior custo** → limite de minutos por plano (já previsto no PLANO §6B).

### 2.3 Margem por plano
Ver a tabela do §1 (típico / 4 h por dia / 8 h por dia, com os limites de cada plano). Para recalcular: `python3 docs/pesquisa/precos/calculadora.py` (secção "Preços finais").

### 2.4 Ponto de equilíbrio (custos fixos ≈ 101 €/mês)
Supabase Pro (~35 $), Vercel Pro (~20 $), assinatura de código (~300 €/ano), domínio/email, faturação certificada — **todos a confirmar**.

| Utilizadores grátis por cada pagante | Pro a 11,99 € (referência) | **Pro a 14,99 €** |
|---|---|---|
| 5 | 15 subscritores | **12 subscritores** |
| 10 | 17 | **13** |
| 20 | 21 | **14** |

Os custos fixos são pequenos: o que decide a rentabilidade é o **custo de aquisição** (anúncios) e a **retenção**, ainda por medir. Regra prática: o custo de aquisição de um pagante deve ficar abaixo de ~3 meses de margem (≈ 28 € a 14,99 €).

### 2.5 Convites (PLANO §7C)
Cada convidado Pro deixa ~9,47 € de margem por mês (a 14,99 €); 1 € de desconto a quem convidou custa ~0,81 € sem IVA. **Compensa**, mesmo que seja mensal enquanto o convidado pagar. Limite natural: o desconto nunca passa do valor da subscrição de quem convidou.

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
- Minutos extra de voz: pacote de 60 min a **9,90 €**. Com a voz própria (0,044 $/min sem cache) custa ~2,47 € → ~67 % de margem; com o agente gerido (0,08 $/min) ~40 %. Vender de preferência só com a voz própria.
- Plano **Max**: 120 min de voz, ~400 mensagens de debrief, 100 setups (ver §1).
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
1. ~~Decidir os preços~~ → Pro 14,99 € e restantes (§1), IVA incluído, decididos a 20/12/2026. Fundador: primeiros 50 pilotos Pro e primeiras 20 equipas. Falta confirmar a conversão na beta; as ofertas de fundador (50 + 20 lugares) são criadas no Super Admin, que as sincroniza com o Stripe.
2. Na beta fechada, registar tokens e minutos por piloto (Super Admin → Métricas) e voltar a correr a calculadora com valores reais.
3. Confirmar Stripe, Vercel e assinatura de código; escolher a voz cloud (ElevenLabs vs pipeline próprio) — é o maior custo variável.
4. Atualizar PLANO §7 e §12 (ponto 4) com a decisão.

## 7. O que o Super Admin tem de permitir configurar (resumo)
| Área | Parâmetros | Valor inicial |
|---|---|---|
| Planos | nome, pilotos incluídos, visível, ordem, dias de teste | Grátis · Pro (1) · Max (1) · Equipa (3) · 7 dias de teste do Pro |
| Preços | mensal, anual **ou** meses oferecidos no anual, lugar extra, passagem a Max | §1 (Pro 14,99 € · Max 36,90 € · Equipa 37,90 € · lugar 13,90 € · +24,90 € para Max · anual = 10 meses; IVA incluído) |
| Limites por plano | jogos, histórico (dias), min de voz cloud, turnos de debrief, setups, perguntas ao vivo | §4 |
| Ofertas | preço, plano, nº de lugares, datas, mantém-se enquanto ativo | Fundador Pro 13,99 € (50) · Fundador Equipa 34,90 € (20) |
| Pacotes | minutos de voz extra, preço | 60 min · 9,90 € |
| Convites | desconto por convidado, uma vez/mensal, limites | 1 € por convidado pagante |
| Calculadora | câmbio, IVA, comissões, preço por token/minuto, custos fixos, perfis de uso, margem mínima | §5 · perfis leve/típico/intenso/4 h/8 h por dia · **margem mínima no pior caso (8 h/dia): hoje 25 %** — avisar e bloquear a publicação abaixo disso |
| Dados | meses até comprimir a telemetria antiga | a definir |

O ficheiro [`precos/calculadora.py`](precos/calculadora.py) é o protótipo destas contas; no produto, a calculadora do Super Admin lê os pressupostos de `pricing_assumptions` e, depois da beta, os custos reais de `usage_counters`.
