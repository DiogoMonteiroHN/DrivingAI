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
  select c.estado from public.criar_pagamento_referencia(u, plano, periodo, metodo, case metodo when 'mbway' then md5(u::text) || md5(u::text) end) c $$;
create function pg_temp.fim(t timestamptz, i interval) returns timestamptz language sql as $$
  select (date_trunc('day', t at time zone 'Europe/Lisbon' + i) + interval '1 day' - interval '1 second') at time zone 'Europe/Lisbon' $$;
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
  assert pg_temp.fails($q$select * from public.criar_pagamento_referencia('00000000-0000-0000-0000-0000000570b2', 'pro', 'mensal', 'multibanco')$q$);
  assert pg_temp.fails($q$select public.terminar_plano_referencia('LM000000000000')$q$);
  assert pg_temp.fails('select * from public.pagamentos_referencia') and pg_temp.fails('select public.rever_referencias()');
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
do $$ begin assert pg_temp.fails($q$select public.definir_fornecedor_pagamento('eupago', 'real', true, array['mensal'])$q$), 'real sem a ronda'; end $$;
reset role;
select public.guardar_endereco_referencias('https://x.supabase.co/functions/v1/pagamentos-referencia');
-- Com o endereço mas sem a ronda a correr, também não. Um pg_net a fingir: a ronda marca a passagem
-- e só chama a função quando há pedidos na hora.
select pg_temp.as_user('00000000-0000-0000-0000-0000000570a1');
do $$ begin assert pg_temp.fails($q$select public.definir_fornecedor_pagamento('eupago', 'real', true, array['mensal'])$q$), 'real sem a ronda a correr'; end $$;
reset role;
create schema if not exists net;
create temp table chamadas (url text);
create function net.http_post(url text, body jsonb, timeout_milliseconds integer) returns bigint language sql as $$
  insert into pg_temp.chamadas values (url); select 1::bigint $$;
do $$ begin
  assert not public.rever_referencias();
  assert (select passou_em = now() from public.referencias_ronda) and not exists (select 1 from chamadas);
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000570a1');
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
  assert public.referencia_emitida(p1, '12345', '123456789', null, now() + interval '3 days');
  assert not public.referencia_emitida(p1, '12345', '999999999', null, now()), 'a referência não se troca';
  -- Verificar: só o dono (ou o aviso), e no máximo de 10 em 10 s.
  assert public.referencia_a_verificar(p1, c) is null;
  j := public.referencia_a_verificar(p1, b);
  assert (j ->> 'verificar') = 'true' and j ->> 'referencia' = '123456789';
  assert (public.referencia_a_verificar(p1, b) ->> 'espera') = 'true';
  -- Trocar a chave com um pedido por pagar: só com a confirmação.
  assert exists (select 1 from public.pagamentos_referencia where id = p1 and estado = 'pendente');
  -- Outro pedido substitui o primeiro; o primeiro, se for pago, conta na mesma.
  assert pg_temp.criar(b, 'pro', 'mensal', 'mbway') = 'ok';
  p2 := (select id from public.pagamentos_referencia where user_id = b and estado = 'criar');
  assert (select estado from public.pagamentos_referencia where id = p1) = 'substituido';
  assert public.confirmar_pagamento_referencia(p1) = 'pago';
  assert public.confirmar_pagamento_referencia(p1) = 'repetido';
  assert (select fornecedor = 'eupago' and estado = 'ativa' and plano = 'pro' and cancelar_no_fim and stripe_subscription_id is null
          and renova_em = pg_temp.fim(now(), '1 month') from public.subscriptions where user_id = b);
  assert public.tem_plano_pago(b) and (select plano from public.profiles where id = b) = 'pro';
  assert exists (select 1 from public.avisos where user_id = b and tipo = 'plano_pago');
  -- O segundo também foi pago: soma, não se perde.
  perform public.referencia_emitida(p2, null, '2914983', 'abc', now() + interval '5 minutes');
  assert public.confirmar_pagamento_referencia(p2) = 'pago';
  assert (select renova_em from public.subscriptions where user_id = b) = pg_temp.fim(pg_temp.fim(now(), '1 month'), '1 month');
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
  assert (select renova_em from public.subscriptions where user_id = b) = pg_temp.fim(now() + interval '4 days', '1 month');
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
  assert (select lugares = 3 and renova_em = pg_temp.fim(now(), '1 year') from public.subscriptions where user_id = c) and public.tem_plano_equipa(c);
  -- Um pagamento pago nunca volta atrás.
  assert not public.referencia_sem_pagamento(p1, 'expirado');
  -- Reembolso: uma anomalia por pedido, o plano não muda sozinho.
  assert public.reembolso_referencia(p1) and not public.reembolso_referencia(p1);
  assert public.tem_plano_equipa(c);
  -- Limite do MB WAY: 4 por hora.
  delete from public.subscriptions where user_id = c;
  for i in 1..4 loop assert pg_temp.criar(c, 'pro', 'mensal', 'mbway') = 'ok'; end loop;
  assert pg_temp.fails(format('select pg_temp.criar(%L, ''pro'', ''mensal'', ''mbway'')', c));
  -- Limite por telemóvel, mesmo de outra conta: 6 por dia.
  for i in 1..2 loop perform public.subir_contador('mbway:num:' || md5(c::text) || md5(c::text), date_trunc('day', now()), 1, 6); end loop;
  delete from public.subscriptions where user_id = b;
  assert pg_temp.fails(format('select * from public.criar_pagamento_referencia(%L, ''pro'', ''mensal'', ''mbway'', %L)', b, md5(c::text) || md5(c::text)));
  assert pg_temp.fails(format('select * from public.criar_pagamento_referencia(%L, ''pro'', ''mensal'', ''mbway'')', b)), 'MB WAY sem o HMAC do número';
  -- Conta apagada com uma referência por pagar: fica registo, sem dono.
  p2 := (select id from public.pagamentos_referencia where user_id = c and estado = 'criar' limit 1);
  delete from auth.users where id = c;
  assert (select user_id is null from public.pagamentos_referencia where id = p2);
  assert public.confirmar_pagamento_referencia(p2) = 'pago_sem_efeito';
  assert public.confirmar_pagamento_referencia('LM000000000000') = 'nao_existe';
