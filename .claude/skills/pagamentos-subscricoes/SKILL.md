---
name: pagamentos-subscricoes
description: Subscrições mensais/anuais (Stripe Billing, ou Merchant of Record como Lemon Squeezy/Paddle), webhooks, IVA na UE e controlo de acesso ao plano Pro. Usar ao mexer em checkout, preços, webhooks ou limites do plano.
---

# Pagamentos e subscrições

## Decisões em aberto
- Stripe (+ Stripe Tax) vs Merchant of Record (Lemon Squeezy/Paddle, que tratam do IVA europeu). Ver `docs/PLANO.md`.
- Valores iniciais de preços e limites: `docs/pesquisa/precos-e-margens.md` (a confirmar com os custos medidos na beta).

## Regras
- O estado da subscrição vem SEMPRE do webhook assinado do fornecedor, nunca do browser.
- Verificar a assinatura do webhook; guardar o id do evento para ser idempotente.
- **Planos, preços, limites e ofertas (ex.: fundador) são configurados no Super Admin, nunca no código** (PLANO §7E). Ficam na base de dados (`plans`, `plan_prices`, `plan_limits`, `offers`) e o Super Admin sincroniza Products/Prices com o Stripe; os price ids vêm da base de dados, não de variáveis de ambiente.
- O código só **lê e verifica** limites (ex.: minutos de voz usados vs `plan_limits`); nenhum número de preço ou limite escrito no código, exceto valores iniciais em migrações/seeds.
- Mudar um preço = criar um Price novo no Stripe e arquivar o antigo; os clientes atuais mantêm o preço (grandfathering) salvo decisão explícita no Super Admin.
- Ofertas com lugares limitados: contar os lugares na base de dados de forma atómica (transação) no webhook, para não passar do limite com pagamentos em simultâneo.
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
