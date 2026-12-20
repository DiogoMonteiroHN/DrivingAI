-- Aceitação dos Termos: só pela função, só no próprio perfil, versão validada.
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000028d1'), ('00000000-0000-0000-0000-0000000028d2'), ('00000000-0000-0000-0000-0000000028d3');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000028d1', 'A', 'A', '1990-01-01', 'termos_a'),
  ('00000000-0000-0000-0000-0000000028d2', 'B', 'B', '1990-01-01', 'termos_b');

select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate($q$select public.aceitar_termos('2026-12-20')$q$) = '42501', 'anon';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000028d1');
do $$ begin
  assert (select termos_versao from public.profiles) is null, 'começa sem aceitação';
  assert pg_temp.sqlstate($q$select public.aceitar_termos('v1')$q$) = '22023', 'versão inválida';
  assert pg_temp.sqlstate($q$select public.aceitar_termos(null)$q$) = '22023', 'versão nula';
  -- Não se escreve direto (só pela função).
  assert pg_temp.sqlstate($q$update public.profiles set termos_versao = '2026-12-20'$q$) = '42501', 'update direto';
  perform public.aceitar_termos('2026-12-20');
  assert (select termos_versao = '2026-12-20' and termos_aceites_em is not null from public.profiles), 'aceite';
end $$;
reset role;

-- Só mudou o próprio perfil.
do $$ begin
  assert (select termos_versao from public.profiles where id = '00000000-0000-0000-0000-0000000028d2') is null, 'o outro não';
end $$;

-- Sem perfil (registo por acabar): erro próprio.
select pg_temp.as_user('00000000-0000-0000-0000-0000000028d3');
do $$ begin
  assert pg_temp.sqlstate($q$select public.aceitar_termos('2026-12-20')$q$) = 'P0002', 'sem perfil';
end $$;
reset role;
-- A limpeza diária apaga os códigos de proteção com mais de 2 dias (e as ligações expiradas).
do $$ begin
  insert into public.limites_pedidos (chave, janela, n) values ('teste:velho', now() - interval '3 days', 1), ('teste:novo', now(), 1);
  insert into public.app_links (device_hash, user_code, ip_hash, expira_em) values
    (repeat('a', 64), 'ABCDEFGH', repeat('b', 64), now() - interval '2 days'),
    (repeat('c', 64), 'ABCDEFGJ', repeat('d', 64), now() + interval '5 minutes');
  perform public.apagar_relatorios_antigos();
  assert not exists (select 1 from public.limites_pedidos where chave = 'teste:velho'), 'limite velho';
  assert exists (select 1 from public.limites_pedidos where chave = 'teste:novo'), 'limite novo fica';
  assert (select count(*) from public.app_links where user_code in ('ABCDEFGH', 'ABCDEFGJ')) = 1, 'ligação expirada';
end $$;
rollback;

select 'Aceitar os termos: todos os testes passaram' as resultado;
