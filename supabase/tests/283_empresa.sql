-- Dados da empresa: todos leem; só o Super Admin com 2FA muda; campos validados.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal2') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.sqlstate(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000028e1'), ('00000000-0000-0000-0000-0000000028e2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000028e1', 'Admin', 'A', '1990-01-01', 'admin_emp'),
  ('00000000-0000-0000-0000-0000000028e2', 'Piloto', 'P', '1990-01-01', 'piloto_emp');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000028e1');

select pg_temp.as_user('00000000-0000-0000-0000-0000000028e2');
do $$ begin
  assert pg_temp.sqlstate($q$select public.definir_empresa('X', '1', 'Rua', 'a@b.pt', 'p@b.pt', 'CNIACC')$q$) = '42501', 'piloto';
  assert pg_temp.sqlstate($q$insert into public.empresa (nome) values ('X')$q$) = '42501', 'insert direto';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000028e1', 'aal1');
do $$ begin
  assert pg_temp.sqlstate($q$select public.definir_empresa('X', '1', 'Rua', 'a@b.pt', 'p@b.pt', 'CNIACC')$q$) = '42501', 'sem 2FA';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000028e1');
do $$ begin
  assert pg_temp.sqlstate($q$select public.definir_empresa('X', '1', 'Rua', 'não é e-mail', '', '')$q$) = '23514', 'e-mail inválido';
  assert pg_temp.sqlstate($q$select public.definir_empresa(repeat('x', 161), '', '', '', '', '')$q$) = '23514', 'nome longo';
  assert pg_temp.sqlstate($q$select public.definir_empresa(E'X\nY', '', '', '', '', '')$q$) = '22023', 'controlo';
  assert pg_temp.sqlstate($q$select public.definir_empresa(E'X\u202eY', '', '', '', '', '')$q$) = '22023', 'bidi';
  assert pg_temp.sqlstate($q$select public.definir_empresa('X', '', '', 'a@..pt', '', '')$q$) = '23514', 'domínio vazio';
  assert pg_temp.sqlstate($q$select public.definir_empresa('X', '', '', 'a@b.xn--p1ai', '', '')$q$) is null, 'punycode';
  perform public.definir_empresa('  LapsMate, Lda. ', '123', 'Rua A, Lisboa', 'Ola@LapsMate.com', '', 'CNIACC');
  perform public.definir_empresa('LapsMate, Lda.', '123', 'Rua A, Lisboa', 'ola@lapsmate.com', 'privacidade@lapsmate.com', 'CNIACC', ' +351 912 345 678 ');
  assert pg_temp.sqlstate($q$select public.definir_empresa('X', '', '', '', '', '', 'telefone')$q$) = '23514', 'telefone inválido';
  -- O site antigo grava sem telefone: o que lá está fica.
  perform public.definir_empresa('LapsMate, Lda.', '123', 'Rua A, Lisboa', 'ola@lapsmate.com', 'privacidade@lapsmate.com', 'CNIACC');
  assert (select telefone = '+351 912 345 678' from public.empresa), 'telefone mantido';
  assert (select count(*) from public.empresa) = 1, 'uma linha';
end $$;
reset role;
-- Qualquer pessoa lê (as páginas legais são públicas), mas não quem mudou.
select pg_temp.as_user(null);
do $$ begin
  assert (select nome from public.empresa) = 'LapsMate, Lda.', 'anon lê o nome';
  assert (select email_privacidade from public.empresa) = 'privacidade@lapsmate.com', 'anon lê o e-mail';
  assert pg_temp.sqlstate($q$select atualizado_por from public.empresa$q$) = '42501', 'quem mudou fica escondido';
end $$;
reset role;
rollback;

select 'Dados da empresa: todos os testes passaram' as resultado;
