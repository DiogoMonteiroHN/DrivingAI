-- Convites: código próprio, registo uma vez nas primeiras 24 h, nunca o próprio, sem leitura direta.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.sqlstate(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000284a1'), ('00000000-0000-0000-0000-0000000284a2'),
  ('00000000-0000-0000-0000-0000000284a3'), ('00000000-0000-0000-0000-0000000284a4'),
  ('00000000-0000-0000-0000-0000000284a5');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico, created_at) values
  ('00000000-0000-0000-0000-0000000284a1', 'A', 'A', '1990-01-01', 'conv_a', now() - interval '30 days'),
  ('00000000-0000-0000-0000-0000000284a2', 'B', 'B', '1990-01-01', 'conv_b', now()),
  ('00000000-0000-0000-0000-0000000284a3', 'C', 'C', '1990-01-01', 'conv_c', now() - interval '2 days'),
  ('00000000-0000-0000-0000-0000000284a4', 'D', 'D', '1990-01-01', 'conv_d', now());
-- a5 não tem perfil.

-- Anónimo não chega a nada.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate($q$select public.meu_convite()$q$) = '42501', 'anon meu_convite';
  assert pg_temp.sqlstate($q$select public.registar_convite('0123456789')$q$) = '42501', 'anon registar';
  assert pg_temp.sqlstate($q$select public.meus_convidados()$q$) = '42501', 'anon contagem';
  assert pg_temp.sqlstate($q$select * from public.convites$q$) = '42501', 'anon tabela';
end $$;
reset role;

-- A cria o código; sempre o mesmo.
select pg_temp.as_user('00000000-0000-0000-0000-0000000284a1');
create temp table cod as select public.meu_convite() as c;
grant select on cod to public;
do $$ begin
  assert (select c ~ '^[0-9a-f]{10}$' from cod), 'formato';
  assert (select c from cod) = public.meu_convite(), 'mesmo código';
  assert public.meus_convidados() = 0, 'zero';
  -- Sem leitura nem escrita direta.
  assert pg_temp.sqlstate($q$select * from public.convites$q$) = '42501', 'ler convites';
  assert pg_temp.sqlstate($q$select * from public.convidados$q$) = '42501', 'ler convidados';
  assert pg_temp.sqlstate($q$insert into public.convidados (convidado, convidou) values ('00000000-0000-0000-0000-0000000284a1', '00000000-0000-0000-0000-0000000284a2')$q$) = '42501', 'escrever';
  -- O próprio não se convida.
  assert public.registar_convite((select c from cod)) = false, 'próprio (e conta antiga)';
end $$;
reset role;

-- B (conta nova) regista-se com o código de A: uma vez só.
select pg_temp.as_user('00000000-0000-0000-0000-0000000284a2');
do $$ begin
  assert public.registar_convite('zz') = false, 'formato inválido';
  assert public.registar_convite(null) = false, 'nulo';
  assert public.registar_convite('ffffffffff') = false, 'código inexistente';
  assert public.registar_convite((select c from cod)) = true, 'registado';
  assert public.registar_convite((select c from cod)) = false, 'segunda vez';
end $$;
reset role;

-- C tem conta com mais de 24 h: não conta.
select pg_temp.as_user('00000000-0000-0000-0000-0000000284a3');
do $$ begin
  assert public.registar_convite((select c from cod)) = false, 'conta antiga';
end $$;
reset role;

-- Sem perfil: sem código e sem registo.
select pg_temp.as_user('00000000-0000-0000-0000-0000000284a5');
do $$ begin
  assert public.meu_convite() is null, 'sem perfil, sem código';
  assert public.registar_convite((select c from cod)) = false, 'sem perfil, sem registo';
end $$;
reset role;

-- D também; A vê 2, os outros 0.
select pg_temp.as_user('00000000-0000-0000-0000-0000000284a4');
do $$ begin
  assert public.registar_convite((select c from cod)) = true, 'D registado';
  assert public.meus_convidados() = 0, 'D não convidou ninguém';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000284a1');
do $$ begin
  assert public.meus_convidados() = 2, 'A tem 2';
end $$;
reset role;

-- Apagar o convidado apaga o registo.
delete from auth.users where id = '00000000-0000-0000-0000-0000000284a4';
do $$ begin
  assert (select count(*) from public.convidados) = 1, 'cascata';
end $$;
rollback;
