---
name: supabase-dados
description: Esquema da base de dados Supabase (Postgres), Storage e Auth do DrivingAI — utilizadores, sessões, voltas, resumos por curva, setups, subscrições. Usar ao criar migrações, políticas RLS ou consultas.
---

# Dados no Supabase

## Princípios
- Telemetria bruta NUNCA vai para tabelas: cada volta é um ficheiro comprimido no Storage (`laps/<user_id>/<session_id>/<lap>.zst`).
- Nas tabelas ficam só resumos (tempos, setores, perdas por curva, pneus), para não estourar o plano.
- RLS ligada em todas as tabelas; cada linha tem `user_id` e a política é `user_id = auth.uid()`.
- Migrações em `supabase/migrations/`, nunca alterações manuais no painel.

## Tabelas iniciais
- `profiles` (id = auth.users.id, nome, plano)
- `sessions` (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes jsonb, criado_em)
- `laps` (id, session_id, numero, tempo_ms, s1_ms, s2_ms, s3_ms, valida, ficheiro_storage)
- `corner_metrics` (lap_id, curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms)
- `setups` (id, session_id, origem [jogo|ia], valores jsonb)
- `licenses` (user_id, nivel, pontos, seguranca, ritmo, consistencia, estilo jsonb, publico bool, atualizado_em) + `license_events` (user_id, sessao, tipo [incidente_causado, contacto, volta_apagada, corrida_limpa, treino], pontos)
- `public_setups` (id, user_id, jogo, carro, pista, condicoes, tipo, valores jsonb, ficheiro_storage, licenca_autor, tempo_ms, valido_regras jsonb, avaliacao_media, copias) + `setup_ratings`
- Classificações: vistas materializadas por jogo/carro/pista/condições/licença, só com perfis públicos
- `subscriptions` (user_id, fornecedor, estado, plano, renova_em) — escrita só pelo webhook de pagamentos (service role).
- `plans`, `plan_prices`, `plan_limits`, `offers` (+ `offer_redemptions`), `pricing_assumptions` — catálogo de planos, preços, limites, ofertas (fundador) e pressupostos da calculadora; escrita só pelo Super Admin (papel `super_admin`, com registo de auditoria), leitura pública só dos planos visíveis.
- `usage_counters` (user_id, mês, minutos_voz, turnos_debrief, setups, perguntas_ao_vivo) — para verificar os limites de `plan_limits` e medir o custo real por utilizador.
