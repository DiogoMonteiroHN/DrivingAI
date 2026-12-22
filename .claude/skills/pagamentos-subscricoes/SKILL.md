---
name: pagamentos-subscricoes
description: Subscrições mensais/anuais (Stripe Billing, ou Merchant of Record como Lemon Squeezy/Paddle), webhooks, IVA na UE e controlo de acesso ao plano Pro. Usar ao mexer em checkout, preços, webhooks ou limites do plano.
---

# Pagamentos e subscrições

## Decisões em aberto
- Stripe (+ Stripe Tax) vs Merchant of Record (Lemon Squeezy/Paddle, que tratam do IVA europeu). Ver `docs/PLANO.md`.
- Preços: só fixar depois de medir o custo por utilizador (IA + voz + storage). Até lá usar `[PREÇO]`.


## Países (decidido)
- Só se vende e só se regista na **UE-27 e no Brasil**. No Checkout do Stripe, limitar os países de faturação a essa lista e recusar no webhook (servidor) cartões/moradas de fora.
- IVA: UE via OSS (Stripe Tax); Brasil — ⚠️ confirmar com o contabilista o tratamento fiscal de vendas a consumidores brasileiros.
## Regras
- O estado da subscrição vem SEMPRE do webhook assinado do fornecedor, nunca do browser.
- Verificar a assinatura do webhook; guardar o id do evento para ser idempotente.
- Os valores do Pro, do Equipa e do lugar extra do Equipa definem-se no Super Admin → Preços e métodos (tabela `precos_planos`; cada valor novo cria um preço no Stripe e o antigo fica reconhecido). Nunca no código. Os segredos `STRIPE_PRECO_*` só valem para o que não tem linha na tabela. Cada aumento de lugares é uma compra (`lugares_compras`), com os seus 14 dias de livre resolução.
- Chaves secretas só em variáveis de ambiente da Vercel; nunca no repositório.
- Plano Grátis tem de funcionar sem conta (agente local); o Pro desbloqueia cloud e IA.

## Convites (afiliados)
- Código/link por utilizador; atribuição guardada desde o 1.º clique (UTM + código).
- Regra base: 1 € de desconto por cada convidado que pague (ver `docs/PLANO.md` §7D); recompensa só após o período de reembolso (14 dias UE) e com o convidado ainda a pagar.
- Créditos aplicados via saldo do cliente/cupões do fornecedor de pagamentos; nunca calculados no browser.
- Anti-abuso: mesmo cartão/dispositivo/email não conta; limite mensal.

## Moeda
- Preço base em EUR. Outras moedas via Stripe Adaptive Pricing (Checkout), que garante a taxa 24 h e paga-nos em EUR; comissão de 2–4 % paga pelo cliente.
- Preço aproximado no site com taxas do BCE (API Frankfurter), cache diária; nunca usar esse valor para cobrar.
