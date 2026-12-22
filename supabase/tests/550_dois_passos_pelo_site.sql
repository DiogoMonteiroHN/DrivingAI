-- Segundo passo do Super Admin só pelo site (20261220049000).
\set ON_ERROR_STOP on
create function pg_temp.como(u uuid, sessao uuid, aal text default 'aal2') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', u::text, true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal, 'session_id', sessao)::text, true);
  set local role authenticated;
end $$;
grant execute on function pg_temp.como(uuid, uuid, text) to public;
begin;
insert into auth.users (id, email) values ('00000000-0000-4000-8000-0000000055a0', 'admin.2fa@exemplo.pt'), ('00000000-0000-4000-8000-0000000055b0', 'outro.2fa@exemplo.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-4000-8000-0000000055a0', 'Ana', 'D', '1990-01-01', 'admin_dois'),
  ('00000000-0000-4000-8000-0000000055b0', 'Rui', 'D', '1990-01-01', 'outro_dois');
insert into public.addresses (user_id, rua, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico in ('admin_dois', 'outro_dois');
insert into auth.mfa_factors (id, user_id, status) values
  ('00000000-0000-4000-8000-0000000055f1', '00000000-0000-4000-8000-0000000055a0', 'verified'),
  ('00000000-0000-4000-8000-0000000055f2', '00000000-0000-4000-8000-0000000055a0', 'verified'),
  ('00000000-0000-4000-8000-0000000055f3', '00000000-0000-4000-8000-0000000055b0', 'verified');
insert into public.super_admins (user_id, fator) values ('00000000-0000-4000-8000-0000000055a0', '00000000-0000-4000-8000-0000000055f1');
delete from public.sessoes_2fa where user_id = '00000000-0000-4000-8000-0000000055a0';  -- a do atalho dos testes
insert into auth.sessions (id, user_id, aal) values
  ('00000000-0000-4000-8000-0000000055a1', '00000000-0000-4000-8000-0000000055a0', 'aal2'),
  ('00000000-0000-4000-8000-0000000055a2', '00000000-0000-4000-8000-0000000055a0', 'aal2'),
  ('00000000-0000-4000-8000-0000000055a3', '00000000-0000-4000-8000-0000000055a0', 'aal1');
-- Desafio n do fator f (o gatilho regista-o); aceite agora se `ok`.
create function pg_temp.desafio(n int, f text, ok boolean) returns uuid language sql as $$
  insert into auth.mfa_challenges (id, factor_id, verified_at)
  values (('00000000-0000-4000-8000-00000000c' || lpad(n::text, 3, '0'))::uuid, ('00000000-0000-4000-8000-0000000055' || f)::uuid, case when ok then now() end)
  returning id
$$;

-- 1. Um desafio por fora, mesmo sem código aceite: aal2 não chega e o site fecha.
do $$ begin perform pg_temp.desafio(1, 'f1', false); end $$;
select pg_temp.como('00000000-0000-4000-8000-0000000055a0', '00000000-0000-4000-8000-0000000055a1');
do $$ begin
  assert not public.is_super_admin(), 'aal2 sem passar pelo site chegou a Super Admin';
  assert not public.tentar_2fa(), 'um desafio por fora devia fechar o segundo passo';
  assert not has_function_privilege('public.marcar_2fa(uuid, uuid, uuid)', 'execute') and not has_function_privilege('public.registar_2fa(uuid, uuid)', 'execute'), 'o piloto marca sessões';
  assert not has_table_privilege('public.sessoes_2fa', 'select') and not has_table_privilege('public.sessoes_2fa', 'insert') and not has_table_privilege('public.desafios_2fa', 'update');
end $$;
reset role;
do $$
declare a uuid := '00000000-0000-4000-8000-0000000055a0'; s uuid := '00000000-0000-4000-8000-0000000055a1'; d uuid;
begin
  -- Com esse desafio por fora, nem um código certo no site marca (corrida entre os dois).
  d := pg_temp.desafio(2, 'f1', true);
  assert public.registar_2fa(a, d);
  assert not public.marcar_2fa(a, s, d), 'marcou com um desafio por fora';
  -- Apagar o fator (o Auth apaga os desafios dele) não apaga o rasto.
  delete from auth.mfa_challenges where id = '00000000-0000-4000-8000-00000000c001';
  assert public.desafio_2fa_por_fora(a), 'o rasto desapareceu com o desafio';
  -- Passados 15 minutos, volta a abrir.
  update public.desafios_2fa set em = now() - interval '16 minutes' where desafio = '00000000-0000-4000-8000-00000000c001';
  assert not public.desafio_2fa_por_fora(a);
end $$;

-- 2. Pelo site: regista, verifica, marca; uma vez por desafio.
do $$
declare a uuid := '00000000-0000-4000-8000-0000000055a0'; b uuid := '00000000-0000-4000-8000-0000000055b0';
  s uuid := '00000000-0000-4000-8000-0000000055a1'; d uuid;
begin
  d := pg_temp.desafio(3, 'f1', false);
  assert not public.registar_2fa(b, d), 'desafio de outro';
  assert public.registar_2fa(a, d) and not public.registar_2fa(a, d), 'regista-se uma vez';
  assert not public.marcar_2fa(a, s, d), 'código por aceitar';
  update auth.mfa_challenges set verified_at = now() where id = d;
  assert not public.marcar_2fa(b, s, d), 'desafio de outro';
  assert public.marcar_2fa(a, s, d);
  assert not public.marcar_2fa(a, '00000000-0000-4000-8000-0000000055a2', d), 'desafio repetido';
  -- Sessão sem aal2; outra app de autenticação; sem app fixa: nada marca.
  d := pg_temp.desafio(4, 'f1', true); assert public.registar_2fa(a, d);
  assert not public.marcar_2fa(a, '00000000-0000-4000-8000-0000000055a3', d), 'sessão aal1';
  d := pg_temp.desafio(5, 'f2', true); assert public.registar_2fa(a, d);
  assert not public.marcar_2fa(a, '00000000-0000-4000-8000-0000000055a2', d), 'outra app';
  update public.super_admins set fator = null where user_id = a;
  d := pg_temp.desafio(6, 'f2', true); assert public.registar_2fa(a, d);
  assert not public.marcar_2fa(a, '00000000-0000-4000-8000-0000000055a2', d), 'fixou a app de quem chegou primeiro';
  assert (select fator from public.super_admins where user_id = a) is null;
end $$;
select pg_temp.como('00000000-0000-4000-8000-0000000055a0', '00000000-0000-4000-8000-0000000055a1');
do $$ begin
  assert public.is_super_admin(), 'o Super Admin que entrou pelo site ficou de fora';
  assert public.tentar_2fa(), 'fechado sem razão';
end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000000055a0', '00000000-0000-4000-8000-0000000055a2');
do $$ begin assert not public.is_super_admin(), 'a marca de uma sessão serviu noutra'; end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000000055a0', '00000000-0000-4000-8000-0000000055a1', 'aal1');
do $$ begin assert not public.is_super_admin(), 'aal1'; end $$;
reset role;

-- 3. Quem não é Super Admin: um desafio por fora não o fecha.
do $$ begin perform pg_temp.desafio(7, 'f3', true); end $$;
select pg_temp.como('00000000-0000-4000-8000-0000000055b0', '00000000-0000-4000-8000-0000000055b1');
do $$ begin assert public.tentar_2fa(), 'fechou uma conta normal'; end $$;
reset role;

-- 4. Ao criar o Super Admin: só fica marcada a sessão que cria, e a app dele fica fixa.
do $$
declare b uuid := '00000000-0000-4000-8000-0000000055b0'; s uuid := '00000000-0000-4000-8000-0000000055b1';
begin
  delete from public.super_admins;
  insert into public.sessoes_2fa (session_id, user_id) values (s, b), ('00000000-0000-4000-8000-0000000055b2', b);
  assert public.criar_primeiro_super_admin(b, s) = 'ok';
  assert exists (select 1 from public.sessoes_2fa where session_id = s);
  assert not exists (select 1 from public.sessoes_2fa where session_id = '00000000-0000-4000-8000-0000000055b2'), 'uma marca antiga passou a Super Admin';
  assert (select fator from public.super_admins where user_id = b) = '00000000-0000-4000-8000-0000000055f3', 'app por fixar';
end $$;
rollback;
select 'ok 550_dois_passos_pelo_site';
