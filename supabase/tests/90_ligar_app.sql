-- Ligar a app à conta: só o servidor cria, levanta e entrega; o piloto vê e confirma uma
-- vez, com limite e 2FA; "Desligar" apaga a sessão do PC.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, anonimo boolean default false, aal text default 'aal1') returns void language plpgsql as $$
begin
  -- Sessão do site (neste teste, com o id do próprio piloto).
  insert into auth.sessions (id, user_id) select x.id, x.id from auth.users x where x.id = u on conflict do nothing;
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'session_id', u, 'is_anonymous', anonimo, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.as_user(uuid, boolean, text), pg_temp.fails(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000000c1'), ('00000000-0000-0000-0000-0000000000c2'),
  ('00000000-0000-0000-0000-0000000000c3'), ('00000000-0000-0000-0000-0000000000c4');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000c1', 'Rui', 'Costa', '1990-01-01', 'rui_c'),
  ('00000000-0000-0000-0000-0000000000c2', 'Sara', 'Lopes', '1992-01-01', 'sara_l'),
  ('00000000-0000-0000-0000-0000000000c4', 'Tó', 'Matos', '1993-01-01', 'to_m');
insert into auth.mfa_factors (user_id, status) values ('00000000-0000-0000-0000-0000000000c4', 'verified');

-- Só o servidor cria ligações; código curto repetido → 'repetido'; limites por IP.
do $$
declare
  r text;
begin
  assert public.criar_ligacao(repeat('a', 64), 'ABCD2345', repeat('1', 64), 'PT', '0.1.0') = 'ok';
  assert public.criar_ligacao(repeat('b', 64), 'ABCD2345', repeat('2', 64), 'PT', '0.1.0') = 'repetido';
  assert pg_temp.fails($q$select public.criar_ligacao(repeat('c', 64), 'abc', repeat('2', 64), null, null)$q$), 'código inválido';
  assert pg_temp.fails($q$select public.criar_ligacao(repeat('c', 64), 'CCCC2222', 'ip', null, null)$q$), 'ip inválido';
  assert public.criar_ligacao(repeat('d', 64), 'WXYZ6789', repeat('3', 64), 'xx', '<script>') = 'ok';
  assert (select pais is null and versao_app is null from public.app_links where device_hash = repeat('d', 64)),
    'contexto inválido guardado';
  -- No máximo 3 por usar por IP.
  assert public.criar_ligacao(repeat('e', 64), 'EEEE2222', repeat('4', 64), null, null) = 'ok';
  assert public.criar_ligacao(repeat('f', 64), 'FFFF2222', repeat('4', 64), null, null) = 'ok';
  assert public.criar_ligacao(repeat('7', 64), 'GGGG2222', repeat('4', 64), null, null) = 'ok';
  assert public.criar_ligacao(repeat('8', 64), 'HHHH2222', repeat('4', 64), null, null) = 'limite', '4.ª por usar';
  -- E 10 pedidos por hora por IP, mesmo que expirem.
  for i in 1..11 loop
    r := public.criar_ligacao(md5('x' || i) || md5('y' || i), 'J' || substr('ABCDEFGHJKL', i, 1) || 'AAAAAA', repeat('5', 64), null, null);
    update public.app_links set expira_em = now() - interval '1 second' where ip_hash = repeat('5', 64);
  end loop;
  assert r = 'limite', format('11.º pedido do IP: %s', r);
end $$;

select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select public.criar_ligacao(repeat('9', 64), 'KKKK2222', repeat('6', 64), null, null)$q$), 'anon criou';
  assert pg_temp.fails($q$select * from public.levantar_ligacao(repeat('a', 64), repeat('9', 64))$q$), 'anon levantou';
  assert pg_temp.fails($q$select public.confirmar_ligacao('ABCD2345')$q$), 'anon confirmou';
  assert pg_temp.fails($q$select * from public.ver_ligacao('ABCD2345')$q$), 'anon viu';
  assert pg_temp.fails('select 1 from public.app_links'), 'anon lê ligações';
end $$;
reset role;

