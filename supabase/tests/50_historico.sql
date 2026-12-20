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

-- Ana e Bruno na equipa desde 2021: os resumos de agora vêem-se; os de 2020 não.
update public.team_members set joined_at = '2021-01-01'
  where team_id = '10000000-0000-0000-0000-000000000001'
    and user_id in ('00000000-0000-0000-0000-00000000000a', '00000000-0000-0000-0000-00000000000b');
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


-- ---------------------------------------------------------------------------------------
-- Revisão independente (passo 2.6): testes que falham hoje.
-- ---------------------------------------------------------------------------------------

-- H1. Consistência igual à de _shared/licenca.ts: com menos de 3 voltas dentro dos 107 %
--     a licença dá 0; o SQL dá 83 (dp = 0 das 2 boas, só desconta os erros).
begin;
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('41000000-0000-0000-0000-000000000001', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'H1', 'F1', 'treino');
insert into public.laps (session_id, user_id, numero, tempo_ms) values
  ('41000000-0000-0000-0000-000000000001', '00000000-0000-0000-0000-00000000000b', 1, 90000),
  ('41000000-0000-0000-0000-000000000001', '00000000-0000-0000-0000-00000000000b', 2, 90000),
  ('41000000-0000-0000-0000-000000000001', '00000000-0000-0000-0000-00000000000b', 3, 200000);
select public.recalcular_progresso('00000000-0000-0000-0000-00000000000b');
do $$ declare c smallint; begin
  select consistencia into c from public.progress_rollups where pista = 'H1' and periodo = 'week';
  assert c = 0, format('H1: consistência %s, licenca.ts dá 0 (menos de 3 voltas boas)', c);
end $$;
rollback;

-- H2. Voltas de ANTES de entrar na equipa, no mesmo período, contam para a equipa e os
--     colegas veem-nas (as sessões dessas voltas estão escondidas pela RLS).
begin;
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at)
select '41000000-0000-0000-0000-000000000002', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'H2', 'F1', 'treino',
       m.joined_at - interval '1 minute'
from public.team_members m
where m.team_id = '10000000-0000-0000-0000-000000000001' and m.user_id = '00000000-0000-0000-0000-00000000000b';
insert into public.laps (session_id, user_id, numero, tempo_ms) values
  ('41000000-0000-0000-0000-000000000002', '00000000-0000-0000-0000-00000000000b', 1, 70000);
select public.recalcular_progresso('00000000-0000-0000-0000-00000000000b');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert not exists (select 1 from public.sessions where id = '41000000-0000-0000-0000-000000000002'),
    'H2: pré-condição (a sessão de antes de entrar está escondida)';
  assert not exists (select 1 from public.progress_rollups where pista = 'H2' and melhor_ms = 70000),
    'H2: a colega vê a melhor volta feita antes de o Bruno entrar na equipa';
  assert not exists (
    select 1 from public.progresso_equipa('10000000-0000-0000-0000-000000000001', 'year', date_trunc('year', now())::date)
    where pista = 'H2'
  ), 'H2: a equipa conta voltas de antes de o Bruno entrar';
end $$;
reset role;
rollback;

-- H3. progresso_equipa mostra a quem acabou de entrar o histórico (individual) de um
--     colega de ANTES de quem pergunta entrar — a RLS das sessões e dos resumos esconde-o.
begin;
update public.team_members set joined_at = '2019-01-01'
  where team_id = '10000000-0000-0000-0000-000000000001' and user_id = '00000000-0000-0000-0000-00000000000b';
insert into public.team_members (team_id, user_id, papel) values
  ('10000000-0000-0000-0000-000000000001', '00000000-0000-0000-0000-00000000000c', 'membro');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at) values
  ('41000000-0000-0000-0000-000000000003', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'H3', 'F1', 'treino', '2021-05-05');
insert into public.laps (session_id, user_id, numero, tempo_ms) values
  ('41000000-0000-0000-0000-000000000003', '00000000-0000-0000-0000-00000000000b', 1, 77000);
select public.recalcular_progresso('00000000-0000-0000-0000-00000000000b');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert not exists (select 1 from public.progress_rollups where pista = 'H3'),
    'H3: pré-condição (a RLS esconde os resumos de 2021 à Carla)';
  assert not exists (
    select 1 from public.progresso_equipa('10000000-0000-0000-0000-000000000001', 'year', '2021-01-01')
    where pista = 'H3'
  ), 'H3: a Carla (entrou agora) vê a melhor volta do Bruno de 2021 pelo resumo da equipa';
end $$;
reset role;
rollback;

-- H4. Uma "condicao" com mais de 30 caracteres (o piloto escreve condicoes) faz falhar
--     o recálculo de TODO o histórico do piloto.
begin;
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
  ('41000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'H4', 'F1', 'treino',
   jsonb_build_object('condicao', repeat('x', 31)));
insert into public.laps (session_id, user_id, numero, tempo_ms) values
  ('41000000-0000-0000-0000-000000000004', '00000000-0000-0000-0000-00000000000b', 1, 90000);
do $$ begin
  assert not pg_temp.fails($q$select public.recalcular_progresso('00000000-0000-0000-0000-00000000000b')$q$),
    'H4: condicao longa faz falhar o recálculo de todo o histórico';
end $$;
rollback;

-- H5. Apagar uma sessão (o piloto pode) não apaga o que dela se tirou nos resumos.
begin;
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('41000000-0000-0000-0000-000000000005', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'H5', 'F1', 'treino');
insert into public.laps (session_id, user_id, numero, tempo_ms) values
  ('41000000-0000-0000-0000-000000000005', '00000000-0000-0000-0000-00000000000b', 1, 90000);
select public.recalcular_progresso('00000000-0000-0000-0000-00000000000b');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000b');
delete from public.sessions where id = '41000000-0000-0000-0000-000000000005';
do $$ begin
  assert not exists (select 1 from public.progress_rollups where pista = 'H5'),
    'H5: a sessão foi apagada mas o resumo continua (e os colegas veem-no)';
end $$;
reset role;
rollback;

-- H6. Os períodos não podem depender do fuso horário de quem chama: segunda 01:00 UTC
--     é a semana de 14/12 (UTC), não a de 07/12.
begin;
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at) values
  ('41000000-0000-0000-0000-000000000006', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'H6', 'F1', 'treino',
   '2026-12-14 01:00+00');
insert into public.laps (session_id, user_id, numero, tempo_ms) values
  ('41000000-0000-0000-0000-000000000006', '00000000-0000-0000-0000-00000000000b', 1, 90000);
set local timezone = 'America/Sao_Paulo';
select public.recalcular_progresso('00000000-0000-0000-0000-00000000000b');
do $$ begin
  assert exists (select 1 from public.progress_rollups where pista = 'H6' and periodo = 'week' and inicio = '2026-12-14'),
    'H6: o período depende do fuso horário da ligação';
end $$;
rollback;

select 'Histórico: todos os testes passaram' as resultado;
