-- 4.3: os primeiros lugares do próprio em rondas fechadas (nunca os de outros).
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.erro(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000297a1'), ('00000000-0000-0000-0000-0000000297a2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000297a1', 'A', 'A', '1990-01-01', 'fe_ana'),
  ('00000000-0000-0000-0000-0000000297a2', 'B', 'B', '1990-01-01', 'fe_bruno');
insert into public.campeonatos (id, nome, jogo, carro, paises, criado_por)
  overriding system value values (29701, 'Taça de Inverno', 'f1-25', 'f1', '{PT}', '00000000-0000-0000-0000-0000000297a1');
insert into public.campeonato_rondas (campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms, fechada_em) values
  (29701, 1, 'pista:10', 'seco', now() - interval '20 days', now() - interval '13 days', 60000, now() - interval '13 days'),
  (29701, 2, 'pista:11', 'seco', now() - interval '12 days', now() - interval '5 days', 60000, now() - interval '5 days'),
  (29701, 3, 'pista:12', 'seco', now() - interval '4 days', now() + interval '3 days', 60000, null);
insert into public.campeonato_resultados_fechados (campeonato_id, numero, user_id, posicao, melhor_ms, pontos) values
  (29701, 1, '00000000-0000-0000-0000-0000000297a1', 1, 90000, 25),
  (29701, 1, '00000000-0000-0000-0000-0000000297a2', 2, 91000, 18),
  (29701, 2, '00000000-0000-0000-0000-0000000297a2', 1, 80000, 25),
  (29701, 2, '00000000-0000-0000-0000-0000000297a1', 2, 81000, 18);

select pg_temp.as_user('00000000-0000-0000-0000-0000000297a1');
do $$ begin
  assert (select count(*) from public.meus_primeiros_lugares()) = 1, 'Ana: uma vitória';
  assert (select numero = 1 and campeonato = 'Taça de Inverno' and pista = 'pista:10' and fechada_em is not null
    from public.meus_primeiros_lugares()), 'ronda 1';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000297a2');
do $$ begin
  assert (select string_agg(numero::text, ',') from public.meus_primeiros_lugares()) = '2', 'Bruno: só a ronda 2';
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.erro('select * from public.meus_primeiros_lugares()') = '42501', 'anon';
end $$;
reset role;
rollback;
