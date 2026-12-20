-- Licença do piloto: quem lê e quem escreve.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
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
insert into public.licenses (user_id, nivel, pontos, seguranca) values
  ('00000000-0000-0000-0000-00000000000a', 'nacional', 90, 60),
  ('00000000-0000-0000-0000-00000000000b', 'kart', 0, null);
insert into public.license_events (user_id, tipo, pontos) values
  ('00000000-0000-0000-0000-00000000000a', 'corrida_limpa', 10);
-- A Ana pôs a licença pública; o Bruno não.
insert into public.public_profile_settings (user_id, mostrar_licenca) values
  ('00000000-0000-0000-0000-00000000000a', true),
  ('00000000-0000-0000-0000-00000000000b', false);

select pg_temp.as_user(null);
do $$ begin
  assert (select count(*) from public.licenses) = 1, 'anónimo: só a licença pública';
  assert (select nivel from public.licenses) = 'nacional';
  assert pg_temp.fails('select 1 from public.license_events'), 'anónimo vê eventos';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-00000000000b');
do $$ begin
  assert (select count(*) from public.licenses) = 2, 'o Bruno vê a sua e a pública da Ana';
  assert (select count(*) from public.license_events) = 0, 'eventos de outros visíveis';
  assert pg_temp.fails($q$update public.licenses set nivel = 'elite'$q$), 'o piloto mudou a licença';
  assert pg_temp.fails($q$insert into public.license_events (user_id, tipo, pontos)
    values ('00000000-0000-0000-0000-00000000000b', 'corrida_limpa', 100)$q$), 'o piloto deu-se pontos';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert (select count(*) from public.licenses) = 1, 'a Carla só vê a pública';
end $$;
rollback;


-- Revisão: casos extra (anexar a supabase/tests/40_licenca.sql).
begin;
-- Duarte: sem linha em public_profile_settings (defeito) -> licença nunca pública.
-- Carla: pôs mostrar_licenca = true mas ainda NÃO tem licença.
insert into public.licenses (user_id, nivel, pontos) values ('00000000-0000-0000-0000-00000000000d', 'nacional', 90);
insert into public.public_profile_settings (user_id, mostrar_licenca) values
  ('00000000-0000-0000-0000-00000000000c', true);

select pg_temp.as_user(null);
do $$ begin
  -- RGPD: privado por defeito (passa).
  assert (select count(*) from public.licenses where user_id = '00000000-0000-0000-0000-00000000000d') = 0,
    'licença sem definições de perfil ficou pública';
  -- Defesa em profundidade (passa): anon/authenticated não escrevem nem apagam.
  assert pg_temp.fails($q$delete from public.licenses$q$) or
    (select count(*) from public.licenses) = 0, 'anónimo apagou';
  -- FALHA HOJE (nit): o anónimo consegue perguntar por RPC a definição de privacidade de
  -- qualquer uuid, mesmo de quem não tem licença. Só deve responder "sim" se houver
  -- licença pública (ou a função não deve estar exposta em public / ao anon).
  assert not coalesce(public.licenca_publica('00000000-0000-0000-0000-00000000000c'), false),
    'licenca_publica revela mostrar_licenca de um utilizador sem licença';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-00000000000d');
do $$ begin
  assert (select count(*) from public.licenses where user_id = '00000000-0000-0000-0000-00000000000d') = 1,
    'o próprio deixou de ver a sua licença';
  assert pg_temp.fails($q$delete from public.licenses$q$) or
    (select count(*) from public.licenses where user_id = '00000000-0000-0000-0000-00000000000d') = 1,
    'o piloto apagou a licença (para recomeçar do zero)';
  assert pg_temp.fails($q$insert into public.licenses (user_id, nivel) values ('00000000-0000-0000-0000-00000000000d', 'elite')
    on conflict (user_id) do update set nivel = 'elite'$q$), 'upsert pelo piloto';
end $$;
reset role;
rollback;

select 'Licença: todos os testes passaram' as resultado;
