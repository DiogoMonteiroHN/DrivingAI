-- 4.4 Lugares extra no Plano Equipa: só o webhook (service_role) muda os lugares; reduzir
-- nunca abaixo dos membros atuais; durante a redução ninguém entra acima do pedido; se a
-- equipa ficar com mais membros do que lugares, só os primeiros têm lugar pago.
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
  ('00000000-0000-0000-0000-0000000460a1'), ('00000000-0000-0000-0000-0000000460a2'),
  ('00000000-0000-0000-0000-0000000460a3'), ('00000000-0000-0000-0000-0000000460a4'),
  ('00000000-0000-0000-0000-0000000460a5'), ('00000000-0000-0000-0000-0000000460a6');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000460a1', 'D', 'D', '1990-01-01', 'lx_dono'),
  ('00000000-0000-0000-0000-0000000460a2', 'B', 'B', '1990-01-01', 'lx_b'),
  ('00000000-0000-0000-0000-0000000460a3', 'C', 'C', '1990-01-01', 'lx_c'),
  ('00000000-0000-0000-0000-0000000460a4', 'E', 'E', '1990-01-01', 'lx_e'),
  ('00000000-0000-0000-0000-0000000460a5', 'F', 'F', '1990-01-01', 'lx_f'),
  ('00000000-0000-0000-0000-0000000460a6', 'P', 'P', '1990-01-01', 'lx_pro');

