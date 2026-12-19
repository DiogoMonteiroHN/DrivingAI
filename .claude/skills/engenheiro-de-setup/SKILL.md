---
name: engenheiro-de-setup
description: Sugestões de setup com IA na cloud (asa, travões, diferencial, pressões, suspensão) a partir da telemetria e das condições (seco, chuva, temperatura), respeitando o parc fermé. Usar ao escrever prompts, a função serverless de setup ou a página de setup no painel.
---

# Engenheiro de setup (cloud)

## Fluxo
1. O agente envia um resumo da sessão (não a telemetria bruta): temperaturas e desgaste dos pneus por volta, perdas por curva, sub/sobreviragem detetada, condições, setup atual.
2. A função (Vercel) junta as regras de `regulamentos-e-parc-ferme` para o momento da sessão.
3. O modelo devolve JSON validado: `{alteracoes:[{parametro, de, para, motivo}], avisos:[]}`.
4. O servidor REJEITA qualquer alteração a um parâmetro bloqueado antes de mostrar ao utilizador.

## Regras do prompt
- O modelo recebe a lista explícita de parâmetros permitidos agora. Diz porquê em linguagem simples.
- Qualificação vs corrida: com parc fermé, o setup tem de ser um compromisso; avisar ANTES da Q1.
- Chuva: sugerir mudanças só se as regras deixarem (ver exceções de chuva por ano).
- Nunca inventar valores fora dos limites do carro no jogo.

## Custos
- Usar o modelo mais barato que dê boas respostas; cache por (pista, carro, condições) quando possível; limitar pedidos por utilizador por dia no plano Pro.
