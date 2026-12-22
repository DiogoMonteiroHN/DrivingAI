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
insert into public.super_admins (user_id) values ('00000000-0000-4000-8000-0000000055a0');
delete from public.sessoes_2fa where user_id = '00000000-0000-4000-8000-0000000055a0';  -- a do atalho dos testes
insert into auth.mfa_factors (id, user_id, status) values
  ('00000000-0000-4000-8000-0000000055f1', '00000000-0000-4000-8000-0000000055a0', 'verified');
insert into auth.sessions (id, user_id, aal) values
  ('00000000-0000-4000-8000-0000000055a1', '00000000-0000-4000-8000-0000000055a0', 'aal2'),
  ('00000000-0000-4000-8000-0000000055a2', '00000000-0000-4000-8000-0000000055a0', 'aal2'),
  ('00000000-0000-4000-8000-0000000055a3', '00000000-0000-4000-8000-0000000055a0', 'aal1');
insert into auth.mfa_challenges (id, factor_id, verified_at) values
  ('00000000-0000-4000-8000-0000000055c1', '00000000-0000-4000-8000-0000000055f1', now()),
  ('00000000-0000-4000-8000-0000000055c2', '00000000-0000-4000-8000-0000000055f1', null),
  ('00000000-0000-4000-8000-0000000055c3', '00000000-0000-4000-8000-0000000055f1', now() - interval '10 minutes');

-- 1. aal2 obtido por fora: não é Super Admin.
select pg_temp.como('00000000-0000-4000-8000-0000000055a0', '00000000-0000-4000-8000-0000000055a1');
do $$ begin
  assert not public.is_super_admin(), 'aal2 sem passar pelo site chegou a Super Admin';
  assert not public.tentar_2fa(), 'um código aceite por fora devia fechar o segundo passo';
  assert not has_function_privilege('public.marcar_2fa(uuid, uuid, uuid)', 'execute'), 'o piloto marca sessões';
  assert not has_table_privilege('public.sessoes_2fa', 'select') and not has_table_privilege('public.sessoes_2fa', 'insert');
end $$;
reset role;

-- 2. Pelo site: marca, uma vez por desafio, e fixa a app.
do $$
declare
  a uuid := '00000000-0000-4000-8000-0000000055a0'; s uuid := '00000000-0000-4000-8000-0000000055a1';
begin
  assert not public.marcar_2fa(a, s, '00000000-0000-4000-8000-0000000055c2'), 'desafio por verificar';
  assert not public.marcar_2fa(a, s, '00000000-0000-4000-8000-0000000055c3'), 'desafio antigo';
  assert not public.marcar_2fa('00000000-0000-4000-8000-0000000055b0', s, '00000000-0000-4000-8000-0000000055c1'), 'desafio de outro';
  assert public.marcar_2fa(a, s, '00000000-0000-4000-8000-0000000055c1');
  assert not public.marcar_2fa(a, '00000000-0000-4000-8000-0000000055a2', '00000000-0000-4000-8000-0000000055c1'), 'desafio repetido';
  assert (select fator from public.super_admins where user_id = a) = '00000000-0000-4000-8000-0000000055f1', 'app por fixar';
end $$;
update auth.mfa_challenges set verified_at = now() - interval '2 hours' where id = '00000000-0000-4000-8000-0000000055c3';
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

-- 3. Sessão sem aal2, e outra app de autenticação: não marcam.
insert into auth.mfa_factors (id, user_id, status) values ('00000000-0000-4000-8000-0000000055f2', '00000000-0000-4000-8000-0000000055a0', 'verified');
insert into auth.mfa_challenges (id, factor_id, verified_at) values
  ('00000000-0000-4000-8000-0000000055c4', '00000000-0000-4000-8000-0000000055f1', now()),
  ('00000000-0000-4000-8000-0000000055c5', '00000000-0000-4000-8000-0000000055f2', now());
do $$ begin
  assert not public.marcar_2fa('00000000-0000-4000-8000-0000000055a0', '00000000-0000-4000-8000-0000000055a3', '00000000-0000-4000-8000-0000000055c4'), 'sessão aal1';
  assert not public.marcar_2fa('00000000-0000-4000-8000-0000000055a0', '00000000-0000-4000-8000-0000000055a2', '00000000-0000-4000-8000-0000000055c5'), 'outra app';
end $$;
rollback;
select 'ok 550_dois_passos_pelo_site';
