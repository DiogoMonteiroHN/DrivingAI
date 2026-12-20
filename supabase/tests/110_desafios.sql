-- Desafios: margem para a volta ideal e a curva onde mais se perde; só do próprio.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u)::text, true);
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000d7'), ('00000000-0000-0000-0000-0000000000d8');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000d7', 'Gil', 'P', '1990-01-01', 'gil_p'),
  ('00000000-0000-0000-0000-0000000000d8', 'Ana', 'Q', '1990-01-01', 'ana_q');

select pg_temp.as_user('00000000-0000-0000-0000-0000000000d7');
do $$
declare sid uuid; l1 uuid; l2 uuid; l3 uuid;
begin
  insert into public.sessions (jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
    ('f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}') returning id into sid;
  -- Melhor 90,0 s; ideal = 29,5 + 30,0 + 29,8 = 89,3 s (0,7 s de margem).
  insert into public.laps (session_id, numero, tempo_ms, valida, microsetores_ms) values
    (sid, 1, 90000, true, '{30000,30000,30000}') returning id into l1;
  insert into public.laps (session_id, numero, tempo_ms, valida, microsetores_ms) values
    (sid, 2, 90300, true, '{29500,30500,30300}') returning id into l2;
  insert into public.laps (session_id, numero, tempo_ms, valida, microsetores_ms) values
    (sid, 3, 90400, true, '{30300,30300,29800}') returning id into l3;
  -- Uma inválida mais rápida não conta.
  insert into public.laps (session_id, numero, tempo_ms, valida, microsetores_ms) values
    (sid, 4, 80000, false, '{20000,30000,30000}');
  insert into public.corner_metrics (lap_id, curva, delta_ms) values
    (l1, 3, 200), (l2, 3, 300), (l3, 3, 250), (l1, 5, 400), (l2, 5, 500);
  assert (select melhor_ms from public.meus_desafios()) = 90000;
  assert (select ideal_ms from public.meus_desafios()) = 89300;
  assert (select margem_ms from public.meus_desafios()) = 700;
  -- A curva 5 perde mais, mas só tem 2 voltas medidas: fica a 3 (média 250).
  assert (select curva from public.meus_desafios()) = 3;
  assert (select curva_perda_ms from public.meus_desafios()) = 250;
  assert (select voltas from public.meus_desafios()) = 3;
  assert (select curva_sessao from public.meus_desafios()) = sid;
end $$;
reset role;

-- Outra sessão (mais recente) com a "curva 7": não se junta à 3 da anterior, e passa a ser
-- a da sessão mais recente. (Criada como servidor, para ter uma hora diferente.)
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at) values
  ('00000000-0000-0000-0000-000000000d71', '00000000-0000-0000-0000-0000000000d7', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}', now() + interval '1 minute');
insert into public.laps (id, session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-000000000d81', '00000000-0000-0000-0000-000000000d71', '00000000-0000-0000-0000-0000000000d7', 1, 91000, true),
  ('00000000-0000-0000-0000-000000000d82', '00000000-0000-0000-0000-000000000d71', '00000000-0000-0000-0000-0000000000d7', 2, 91100, true),
  ('00000000-0000-0000-0000-000000000d83', '00000000-0000-0000-0000-000000000d71', '00000000-0000-0000-0000-0000000000d7', 3, 91200, true);
insert into public.corner_metrics (lap_id, user_id, curva, delta_ms) values
  ('00000000-0000-0000-0000-000000000d81', '00000000-0000-0000-0000-0000000000d7', 7, 100),
  ('00000000-0000-0000-0000-000000000d82', '00000000-0000-0000-0000-0000000000d7', 7, 120),
  ('00000000-0000-0000-0000-000000000d83', '00000000-0000-0000-0000-0000000000d7', 7, 3000);
select pg_temp.as_user('00000000-0000-0000-0000-0000000000d7');
do $$ begin
  assert (select curva from public.meus_desafios()) = 7;
  assert (select curva_sessao from public.meus_desafios()) = '00000000-0000-0000-0000-000000000d71';
  -- Mediana: um bloqueio de 3 s não domina.
  assert (select curva_perda_ms from public.meus_desafios()) = 120;
end $$;
reset role;

-- A volta ideal nunca aparece acima da melhor.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000d7');
do $$
declare sid uuid;
begin
  insert into public.sessions (jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
    ('f1-25', 2026, 'pista:9', 'f1', 'treino', '{"inicio":"seco"}') returning id into sid;
  -- A melhor (80,0 s) sem microsetores; a outra dá um "ideal" de 80,4 s.
  insert into public.laps (session_id, numero, tempo_ms, valida) values (sid, 1, 80000, true);
  insert into public.laps (session_id, numero, tempo_ms, valida, microsetores_ms) values
    (sid, 2, 80400, true, '{40200,40200}');
  assert (select ideal_ms from public.meus_desafios() where pista = 'pista:9') is null;
  assert (select margem_ms from public.meus_desafios() where pista = 'pista:9') is null;
end $$;
reset role;

-- Outro piloto não vê nada.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000d8');
do $$ begin
  assert (select count(*) from public.meus_desafios()) = 0;
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails('select * from public.meus_desafios()');
end $$;
reset role;
rollback;

select 'Desafios: todos os testes passaram' as resultado;
