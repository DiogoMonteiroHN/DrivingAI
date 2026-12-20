-- Pedir uma língua: um voto por língua e país, até 20 por piloto; só o Super Admin vê a lista.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal2') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.fails(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000000b1'), ('00000000-0000-0000-0000-0000000000b2'),
  ('00000000-0000-0000-0000-0000000000b3');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000b1', 'Admin', 'A', '1990-01-01', 'admin_b'),
  ('00000000-0000-0000-0000-0000000000b2', 'Pierre', 'P', '1990-01-01', 'pierre_p'),
  ('00000000-0000-0000-0000-0000000000b3', 'Luca', 'L', '1990-01-01', 'luca_l');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000000b1');

select pg_temp.as_user('00000000-0000-0000-0000-0000000000b2');
insert into public.language_requests (lingua, pais, comentario) values ('fr', 'FR', 'Pour mes amis');
do $$ begin
  assert pg_temp.fails($q$insert into public.language_requests (lingua, pais) values ('fr', 'FR')$q$), 'um voto';
  assert pg_temp.fails($q$insert into public.language_requests (lingua, pais) values ('FR', 'fr')$q$), 'formato';
  assert pg_temp.fails($q$insert into public.language_requests (lingua, pais) values ('pt', 'PT')$q$), 'já existe';
  assert pg_temp.fails($q$select * from public.linguas_pedidas()$q$), 'piloto não vê a lista';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000000b3');
insert into public.language_requests (lingua, pais) values ('fr', 'FR'), ('it', 'IT');
do $$
declare i int;
begin
  -- Até 20 por piloto.
  for i in 1..18 loop
    insert into public.language_requests (lingua, pais) values ('de', chr(65 + i / 26) || chr(65 + i % 26));
  end loop;
  assert pg_temp.fails($q$insert into public.language_requests (lingua, pais) values ('nl', 'NL')$q$), 'mais de 20';
  -- Só vê os seus.
  assert (select count(*) from public.language_requests) = 20;
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000000b1');
do $$
declare r record;
begin
  select * into strict r from public.linguas_pedidas() where lingua = 'fr';
  assert r.pais = 'FR' and r.pedidos = 2 and r.pagos = 0, format('%s', r);
  assert r.comentarios = array['Pour mes amis'], format('%s', r.comentarios);
  assert (select lingua from public.linguas_pedidas() limit 1) = 'fr', 'o mais pedido primeiro';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000000b1', 'aal1');
do $$ begin
  assert pg_temp.fails($q$select * from public.linguas_pedidas()$q$), 'sem 2FA não';
end $$;
reset role;
rollback;

select 'Línguas pedidas: todos os testes passaram' as resultado;