-- Ainda por confirmar: pendente; perguntar logo a seguir: devagar.
do $$
declare r record;
begin
  select * into r from public.levantar_ligacao(repeat('a', 64), repeat('9', 64));
  assert r.estado = 'pendente' and r.piloto is null, r.estado;
  select * into r from public.levantar_ligacao(repeat('a', 64), repeat('9', 64));
  assert r.estado = 'devagar', r.estado;
  select * into r from public.levantar_ligacao(repeat('0', 64), repeat('9', 64));
  assert r.estado = 'expirado', 'desconhecido = expirado';
  select * into r from public.levantar_ligacao(repeat('0', 64), 'ip');
  assert r.estado = 'devagar', 'ip inválido passou';
end $$;

-- Sem perfil, sessão anónima ou 2FA por usar: não vê nem confirma.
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
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c4', false, 'aal1');
do $$ begin
  assert pg_temp.fails($q$select * from public.ver_ligacao('ABCD-2345')$q$), 'com 2FA mas sessão aal1 viu';
end $$;
reset role;

-- O piloto vê o contexto e confirma (com traço e minúsculas).
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c1');
do $$
declare v record;
begin
  assert pg_temp.fails('select 1 from public.app_links'), 'piloto lê ligações';
  assert pg_temp.fails($q$select * from public.levantar_ligacao(repeat('a', 64), repeat('9', 64))$q$), 'piloto levantou';
  assert pg_temp.fails($q$select public.entregar_ligacao(repeat('a', 64), gen_random_uuid())$q$), 'piloto entregou';
  select * into v from public.ver_ligacao('abcd-2345');
  assert v.estado = 'ok' and v.pais = 'PT' and v.versao_app = '0.1.0' and v.pedido_ha_s >= 0, v.estado;
  assert public.confirmar_ligacao('abcd-2345') = 'ok';
end $$;
reset role;
-- Outro piloto já não a vê nem a apanha.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c2');
do $$ begin
  assert (select estado from public.ver_ligacao('ABCD2345')) = 'invalido';
  assert public.confirmar_ligacao('ABCD2345') = 'invalido', 'confirmou duas vezes';
end $$;
reset role;

-- A app recebe o piloto; enquanto o servidor cria a sessão, outra pergunta espera; a
-- entrega gasta a ligação e põe o PC na lista.
update public.app_links set ultimo_pedido = now() - interval '5 seconds' where device_hash = repeat('a', 64);
insert into auth.sessions (id, user_id) values ('00000000-0000-0000-0000-00000000005e', '00000000-0000-0000-0000-0000000000c1');
do $$
declare r record;
begin
  select * into r from public.levantar_ligacao(repeat('a', 64), repeat('9', 64));
  assert r.estado = 'ligado' and r.piloto = '00000000-0000-0000-0000-0000000000c1', r.estado;
  update public.app_links set ultimo_pedido = now() - interval '5 seconds' where device_hash = repeat('a', 64);
  select * into r from public.levantar_ligacao(repeat('a', 64), repeat('9', 64));
  assert r.estado = 'devagar', 'reserva não protegeu';
  -- Falhou a criar a sessão: passados 30 s, pode tentar de novo.
  update public.app_links set reservado_em = now() - interval '31 seconds', ultimo_pedido = null where device_hash = repeat('a', 64);
  select * into r from public.levantar_ligacao(repeat('a', 64), repeat('9', 64));
  assert r.estado = 'ligado', 'não deu para repetir';
  -- Reserva já passada: não entrega e apaga a sessão que se criou.
  insert into auth.sessions (id, user_id) values ('00000000-0000-0000-0000-00000000006e', '00000000-0000-0000-0000-0000000000c1');
  update public.app_links set reservado_em = now() - interval '31 seconds' where device_hash = repeat('a', 64);
  assert not public.entregar_ligacao(repeat('a', 64), '00000000-0000-0000-0000-00000000006e'), 'entregou fora da reserva';
  assert not exists (select 1 from auth.sessions where id = '00000000-0000-0000-0000-00000000006e'), 'sessão solta ficou';
  update public.app_links set reservado_em = now() where device_hash = repeat('a', 64);
  assert public.entregar_ligacao(repeat('a', 64), '00000000-0000-0000-0000-00000000005e');
  assert not public.entregar_ligacao(repeat('a', 64), gen_random_uuid()), 'entregou duas vezes';
  -- anular_sessao_ligacao nunca apaga a sessão de um PC da lista.
  perform public.anular_sessao_ligacao('00000000-0000-0000-0000-00000000005e');
  assert exists (select 1 from auth.sessions where id = '00000000-0000-0000-0000-00000000005e'), 'anulou PC ligado';
  update public.app_links set reservado_em = null, ultimo_pedido = null where device_hash = repeat('a', 64);
  select * into r from public.levantar_ligacao(repeat('a', 64), repeat('9', 64));
  assert r.estado = 'expirado', 'levantou depois de entregue';
