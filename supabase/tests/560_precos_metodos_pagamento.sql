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
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000560a1'), ('00000000-0000-0000-0000-0000000560b2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000560a1', 'Admin', 'A', '1990-01-01', 'admin_560'),
  ('00000000-0000-0000-0000-0000000560b2', 'Piloto', 'B', '1990-01-01', 'piloto_560');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000560a1');
update public.countries set estado = 'aberto' where code = 'PT';

-- Só a função (service role) grava preços, e só em nome de um Super Admin.
set local role service_role;
do $$
begin
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000560b2', 'pro', 'mensal', 1499, 'price_A')$q$), 'quem não é admin não grava';
  perform public.registar_preco_plano('00000000-0000-0000-0000-0000000560a1', 'pro', 'mensal', 1399, 'price_A');
  perform public.registar_preco_plano('00000000-0000-0000-0000-0000000560a1', 'pro', 'mensal', 1499, 'price_B');
  perform public.registar_preco_plano('00000000-0000-0000-0000-0000000560a1', 'equipa', 'anual', 37900, 'price_C');
  -- Um ativo por plano/período; o anterior fica desativado (histórico).
  assert (select count(*) from public.precos_planos where plano = 'pro' and periodo = 'mensal') = 2;
  assert (select stripe_preco from public.precos_planos where plano = 'pro' and periodo = 'mensal' and ativo) = 'price_B';
  assert (select desativado_em is not null from public.precos_planos where stripe_preco = 'price_A');
  -- O mesmo preço outra vez: nada muda.
  assert not public.registar_preco_plano('00000000-0000-0000-0000-0000000560a1', 'pro', 'mensal', 1499, 'price_B');
  -- A função vê todos os códigos (para reconhecer quem paga o preço antigo).
  assert (select count(*) from public.precos_stripe()) = 3;
  -- Valores fora dos limites, outros planos e códigos inválidos não entram.
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000560a1', 'max', 'mensal', 3690, 'price_D')$q$);
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000560a1', 'pro', 'anual', 50, 'price_D')$q$);
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000560a1', 'pro', 'anual', 14990, 'nao_e_codigo')$q$);
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000560a1', 'pro', 'anual', 14990, 'price_B')$q$), 'código repetido';
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000560a1', 'pro', 'anual', 14990, null)$q$), 'sem código do Stripe';
  assert (select count(*) from public.precos_planos) = 3, 'uma recusa não deixa nada a meio';
  -- Substituir o preço dos segredos: o antigo entra no histórico, já desativado.
  perform public.registar_preco_plano('00000000-0000-0000-0000-0000000560a1', 'equipa', 'mensal', 3790, 'price_E2', 'price_E1', 3490);
  assert (select not ativo and valor_cents = 3490 and desativado_em is not null from public.precos_planos where stripe_preco = 'price_E1');
  assert (select stripe_preco from public.precos_planos where plano = 'equipa' and periodo = 'mensal' and ativo) = 'price_E2';
  -- Um preço não se muda nem se apaga (nem pela service role).
  assert pg_temp.fails($q$update public.precos_planos set valor_cents = 999 where stripe_preco = 'price_B'$q$);
  assert pg_temp.fails($q$update public.precos_planos set ativo = true, desativado_em = null where stripe_preco = 'price_A'$q$);
  assert pg_temp.fails($q$update public.precos_planos set stripe_preco = 'price_Z' where stripe_preco = 'price_B'$q$);
  assert pg_temp.fails($q$delete from public.precos_planos where stripe_preco = 'price_A'$q$);
  assert pg_temp.fails('truncate public.precos_planos');
  assert pg_temp.fails('truncate public.metodos_pagamento_pais');
end $$;
reset role;

-- Página pública: só os ativos, sem códigos do Stripe.
select pg_temp.as_user(null);
do $$
begin
  assert (select count(*) from public.precos_publicos()) = 3;
  assert (select valor_cents from public.precos_publicos() where plano = 'pro' and periodo = 'mensal') = 1499;
  assert pg_temp.fails('select * from public.precos_planos'), 'anónimo não lê a tabela';
  assert pg_temp.fails('select * from public.precos_stripe()'), 'anónimo não vê os códigos';
  assert pg_temp.fails($q$select public.registar_preco_plano('00000000-0000-0000-0000-0000000560a1', 'pro', 'mensal', 1, 'price_Q')$q$);
end $$;
reset role;

-- Piloto (sem ser admin): não vê o histórico nem muda métodos.
select pg_temp.as_user('00000000-0000-0000-0000-0000000560b2');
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
select pg_temp.as_user('00000000-0000-0000-0000-0000000560a1', 'aal1');
do $$
begin
  assert (select count(*) from public.admin_precos()) = 0;
  assert pg_temp.fails($q$select public.definir_metodos_pais('PT', array['cartao'], null, null)$q$);
end $$;
reset role;

-- Admin com 2FA: vê o histórico e escolhe os métodos de cada país aberto.
select pg_temp.as_user('00000000-0000-0000-0000-0000000560a1');
do $$
begin
  assert (select count(*) from public.admin_precos()) = 5;
  assert (select count(*) from public.precos_planos) = 5;
  -- Auditoria: o valor antes e depois, e quem mudou.
  assert (select count(*) from public.admin_auditoria where area = 'precos') = 4;
  assert exists (select 1 from public.admin_auditoria where area = 'precos' and alvo = 'pro_mensal' and acao = 'mudar'
    and antes ->> 'valor_cents' = '1399' and depois ->> 'valor_cents' = '1499' and feito_por = '00000000-0000-0000-0000-0000000560a1');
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
  -- Repetidos contam uma vez; países fechados não se mudam nem aparecem na lista.
  perform public.definir_metodos_pais('PT', array['cartao', 'cartao'], null, null);
  assert (select metodos from public.admin_metodos_pais() where pais = 'PT') = array['cartao'];
  assert (select count(*) from public.admin_auditoria where area = 'metodos_pagamento' and alvo = 'PT') = 3;
  assert pg_temp.fails($q$select public.definir_metodos_pais((select code from public.countries where estado <> 'aberto' limit 1), array['cartao'], null, null)$q$);
  assert not exists (select 1 from public.admin_metodos_pais() m join public.countries c on c.code = m.pais where c.estado <> 'aberto');
  -- Mesmo o admin não escreve direto nas tabelas.
  assert pg_temp.fails($q$insert into public.precos_planos (plano, periodo, valor_cents, criado_por) values ('pro','anual',100,'00000000-0000-0000-0000-0000000560a1')$q$);
  assert pg_temp.fails('delete from public.metodos_pagamento_pais');
end $$;
reset role;
rollback;

select 'Preços e métodos de pagamento: todos os testes passaram' as resultado;
