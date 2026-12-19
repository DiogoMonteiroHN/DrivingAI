---
name: pagamentos-subscricoes
description: Subscrições mensais/anuais (Stripe Billing, ou Merchant of Record como Lemon Squeezy/Paddle), webhooks, IVA na UE e controlo de acesso ao plano Pro. Usar ao mexer em checkout, preços, webhooks ou limites do plano.
---

# Pagamentos e subscrições

## Decisões em aberto
- Stripe (+ Stripe Tax) vs Merchant of Record (Lemon Squeezy/Paddle, que tratam do IVA europeu). Ver `docs/PLANO.md`.
- Preços: só fixar depois de medir o custo por utilizador (IA + voz + storage). Até lá usar `[PREÇO]`.

## Regras
- O estado da subscrição vem SEMPRE do webhook assinado do fornecedor, nunca do browser.
- Verificar a assinatura do webhook; guardar o id do evento para ser idempotente.
- Os preços ficam no fornecedor (price ids em variáveis de ambiente), não no código.
- Chaves secretas só em variáveis de ambiente da Vercel; nunca no repositório.
- Plano Grátis tem de funcionar sem conta (agente local); o Pro desbloqueia cloud e IA.
