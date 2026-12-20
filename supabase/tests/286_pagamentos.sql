-- Pagamentos: só o servidor escreve; evento repetido não muda nada; leitura antiga não
-- sobrepõe; duas subscrições e cliente de outra conta ficam como anomalia; o piloto só lê a sua.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.sqlstate(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000286a1'), ('00000000-0000-0000-0000-0000000286a2'),
  ('00000000-0000-0000-0000-0000000286a3');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000286a1', 'A', 'A', '1990-01-01', 'pag_a'),
  ('00000000-0000-0000-0000-0000000286a2', 'B', 'B', '1990-01-01', 'pag_b'),
  ('00000000-0000-0000-0000-0000000286a3', 'C', 'C', '1990-01-01', 'pag_c');
update public.countries set estado = 'aberto' where code = 'PT';
update public.countries set estado = 'fechado' where code = 'ES';
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais) values
  ('00000000-0000-0000-0000-0000000286a1', 'Rua', '1', '1000-001', 'Lisboa', 'Lisboa', 'PT');

-- O piloto não chega a nada disto.
select pg_temp.as_user('00000000-0000-0000-0000-0000000286a1');
do $$ begin
  assert pg_temp.sqlstate($q$select public.aplicar_subscricao_stripe('evt_1', 't', '00000000-0000-0000-0000-0000000286a1', 'cus_a', 'sub_a', 'ativa', 'pro', 'mensal', now(), false, now())$q$) = '42501', 'piloto aplica';
  assert pg_temp.sqlstate($q$select public.pode_comprar('00000000-0000-0000-0000-0000000286a1')$q$) = '42501', 'pode_comprar';
  assert pg_temp.sqlstate($q$select * from public.stripe_eventos$q$) = '42501', 'eventos';
  assert pg_temp.sqlstate($q$select * from public.pagamentos_anomalias$q$) = '42501', 'anomalias';
  assert pg_temp.sqlstate($q$select * from public.stripe_clientes$q$) = '42501', 'clientes';
  assert pg_temp.sqlstate($q$insert into public.subscriptions (user_id, fornecedor, estado, plano) values ('00000000-0000-0000-0000-0000000286a1', 'stripe', 'ativa', 'pro')$q$) = '42501', 'piloto escreve subscrição';
  assert pg_temp.sqlstate($q$update public.profiles set plano = 'pro'$q$) = '42501', 'piloto muda plano';
end $$;
reset role;

