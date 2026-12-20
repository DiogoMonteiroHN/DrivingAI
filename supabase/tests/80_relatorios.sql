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

-- guardar_relatorio: só o servidor; limites por PC (10/dia), por IP (30/dia) e global.
select pg_temp.as_user('00000000-0000-0000-0000-00000000000b');
do $$ begin
  assert pg_temp.fails($q$select public.guardar_relatorio(repeat('ab',16), repeat('ab',16), repeat('0',64), null, '1', '{}')$q$),
    'piloto chamou guardar_relatorio';
  assert pg_temp.fails('select 1 from public.crash_report_limits'), 'piloto lê os contadores';
  assert pg_temp.fails($q$select public.subir_contador('global', now(), 1, 1)$q$), 'piloto mexe nos contadores';
end $$;
reset role;
create function pg_temp.guarda(dev text, pc text, ip text, u uuid default null) returns boolean
language plpgsql as $$
begin
  perform public.guardar_relatorio(dev, pc, ip, u, '0.1.0', '{"kind":"erro"}');
  return true;
exception when sqlstate 'LR429' then
  return false;
end $$;
do $$
declare
  ok int := 0;
begin
  for i in 1..12 loop
    if pg_temp.guarda(repeat('ef', 16), repeat('ef', 16), repeat('1', 64)) then ok := ok + 1; end if;
  end loop;
  assert ok = 10, format('limite por PC: %s guardados', ok);
  -- IP: 30 por dia, mesmo trocando o id do PC (que o cliente escolhe).
  ok := 0;
  for i in 1..35 loop
    if pg_temp.guarda(md5(i::text), md5(i::text), repeat('2', 64)) then ok := ok + 1; end if;
  end loop;
  assert ok = 30, format('limite por IP: %s guardados', ok);
  -- Uma tentativa recusada (IP cheio) não gasta o limite do PC.
  assert not pg_temp.guarda(repeat('bb', 16), repeat('bb', 16), repeat('2', 64));
  assert not exists (select 1 from public.crash_report_limits where chave = 'pc:' || repeat('bb', 16)),
    'tentativa recusada subiu o contador do PC';
  -- Conta sem perfil: o relatório fica, anónimo (não rebenta com a chave estrangeira).
  assert pg_temp.guarda(repeat('aa', 16), repeat('aa', 16), repeat('3', 64), '00000000-0000-0000-0000-0000000000ff');
  assert (select user_id from public.crash_reports where device_id = repeat('aa', 16)) is null;
  -- Chaves de limite inválidas são recusadas.
  assert pg_temp.fails($q$select public.guardar_relatorio(repeat('ab',16), 'x', repeat('0',64), null, '1', '{}')$q$);
  assert pg_temp.fails($q$select public.guardar_relatorio(repeat('ab',16), repeat('ab',16), 'ip', null, '1', '{}')$q$);
  -- Teto diário de espaço.
  update public.crash_report_limits set n = 50 * 1024 * 1024 where chave = 'bytes';
  assert not pg_temp.guarda(repeat('cc', 16), repeat('cc', 16), repeat('4', 64)), 'teto de bytes';
end $$;
rollback;

select 'Relatórios: todos os testes passaram' as resultado;
