-- countries.lingua tem de ser uma língua do registo (migração 20261220032000).
\set ON_ERROR_STOP on
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;

begin;
do $$ begin
  assert exists (select 1 from pg_constraint where conname = 'countries_lingua_fkey'), 'falta a chave estrangeira';
  assert not exists (select 1 from public.countries c where not exists (select 1 from public.linguas l where l.codigo = c.lingua)),
    'país com língua fora do registo';
  -- Uma língua que não existe no registo: recusada (23503 = chave estrangeira).
  assert pg_temp.sqlstate($q$update public.countries set lingua = 'fr-FR' where code = 'PT'$q$) = '23503', 'fr-FR aceite sem estar no registo';
  -- Uma língua do registo, mesmo em preparação, serve (a voz e os textos preparam-se antes de abrir).
  insert into public.linguas (codigo, caminho, nome, estado) values ('fr-FR', 'fr', 'Français', 'em-preparacao');
  assert pg_temp.sqlstate($q$update public.countries set lingua = 'fr-FR' where code = 'FR'$q$) is null, 'fr-FR do registo recusado';
  -- Apagar uma língua que um país usa: recusado.
  assert pg_temp.sqlstate($q$delete from public.linguas where codigo = 'fr-FR'$q$) = '23503', 'apagou uma língua em uso por um país';
end $$;
rollback;
select 'ok: países só com línguas do registo';
