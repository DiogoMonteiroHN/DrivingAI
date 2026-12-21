-- "A tua equipa" (3.5): só o próprio lê e escreve, só nas suas sessões, documento válido.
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
  ('00000000-0000-0000-0000-0000000041e1'), ('00000000-0000-0000-0000-0000000041e2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000041e1', 'Ana', 'E', '1990-01-01', 'ana_e'),
  ('00000000-0000-0000-0000-0000000041e2', 'Beto', 'E', '1990-01-01', 'beto_e');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico in ('ana_e', 'beto_e');
-- Colegas de equipa (para provar que nem assim se vê).
insert into public.teams (id, nome, owner_id) values
  ('00000000-0000-0000-0000-0000000041f1', 'Equipa E', '00000000-0000-0000-0000-0000000041e1');
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-0000-0000-0000000041f1', '00000000-0000-0000-0000-0000000041e1', 'dono', now() - interval '1 hour'),
  ('00000000-0000-0000-0000-0000000041f1', '00000000-0000-0000-0000-0000000041e2', 'membro', now() - interval '1 hour');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000041a1', '00000000-0000-0000-0000-0000000041e1', 'f1-25', 2026, 'pista:5', 'f1', 'treino'),
  ('00000000-0000-0000-0000-0000000041a2', '00000000-0000-0000-0000-0000000041e2', 'f1-25', 2026, 'pista:5', 'f1', 'treino');
commit;

do $$ begin
  assert public.sessao_equipa_ok('{"especialistas":[{"id":"spotter","observacoes":12,"ditas":10,"ultima":["spot.clear"],"importante":["spot.left"]}]}');
  assert not public.sessao_equipa_ok('{"especialistas":[]}');
  assert not public.sessao_equipa_ok('{"especialistas":[{"id":"colegas","observacoes":1,"ditas":0,"ultima":[],"importante":[]}]}');
  assert not public.sessao_equipa_ok('{"especialistas":[{"id":"spotter","observacoes":1,"ditas":2,"ultima":[],"importante":[]}]}'), 'mais ditas';
  assert not public.sessao_equipa_ok('{"especialistas":[{"id":"spotter","observacoes":1,"ditas":0,"ultima":["../x"],"importante":[]}]}');
  assert not public.sessao_equipa_ok('{"especialistas":[{"id":"spotter","observacoes":1,"ditas":0,"ultima":[],"importante":[]},{"id":"spotter","observacoes":1,"ditas":0,"ultima":[],"importante":[]}]}'), 'repetido';
  assert not public.sessao_equipa_ok('{"especialistas":[{"id":"spotter","observacoes":1.5,"ditas":0,"ultima":[],"importante":[]}]}');
  assert not public.sessao_equipa_ok('{"especialistas":[{"id":"spotter","observacoes":1,"ditas":0,"ultima":[],"importante":[],"nome":"x"}]}');
  assert not public.sessao_equipa_ok('[]');
  assert not public.sessao_equipa_ok(null);
end $$;

-- A Ana escreve a sua e lê-a; o upsert (on conflict) muda-a.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000041e1');
insert into public.sessao_equipa (session_id, resumo) values ('00000000-0000-0000-0000-0000000041a1',
  '{"especialistas":[{"id":"spotter","observacoes":3,"ditas":3,"ultima":["spot.clear"],"importante":[]}]}');
insert into public.sessao_equipa (session_id, resumo) values ('00000000-0000-0000-0000-0000000041a1',
  '{"especialistas":[{"id":"spotter","observacoes":5,"ditas":4,"ultima":["spot.clear"],"importante":[]}]}')
  on conflict (session_id) do update set session_id = excluded.session_id, resumo = excluded.resumo;
do $$ begin
  assert (select (resumo -> 'especialistas' -> 0 ->> 'observacoes')::int from public.sessao_equipa) = 5;
  assert pg_temp.fails($q$insert into public.sessao_equipa (session_id, resumo) values ('00000000-0000-0000-0000-0000000041a2',
    '{"especialistas":[{"id":"spotter","observacoes":1,"ditas":1,"ultima":[],"importante":[]}]}')$q$),
    'escreveu na sessão do colega';
  assert pg_temp.fails($q$insert into public.sessao_equipa (session_id, user_id, resumo) values ('00000000-0000-0000-0000-0000000041a2',
    '00000000-0000-0000-0000-0000000041e2', '{"especialistas":[{"id":"spotter","observacoes":1,"ditas":1,"ultima":[],"importante":[]}]}')$q$);
end $$;
commit;

-- O colega de equipa não vê a da Ana; anónimo nada.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000041e2');
do $$ begin
  assert (select count(*) from public.sessao_equipa) = 0, 'o colega vê';
end $$;
rollback;
begin;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails('select 1 from public.sessao_equipa');
end $$;
rollback;

-- Apagar a sessão apaga a equipa.
delete from public.sessions where id = '00000000-0000-0000-0000-0000000041a1';
do $$ begin
  assert (select count(*) from public.sessao_equipa) = 0;
end $$;

select 'ok 410_sessao_equipa';
