-- Limites do envio do link: por IP (10/h, 30/dia) e por e-mail (5/h, 10/dia), só hashes.
\set ON_ERROR_STOP on

create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.fails(text) to public;

begin;

-- Só hashes de 64 hex.
do $$ begin
  assert pg_temp.fails($q$select public.limite_link('1.2.3.4', repeat('a', 64))$q$), 'ip em claro aceite';
  assert pg_temp.fails($q$select public.limite_link(repeat('a', 64), 'rui@exemplo.pt')$q$), 'e-mail em claro aceite';
  assert pg_temp.fails($q$select public.limite_link(null, repeat('a', 64))$q$), 'ip nulo aceite';
  assert pg_temp.fails($q$select public.limite_link(repeat('A', 64), repeat('a', 64))$q$), 'maiúsculas aceites';
end $$;

-- E-mail: 5 por hora, mesmo vindo de IPs diferentes.
do $$
declare i int;
begin
  for i in 1..5 loop
    assert public.limite_link(md5('ip' || i) || md5('x' || i), repeat('e', 64)), format('pedido %s do e-mail', i);
  end loop;
  assert not public.limite_link(repeat('9', 64), repeat('e', 64)), '6.º pedido do e-mail passou';
end $$;

-- IP: 10 por hora, com e-mails diferentes; no limite, o e-mail não é gasto.
do $$
declare i int;
begin
  for i in 1..10 loop
    assert public.limite_link(repeat('1', 64), md5('e' || i) || md5('f' || i)), format('pedido %s do IP', i);
  end loop;
  assert not public.limite_link(repeat('1', 64), repeat('2', 64)), '11.º pedido do IP passou';
  assert not exists (select 1 from public.limites_pedidos where chave = 'link-email-h:' || repeat('2', 64)),
    'IP no limite gastou o e-mail';
end $$;

-- Por dia: 10 por e-mail (passadas as janelas de uma hora).
do $$
declare i int; ok int := 0;
begin
  for i in 1..12 loop
    -- Simula horas diferentes: apaga só a janela de uma hora deste e-mail.
    delete from public.limites_pedidos where chave = 'link-email-h:' || repeat('3', 64);
    if public.limite_link(md5('d' || i) || md5('g' || i), repeat('3', 64)) then ok := ok + 1; end if;
  end loop;
  assert ok = 10, format('por dia passaram %s (esperado 10)', ok);
end $$;

-- Por dia: 30 por IP.
do $$
declare i int; ok int := 0;
begin
  for i in 1..35 loop
    delete from public.limites_pedidos where chave = 'link-ip-h:' || repeat('4', 64);
    if public.limite_link(repeat('4', 64), md5('h' || i) || md5('k' || i)) then ok := ok + 1; end if;
  end loop;
  assert ok = 30, format('por dia o IP passou %s (esperado 30)', ok);
end $$;

-- Permissões: anon chama (o site não tem sessão neste passo); authenticated não; ninguém lê a tabela.
set local role anon;
do $$ begin
  assert public.limite_link(repeat('5', 64), repeat('6', 64)), 'anon não conseguiu chamar';
  assert pg_temp.fails($q$select * from public.limites_pedidos$q$), 'anon leu os contadores';
  assert pg_temp.fails($q$select public.subir_limite('x', interval '1 hour', 1000)$q$), 'anon subiu contador à mão';
end $$;
reset role;
set local role authenticated;
do $$ begin
  assert pg_temp.fails($q$select public.limite_link(repeat('5', 64), repeat('6', 64))$q$), 'authenticated chamou';
end $$;
reset role;

rollback;
select 'ok 180_limite_link';
