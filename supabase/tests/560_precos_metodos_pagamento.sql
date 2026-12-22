-- Preços dos planos e métodos de pagamento por país (Super Admin).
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
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000000e1') on conflict do nothing;

-- Só a função (service role) grava preços, e só em nome de um Super Admin.
set local role service_role;
do $$
begin
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000000e2', 'pro', 'mensal', 1499, 'price_A')$q$), 'quem não é admin não grava';
  perform public.registar_preco_plano('00000000-0000-0000-0000-0000000000e1', 'pro', 'mensal', 1399, 'price_A');
  perform public.registar_preco_plano('00000000-0000-0000-0000-0000000000e1', 'pro', 'mensal', 1499, 'price_B');
  perform public.registar_preco_plano('00000000-0000-0000-0000-0000000000e1', 'equipa', 'anual', 37900, 'price_C');
  -- Um ativo por plano/período; o anterior fica desativado (histórico).
  assert (select count(*) from public.precos_planos where plano = 'pro' and periodo = 'mensal') = 2;
  assert (select stripe_preco from public.precos_planos where plano = 'pro' and periodo = 'mensal' and ativo) = 'price_B';
  assert (select desativado_em is not null from public.precos_planos where stripe_preco = 'price_A');
  -- A função vê todos os códigos (para reconhecer quem paga o preço antigo).
  assert (select count(*) from public.precos_stripe()) = 3;
  -- Valores fora dos limites, outros planos e códigos inválidos não entram.
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000000e1', 'max', 'mensal', 3690, 'price_D')$q$);
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000000e1', 'pro', 'anual', 50, 'price_D')$q$);
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000000e1', 'pro', 'anual', 14990, 'nao_e_codigo')$q$);
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000000e1', 'pro', 'anual', 14990, 'price_B')$q$), 'código repetido';
  -- Um preço não se muda nem se apaga (nem pela service role).
  assert pg_temp.fails($q$update public.precos_planos set valor_cents = 999 where stripe_preco = 'price_B'$q$);
  assert pg_temp.fails($q$update public.precos_planos set ativo = true, desativado_em = null where stripe_preco = 'price_A'$q$);
  assert pg_temp.fails($q$update public.precos_planos set stripe_preco = 'price_Z' where stripe_preco = 'price_B'$q$);
  assert pg_temp.fails($q$delete from public.precos_planos where stripe_preco = 'price_A'$q$);
end $$;
reset role;

-- Página pública: só os ativos, sem códigos do Stripe.
select pg_temp.as_user(null);
do $$
begin
  assert (select count(*) from public.precos_publicos()) = 2;
  assert (select valor_cents from public.precos_publicos() where plano = 'pro' and periodo = 'mensal') = 1499;
  assert pg_temp.fails('select * from public.precos_planos'), 'anónimo não lê a tabela';
  assert pg_temp.fails('select * from public.precos_stripe()'), 'anónimo não vê os códigos';
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000000e1', 'pro', 'mensal', 1, 'price_Q')$q$);
end $$;
reset role;

-- Piloto (sem ser admin): não vê o histórico nem muda métodos.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000e2');
do $$
begin
  assert (select count(*) from public.admin_precos()) = 0;
  assert (select count(*) from public.precos_planos) = 0, 'RLS: piloto não lê';
  assert (select count(*) from public.admin_metodos_pais()) = 0;
  assert pg_temp.fails($q$select public.definir_metodos_pais('PT', array['cartao','mbway'], null, 'ifthenpay')$q$);
  assert pg_temp.fails('select * from public.precos_stripe()');
end $$;
reset role;

-- Admin sem 2FA: igual a um piloto.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000e1', 'aal1');
do $$
begin
  assert (select count(*) from public.admin_precos()) = 0;
  assert pg_temp.fails($q$select public.definir_metodos_pais('PT', array['cartao'], null, null)$q$);
end $$;
reset role;

-- Admin com 2FA: vê o histórico e escolhe os métodos de cada país aberto.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000e1');
do $$
begin
  assert (select count(*) from public.admin_precos()) = 3;
  assert (select count(*) from public.precos_planos) = 3;
  -- Sem linha: só cartão.
  assert (select metodos from public.admin_metodos_pais() where pais = 'PT') = array['cartao'];
  perform public.definir_metodos_pais('pt', array['cartao', 'multibanco', 'mbway'], 'ifthenpay', 'eupago');
  assert (select fornecedor_multibanco from public.admin_metodos_pais() where pais = 'PT') = 'ifthenpay';
  assert (select fornecedor_mbway from public.admin_metodos_pais() where pais = 'PT') = 'eupago';
  -- Tirar o MB WAY apaga o fornecedor dele.
  perform public.definir_metodos_pais('PT', array['cartao', 'multibanco'], 'eupago', 'ifthenpay');
  assert (select fornecedor_mbway is null and fornecedor_multibanco = 'eupago' from public.admin_metodos_pais() where pais = 'PT');
  -- Inválidos: sem métodos, método desconhecido, Multibanco sem fornecedor, fornecedor desconhecido, país inexistente.
  assert pg_temp.fails($q$select public.definir_metodos_pais('PT', array[]::text[], null, null)$q$);
  assert pg_temp.fails($q$select public.definir_metodos_pais('PT', array['bitcoin'], null, null)$q$);
  assert pg_temp.fails($q$select public.definir_metodos_pais('PT', array['multibanco'], null, null)$q$);
  assert pg_temp.fails($q$select public.definir_metodos_pais('PT', array['mbway'], null, 'paypal')$q$);
  assert pg_temp.fails($q$select public.definir_metodos_pais('ZZ', array['cartao'], null, null)$q$);
  -- Países fechados não aparecem na lista.
  assert not exists (select 1 from public.admin_metodos_pais() where pais = 'US');
  -- Mesmo o admin não escreve direto nas tabelas.
  assert pg_temp.fails($q$insert into public.precos_planos (plano, periodo, valor_cents, criado_por) values ('pro','anual',100,'00000000-0000-0000-0000-0000000000e1')$q$);
  assert pg_temp.fails($q$delete from public.metodos_pagamento_pais$q$) or (select count(*) from public.metodos_pagamento_pais) = 1;
end $$;
reset role;
rollback;

select 'Preços e métodos de pagamento: todos os testes passaram' as resultado;
