-- O membro com lugar pago vê a equipa; quem está fora dos lugares, o dono e os outros não.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.erro(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000288a1'), ('00000000-0000-0000-0000-0000000288a2'),
  ('00000000-0000-0000-0000-0000000288a3');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000288a1', 'D', 'D', '1990-01-01', 'lug_dono'),
  ('00000000-0000-0000-0000-0000000288a2', 'B', 'B', '1990-01-01', 'lug_b'),
  ('00000000-0000-0000-0000-0000000288a3', 'C', 'C', '1990-01-01', 'lug_c');
insert into public.subscriptions (user_id, fornecedor, estado, plano) values
  ('00000000-0000-0000-0000-0000000288a1', 'stripe', 'ativa', 'equipa');
insert into public.teams (id, nome, owner_id, lugares) values
  ('00000000-0000-0000-0000-00000288f001', 'Os Lentos', '00000000-0000-0000-0000-0000000288a1', 2);
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-0000-0000-00000288f001', '00000000-0000-0000-0000-0000000288a1', 'dono', now() - interval '3 days'),
  ('00000000-0000-0000-0000-00000288f001', '00000000-0000-0000-0000-0000000288a2', 'membro', now() - interval '2 days'),
  ('00000000-0000-0000-0000-00000288f001', '00000000-0000-0000-0000-0000000288a3', 'membro', now() - interval '1 day');

select pg_temp.as_user('00000000-0000-0000-0000-0000000288a2');
do $$ begin
  assert (select equipa = 'Os Lentos' and dono = 'lug_dono' from public.meu_lugar_pago_equipa()), 'B tem lugar';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000288a3');
do $$ begin
  assert (select count(*) from public.meu_lugar_pago_equipa()) = 0, 'C fora dos 2 lugares';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000288a1');
do $$ begin
  assert (select count(*) from public.meu_lugar_pago_equipa()) = 0, 'o dono não conta (tem a sua subscrição)';
end $$;
reset role;
-- A mesma regra, do lado do servidor (função pagamentos).
do $$ begin
  assert public.tem_lugar_pago_equipa('00000000-0000-0000-0000-0000000288a2'), 'servidor: B tem lugar';
  assert not public.tem_lugar_pago_equipa('00000000-0000-0000-0000-0000000288a3'), 'servidor: C fora';
  assert not public.tem_lugar_pago_equipa('00000000-0000-0000-0000-0000000288a1'), 'servidor: dono não';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000288a2');
do $$ begin
  assert pg_temp.erro('select public.tem_lugar_pago_equipa(auth.uid())') = '42501', 'só o servidor';
end $$;
reset role;
update public.subscriptions set estado = 'cancelada' where user_id = '00000000-0000-0000-0000-0000000288a1';
select pg_temp.as_user('00000000-0000-0000-0000-0000000288a2');
do $$ begin
  assert (select count(*) from public.meu_lugar_pago_equipa()) = 0, 'dono sem plano: nada';
end $$;
reset role;
do $$ begin
  assert not public.tem_lugar_pago_equipa('00000000-0000-0000-0000-0000000288a2'), 'servidor: dono sem plano';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000288a2');
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.erro('select * from public.meu_lugar_pago_equipa()') = '42501', 'anon';
end $$;
reset role;
rollback;
