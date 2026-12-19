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

## Histórico (decidido)
- Nada se apaga por defeito: sessões, voltas, setups, rádio e progresso ficam guardados por piloto e por equipa.
- Tabelas de resumo `progress_rollups` (user_id ou team_id, track_id, car, condição, período `week|month|year`, início do período, melhor volta, consistência, skills) atualizadas no fim de cada sessão, para os filtros "há 1 semana / 1 mês / 1 ano" serem rápidos.
- RLS: o piloto vê os seus; membros da equipa veem os da equipa; ao sair da equipa os dados pessoais deixam de ser visíveis para ela.

## Tabelas iniciais
- `profiles` (id = auth.users.id, nome, plano)
- `sessions` (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes jsonb, criado_em)
- `laps` (id, session_id, numero, tempo_ms, s1_ms, s2_ms, s3_ms, valida, ficheiro_storage)
- `corner_metrics` (lap_id, curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms)
- `setups` (id, session_id, origem [jogo|ia], valores jsonb)
- `licenses` (user_id, nivel, pontos, seguranca, ritmo, consistencia, estilo jsonb, publico bool, atualizado_em) + `license_events` (user_id, sessao, tipo [incidente_causado, contacto, volta_apagada, corrida_limpa, treino], pontos)
- `public_setups` (id, user_id, jogo, carro, pista, condicoes, tipo, valores jsonb, ficheiro_storage, licenca_autor, tempo_ms, valido_regras jsonb, avaliacao_media, copias) + `setup_ratings`
- Classificações: vistas materializadas por jogo/carro/pista/condições/licença, só com perfis públicos
- `radio_messages` (id, session_id, user_id, origem [engenheiro|piloto|debrief], especialista, texto, volta, curva, microsetor, distancia_m, enviado_em) — transcrição; RLS por user_id; sem áudio
- `subscriptions` (user_id, fornecedor, estado, plano, renova_em) — escrita só pelo webhook de pagamentos (service role).