end $$;

-- Prazos: nunca 'expirado' sem o fornecedor ter respondido depois do prazo.
do $$
declare b constant uuid := '00000000-0000-0000-0000-0000000570b2'; est text;
begin
  insert into public.pagamentos_referencia (id, user_id, plano, periodo, valor_cents, metodo, fornecedor, modo, estado, referencia, criado_em, expira_em, verificado_em, consultado_em) values
    ('LM0000000000B1', b, 'pro', 'mensal', 1499, 'multibanco', 'eupago', 'real', 'pendente', '11', now() - interval '5 days', now() - interval '2 days', now() - interval '1 hour', now() - interval '3 days'),
    ('LM0000000000B2', b, 'pro', 'mensal', 1499, 'multibanco', 'eupago', 'real', 'pendente', '12', now() - interval '5 days', now() - interval '2 days', now(), now()),
    ('LM0000000000B3', b, 'pro', 'mensal', 1499, 'multibanco', 'eupago', 'real', 'substituido', '13', now() - interval '15 days', now() - interval '11 days', now(), null),
    ('LM0000000000B4', b, 'pro', 'mensal', 1499, 'mbway', 'eupago', 'real', 'criar', null, now() - interval '2 hours', null, null, null),
    ('LM0000000000B5', b, 'pro', 'mensal', 1499, 'multibanco', 'eupago', 'real', 'criar', null, now() - interval '2 hours', null, null, null),
    ('LM0000000000B7', b, 'pro', 'mensal', 1499, 'mbway', 'eupago', 'real', 'incerto', null, now() - interval '4 days', null, null, null),
    ('LM0000000000B6', b, 'pro', 'mensal', 1499, 'mbway', 'eupago', 'real', 'pendente', '16', now() - interval '3 minutes', now() + interval '2 minutes', null, null);
  assert (select array_agg(x order by x) from public.referencias_a_rever() x) = array['LM0000000000B1', 'LM0000000000B6'];
  perform public.fechar_planos_referencia();
  select string_agg(estado, ',' order by id) into est from public.pagamentos_referencia where id like 'LM0000000000B%';
  assert est = 'pendente,expirado,expirado,incerto,erro,pendente,expirado', est;
  assert (select count(*) from public.pagamentos_anomalias where motivo = 'referencia_por_verificar' and detalhe ->> 'pedido' = 'LM0000000000B3') = 1;
  assert (select count(*) from public.pagamentos_anomalias where motivo = 'referencia_por_verificar' and detalhe ->> 'pedido' = 'LM0000000000B7') = 1;
  -- Um incerto ainda se confirma (o aviso traz a referência).
  assert (public.referencia_a_verificar('LM0000000000B4') ->> 'verificar') = 'true';
  assert public.referencia_emitida('LM0000000000B4', null, '14', null, now());
  assert public.confirmar_pagamento_referencia('LM0000000000B4') = 'pago';
  assert public.confirmar_pagamento_referencia('LM0000000000B1') = 'pago';
  assert public.rever_referencias();
  assert (select url from chamadas) = 'https://x.supabase.co/functions/v1/pagamentos-referencia/ronda';
end $$;
-- Trocar a chave com pedidos por fechar pede confirmação; terminar um plano por referência.
select pg_temp.as_user('00000000-0000-0000-0000-0000000570a1');
do $$ begin
  assert pg_temp.fails($q$select public.definir_chave_pagamento('eupago', 'api', 'real', 'nova-aaaa-bbbb')$q$);
  perform public.definir_chave_pagamento('eupago', 'api', 'real', 'nova-aaaa-bbbb', true);
  assert not (select ligado from public.admin_fornecedores_pagamento() where fornecedor = 'eupago'), 'trocar a chave desliga';
  assert public.terminar_plano_referencia('LM0000000000AA') = 'nao_existe';
  -- B1 renovou B4: terminar a renovação deixa os dias já pagos; só depois se termina o primeiro.
  assert public.terminar_plano_referencia('LM0000000000B4') = 'sem_efeito';
  assert public.terminar_plano_referencia('LM0000000000B1') = 'ok';
  assert (select fim from public.admin_pagamentos_referencia() where id = 'LM0000000000B4') > now() + interval '27 days';
  assert public.terminar_plano_referencia('LM0000000000B1') = 'sem_efeito';
  assert public.terminar_plano_referencia('LM0000000000B4') = 'ok';
  assert public.terminar_plano_referencia('LM0000000000B4') = 'sem_efeito';
end $$;
reset role;
do $$ begin assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000570b2'); end $$;

-- O piloto só vê os seus.
select pg_temp.as_user('00000000-0000-0000-0000-0000000570d4');
do $$ begin assert (select count(*) from public.meus_pagamentos_referencia()) = 0; end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000570b2');
do $$ begin assert (select count(*) from public.meus_pagamentos_referencia()) = 10; end $$;
reset role;
rollback;
select 'Pagamentos por referência: todos os testes passaram' as resultado;
