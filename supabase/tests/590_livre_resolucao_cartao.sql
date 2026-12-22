-- Livre resolução das subscrições com cartão: prazo da primeira contratação, uma vez, só do próprio.
\set ON_ERROR_STOP on
create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin execute q; return false; exception when others then return true; end $$;
grant execute on all functions in schema pg_temp to public;
begin;
insert into auth.users (id, email) values ('00000000-0000-0000-0000-0000000590a1', 'a@x.pt'), ('00000000-0000-0000-0000-0000000590b2', 'b@x.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000590a1', 'Ana', 'A', '1990-01-01', 'ana_590'),
  ('00000000-0000-0000-0000-0000000590b2', 'Rui', 'B', '1990-01-01', 'rui_590');
insert into public.subscriptions (user_id, fornecedor, estado, plano, periodo, stripe_subscription_id, stripe_customer_id) values
  ('00000000-0000-0000-0000-0000000590a1', 'stripe', 'ativa', 'pro', 'mensal', 'sub_590a', 'cus_590a'),
  ('00000000-0000-0000-0000-0000000590b2', 'stripe', 'ativa', 'pro', 'anual', 'sub_590b', 'cus_590b');
-- A do Rui tem 20 dias; falhar e voltar a pagar não abre outro prazo.
update public.subscriptions set contrato_em = now() - interval '20 days' where stripe_subscription_id = 'sub_590b';
update public.subscriptions set estado = 'pagamento_falhou' where stripe_subscription_id = 'sub_590b';
update public.subscriptions set estado = 'ativa', stripe_subscription_id = 'sub_590b' where stripe_subscription_id = 'sub_590b';
select pg_temp.as_user('00000000-0000-0000-0000-0000000590b2');
do $$ begin
  assert (select resolucao_ate is null and contrato_em < now() - interval '19 days' from public.minha_resolucao_cartao());
  assert public.pedir_livre_resolucao_cartao('sub_590b', 'b@x.pt') = 'prazo';
  assert public.pedir_livre_resolucao_cartao('sub_590a', 'b@x.pt') = 'nao_existe', 'de outro piloto';
  assert pg_temp.fails($q$update public.subscriptions set contrato_em = now()$q$);
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000590a1');
do $$ begin
  assert (select resolucao_ate > now() + interval '13 days' and id = 'sub_590a' from public.minha_resolucao_cartao());
  assert public.pedir_livre_resolucao_cartao('sub_590a', 'x') = 'email';
  assert public.pedir_livre_resolucao_cartao('sub_590a', ' A@x.pt ') = 'ok';
  assert public.pedir_livre_resolucao_cartao('sub_590a', 'a@x.pt') = 'repetido';
  assert (select resolucao_ate is null and resolucao_em is not null from public.minha_resolucao_cartao());
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin assert pg_temp.fails($q$select public.pedir_livre_resolucao_cartao('sub_590a', 'a@x.pt')$q$); end $$;
reset role;
do $$ begin
  assert (select count(*) from public.pagamentos_anomalias where motivo = 'livre_resolucao' and detalhe ->> 'pedido' = 'sub_590a' and detalhe ->> 'email' = 'a@x.pt') = 1;
  -- Uma subscrição nova é outro contrato; pagar por referência não deixa prazo do cartão.
  update public.subscriptions set stripe_subscription_id = 'sub_590c' where stripe_subscription_id = 'sub_590a';
  assert (select contrato_em is not null and resolucao_em is null from public.subscriptions where stripe_subscription_id = 'sub_590c');
end $$;
-- Nunca chegou a estar paga: sem prazo. Só conta quando ficar ativa.
do $$ begin
  update public.subscriptions set stripe_subscription_id = 'sub_590d', estado = 'cancelada' where stripe_subscription_id = 'sub_590c';
  assert (select contrato_em is null from public.subscriptions where stripe_subscription_id = 'sub_590d');
  -- De Multibanco/MB WAY para cartão, pelo caminho do webhook: tem prazo logo no primeiro evento.
  update public.subscriptions set fornecedor = 'ifthenpay', stripe_subscription_id = null, lido_stripe_em = null, renova_em = now() - interval '1 day'
    where user_id = '00000000-0000-0000-0000-0000000590a1';
  assert (select contrato_em is null and fornecedor = 'ifthenpay' from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000590a1');
  insert into public.addresses (user_id, pais, rua, numero, localidade, regiao, codigo_postal)
    values ('00000000-0000-0000-0000-0000000590a1', 'PT', 'Rua A', '1', 'Lisboa', 'Lisboa', '1000-001');
  assert public.aplicar_subscricao_stripe('evt_590', 'customer.subscription.created', '00000000-0000-0000-0000-0000000590a1', 'cus_590a', 'sub_590e',
    'ativa', 'pro', 'mensal', now() + interval '30 days', false, now(), null) = 'aplicado';
  assert (select fornecedor = 'stripe' and contrato_em is not null from public.subscriptions where stripe_subscription_id = 'sub_590e');
end $$;
rollback;
select 'Livre resolução do cartão: todos os testes passaram' as resultado;
