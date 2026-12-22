-- Lugares extra: preço no Super Admin e livre resolução por compra (20261220055050).
\set ON_ERROR_STOP on
create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin execute q; return false; exception when others then return true; end $$;
create function pg_temp.aplicar(ev text, estado text, plano text, lug integer, lido timestamptz default now(), sub text default 'sub_610a') returns text language sql as $$
  select public.aplicar_subscricao_stripe(ev, 't', '00000000-0000-0000-0000-0000000610a1', 'cus_610a', sub, estado, plano,
    case when plano is not null then 'mensal' end, now() + interval '30 days', false, lido, lug)
$$;
grant execute on all functions in schema pg_temp to public;
begin;
insert into auth.users (id, email) values ('00000000-0000-0000-0000-0000000610a1', 'a610@x.pt'), ('00000000-0000-0000-0000-0000000610b2', 'b610@x.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000610a1', 'Ana', 'A', '1990-01-01', 'ana_610'),
  ('00000000-0000-0000-0000-0000000610b2', 'Rui', 'B', '1990-01-01', 'rui_610');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000610b2');

-- Preços do lugar: entram, aparecem à função, e não abrem outros planos.
do $$ begin
  assert public.registar_preco_plano('00000000-0000-0000-0000-0000000610b2', 'lugar', 'mensal', 1190, 'price_L610a');
  assert public.registar_preco_plano('00000000-0000-0000-0000-0000000610b2', 'lugar', 'mensal', 1290, 'price_L610b');
  assert (select array_agg(stripe_preco || ativo order by stripe_preco) from public.precos_stripe() where plano = 'lugar') = array['price_L610afalse', 'price_L610btrue'];
  assert pg_temp.fails($q$insert into public.precos_planos (plano, periodo, valor_cents, criado_por) values ('max', 'mensal', 1000, '00000000-0000-0000-0000-0000000610b2')$q$);
end $$;

do $$ begin
  -- Os 3 do plano não são uma compra de lugares.
  assert pg_temp.aplicar('evt_6101', 'ativa', 'equipa', 3) = 'aplicado';
  assert (select count(*) from public.lugares_compras) = 0;
  -- 3 → 5: uma compra de 2. O mesmo evento, e outro com os mesmos lugares, não a repetem.
  assert pg_temp.aplicar('evt_6102', 'ativa', 'equipa', 5) = 'aplicado';
  assert pg_temp.aplicar('evt_6102', 'ativa', 'equipa', 5) = 'repetido';
  assert pg_temp.aplicar('evt_6103', 'ativa', 'equipa', 5) = 'aplicado';
  assert (select count(*) = 1 and min(lugares) = 2 and min(total) = 5 and min(stripe_customer_id) = 'cus_610a' from public.lugares_compras);
  -- Uma leitura antiga não conta como compra.
  assert pg_temp.aplicar('evt_6104', 'ativa', 'equipa', 9, now() - interval '1 hour') = 'antigo';
  -- Reduzir não é compra; voltar a aumentar é outra.
  assert pg_temp.aplicar('evt_6105', 'ativa', 'equipa', 4) = 'aplicado';
  assert (select count(*) from public.lugares_compras) = 1;
  assert pg_temp.aplicar('evt_6106', 'ativa', 'equipa', 7) = 'aplicado';
  assert (select array_agg(lugares order by id) from public.lugares_compras) = array[2, 3];
  -- Com o pagamento em falta, ou a descer sem plano conhecido, não se regista compra.
  assert pg_temp.aplicar('evt_6107', 'pagamento_falhou', 'equipa', 8) = 'aplicado';
  assert pg_temp.aplicar('evt_6108', 'pagamento_falhou', null, null) = 'aplicado';
  assert (select count(*) from public.lugares_compras) = 2;
  -- Quando o pagamento fica em dia, o lugar a mais (7 → 8) é uma compra, uma só vez.
  assert pg_temp.aplicar('evt_6109', 'ativa', 'equipa', 8) = 'aplicado';
  assert pg_temp.aplicar('evt_61010', 'ativa', 'equipa', 8) = 'aplicado';
  assert (select array_agg(lugares order by id) from public.lugares_compras) = array[2, 3, 1];
  -- A primeira já passou do prazo.
  update public.lugares_compras set comprado_em = now() - interval '25 days' where lugares = 2;
end $$;

