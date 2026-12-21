-- Índices de user_id em lap_consumo e lap_setups (migração 20261220024100).
\set ON_ERROR_STOP on
do $$ begin
  if not exists (select 1 from pg_indexes where schemaname = 'public' and tablename = 'lap_consumo'
                 and indexdef like '%(user_id)') then
    raise exception 'falta o índice de user_id em lap_consumo';
  end if;
  if not exists (select 1 from pg_indexes where schemaname = 'public' and tablename = 'lap_setups'
                 and indexdef like '%(user_id)') then
    raise exception 'falta o índice de user_id em lap_setups';
  end if;
end $$;
select 'ok: índices de user_id em lap_consumo e lap_setups';