end $$;

-- Lista de PCs: cada um vê os seus; "Desligar" apaga a sessão, e só a sua.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c2');
do $$ begin
  assert not exists (select 1 from public.app_dispositivos), 'viu PCs de outro';
  assert not public.desligar_dispositivo((select max(id) from public.app_dispositivos)), 'desligou PC de outro';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c1');
do $$ begin
  assert (select count(*) from public.app_dispositivos) = 1;
  assert public.desligar_dispositivo((select id from public.app_dispositivos));
end $$;
reset role;
do $$ begin
  assert not exists (select 1 from auth.sessions where id = '00000000-0000-0000-0000-00000000005e'), 'sessão ficou';
end $$;

-- Confirmar no fim do prazo dá mais um minuto; expirada não se confirma.
update public.app_links set expira_em = now() + interval '5 seconds' where device_hash = repeat('e', 64);
update public.app_links set expira_em = now() - interval '1 second' where device_hash = repeat('d', 64);
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c2');
do $$ begin
  assert public.confirmar_ligacao('WXYZ6789') = 'invalido', 'confirmou expirada';
  assert public.confirmar_ligacao('EEEE2222') = 'ok';
end $$;
reset role;
do $$ begin
  assert (select expira_em > now() + interval '50 seconds' from public.app_links where device_hash = repeat('e', 64)),
    'não deu tempo à app';
end $$;

-- Limite de tentativas: 10 por hora (contam todas as de ver e confirmar).
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c2');
do $$
declare
  r text;
  i int := 0;
begin
  loop
    r := public.confirmar_ligacao('ZZZZ2222');
    i := i + 1;
    exit when r = 'limite' or i > 20;
  end loop;
  assert r = 'limite', 'sem limite de tentativas';
  assert pg_temp.fails('select 1 from public.limites_pedidos'), 'piloto lê limites';
end $$;
reset role;
do $$ begin
  assert (select n from public.limites_pedidos where chave = 'confirmar:00000000-0000-0000-0000-0000000000c2') = 11;
end $$;
-- Com 2FA verificado e sessão aal1: não vê nem desliga PCs.
insert into public.app_dispositivos (user_id, session_id) values
  ('00000000-0000-0000-0000-0000000000c4', '00000000-0000-0000-0000-00000000007e');
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c4', false, 'aal1');
do $$ begin
  assert not exists (select 1 from public.app_dispositivos), 'aal1 com 2FA viu PCs';
  assert pg_temp.fails($q$select public.desligar_dispositivo(1)$q$), 'aal1 com 2FA desligou';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c4', false, 'aal2');
do $$ begin
  assert (select count(*) from public.app_dispositivos) = 1, 'aal2 não vê os seus PCs';
  assert public.desligar_dispositivo((select id from public.app_dispositivos));
end $$;
reset role;

-- Tentativas de 2FA no site: 10 por hora por piloto; anon não pode.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails('select public.tentar_2fa()'), 'anon tentou 2FA';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c1');
do $$
declare ok int := 0;
begin
  for i in 1..12 loop
    if public.tentar_2fa() then ok := ok + 1; end if;
  end loop;
  assert ok = 10, format('tentativas de 2FA: %s', ok);
end $$;
reset role;
rollback;

select 'Ligar a app: todos os testes passaram' as resultado;