set local role service_role;
do $$
declare r text;
begin
  -- Quem pode comprar.
  assert (select estado from public.pode_comprar('00000000-0000-0000-0000-0000000286a1')) = 'ok', 'A pode';
  assert (select estado from public.pode_comprar('00000000-0000-0000-0000-0000000286a2')) = 'pais', 'B sem morada';
  assert (select estado from public.pode_comprar('00000000-0000-0000-0000-0000000286ff')) = 'sem_perfil', 'sem perfil';
  assert public.pais_vendavel('pt') and not public.pais_vendavel('ES') and not public.pais_vendavel('US'), 'países';

  -- Cliente ligado uma vez.
  assert public.ligar_cliente_stripe('00000000-0000-0000-0000-0000000286a1', 'cus_a') = 'cus_a', 'liga';
  assert public.ligar_cliente_stripe('00000000-0000-0000-0000-0000000286a1', 'cus_outro') = 'cus_a', 'mantém o primeiro';

  -- Aplica, repete e leitura antiga.
  r := public.aplicar_subscricao_stripe('evt_1', 'customer.subscription.created', '00000000-0000-0000-0000-0000000286a1', 'cus_a', 'sub_a', 'ativa', 'pro', 'mensal', now() + interval '30 days', false, now());
  assert r = 'aplicado', r;
  assert (select plano from public.profiles where id = '00000000-0000-0000-0000-0000000286a1') = 'pro', 'perfil pro';
  assert (select estado from public.pode_comprar('00000000-0000-0000-0000-0000000286a1')) = 'ja_tem', 'já tem';
  assert public.aplicar_subscricao_stripe('evt_1', 'customer.subscription.created', '00000000-0000-0000-0000-0000000286a1', 'cus_a', 'sub_a', 'cancelada', 'pro', 'mensal', now(), false, now() + interval '1 minute') = 'repetido', 'repetido';
  assert (select estado from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000286a1') = 'ativa', 'repetido não muda';
  assert public.aplicar_subscricao_stripe('evt_2', 'customer.subscription.updated', '00000000-0000-0000-0000-0000000286a1', 'cus_a', 'sub_a', 'pagamento_falhou', 'pro', 'mensal', now(), false, now() - interval '1 hour') = 'antigo', 'leitura antiga';
  assert (select estado from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000286a1') = 'ativa', 'antiga não muda';

  -- Pagamento falhado: deixa de ser pago (perfil volta a grátis).
  assert public.aplicar_subscricao_stripe('evt_3', 'customer.subscription.updated', '00000000-0000-0000-0000-0000000286a1', 'cus_a', 'sub_a', 'pagamento_falhou', 'pro', 'mensal', now(), false, now() + interval '1 minute') = 'aplicado', 'falhou';
  assert (select plano from public.profiles where id = '00000000-0000-0000-0000-0000000286a1') = 'gratis', 'perfil grátis';
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000286a1'), 'sem plano pago';

  -- Outra subscrição da mesma conta enquanto há uma em curso: anomalia, nada muda.
  assert public.aplicar_subscricao_stripe('evt_4', 'customer.subscription.created', '00000000-0000-0000-0000-0000000286a1', 'cus_a', 'sub_b', 'ativa', 'equipa', 'anual', now(), false, now() + interval '2 minutes') = 'anomalia', 'duas';
  assert (select stripe_subscription_id from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000286a1') = 'sub_a', 'a primeira fica';
  assert (select count(*) from public.pagamentos_anomalias where motivo = 'duas_subscricoes') = 1, 'anomalia registada';
  -- Uma subscrição antiga a acabar não mexe na em vigor.
  assert public.aplicar_subscricao_stripe('evt_5', 'customer.subscription.deleted', '00000000-0000-0000-0000-0000000286a1', 'cus_a', 'sub_b', 'cancelada', 'equipa', 'anual', now(), false, now() + interval '3 minutes') = 'antigo', 'antiga a acabar';

  -- Cliente de outra conta: anomalia.
  assert public.aplicar_subscricao_stripe('evt_6', 'customer.subscription.created', '00000000-0000-0000-0000-0000000286a2', 'cus_a', 'sub_c', 'ativa', 'pro', 'mensal', now(), false, now()) = 'anomalia', 'cliente de outra conta';
  assert not exists (select 1 from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000286a2'), 'B sem subscrição';
  -- Sem conta: anomalia.
  assert public.aplicar_subscricao_stripe('evt_7', 't', null, 'cus_z', 'sub_z', 'ativa', 'pro', 'mensal', now(), false, now()) = 'anomalia', 'sem conta';
  -- Valores inválidos.
  assert pg_temp.sqlstate($q$select public.aplicar_subscricao_stripe('evt_8', 't', '00000000-0000-0000-0000-0000000286a3', 'cus_c', 'sub_d', 'outra', 'pro', 'mensal', now(), false, now())$q$) = '22023', 'estado inválido';
  assert pg_temp.sqlstate($q$select public.aplicar_subscricao_stripe('nao_evt', 't', '00000000-0000-0000-0000-0000000286a3', 'cus_c', 'sub_d', 'ativa', 'pro', 'mensal', now(), false, now())$q$) = '23514', 'id de evento inválido';

  -- Cancelamento no fim do período e eventos sem efeito.
  assert public.aplicar_subscricao_stripe('evt_9', 'customer.subscription.updated', '00000000-0000-0000-0000-0000000286a1', 'cus_a', 'sub_a', 'ativa', 'pro', 'anual', now(), true, now() + interval '5 minutes') = 'aplicado', 'cancelar no fim';
  assert (select cancelar_no_fim and periodo = 'anual' from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000286a1'), 'campos';
  perform public.registar_anomalia_pagamento('evt_11', null, 'pais_nao_vendavel', '{}');
  perform public.registar_anomalia_pagamento('evt_11', null, 'pais_nao_vendavel', '{}');
  assert (select count(*) from public.pagamentos_anomalias where evento_id = 'evt_11') = 1, 'anomalia repetida conta uma vez';
  -- Preço que já não reconhecemos: descer aplica (mantém o plano); subir sem plano é inválido.
  assert public.aplicar_subscricao_stripe('evt_12', 'customer.subscription.updated', '00000000-0000-0000-0000-0000000286a1', 'cus_a', 'sub_a', 'cancelada', null, null, now(), false, now() + interval '6 minutes') = 'aplicado', 'descer sem preço';
  assert (select estado = 'cancelada' and plano = 'pro' and periodo = 'anual' from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000286a1'), 'mantém plano e período';
  assert (select plano from public.profiles where id = '00000000-0000-0000-0000-0000000286a1') = 'gratis', 'perfil grátis';
  assert pg_temp.sqlstate($q$select public.aplicar_subscricao_stripe('evt_13', 't', '00000000-0000-0000-0000-0000000286a1', 'cus_a', 'sub_a', 'ativa', null, null, now(), false, now())$q$) = '22023', 'subir sem plano';
  assert public.aplicar_subscricao_stripe('evt_14', 't', '00000000-0000-0000-0000-0000000286a3', 'cus_c', 'sub_e', 'cancelada', null, null, now(), false, now()) = 'antigo', 'descer sem nada para descer';
  -- Conta com um cliente e subscrição de outro cliente novo: anomalia.
  assert public.aplicar_subscricao_stripe('evt_15', 't', '00000000-0000-0000-0000-0000000286a1', 'cus_novo', 'sub_a', 'ativa', 'pro', 'mensal', now(), false, now() + interval '7 minutes') = 'anomalia', 'cliente diferente';
  assert (select count(*) from public.pagamentos_anomalias where motivo = 'cliente_diferente') = 1, 'anomalia cliente diferente';
  assert public.registar_evento_stripe('evt_10', 'invoice.paid', 'ignorado'), 'novo';
  assert not public.registar_evento_stripe('evt_10', 'invoice.paid', 'ignorado'), 'repetido';
end $$;
reset role;

-- Anomalias: só o Super Admin (com 2FA) as vê e resolve.
select pg_temp.as_user('00000000-0000-0000-0000-0000000286a1');
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.anomalias_pagamento()$q$) = '42501', 'piloto vê anomalias';
  assert pg_temp.sqlstate($q$select public.resolver_anomalia_pagamento(1)$q$) = '42501', 'piloto resolve';
end $$;
reset role;
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000286a3');
select set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000286a3', true);
select set_config('request.jwt.claims', json_build_object('sub', '00000000-0000-0000-0000-0000000286a3', 'aal', 'aal2')::text, true);
set local role authenticated;
do $$
declare n int; i bigint;
begin
  select count(*), min(id) into n, i from public.anomalias_pagamento();
  assert n >= 3, 'admin vê anomalias abertas';
  assert public.resolver_anomalia_pagamento(i), 'resolve';
  assert not public.resolver_anomalia_pagamento(i), 'já resolvida';
  assert (select count(*) from public.anomalias_pagamento()) = n - 1, 'menos uma aberta';
  assert (select count(*) from public.anomalias_pagamento(true)) = n, 'todas';
end $$;
reset role;
-- O piloto lê só a sua subscrição.
select pg_temp.as_user('00000000-0000-0000-0000-0000000286a2');
do $$ begin
  assert (select count(*) from public.subscriptions) = 0, 'B não vê a de A';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000286a1');
do $$ begin
  assert (select count(*) from public.subscriptions) = 1, 'A vê a sua';
end $$;
reset role;
rollback;
