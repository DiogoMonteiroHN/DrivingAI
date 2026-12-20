-- Configuração da IA do debrief: só o Super Admin com 2FA muda; a chave nunca volta a sair
-- a não ser para quem tem o código do servidor.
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
create table pg_temp.guardado (t text);
grant all on pg_temp.guardado to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000028b1'), ('00000000-0000-0000-0000-0000000028b2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000028b1', 'Admin', 'A', '1990-01-01', 'admin_28'),
  ('00000000-0000-0000-0000-0000000028b2', 'Piloto', 'P', '1990-01-01', 'piloto_28');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000028b1');

-- Um piloto não muda nada nem lê a configuração.
select pg_temp.as_user('00000000-0000-0000-0000-0000000028b2');
do $$ begin
  assert pg_temp.sqlstate($q$select public.definir_chave_anthropic('sk-ant-abcdefghijklmnopqrstuvwxyz')$q$) = '42501', 'piloto chave';
  assert pg_temp.sqlstate($q$select public.definir_modelo_debrief('claude-sonnet-5-5')$q$) = '42501', 'piloto modelo';
  assert pg_temp.sqlstate($q$select public.gerar_token_debrief()$q$) = '42501', 'piloto código';
  assert pg_temp.sqlstate($q$select public.guardar_segredo_debrief('x', 'y', 'z')$q$) = '42501', 'função interna';
  assert (select count(*) from public.debrief_config) = 0, 'piloto lê';
end $$;
reset role;

-- O Super Admin sem 2FA também não.
select pg_temp.as_user('00000000-0000-0000-0000-0000000028b1', 'aal1');
do $$ begin
  assert pg_temp.sqlstate($q$select public.definir_chave_anthropic('sk-ant-abcdefghijklmnopqrstuvwxyz')$q$) = '42501', 'sem 2FA';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000028b1');
do $$ begin
  assert pg_temp.sqlstate($q$select public.definir_chave_anthropic('não é uma chave')$q$) = '22023', 'formato';
  assert pg_temp.sqlstate($q$select public.definir_modelo_debrief('gpt-5')$q$) = '23514', 'modelo inválido';
  perform public.definir_chave_anthropic('sk-ant-abcdefghijklmnopqrstuvwxyz');
  perform public.definir_modelo_debrief('claude-sonnet-5-5');
  insert into pg_temp.guardado values (public.gerar_token_debrief());
  assert (select length(t) from pg_temp.guardado) = 64, 'código com 64';
  assert (select modelo from public.debrief_config) = 'claude-sonnet-5-5', 'modelo guardado';
  assert (select chave_em is not null and token_em is not null from public.debrief_config), 'datas';
  -- A chave nunca está numa tabela que o painel leia.
  assert (select to_jsonb(c)::text from public.debrief_config c) not like '%sk-ant%', 'chave fora da tabela';
end $$;
reset role;

-- Com o código certo (anon, como o servidor da Vercel): chave e modelo. Com outro: nada.
select pg_temp.as_user(null);
do $$ begin
  assert public.config_debrief_servidor((select t from pg_temp.guardado)) ->> 'chave' = 'sk-ant-abcdefghijklmnopqrstuvwxyz', 'código certo';
  assert public.config_debrief_servidor((select t from pg_temp.guardado)) ->> 'modelo' = 'claude-sonnet-5-5', 'modelo';
  assert public.config_debrief_servidor(repeat('0', 64)) is null, 'código errado';
  assert public.config_debrief_servidor(null) is null, 'sem código';
  assert public.config_debrief_servidor('') is null, 'vazio';
  assert pg_temp.sqlstate($q$select * from public.debrief_config$q$) is not null, 'anon não lê a tabela';
end $$;
reset role;

-- Gerar outro código: o anterior deixa de valer.
select pg_temp.as_user('00000000-0000-0000-0000-0000000028b1');
do $$ begin perform public.gerar_token_debrief(); end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert public.config_debrief_servidor((select t from pg_temp.guardado)) is null, 'código antigo';
end $$;
reset role;
rollback;

select 'Configuração do debrief: todos os testes passaram' as resultado;
