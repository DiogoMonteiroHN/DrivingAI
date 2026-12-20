-- Comparações da equipa: só membros atuais; de cada colega só o que fez em equipa.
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
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000000c1'), ('00000000-0000-0000-0000-0000000000c2'), ('00000000-0000-0000-0000-0000000000c3');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000c1', 'Rita', 'A', '1990-01-01', 'rita_a'),
  ('00000000-0000-0000-0000-0000000000c2', 'Nuno', 'B', '1990-01-01', 'nuno_b'),
  ('00000000-0000-0000-0000-0000000000c3', 'Fora', 'C', '1990-01-01', 'fora_c');
insert into public.teams (id, nome, owner_id) values
  ('00000000-0000-0000-0000-0000000000e9', 'Equipa Z', '00000000-0000-0000-0000-0000000000c1');
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-0000-0000-0000000000e9', '00000000-0000-0000-0000-0000000000c1', 'dono', now() - interval '1 hour'),
  ('00000000-0000-0000-0000-0000000000e9', '00000000-0000-0000-0000-0000000000c2', 'membro', now() - interval '1 hour');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at) values
  ('00000000-0000-0000-0000-0000000009c1', '00000000-0000-0000-0000-0000000000c1', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}', now()),
  ('00000000-0000-0000-0000-0000000009c2', '00000000-0000-0000-0000-0000000000c2', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}', now()),
  -- Do Nuno antes de entrar na equipa: não conta.
  ('00000000-0000-0000-0000-0000000009c3', '00000000-0000-0000-0000-0000000000c2', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '2 hours'),
  ('00000000-0000-0000-0000-0000000009c4', '00000000-0000-0000-0000-0000000000c3', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}', now());
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-0000000009c1', '00000000-0000-0000-0000-0000000000c1', 1, 90000, true),
  ('00000000-0000-0000-0000-0000000009c1', '00000000-0000-0000-0000-0000000000c1', 3, 92000, true),
  -- Um pião: fora dos 107 %, não conta para a média.
  ('00000000-0000-0000-0000-0000000009c1', '00000000-0000-0000-0000-0000000000c1', 4, 120000, true),
  ('00000000-0000-0000-0000-0000000009c1', '00000000-0000-0000-0000-0000000000c1', 2, 85000, false),
  ('00000000-0000-0000-0000-0000000009c2', '00000000-0000-0000-0000-0000000000c2', 1, 89500, true),
  ('00000000-0000-0000-0000-0000000009c3', '00000000-0000-0000-0000-0000000000c2', 1, 80000, true),
  ('00000000-0000-0000-0000-0000000009c4', '00000000-0000-0000-0000-0000000000c3', 1, 70000, true);

select pg_temp.as_user('00000000-0000-0000-0000-0000000000c1');
do $$
declare ini date := date_trunc('week', now() at time zone 'UTC')::date;
begin
  assert (select count(*) from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'week', ini)) = 2;
  assert (select melhor_ms from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'week', ini) where piloto = 'nuno_b') = 89500,
    'a volta de antes de entrar contou';
  assert (select melhor_ms from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'week', ini) where sou_eu) = 90000;
  assert (select media_ms from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'week', ini) where sou_eu) = 91000,
    'a média contou o pião ou a volta inválida';
  assert (select voltas from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'week', ini) where sou_eu) = 3;
  assert not exists (select 1 from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'week', ini) where piloto = 'fora_c');
  assert (select condicao from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'week', ini) limit 1) = 'seco';
  -- Período inventado: nada (nunca erro).
  assert (select count(*) from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'day', ini)) = 0;
  assert (select count(*) from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'xyz', ini)) = 0;
end $$;
reset role;

-- Quem não é da equipa não vê nada.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c3');
do $$ begin
  assert (select count(*) from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'year',
    date_trunc('year', now() at time zone 'UTC')::date)) = 0;
end $$;
reset role;

-- Quem saiu deixa de ver.
update public.team_members set left_at = now() where user_id = '00000000-0000-0000-0000-0000000000c2';
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c2');
do $$ begin
  assert (select count(*) from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'year',
    date_trunc('year', now() at time zone 'UTC')::date)) = 0;
end $$;
reset role;

select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select * from public.comparar_equipa('00000000-0000-0000-0000-0000000000e9', 'year', '2026-01-01')$q$);
end $$;
reset role;
rollback;

select 'Comparar equipa: todos os testes passaram' as resultado;
