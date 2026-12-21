-- Índices nas chaves estrangeiras user_id de lap_consumo e lap_setups (auditoria de
-- 21/12, docs/auditoria/2026-12-21-producao.md, advisor unindexed_foreign_keys).
-- Estas duas tabelas crescem uma linha por volta e são apagadas em cascata quando um
-- piloto apaga a conta (profiles → on delete cascade): sem índice, cada conta apagada
-- percorre as tabelas inteiras. Também servem a RLS de leitura (user_id = auth.uid()).
-- Só cria índices: não muda dados, permissões nem comportamento.
create index if not exists lap_consumo_user_id_idx on public.lap_consumo (user_id);
create index if not exists lap_setups_user_id_idx on public.lap_setups (user_id);
