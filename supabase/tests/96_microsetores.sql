-- Microsetores: a tabela só aceita listas que somam o tempo oficial da volta.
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000e1');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000e1', 'Rui', 'Sá', '1990-01-01', 'rui_s');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-00000000006a', '00000000-0000-0000-0000-0000000000e1', 'f1-25', 2026, 'pista:5', 'f1', 'treino');

select pg_temp.as_user('00000000-0000-0000-0000-0000000000e1');
do $$ begin
  -- O piloto insere a volta com os microsetores (como a app faz).
  insert into public.laps (session_id, numero, tempo_ms, valida, microsetores_ms)
    values ('00000000-0000-0000-0000-00000000006a', 1, 90000, true, '{30000,30000,30000}');
  -- Sem microsetores também serve.
  insert into public.laps (session_id, numero, tempo_ms, valida)
    values ('00000000-0000-0000-0000-00000000006a', 2, 90000, true);
  -- Não somam o tempo da volta.
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, tempo_ms, microsetores_ms)
    values ('00000000-0000-0000-0000-00000000006a', 3, 90000, '{1,2,3}')$q$);
  -- Sem tempo oficial.
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, microsetores_ms)
    values ('00000000-0000-0000-0000-00000000006a', 4, '{1}')$q$);
  -- Negativo, nulo, vazio, mais de 100, duas dimensões.
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, tempo_ms, microsetores_ms)
    values ('00000000-0000-0000-0000-00000000006a', 5, 10, '{20,-10}')$q$);
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, tempo_ms, microsetores_ms)
    values ('00000000-0000-0000-0000-00000000006a', 6, 10, '{10,null}')$q$);
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, tempo_ms, microsetores_ms)
    values ('00000000-0000-0000-0000-00000000006a', 7, 10, '{}')$q$);
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, tempo_ms, microsetores_ms)
    values ('00000000-0000-0000-0000-00000000006a', 8, 101,
      (select array_agg(1) from generate_series(1, 101)))$q$);
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, tempo_ms, microsetores_ms)
    values ('00000000-0000-0000-0000-00000000006a', 9, 4, '{{1,1},{1,1}}')$q$);
  -- Mudar o tempo sem mudar os microsetores deixa de bater certo: recusado.
  assert pg_temp.fails($q$update public.laps set tempo_ms = 91000
    where session_id = '00000000-0000-0000-0000-00000000006a' and numero = 1$q$);
  update public.laps set tempo_ms = 91000, microsetores_ms = '{31000,30000,30000}'
    where session_id = '00000000-0000-0000-0000-00000000006a' and numero = 1;
  assert (select microsetores_ms from public.laps
    where session_id = '00000000-0000-0000-0000-00000000006a' and numero = 1) = '{31000,30000,30000}';
end $$;
reset role;
rollback;

select 'Microsetores: todos os testes passaram' as resultado;
