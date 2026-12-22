-- Limites do envio do link: IP (10/h, 30/dia), par e-mail+IP (5/h, 10/dia), e-mail (10/h). Só hashes.
\set ON_ERROR_STOP on

create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.fails(text) to public;
-- Hash de teste (64 hex) a partir de um texto.
create function pg_temp.h(t text) returns text language sql as $$ select md5(t) || md5(t || '.') $$;
grant execute on function pg_temp.h(text) to public;

begin;

-- Só hashes de 64 hex.
do $$ begin
  assert pg_temp.fails($q$select public.limite_link('1.2.3.4', repeat('a', 64), repeat('a', 64))$q$), 'ip em claro aceite';
  assert pg_temp.fails($q$select public.limite_link(repeat('a', 64), repeat('a', 64), 'rui@exemplo.pt')$q$), 'e-mail em claro aceite';
  assert pg_temp.fails($q$select public.limite_link(repeat('a', 64), null, repeat('a', 64))$q$), 'par nulo aceite';
  assert pg_temp.fails($q$select public.limite_link(repeat('A', 64), repeat('a', 64), repeat('a', 64))$q$), 'maiúsculas aceites';
end $$;

-- Par e-mail+IP: 5 por hora.
do $$
declare i int;
begin
  for i in 1..5 loop
    assert public.limite_link(pg_temp.h('ip1'), pg_temp.h('par1'), pg_temp.h('mail1')), format('pedido %s do par', i);
  end loop;
  assert not public.limite_link(pg_temp.h('ip1'), pg_temp.h('par1'), pg_temp.h('mail1')), '6.º pedido do par passou';
end $$;

-- E-mail sozinho: 10 por hora, de IPs (e pares) diferentes; o 11.º falha.
do $$
declare i int;
begin
  for i in 1..10 loop
    assert public.limite_link(pg_temp.h('ipm' || i), pg_temp.h('parm' || i), pg_temp.h('mail2')), format('pedido %s do e-mail', i);
    perform public.limite_link_enviado(pg_temp.h('mail2'));
  end loop;
  assert not public.limite_link(pg_temp.h('ipm99'), pg_temp.h('parm99'), pg_temp.h('mail2')), '11.º pedido do e-mail passou';
  -- Sem limite diário do e-mail: passada a hora, volta a passar.
  delete from public.limites_pedidos where chave = 'link-email-h:' || pg_temp.h('mail2');
  assert public.limite_link(pg_temp.h('ipm100'), pg_temp.h('parm100'), pg_temp.h('mail2')), 'e-mail bloqueado depois da hora';
end $$;

-- IP: 10 por hora; no limite, o par e o e-mail não são gastos.
do $$
declare i int;
begin
  for i in 1..10 loop
    assert public.limite_link(pg_temp.h('ip3'), pg_temp.h('par3' || i), pg_temp.h('mail3' || i)), format('pedido %s do IP', i);
  end loop;
  assert not public.limite_link(pg_temp.h('ip3'), pg_temp.h('par3x'), pg_temp.h('mail3x')), '11.º pedido do IP passou';
  assert not exists (select 1 from public.limites_pedidos
    where chave in ('link-par-h:' || pg_temp.h('par3x'), 'link-email-h:' || pg_temp.h('mail3x'))),
    'IP no limite gastou o par ou o e-mail';
end $$;

-- Por dia: 10 por par (passadas as janelas de uma hora).
do $$
declare i int; ok int := 0;
begin
  for i in 1..12 loop
    delete from public.limites_pedidos where chave in ('link-par-h:' || pg_temp.h('par4'), 'link-ip-h:' || pg_temp.h('ip4'),
      'link-email-h:' || pg_temp.h('mail4'));
    if public.limite_link(pg_temp.h('ip4'), pg_temp.h('par4'), pg_temp.h('mail4')) then ok := ok + 1; end if;
  end loop;
  assert ok = 10, format('por dia o par passou %s (esperado 10)', ok);
end $$;

-- Por dia: 30 por IP.
do $$
declare i int; ok int := 0;
begin
  for i in 1..35 loop
    delete from public.limites_pedidos where chave = 'link-ip-h:' || pg_temp.h('ip5');
    if public.limite_link(pg_temp.h('ip5'), pg_temp.h('par5' || i), pg_temp.h('mail5' || i)) then ok := ok + 1; end if;
  end loop;
  assert ok = 30, format('por dia o IP passou %s (esperado 30)', ok);
end $$;

-- Permissões: só o servidor (service role, pela função site-servidor; 20261220024300) chama;
-- anon e authenticated não; ninguém lê a tabela.
set local role service_role;
do $$ begin
  assert public.limite_link(repeat('5', 64), repeat('6', 64), repeat('7', 64)), 'o servidor não conseguiu chamar';
end $$;
reset role;
set local role anon;
do $$ begin
  assert pg_temp.fails($q$select public.limite_link(repeat('5', 64), repeat('6', 64), repeat('7', 64))$q$), 'anon chamou';
  assert pg_temp.fails($q$select * from public.limites_pedidos$q$), 'anon leu os contadores';
  assert pg_temp.fails($q$select public.subir_limite('x', interval '1 hour', 1000)$q$), 'anon subiu contador à mão';
end $$;
reset role;
set local role authenticated;
do $$ begin
  assert pg_temp.fails($q$select public.limite_link(repeat('5', 64), repeat('6', 64), repeat('7', 64))$q$), 'authenticated chamou';
end $$;
reset role;

rollback;
select 'ok 180_limite_link';
