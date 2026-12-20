-- Histórico por piloto e por equipa.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.fails(text) to public;

begin;
-- Bruno (equipa X com a Ana): 4 voltas numa sessão de agora; uma inválida não conta.
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
  ('40000000-0000-0000-0000-00000000000b', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'Estoril', 'F1', 'treino', '{"condicao":"seco"}');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('40000000-0000-0000-0000-00000000000b', '00000000-0000-0000-0000-00000000000b', 1, 90000, true),
  ('40000000-0000-0000-0000-00000000000b', '00000000-0000-0000-0000-00000000000b', 2, 90100, true),
  ('40000000-0000-0000-0000-00000000000b', '00000000-0000-0000-0000-00000000000b', 3, 89900, true),
  ('40000000-0000-0000-0000-00000000000b', '00000000-0000-0000-0000-00000000000b', 4, 80000, false);
-- Uma sessão antiga do Bruno (antes da equipa).
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at) values
  ('40000000-0000-0000-0000-0000000000b0', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'Monza', 'F1', 'treino', '2020-03-10');
insert into public.laps (session_id, user_id, numero, tempo_ms) values
  ('40000000-0000-0000-0000-0000000000b0', '00000000-0000-0000-0000-00000000000b', 1, 81000);

select public.recalcular_progresso('00000000-0000-0000-0000-00000000000b');
do $$
declare r record;
begin
  select * into r from public.progress_rollups
   where user_id = '00000000-0000-0000-0000-00000000000b' and pista = 'Estoril' and periodo = 'week'
     and inicio = date_trunc('week', now())::date;
  assert r.melhor_ms = 89900, 'a volta inválida (80 000) contou';
  assert r.voltas >= 3, 'voltas';
  assert r.consistencia between 90 and 100, format('consistência %s', r.consistencia);
  assert exists (select 1 from public.progress_rollups where pista = 'Monza' and periodo = 'year' and inicio = '2020-01-01'),
    'período antigo em falta';
end $$;

-- Ana (colega): vê os resumos do Bruno feitos enquanto equipa, não os de 2020.
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert exists (select 1 from public.progress_rollups where pista = 'Estoril'), 'não vê os resumos do colega';
  assert not exists (select 1 from public.progress_rollups where pista = 'Monza'), 'vê resumos de antes da equipa';
  assert pg_temp.fails($q$select public.recalcular_progresso('00000000-0000-0000-0000-00000000000b')$q$),
    'piloto recalculou';
  assert pg_temp.fails($q$insert into public.progress_rollups (user_id, pista, carro, periodo, inicio, melhor_ms, voltas)
    values ('00000000-0000-0000-0000-00000000000a', 'X', 'Y', 'week', '2026-01-05', 1, 1)$q$), 'piloto escreveu resumos';
  assert exists (
    select 1 from public.progresso_equipa('10000000-0000-0000-0000-000000000001', 'week', date_trunc('week', now())::date)
    where pista = 'Estoril' and melhor_ms = 89900
  ), 'resumo da equipa';
  assert not exists (
    select 1 from public.progresso_equipa('10000000-0000-0000-0000-000000000001', 'year', '2020-01-01')
  ), 'a equipa conta o que o Bruno fez antes de entrar';
end $$;
reset role;

-- Carla (fora da equipa): nada.
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert not exists (select 1 from public.progress_rollups), 'vê resumos de outros';
  assert not exists (
    select 1 from public.progresso_equipa('10000000-0000-0000-0000-000000000001', 'week', date_trunc('week', now())::date)
  ), 'vê o resumo de uma equipa que não é a sua';
end $$;
reset role;

-- Anónimo: nem a função.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select * from public.progresso_equipa('10000000-0000-0000-0000-000000000001', 'week', '2026-01-05')$q$),
    'anónimo chamou o resumo da equipa';
end $$;
rollback;

select 'Histórico: todos os testes passaram' as resultado;
