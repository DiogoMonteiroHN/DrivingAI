-- Plano real: quem paga vs quem tem as funções pagas (beta); o plano do próprio para o menu;
-- línguas pedidas contam como "pagos" só quem paga.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal2') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.erro(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000290a1'), ('00000000-0000-0000-0000-0000000290a2'),
  ('00000000-0000-0000-0000-0000000290a3'), ('00000000-0000-0000-0000-0000000290a4'),
  ('00000000-0000-0000-0000-0000000290a5'), ('00000000-0000-0000-0000-0000000290ad');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000290a1', 'A', 'A', '1990-01-01', 'pr_pro'),
  ('00000000-0000-0000-0000-0000000290a2', 'B', 'B', '1990-01-01', 'pr_dono'),
  ('00000000-0000-0000-0000-0000000290a3', 'C', 'C', '1990-01-01', 'pr_membro'),
  ('00000000-0000-0000-0000-0000000290a4', 'D', 'D', '1990-01-01', 'pr_beta'),
  ('00000000-0000-0000-0000-0000000290a5', 'E', 'E', '1990-01-01', 'pr_gratis'),
  ('00000000-0000-0000-0000-0000000290ad', 'S', 'S', '1990-01-01', 'pr_admin');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000290ad');
insert into public.subscriptions (user_id, fornecedor, estado, plano) values
  ('00000000-0000-0000-0000-0000000290a1', 'stripe', 'ativa', 'pro'),
  ('00000000-0000-0000-0000-0000000290a2', 'stripe', 'ativa', 'equipa');
insert into public.teams (id, nome, owner_id, lugares) values
  ('00000000-0000-0000-0000-00000290f001', 'Os Rápidos', '00000000-0000-0000-0000-0000000290a2', 3);
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-0000-0000-00000290f001', '00000000-0000-0000-0000-0000000290a2', 'dono', now() - interval '2 days'),
  ('00000000-0000-0000-0000-00000290f001', '00000000-0000-0000-0000-0000000290a3', 'membro', now() - interval '1 day');
insert into public.beta_inscricoes (user_id, jogos, consentimento_em, estado, acesso_ate) values
  ('00000000-0000-0000-0000-0000000290a4', array['acc'], now(), 'ativo', now() + interval '10 days');

do $$ begin
  assert public.plano_pago_real('00000000-0000-0000-0000-0000000290a1'), 'pro paga';
  assert public.plano_pago_real('00000000-0000-0000-0000-0000000290a2'), 'dono paga';
  assert public.plano_pago_real('00000000-0000-0000-0000-0000000290a3'), 'lugar pago';
  assert not public.plano_pago_real('00000000-0000-0000-0000-0000000290a4'), 'beta não paga';
  assert public.tem_plano_pago('00000000-0000-0000-0000-0000000290a4'), 'beta tem as funções';
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000290a5'), 'grátis não';
end $$;

-- Equivalência com a regra anterior: membro fora dos lugares, pagamento em falta, dono sem
-- subscrição ativa.
update public.teams set lugares = 1 where id = '00000000-0000-0000-0000-00000290f001';
do $$ begin
  assert not public.plano_pago_real('00000000-0000-0000-0000-0000000290a3'), 'membro fora dos lugares';
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000290a3'), 'membro fora dos lugares (funções)';
end $$;
update public.teams set lugares = 3 where id = '00000000-0000-0000-0000-00000290f001';
update public.subscriptions set estado = 'pagamento_falhou' where user_id = '00000000-0000-0000-0000-0000000290a2';
do $$ begin
  assert not public.plano_pago_real('00000000-0000-0000-0000-0000000290a2'), 'dono com pagamento em falta';
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000290a3'), 'membro de dono sem plano ativo';
end $$;
update public.subscriptions set estado = 'ativa' where user_id = '00000000-0000-0000-0000-0000000290a2';

-- O plano de cada um, visto pelo próprio.
do $$
declare r record;
begin
  for r in select * from (values
    ('00000000-0000-0000-0000-0000000290a1'::uuid, 'pro'), ('00000000-0000-0000-0000-0000000290a2'::uuid, 'equipa'),
    ('00000000-0000-0000-0000-0000000290a3'::uuid, 'equipa'), ('00000000-0000-0000-0000-0000000290a4'::uuid, 'beta'),
    ('00000000-0000-0000-0000-0000000290a5'::uuid, 'gratis')) v(u, esperado) loop
    perform pg_temp.as_user(r.u);
    assert public.meu_plano() = r.esperado, format('%s → %s', r.esperado, public.meu_plano());
    execute 'reset role';
  end loop;
end $$;

-- Pagamento em falta continua a ser o plano dele no menu.
update public.subscriptions set estado = 'pagamento_falhou' where user_id = '00000000-0000-0000-0000-0000000290a1';
select pg_temp.as_user('00000000-0000-0000-0000-0000000290a1');
do $$ begin
  assert public.meu_plano() = 'pro', 'pagamento em falta';
  assert pg_temp.erro('select public.plano_pago_real(auth.uid())') = '42501', 'interna';
end $$;
reset role;

-- Línguas pedidas: o piloto da beta não conta como pago; o membro com lugar conta.
select pg_temp.as_user('00000000-0000-0000-0000-0000000290a4');
insert into public.language_requests (lingua, pais) values ('fr', 'FR');
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000290a3');
insert into public.language_requests (lingua, pais) values ('fr', 'FR');
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000290ad');
do $$ declare r record; begin
  select * into strict r from public.linguas_pedidas() where lingua = 'fr';
  assert r.pedidos = 2 and r.pagos = 1, format('%s', r);
end $$;
reset role;

select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.erro('select public.meu_plano()') = '42501', 'anon';
end $$;
reset role;
rollback;
