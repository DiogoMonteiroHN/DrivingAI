-- Ligar a app à conta: só o servidor cria e levanta; o piloto confirma uma vez, com limite.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, anonimo boolean default false) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'is_anonymous', anonimo)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.as_user(uuid, boolean), pg_temp.fails(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000000c1'), ('00000000-0000-0000-0000-0000000000c2'),
  ('00000000-0000-0000-0000-0000000000c3');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000c1', 'Rui', 'Costa', '1990-01-01', 'rui_c'),
  ('00000000-0000-0000-0000-0000000000c2', 'Sara', 'Lopes', '1992-01-01', 'sara_l');

-- Só o servidor cria ligações; o código curto repetido devolve false.
do $$ begin
  assert public.criar_ligacao(repeat('a', 64), 'ABCD2345');
  assert not public.criar_ligacao(repeat('b', 64), 'ABCD2345'), 'código curto repetido';
  assert pg_temp.fails($q$select public.criar_ligacao(repeat('c', 64), 'abc')$q$), 'código inválido';
  assert public.criar_ligacao(repeat('d', 64), 'WXYZ6789');
end $$;

select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select public.criar_ligacao(repeat('e', 64), 'EEEE2222')$q$), 'anon criou';
  assert pg_temp.fails($q$select * from public.levantar_ligacao(repeat('a', 64))$q$), 'anon levantou';
  assert pg_temp.fails($q$select public.confirmar_ligacao('ABCD2345')$q$), 'anon confirmou';
  assert pg_temp.fails('select 1 from public.app_links'), 'anon lê ligações';
end $$;
reset role;

-- Ainda por confirmar: pendente; perguntar logo a seguir: devagar.
do $$
declare r record;
begin
  select * into r from public.levantar_ligacao(repeat('a', 64));
  assert r.estado = 'pendente' and r.piloto is null, r.estado;
  select * into r from public.levantar_ligacao(repeat('a', 64));
  assert r.estado = 'devagar', r.estado;
  select * into r from public.levantar_ligacao(repeat('f', 64));
  assert r.estado = 'expirado', 'desconhecido = expirado';
end $$;

-- Sessão anónima ou sem perfil não confirma; o piloto confirma (com traço e minúsculas).
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c3');
do $$ begin
  assert pg_temp.fails($q$select public.confirmar_ligacao('ABCD-2345')$q$), 'sem perfil confirmou';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c1', true);
do $$ begin
  assert pg_temp.fails($q$select public.confirmar_ligacao('ABCD-2345')$q$), 'sessão anónima confirmou';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c1');
do $$ begin
  assert pg_temp.fails('select 1 from public.app_links'), 'piloto lê ligações';
  assert pg_temp.fails($q$select * from public.levantar_ligacao(repeat('a', 64))$q$), 'piloto levantou';
  assert public.confirmar_ligacao('abcd-2345') = 'ok';
end $$;
reset role;
-- Outro piloto já não a apanha.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c2');
do $$ begin
  assert public.confirmar_ligacao('ABCD2345') = 'invalido', 'confirmou duas vezes';
end $$;
reset role;

-- A app recebe o piloto UMA vez.
update public.app_links set ultimo_pedido = now() - interval '5 seconds' where device_hash = repeat('a', 64);
do $$
declare r record;
begin
  select * into r from public.levantar_ligacao(repeat('a', 64));
  assert r.estado = 'ligado' and r.piloto = '00000000-0000-0000-0000-0000000000c1', r.estado;
  select * into r from public.levantar_ligacao(repeat('a', 64));
  assert r.estado = 'expirado', 'entregou duas vezes';
end $$;

-- Expirada: não se confirma nem se levanta.
update public.app_links set expira_em = now() - interval '1 second' where device_hash = repeat('d', 64);
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c2');
do $$ begin
  assert public.confirmar_ligacao('WXYZ6789') = 'invalido', 'confirmou expirada';
end $$;
reset role;

-- Limite de tentativas: 10 por hora (já gastou 1).
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c2');
do $$
declare
  r text;
begin
  for i in 1..8 loop
    perform public.confirmar_ligacao('ZZZZ2222');
  end loop;
  r := public.confirmar_ligacao('ZZZZ2222');
  assert r = 'limite', format('11.ª tentativa: %s', r);
end $$;
reset role;
rollback;

select 'Ligar a app: todos os testes passaram' as resultado;
