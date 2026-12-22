-- Multibanco e MB WAY por referência (ifthenpay/Eupago): chaves, opções, aplicar e acabar.
\set ON_ERROR_STOP on
create function pg_temp.as_user(u uuid, aal text default 'aal2') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin execute q; return false; exception when others then return true; end $$;
create function pg_temp.criar(u uuid, plano text, periodo text, metodo text) returns text language sql as $$
  select c.estado from public.criar_pagamento_referencia(u, plano, periodo, metodo) c $$;
create function pg_temp.ultimo(u uuid) returns text language sql as $$
  select id from public.pagamentos_referencia where user_id = u order by criado_em desc, (estado = 'criar') desc limit 1 $$;
grant execute on all functions in schema pg_temp to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000570a1'), ('00000000-0000-0000-0000-0000000570b2'),
  ('00000000-0000-0000-0000-0000000570c3'), ('00000000-0000-0000-0000-0000000570d4');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000570a1', 'Admin', 'A', '1990-01-01', 'admin_570'),
  ('00000000-0000-0000-0000-0000000570b2', 'Piloto', 'B', '1990-01-01', 'piloto_570'),
  ('00000000-0000-0000-0000-0000000570c3', 'Cartao', 'C', '1990-01-01', 'cartao_570'),
  ('00000000-0000-0000-0000-0000000570d4', 'Fora', 'D', '1990-01-01', 'fora_570');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000570a1');
update public.countries set estado = 'aberto' where code in ('PT', 'ES');
insert into public.addresses (user_id, pais, rua, numero, localidade, regiao, codigo_postal)
  select id, case when nome = 'Fora' then 'ES' else 'PT' end, 'Rua', '1', 'Lisboa', 'Lisboa', '1000-001' from public.profiles where nome_publico like '%\_570';
insert into public.precos_planos (plano, periodo, valor_cents, criado_por) values
  ('pro', 'mensal', 1499, '00000000-0000-0000-0000-0000000570a1'), ('equipa', 'anual', 37900, '00000000-0000-0000-0000-0000000570a1');

-- Piloto e admin sem 2FA não tocam em nada; ninguém lê as chaves nem confirma pagamentos.
select pg_temp.as_user('00000000-0000-0000-0000-0000000570b2');
do $$ begin
  assert pg_temp.fails($q$select public.definir_chave_pagamento('eupago', 'api', 'teste', 'abcd-1234')$q$);
  assert pg_temp.fails($q$select public.definir_fornecedor_pagamento('eupago', 'real', false, array['mensal'])$q$);
  assert pg_temp.fails($q$select public.chaves_pagamento('eupago', 'teste')$q$);
  assert pg_temp.fails($q$select public.confirmar_pagamento_referencia('LM000000000000')$q$);
  assert pg_temp.fails($q$select * from public.criar_pagamento_referencia('00000000-0000-0000-0000-0000000570b2', 'pro', 'mensal', 'mbway')$q$);
  assert pg_temp.fails('select * from public.pagamentos_referencia');
  assert (select count(*) from public.admin_fornecedores_pagamento()) = 0;
  assert (select count(*) from public.admin_pagamentos_referencia()) = 0;
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000570a1', 'aal1');
do $$ begin
  assert pg_temp.fails($q$select public.definir_chave_pagamento('eupago', 'api', 'teste', 'abcd-1234')$q$);
end $$;
reset role;

-- Super Admin: chaves, ligar e os travões.
select pg_temp.as_user('00000000-0000-0000-0000-0000000570a1');
do $$ begin
  assert pg_temp.fails($q$select public.definir_fornecedor_pagamento('eupago', 'teste', true, array['mensal','anual'])$q$), 'liga sem chave';
  assert pg_temp.fails($q$select public.definir_chave_pagamento('ifthenpay', 'aviso', 'real', 'abcd-1234')$q$), 'a chave do aviso não se escreve';
  assert pg_temp.fails($q$select public.definir_chave_pagamento('eupago', 'api', 'teste', 'com espaço')$q$);
  perform public.definir_chave_pagamento('eupago', 'api', 'teste', 'demo-aaaa-bbbb-cccc');
  perform public.definir_fornecedor_pagamento('eupago', 'teste', true, array['mensal','anual']);
  assert pg_temp.fails($q$select public.definir_fornecedor_pagamento('eupago', 'real', true, array['mensal'])$q$), 'real sem a chave de produção';
  perform public.definir_chave_pagamento('ifthenpay', 'multibanco', 'real', 'AAA-000001');
  perform public.definir_chave_pagamento('ifthenpay', 'backoffice', 'real', '1111-2222-3333-4444');
  assert pg_temp.fails($q$select public.definir_fornecedor_pagamento('ifthenpay', 'real', true, array['mensal'])$q$), 'real sem aviso ativado';
  assert (select chaves from public.admin_fornecedores_pagamento() where fornecedor = 'eupago') = array['api_teste'];
  assert (select chaves from public.admin_fornecedores_pagamento() where fornecedor = 'ifthenpay') = array['backoffice', 'multibanco'];
  perform public.definir_metodos_pais('PT', array['multibanco', 'mbway'], 'eupago', 'eupago');
  assert (select metodos from public.admin_metodos_pais() where pais = 'PT') = array['cartao', 'mbway', 'multibanco'], 'cartão sempre';
  -- A chave nunca vai para a auditoria.
  assert not exists (select 1 from public.admin_auditoria where coalesce(antes, '{}')::text || coalesce(depois, '{}')::text like '%demo-aaaa%');
  -- Em teste, o Super Admin vê os métodos.
  assert (select count(*) from public.minhas_opcoes_referencia()) = 2;
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000570b2');
do $$ begin assert (select count(*) from public.minhas_opcoes_referencia()) = 0, 'em teste o piloto não vê'; end $$;
reset role;

