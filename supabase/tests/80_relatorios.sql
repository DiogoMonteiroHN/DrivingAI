-- Relatórios de erro: só o servidor escreve; só o Super Admin (com 2FA) lê.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal1') returns void language plpgsql as $$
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
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-00000000000a');
insert into public.crash_reports (device_id, versao, relatorio, created_at) values
  (repeat('cd', 16), '0.1.0', '{"kind":"erro"}', now()),
  (repeat('cd', 16), '0.1.0', '{"kind":"erro"}', now() - interval '100 days');

select pg_temp.as_user('00000000-0000-0000-0000-00000000000b');
do $$ begin
  assert not exists (select 1 from public.crash_reports), 'piloto lê relatórios';
  assert pg_temp.fails($q$insert into public.crash_reports (device_id, versao, relatorio) values (repeat('ab', 16), '1', '{}')$q$),
    'piloto escreveu um relatório';
  assert pg_temp.fails('select public.apagar_relatorios_antigos()'), 'piloto apagou relatórios';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-00000000000a', 'aal1');
do $$ begin
  assert not exists (select 1 from public.crash_reports), 'Super Admin sem 2FA lê relatórios';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a', 'aal2');
do $$ begin
  assert (select count(*) from public.crash_reports where device_id = repeat('cd', 16)) = 2, 'Super Admin com 2FA não lê';
end $$;
reset role;

do $$ begin
  assert public.apagar_relatorios_antigos() >= 1, 'não apagou o antigo';
  assert not exists (select 1 from public.crash_reports where created_at < now() - interval '90 days');
end $$;
rollback;

select 'Relatórios: todos os testes passaram' as resultado;
