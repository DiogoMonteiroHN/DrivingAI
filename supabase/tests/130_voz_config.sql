-- Configuração da voz no Super Admin: só o Super Admin com 2FA muda; a chave nunca volta.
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000a1'), ('00000000-0000-0000-0000-0000000000a2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000a1', 'Admin', 'A', '1990-01-01', 'admin_a'),
  ('00000000-0000-0000-0000-0000000000a2', 'Piloto', 'B', '1990-01-01', 'piloto_b');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000000a1');

-- Super Admin com 2FA: configura tudo.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000a1');
do $$ begin
  perform public.definir_chave_elevenlabs('sk_abcdefghijklmnopqrstuvwxyz012345');
  perform public.definir_voz_lingua('pt-PT', 'AbCdEfGh12345678', 'Engenheiro PT');
  perform public.definir_voz_lingua('pt-PT', 'ZyXwVuTs87654321', 'Engenheiro PT v2');
  perform public.definir_modelo_voz('eleven_multilingual_v2');
  assert (select voz_id from public.voz_config where lingua = 'pt-PT') = 'ZyXwVuTs87654321';
  assert (select chave_em from public.voz_modelo) is not null;
  -- Valores estranhos recusados.
  assert pg_temp.fails($q$select public.definir_voz_lingua('fr-FR', 'AbCdEfGh12345678', '')$q$);
  assert pg_temp.fails($q$select public.definir_voz_lingua('es-ES', 'x/../y', '')$q$);
  assert pg_temp.fails($q$select public.definir_chave_elevenlabs('curta')$q$);
  assert pg_temp.fails($q$select public.definir_chave_elevenlabs('sk_abc def ghijklmnopqrstuvwxyz')$q$);
  assert pg_temp.fails($q$select public.definir_modelo_voz('Modelo Estranho')$q$);
  -- A chave não se lê de lado nenhum.
  assert pg_temp.fails('select public.config_voz_servidor()');
  assert pg_temp.fails('select * from vault.decrypted_secrets');
end $$;
reset role;

-- Trocar a chave substitui a anterior (um só segredo).
select pg_temp.as_user('00000000-0000-0000-0000-0000000000a1');
select public.definir_chave_elevenlabs('sk_novachavenovachavenovachave99');
reset role;
do $$ begin
  assert (select count(*) from vault.secrets where name = 'elevenlabs_api_key') = 1;
end $$;

-- O servidor lê tudo.
set local role service_role;
do $$ declare c jsonb := public.config_voz_servidor();
begin
  assert c ->> 'chave' = 'sk_novachavenovachavenovachave99';
  assert c ->> 'modelo' = 'eleven_multilingual_v2';
  assert c -> 'vozes' ->> 'pt-PT' = 'ZyXwVuTs87654321';
end $$;
reset role;

-- Super Admin sem 2FA nesta sessão, ou um piloto: nada.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000a1', 'aal1');
do $$ begin
  assert pg_temp.fails($q$select public.definir_voz_lingua('pt-PT', 'AbCdEfGh12345678', '')$q$);
  assert (select count(*) from public.voz_config) = 0, 'leu sem 2FA';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000000a2');
do $$ begin
  assert pg_temp.fails($q$select public.definir_chave_elevenlabs('sk_abcdefghijklmnopqrstuvwxyz012345')$q$);
  assert pg_temp.fails($q$select public.definir_modelo_voz('eleven_flash_v2_5')$q$);
  assert (select count(*) from public.voz_config) = 0;
  assert (select count(*) from public.voz_modelo) = 0;
  assert pg_temp.fails($q$insert into public.voz_config (lingua, voz_id) values ('pt-PT', 'AbCdEfGh12345678')$q$);
end $$;
reset role;
rollback;

select 'Configuração da voz: todos os testes passaram' as resultado;