set local role service_role;
do $$ begin
  assert public.chaves_pagamento('eupago', 'teste') = '{"api": "demo-aaaa-bbbb-cccc"}';
  assert public.chaves_pagamento('eupago', 'real') = '{}';
  assert length(public.chave_aviso_ifthenpay()) = 48 and public.chave_aviso_ifthenpay() = public.chave_aviso_ifthenpay();
  assert pg_temp.criar('00000000-0000-0000-0000-0000000570b2', 'pro', 'mensal', 'multibanco') = 'metodo', 'em teste o piloto não compra';
end $$;
reset role;

-- Modo real: chaves próprias.
select pg_temp.as_user('00000000-0000-0000-0000-0000000570a1');
select public.definir_chave_pagamento('eupago', 'api', 'real', 'real-aaaa-bbbb-cccc');
select public.definir_fornecedor_pagamento('eupago', 'real', true, array['mensal','anual']);
reset role;

do $$
declare
  b constant uuid := '00000000-0000-0000-0000-0000000570b2';
  c constant uuid := '00000000-0000-0000-0000-0000000570c3';
  p1 text; p2 text; j jsonb; f1 timestamptz;
begin
  -- País sem o método, preço por definir.
  assert pg_temp.criar('00000000-0000-0000-0000-0000000570d4', 'pro', 'mensal', 'mbway') = 'metodo';
  assert pg_temp.criar(b, 'pro', 'anual', 'mbway') = 'preco';
  -- Pedido: o valor vem do Super Admin.
  assert pg_temp.criar(b, 'pro', 'mensal', 'multibanco') = 'ok';
  p1 := pg_temp.ultimo(b);
  assert (select valor_cents = 1499 and estado = 'criar' and modo = 'real' and length(id) <= 15 from public.pagamentos_referencia where id = p1);
  assert (public.referencia_a_verificar(p1) ->> 'verificar') = 'false', 'sem referência não há o que verificar';
  assert public.referencia_emitida(p1, '12345', '123456789', null, now() + interval '3 days');
  assert not public.referencia_emitida(p1, '12345', '999999999', null, now()), 'a referência não se troca';
  -- Verificar: só o dono (ou o aviso), e no máximo de 10 em 10 s.
  assert public.referencia_a_verificar(p1, c) is null;
  j := public.referencia_a_verificar(p1, b);
  assert (j ->> 'verificar') = 'true' and j ->> 'referencia' = '123456789';
  assert (public.referencia_a_verificar(p1, b) ->> 'espera') = 'true';
  -- Outro pedido substitui o primeiro; o primeiro, se for pago, conta na mesma.
  assert pg_temp.criar(b, 'pro', 'mensal', 'mbway') = 'ok';
  p2 := (select id from public.pagamentos_referencia where user_id = b and estado = 'criar');
  assert (select estado from public.pagamentos_referencia where id = p1) = 'substituido';
  assert public.confirmar_pagamento_referencia(p1) = 'pago';
  assert public.confirmar_pagamento_referencia(p1) = 'repetido';
  assert (select fornecedor = 'eupago' and estado = 'ativa' and plano = 'pro' and cancelar_no_fim and stripe_subscription_id is null
          and renova_em = now() + interval '1 month' from public.subscriptions where user_id = b);
  assert public.tem_plano_pago(b) and (select plano from public.profiles where id = b) = 'pro';
  assert exists (select 1 from public.avisos where user_id = b and tipo = 'plano_pago');
  -- O segundo também foi pago: soma, não se perde.
  perform public.referencia_emitida(p2, null, '2914983', 'abc', now() + interval '5 minutes');
  assert public.confirmar_pagamento_referencia(p2) = 'pago';
  assert (select renova_em from public.subscriptions where user_id = b) = now() + interval '1 month' + interval '1 month';
  -- Longe do fim não se renova; nem se compra outro plano nem o cartão por cima.
  assert pg_temp.criar(b, 'pro', 'mensal', 'mbway') = 'ja_tem';
  assert (select estado from public.pode_comprar(b)) = 'ja_tem';
  -- A 4 dias do fim: avisa uma vez e deixa renovar o mesmo plano (não outro).
  update public.subscriptions set renova_em = now() + interval '4 days' where user_id = b;
  assert public.fechar_planos_referencia() = 0;
  perform public.fechar_planos_referencia();
  assert (select count(*) from public.avisos where user_id = b and tipo = 'plano_acaba') = 1;
  assert pg_temp.criar(b, 'equipa', 'anual', 'multibanco') = 'ja_tem';
  assert pg_temp.criar(b, 'pro', 'mensal', 'multibanco') = 'ok';
  p1 := (select id from public.pagamentos_referencia where user_id = b and estado = 'criar');
  assert public.confirmar_pagamento_referencia(p1) = 'pago';
  assert (select renova_em from public.subscriptions where user_id = b) = now() + interval '4 days' + interval '1 month';
  -- Acabou: o plano acaba.
  update public.subscriptions set renova_em = now() - interval '1 minute' where user_id = b;
  assert public.fechar_planos_referencia() = 1;
  assert not public.tem_plano_pago(b) and (select plano from public.profiles where id = b) = 'gratis';
  assert (select estado from public.pode_comprar(b)) = 'ok', 'depois já pode pagar com cartão';
  -- Do cartão: a linha passa a ser do Stripe e o fecho por referência não lhe toca.
  assert public.aplicar_subscricao_stripe('evt_570a', 'customer.subscription.created', b, 'cus_570b', 'sub_570b', 'ativa', 'pro', 'mensal',
    now() - interval '1 minute', false, now(), null) = 'aplicado';
  assert (select fornecedor from public.subscriptions where user_id = b) = 'stripe';
  assert public.fechar_planos_referencia() = 0 and public.tem_plano_pago(b);

  -- Quem já paga por cartão: o dinheiro da referência não muda nada e fica para ver.
  insert into public.pagamentos_referencia (id, user_id, plano, periodo, valor_cents, metodo, fornecedor, modo, estado, referencia)
    values ('LM0000000000AA', b, 'pro', 'mensal', 1499, 'multibanco', 'eupago', 'real', 'pendente', '1');
  assert public.confirmar_pagamento_referencia('LM0000000000AA') = 'pago_sem_efeito';
  assert (select detalhe ->> 'porque' from public.pagamentos_anomalias where motivo = 'referencia_sem_efeito' and user_id = b) = 'subscricao_stripe';
  assert (select stripe_subscription_id from public.subscriptions where user_id = b) = 'sub_570b';

  -- Equipa: 3 lugares.
  assert pg_temp.criar(c, 'equipa', 'anual', 'multibanco') = 'ok';
  p1 := (select id from public.pagamentos_referencia where user_id = c);
  assert public.confirmar_pagamento_referencia(p1) = 'pago';
  assert (select lugares = 3 and renova_em = now() + interval '1 year' from public.subscriptions where user_id = c) and public.tem_plano_equipa(c);
  -- Um pagamento pago nunca volta atrás.
  assert not public.referencia_sem_pagamento(p1, 'expirado');
  -- Limite do MB WAY: 4 por hora.
  delete from public.subscriptions where user_id = c;
  for i in 1..4 loop assert pg_temp.criar(c, 'pro', 'mensal', 'mbway') = 'ok'; end loop;
  assert pg_temp.fails(format('select pg_temp.criar(%L, ''pro'', ''mensal'', ''mbway'')', c));
  -- Conta apagada com uma referência por pagar: fica registo, sem dono.
  p2 := (select id from public.pagamentos_referencia where user_id = c and estado = 'criar');
  delete from auth.users where id = c;
  assert (select user_id is null from public.pagamentos_referencia where id = p2);
  assert public.confirmar_pagamento_referencia(p2) = 'pago_sem_efeito';
  assert public.confirmar_pagamento_referencia('LM000000000000') = 'nao_existe';
end $$;

-- O piloto só vê os seus.
select pg_temp.as_user('00000000-0000-0000-0000-0000000570d4');
do $$ begin assert (select count(*) from public.meus_pagamentos_referencia()) = 0; end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000570b2');
do $$ begin assert (select count(*) from public.meus_pagamentos_referencia()) = 4; end $$;
reset role;
rollback;
select 'Pagamentos por referência: todos os testes passaram' as resultado;