create temp table ids as select id, lugares from public.lugares_compras;
grant select on ids to public;
-- Outro piloto não vê nem resolve; ninguém mexe na tabela.
select pg_temp.as_user('00000000-0000-0000-0000-0000000610b2');
do $$ begin
  assert (select count(*) from public.minhas_compras_lugares()) = 0;
  assert public.pedir_livre_resolucao_lugares((select 'lug_' || id from ids where lugares = 3), 'b@x.pt') = 'nao_existe';
  assert pg_temp.fails('select * from public.lugares_compras');
  assert pg_temp.fails('update public.lugares_compras set comprado_em = now()');
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails('select * from public.minhas_compras_lugares()');
  assert pg_temp.fails($q$select public.pedir_livre_resolucao_lugares('lug_1', 'a@x.pt')$q$);
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000610a1');
do $$ declare novo text; velho text; begin
  select 'lug_' || id into novo from ids where lugares = 3;
  select 'lug_' || id into velho from ids where lugares = 2;
  assert (select resolucao_ate > now() + interval '13 days' from public.minhas_compras_lugares() where id = novo);
  assert (select resolucao_ate is null from public.minhas_compras_lugares() where id = velho);
  assert public.pedir_livre_resolucao_lugares(velho, 'a@x.pt') = 'prazo';
  assert public.pedir_livre_resolucao_lugares(novo, 'x') = 'email';
  assert public.pedir_livre_resolucao_lugares('lug_x', 'a@x.pt') = 'nao_existe';
  assert public.pedir_livre_resolucao_lugares(null, 'a@x.pt') = 'nao_existe';
  assert public.pedir_livre_resolucao_lugares(novo, ' A@x.pt ') = 'ok';
  assert public.pedir_livre_resolucao_lugares(novo, 'a@x.pt') = 'repetido';
  assert (select resolucao_ate is null and resolucao_em is not null from public.minhas_compras_lugares() where id = novo);
end $$;
reset role;
do $$ begin
  -- Um caso para o Super Admin; o plano e os lugares não mudam sozinhos.
  assert (select count(*) = 1 and min(detalhe ->> 'lugares') = '3' and min(detalhe ->> 'total') = '7' and min(detalhe ->> 'atuais') = '8' and min(jsonb_array_length(detalhe -> 'outras')) = 2 and min(detalhe ->> 'subscricao') = 'sub_610a' and min(detalhe ->> 'email') = 'a@x.pt'
    from public.pagamentos_anomalias where user_id = '00000000-0000-0000-0000-0000000610a1' and motivo = 'livre_resolucao');
  assert (select plano = 'equipa' and lugares = 8 and resolucao_em is null from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000610a1');
end $$;
-- Resolver o plano todo inclui os lugares, e avisa do que já se pediu à parte (3).
select pg_temp.as_user('00000000-0000-0000-0000-0000000610a1');
do $$ begin assert public.pedir_livre_resolucao_cartao('sub_610a', 'a@x.pt') = 'ok'; end $$;
reset role;
do $$ begin
  assert (select detalhe ->> 'lugares_ja_pedidos' = '3' from public.pagamentos_anomalias where detalhe ->> 'pedido' = 'sub_610a');
  -- Lugares comprados depois de pedir a resolução do plano entram nesse pedido.
  assert pg_temp.aplicar('evt_61011', 'ativa', 'equipa', 9) = 'aplicado';
  assert (select count(*) filter (where resolucao_em is null) = 0 and count(*) = 4 from public.lugares_compras);
  -- Acaba essa subscrição e começa outra: as compras antigas não voltam a poder pedir-se.
  assert pg_temp.aplicar('evt_61012', 'cancelada', 'equipa', 9) = 'aplicado';
  assert pg_temp.aplicar('evt_61013', 'ativa', 'equipa', 3, now(), 'sub_610b') = 'aplicado';
  assert (select count(*) from public.lugares_compras) = 4;
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000610a1');
do $$ begin
  assert (select count(*) from public.minhas_compras_lugares() where resolucao_ate is not null) = 0;
  assert public.pedir_livre_resolucao_lugares((select 'lug_' || id from ids where lugares = 1), 'a@x.pt') = 'repetido';
end $$;
reset role;
do $$ begin
  -- Subscrição nova: conta a partir dos 3. Depois de acabar, o pedido vai sem lugares atuais.
  assert pg_temp.aplicar('evt_61014', 'ativa', 'equipa', 5, now(), 'sub_610b') = 'aplicado';
  assert (select lugares = 2 and total = 5 and resolucao_em is null from public.lugares_compras where stripe_subscription_id = 'sub_610b');
  assert pg_temp.aplicar('evt_61015', 'cancelada', 'equipa', 5, now(), 'sub_610b') = 'aplicado';
  insert into ids select id, 99 from public.lugares_compras where stripe_subscription_id = 'sub_610b';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000610a1');
do $$ begin assert public.pedir_livre_resolucao_lugares((select 'lug_' || id from ids where lugares = 99), 'a@x.pt') = 'ok'; end $$;
reset role;
do $$ begin
  assert (select detalhe ->> 'atuais' is null and detalhe ->> 'lugares' = '2' from public.pagamentos_anomalias where detalhe ->> 'subscricao' = 'sub_610b');
  -- Está na exportação dos dados e sai com a conta.
  assert position('''lugares_compras''' in pg_get_functiondef('public.exportar_meus_dados(text, int)'::regprocedure)) > 0;
  assert position('''pagamentos_referencia''' in pg_get_functiondef('public.exportar_meus_dados(text, int)'::regprocedure)) > 0;
  delete from public.profiles where id = '00000000-0000-0000-0000-0000000610a1';
  assert (select count(*) from public.lugares_compras) = 0;
end $$;
rollback;
select 'Lugares extra (preço e livre resolução): todos os testes passaram' as resultado;