-- Nem o piloto nem anon chegam às funções novas.
select pg_temp.as_user('00000000-0000-0000-0000-0000000460a1');
do $$ begin
  assert pg_temp.sqlstate($q$select public.aplicar_subscricao_stripe('evt_lx0', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx', 'ativa', 'equipa', 'mensal', now(), false, now(), 20)$q$) = '42501', 'piloto aplica lugares';
  assert pg_temp.sqlstate($q$select * from public.pedir_lugares_equipa('00000000-0000-0000-0000-0000000460a1', 5)$q$) = '42501', 'piloto pede lugares';
  assert pg_temp.sqlstate($q$select public.cancelar_pedido_lugares('00000000-0000-0000-0000-0000000460a1')$q$) = '42501', 'piloto cancela pedido';
  assert pg_temp.sqlstate($q$update public.subscriptions set lugares = 20$q$) = '42501', 'piloto muda lugares da subscrição';
  assert pg_temp.sqlstate($q$update public.teams set lugares = 20$q$) = '42501', 'piloto muda lugares da equipa';
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.pedir_lugares_equipa('00000000-0000-0000-0000-0000000460a1', 5)$q$) = '42501', 'anon pede lugares';
end $$;
reset role;

-- O webhook compra o Equipa com 5 lugares (2 extra) antes de haver equipa.
set local role service_role;
do $$ begin
  assert pg_temp.sqlstate($q$select public.aplicar_subscricao_stripe('evt_lx1', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx', 'ativa', 'equipa', 'mensal', now(), false, now(), null)$q$) = '22023', 'Equipa sem lugares';
  assert pg_temp.sqlstate($q$select public.aplicar_subscricao_stripe('evt_lx1', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx', 'ativa', 'equipa', 'mensal', now(), false, now(), 21)$q$) = '22023', 'acima do máximo';
  assert pg_temp.sqlstate($q$select public.aplicar_subscricao_stripe('evt_lx1', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx', 'ativa', 'equipa', 'mensal', now(), false, now(), 2)$q$) = '22023', 'abaixo dos incluídos';
  assert pg_temp.sqlstate($q$select public.aplicar_subscricao_stripe('evt_lx1', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx', 'ativa', 'pro', 'mensal', now(), false, now(), 5)$q$) = '22023', 'Pro com lugares';
  assert not exists (select 1 from public.stripe_eventos where id = 'evt_lx1'), 'recusado não regista o evento';
  assert public.aplicar_subscricao_stripe('evt_lx1', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx',
    'ativa', 'equipa', 'mensal', now() + interval '30 days', false, now() - interval '1 hour', 5) = 'aplicado', 'aplica';
  assert (select lugares from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000460a1') = 5, 'subscrição com 5';
end $$;
reset role;

-- A equipa nasce com os lugares já pagos.
create temp table lx_cod (n int, codigo text);
grant all on lx_cod to public;
select pg_temp.as_user('00000000-0000-0000-0000-0000000460a1');
do $$ begin
  perform public.criar_equipa('Os Extra');
  assert (select (public.minha_equipa()->>'lugares')::int) = 5, 'nasce com 5';
  insert into lx_cod select g, public.criar_convite_equipa() from generate_series(1, 5) g;
end $$;
reset role;
-- Entram B e C (3 membros com o dono).
select pg_temp.as_user('00000000-0000-0000-0000-0000000460a2');
select public.entrar_equipa((select codigo from lx_cod where n = 1));
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000460a3');
select public.entrar_equipa((select codigo from lx_cod where n = 2));
reset role;

set local role service_role;
do $$
declare r record;
begin
  -- Reduzir abaixo dos membros atuais: recusado, nada muda.
  select * into r from public.pedir_lugares_equipa('00000000-0000-0000-0000-0000000460a1', 3);
  assert r.estado = 'ok' and r.subscricao = 'sub_lx' and r.periodo = 'mensal' and r.membros = 3, 'para 3 com 3 membros passa';
  perform public.cancelar_pedido_lugares('00000000-0000-0000-0000-0000000460a1');
  assert (select entrada_limite from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a1') is null, 'cancelar limpa';
  assert pg_temp.sqlstate($q$select * from public.pedir_lugares_equipa('00000000-0000-0000-0000-0000000460a1', 21)$q$) = '22023', 'pedido acima do máximo';
  assert (select estado from public.pedir_lugares_equipa('00000000-0000-0000-0000-0000000460a6', 5)) = 'sem_plano', 'sem Equipa';
  -- Aumentar não tranca as entradas.
  select * into r from public.pedir_lugares_equipa('00000000-0000-0000-0000-0000000460a1', 8);
  assert r.estado = 'ok', 'aumentar';
  assert (select entrada_limite from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a1') is null, 'aumentar sem trinco';
  -- Um pedido de cada vez: o segundo, com o primeiro a caminho do Stripe, é recusado.
  assert (select estado from public.pedir_lugares_equipa('00000000-0000-0000-0000-0000000460a1', 9)) = 'em_curso', 'dois ao mesmo tempo';
  -- Um pedido esquecido (a função morreu a meio) deixa de contar ao fim de 2 minutos.
  update public.lugares_pedidos set ate = now() - interval '1 second' where user_id = '00000000-0000-0000-0000-0000000460a1';
  assert (select estado from public.pedir_lugares_equipa('00000000-0000-0000-0000-0000000460a1', 9)) = 'ok', 'pedido esquecido expira';
  perform public.fim_pedido_lugares('00000000-0000-0000-0000-0000000460a1');
  -- Reduzir para 4: ninguém entra acima de 4 enquanto o Stripe não responde.
  select * into r from public.pedir_lugares_equipa('00000000-0000-0000-0000-0000000460a1', 4);
  assert r.estado = 'ok', 'reduzir para 4';
  assert (select entrada_limite = 4 and entrada_limite_ate > now() from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a1'), 'trinco 4';
  assert (select lugares from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a1') = 5, 'pedir não muda os lugares';
  -- Fim do pedido: larga o pedido, o limite de entrada fica.
  perform public.fim_pedido_lugares('00000000-0000-0000-0000-0000000460a1');
  assert not exists (select 1 from public.lugares_pedidos where user_id = '00000000-0000-0000-0000-0000000460a1'), 'pedido largado';
  assert (select entrada_limite from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a1') = 4, 'limite fica';
  -- Um webhook com uma leitura de antes da redução (5) não tira o limite de entrada.
  assert public.aplicar_subscricao_stripe('evt_lx1b', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx',
    'ativa', 'equipa', 'mensal', now() + interval '30 days', false, now() - interval '50 minutes', 5) = 'aplicado', 'leitura antiga a 5';
  assert (select entrada_limite from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a1') = 4, 'limite fica com 5 aplicado';
end $$;
reset role;
-- E entra (4 de 4); F já não (cheia pelo pedido, apesar de lugares = 5).
select pg_temp.as_user('00000000-0000-0000-0000-0000000460a4');
select public.entrar_equipa((select codigo from lx_cod where n = 3));
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000460a5');
do $$ begin
  assert pg_temp.sqlstate($q$select public.entrar_equipa((select codigo from lx_cod where n = 4))$q$) = 'P0001', 'cheia durante a redução';
end $$;
reset role;

set local role service_role;
do $$
declare r record;
begin
  -- Agora com 4 membros, pedir 3 é recusado (e não fica pedido a ocupar).
  select * into r from public.pedir_lugares_equipa('00000000-0000-0000-0000-0000000460a1', 3);
  assert r.estado = 'membros' and r.membros = 4 and r.subscricao is null, 'abaixo dos membros';
  assert not exists (select 1 from public.lugares_pedidos where user_id = '00000000-0000-0000-0000-0000000460a1'), 'recusado larga o pedido';
  -- Um trinco que passou da hora já não conta.
  update public.teams set entrada_limite = 4, entrada_limite_ate = now() - interval '1 minute'
    where owner_id = '00000000-0000-0000-0000-0000000460a1';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000460a5');
select public.entrar_equipa((select codigo from lx_cod where n = 4));
reset role;

-- O webhook aplica 4 lugares (mudança feita no Stripe com 5 membros): aplica, limpa o trinco,
-- e o último a entrar fica sem lugar pago (não fica "pendurado": a regra de sempre).
set local role service_role;
do $$ begin
  update public.teams set entrada_limite = 4, entrada_limite_ate = now() + interval '1 hour'
    where owner_id = '00000000-0000-0000-0000-0000000460a1';
  assert public.aplicar_subscricao_stripe('evt_lx2', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx',
    'ativa', 'equipa', 'mensal', now() + interval '30 days', false, now() - interval '30 minutes', 4) = 'aplicado', 'reduz';
  assert (select lugares = 4 and entrada_limite is null and entrada_limite_ate is null from public.teams
    where owner_id = '00000000-0000-0000-0000-0000000460a1'), 'equipa com 4, sem trinco';
  assert (select lugares from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000460a1') = 4, 'subscrição com 4';
  assert public.tem_lugar_pago_equipa('00000000-0000-0000-0000-0000000460a4'), 'E (4.º) tem lugar';
  assert not public.tem_lugar_pago_equipa('00000000-0000-0000-0000-0000000460a5'), 'F (5.º) sem lugar pago';
  assert public.tem_plano_pago('00000000-0000-0000-0000-0000000460a4') and not public.tem_plano_pago('00000000-0000-0000-0000-0000000460a5'), 'funções pagas só aos 4 primeiros';

  -- Repetido e leitura antiga não mudam os lugares.
  assert public.aplicar_subscricao_stripe('evt_lx2', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx',
    'ativa', 'equipa', 'mensal', now(), false, now(), 9) = 'repetido', 'repetido';
  assert public.aplicar_subscricao_stripe('evt_lx3', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx',
    'ativa', 'equipa', 'mensal', now(), false, now() - interval '2 hours', 9) = 'antigo', 'antigo';
  assert (select lugares from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a1') = 4, 'continua 4';

  -- Descer sem plano conhecido (preço estranho): mantém os lugares.
  assert public.aplicar_subscricao_stripe('evt_lx4', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx',
    'pagamento_falhou', null, null, now(), false, now() - interval '20 minutes', null) = 'aplicado', 'desce';
  assert (select lugares from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000460a1') = 4, 'mantém na subscrição';
  assert (select lugares from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a1') = 4, 'mantém na equipa';
  -- Com o pagamento em falta não se mudam lugares.
  assert (select estado from public.pedir_lugares_equipa('00000000-0000-0000-0000-0000000460a1', 6)) = 'pagamento', 'pagamento em falta';

  -- Volta a ativa com 6: aplica.
  assert public.aplicar_subscricao_stripe('evt_lx5', 't', '00000000-0000-0000-0000-0000000460a1', 'cus_lx', 'sub_lx',
    'ativa', 'equipa', 'mensal', now(), false, now() - interval '10 minutes', 6) = 'aplicado', 'sobe';
  assert (select lugares from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a1') = 6, 'equipa com 6';
  assert public.tem_lugar_pago_equipa('00000000-0000-0000-0000-0000000460a5'), 'F volta a ter lugar';

  -- O Pro: sem lugares, e a versão antiga (11 argumentos, da função já publicada) continua.
  assert public.aplicar_subscricao_stripe('evt_lx6', 't', '00000000-0000-0000-0000-0000000460a6', 'cus_lxp', 'sub_lxp',
    'ativa', 'pro', 'anual', now(), false, now(), null) = 'aplicado', 'pro';
  assert (select lugares from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000460a6') is null, 'Pro sem lugares';
  assert public.aplicar_subscricao_stripe('evt_lx7', 't', '00000000-0000-0000-0000-0000000460a6', 'cus_lxp', 'sub_lxp',
    'ativa', 'pro', 'anual', now(), false, now()) = 'aplicado', 'versão antiga';

  -- A equipa passa a outro dono (ex.: apagar a conta): os lugares passam a ser os dele, nunca os
  -- do anterior. B tem o Equipa só com 3 lugares; E não tem lugares extra nenhuns (3).
  update public.teams set entrada_limite = 5, entrada_limite_ate = now() + interval '1 hour'
    where owner_id = '00000000-0000-0000-0000-0000000460a1';
  insert into public.subscriptions (user_id, fornecedor, estado, plano, lugares)
    values ('00000000-0000-0000-0000-0000000460a2', 'stripe', 'ativa', 'equipa', 3);
  update public.teams set owner_id = '00000000-0000-0000-0000-0000000460a2' where owner_id = '00000000-0000-0000-0000-0000000460a1';
  assert (select lugares = 3 and entrada_limite is null from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a2'), 'novo dono: 3';
  update public.subscriptions set lugares = 7 where user_id = '00000000-0000-0000-0000-0000000460a1';
  update public.teams set owner_id = '00000000-0000-0000-0000-0000000460a1' where owner_id = '00000000-0000-0000-0000-0000000460a2';
  assert (select lugares from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a1') = 7, 'volta: os 7 dele';
  update public.teams set owner_id = '00000000-0000-0000-0000-0000000460a4' where owner_id = '00000000-0000-0000-0000-0000000460a1';
  assert (select lugares from public.teams where owner_id = '00000000-0000-0000-0000-0000000460a4') = 3, 'sem subscrição: 3';
end $$;
reset role;

-- Os grants: só o service_role executa as funções novas.
do $$ begin
  assert not has_function_privilege('authenticated', 'public.pedir_lugares_equipa(uuid, integer)', 'execute'), 'authenticated pedir';
  assert not has_function_privilege('anon', 'public.cancelar_pedido_lugares(uuid)', 'execute'), 'anon cancelar';
  assert not has_function_privilege('authenticated', 'public.fim_pedido_lugares(uuid)', 'execute'), 'authenticated fim';
  assert not has_table_privilege('authenticated', 'public.lugares_pedidos', 'select'), 'pedidos fechados';
  assert not has_function_privilege('authenticated', 'public.aplicar_subscricao_stripe(text, text, uuid, text, text, text, text, text, timestamptz, boolean, timestamptz, integer)', 'execute'), 'authenticated aplicar';
  assert has_function_privilege('service_role', 'public.pedir_lugares_equipa(uuid, integer)', 'execute'), 'service_role pedir';
  assert has_function_privilege('authenticated', 'public.entrar_equipa(text)', 'execute'), 'entrar continua';
  assert not has_function_privilege('anon', 'public.entrar_equipa(text)', 'execute'), 'anon não entra';
end $$;

-- O piloto lê os lugares da sua subscrição (para a página), não os de outros.
select pg_temp.as_user('00000000-0000-0000-0000-0000000460a1');
do $$ begin
  assert (select lugares from public.subscriptions) = 7, 'lê os seus';
  assert (select count(*) from public.subscriptions) = 1, 'só a sua';
end $$;
reset role;
rollback;
