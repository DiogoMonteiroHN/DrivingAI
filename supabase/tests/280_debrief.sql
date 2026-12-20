-- Debrief (3.3): só planos pagos, limites, só na própria sessão, escrita só por
-- guardar_debrief (validada), o piloto só lê e apaga o que é seu.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal1') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.sqlstate(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000028a1'), ('00000000-0000-0000-0000-0000000028a2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000028a1', 'Pago', 'A', '1990-01-01', 'pago_a'),
  ('00000000-0000-0000-0000-0000000028a2', 'Gratis', 'B', '1990-01-01', 'gratis_b');
insert into public.subscriptions (user_id, fornecedor, estado, plano) values
  ('00000000-0000-0000-0000-0000000028a1', 'stripe', 'ativa', 'pro');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000028c1', '00000000-0000-0000-0000-0000000028a1', 'f1-25', 2025, 'spa', 'mclaren', 'treino'),
  ('00000000-0000-0000-0000-0000000028c2', '00000000-0000-0000-0000-0000000028a2', 'f1-25', 2025, 'spa', 'ferrari', 'treino');

-- Sem sessão (anon): nada.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate($q$select public.pedir_debrief('00000000-0000-0000-0000-0000000028c1')$q$) is not null, 'anon pede';
  assert pg_temp.sqlstate($q$select * from public.debrief_mensagens$q$) is not null, 'anon lê';
end $$;
reset role;

-- Plano grátis: 'plano'; sessão de outro: 42501.
select pg_temp.as_user('00000000-0000-0000-0000-0000000028a2');
do $$ begin
  assert not public.tenho_debrief(), 'grátis não tem';
  assert public.pedir_debrief('00000000-0000-0000-0000-0000000028c2') = 'plano', 'grátis';
  assert pg_temp.sqlstate($q$select public.pedir_debrief('00000000-0000-0000-0000-0000000028c1')$q$) = '42501', 'sessão de outro';
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', null, 'Olá', '[]')$q$) = '42501', 'guardar na sessão de outro';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000028a1');
do $$
begin
  assert public.tenho_debrief(), 'tem plano';
  -- Guardar sem pedir antes: não (escapava ao plano e aos limites).
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', null, 'Olá', '[]')$q$) = '42501', 'guardar sem pedido';
  assert public.pedir_debrief('00000000-0000-0000-0000-0000000028c1') = 'ok', 'pago';
  -- Escrever direto nas tabelas: não.
  assert pg_temp.sqlstate($q$insert into public.debrief_mensagens (session_id, user_id, papel, texto)
    values ('00000000-0000-0000-0000-0000000028c1', '00000000-0000-0000-0000-0000000028a1', 'engenheiro', 'x')$q$) = '42501', 'insert direto';
  assert pg_temp.sqlstate($q$update public.debrief_mensagens set texto = 'x'$q$) = '42501', 'update direto';
  assert pg_temp.sqlstate($q$select * from public.debrief_pedidos$q$) = '42501', 'pedidos escondidos';
  -- Abertura (sem mensagem do piloto).
  perform public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', null, 'Resumo da sessão.', null);
  -- O pedido foi gasto: guardar outra vez sem pedir falha.
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', 'a', 'b', '[]')$q$) = '42501', 'pedido de uso único';
  perform public.pedir_debrief('00000000-0000-0000-0000-0000000028c1');
  -- Segunda abertura (outro separador): não.
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', null, 'Outro resumo', '[]')$q$) = 'P0001', 'segunda abertura';
  perform public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', 'A traseira fugia na 6.', 'Combinado.',
    '[{"tipo":"setup","texto":"Menos 1 de asa traseira"},{"tipo":"alvo","texto":"1:45,0"}]');
  assert (select count(*) from public.debrief_mensagens) = 3, 'mensagens';
  assert (select string_agg(papel, ',' order by id) from public.debrief_mensagens) = 'engenheiro,piloto,engenheiro', 'ordem';
  assert (select count(*) from public.debrief_decisoes) = 2, 'decisões';
  -- Validação (com um pedido à espera, para falhar pela validação e não pela falta dele).
  perform public.pedir_debrief('00000000-0000-0000-0000-0000000028c1');
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', 'p', '', '[]')$q$) = '22023', 'vazio';
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', repeat('a', 1001), 'x', '[]')$q$) = '22023', 'piloto longo';
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', 'p', 'x', '[{"tipo":"outro","texto":"y"}]')$q$) = '22023', 'tipo';
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', 'p', 'x', '[{"tipo":"nota","texto":5}]')$q$) = '22023', 'texto não é texto';
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', 'p', 'x', '{"tipo":"nota"}')$q$) = '22023', 'não é lista';
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', 'p', 'x',
    '[{"tipo":"nota","texto":"a"},{"tipo":"nota","texto":"b"},{"tipo":"nota","texto":"c"},{"tipo":"nota","texto":"d"}]')$q$) = '22023', 'mais de 3';
end $$;
reset role;
-- Pedidos com mais de 3 minutos já não valem.
update public.debrief_pedidos set criado_em = now() - interval '4 minutes';
select pg_temp.as_user('00000000-0000-0000-0000-0000000028a1');
do $$ begin
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', 'p', 'x', '[]')$q$) = '42501', 'pedido velho';
end $$;
reset role;
delete from public.crash_report_limits where chave like 'debrief:min:%';
select pg_temp.as_user('00000000-0000-0000-0000-0000000028a1');
do $$
declare i int;
begin
  -- No máximo 10 decisões por sessão: as que passam não se guardam (sem erro).
  for i in 1..4 loop
    perform public.pedir_debrief('00000000-0000-0000-0000-0000000028c1');
    perform public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', 'p', 'x',
      '[{"tipo":"nota","texto":"a"},{"tipo":"nota","texto":"b"},{"tipo":"nota","texto":"c"}]');
  end loop;
  assert (select count(*) from public.debrief_decisoes) = 10, 'máximo 10 decisões';
  -- Limite por minuto: 6 pedidos (4 já foram); o 7.º é LR429.
  for i in 1..2 loop
    perform public.pedir_debrief('00000000-0000-0000-0000-0000000028c1');
  end loop;
  assert pg_temp.sqlstate($q$select public.pedir_debrief('00000000-0000-0000-0000-0000000028c1')$q$) = 'LR429', 'por minuto';
end $$;
reset role;

-- O outro piloto não vê nada do primeiro.
select pg_temp.as_user('00000000-0000-0000-0000-0000000028a2');
do $$ begin
  assert (select count(*) from public.debrief_mensagens) = 0, 'mensagens de outro';
  assert (select count(*) from public.debrief_decisoes) = 0, 'decisões de outro';
  delete from public.debrief_mensagens;
end $$;
reset role;
do $$ begin
  assert (select count(*) from public.debrief_mensagens) = 11, 'o outro não apagou';
end $$;

-- 20 mensagens do piloto por sessão: depois disso, 'cheio'. Limite por dia: 30.
do $$
declare i int;
begin
  for i in 1..19 loop
    insert into public.debrief_mensagens (session_id, user_id, papel, texto)
    values ('00000000-0000-0000-0000-0000000028c1', '00000000-0000-0000-0000-0000000028a1', 'piloto', 'p');
  end loop;
  delete from public.crash_report_limits where chave like 'debrief:min:%';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000028a1');
do $$ begin
  assert public.pedir_debrief('00000000-0000-0000-0000-0000000028c1') = 'cheio', 'conversa cheia';
end $$;
reset role;
-- Um pedido feito antes de a conversa encher (outro separador) não passa das 20.
insert into public.debrief_pedidos (session_id, user_id)
values ('00000000-0000-0000-0000-0000000028c1', '00000000-0000-0000-0000-0000000028a1');
select pg_temp.as_user('00000000-0000-0000-0000-0000000028a1');
do $$ begin
  assert pg_temp.sqlstate($q$select public.guardar_debrief('00000000-0000-0000-0000-0000000028c1', 'p', 'x', '[]')$q$) = 'P0001', 'corrida passa das 20';
end $$;
reset role;
do $$ begin
  delete from public.debrief_mensagens where papel = 'piloto';
  update public.crash_report_limits set n = 30 where chave like 'debrief:dia:%';
  delete from public.crash_report_limits where chave like 'debrief:min:%';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000028a1');
do $$ begin
  assert pg_temp.sqlstate($q$select public.pedir_debrief('00000000-0000-0000-0000-0000000028c1')$q$) = 'LR429', 'por dia';
  -- O próprio apaga a conversa.
  delete from public.debrief_mensagens;
  delete from public.debrief_decisoes;
end $$;
reset role;
do $$ begin
  assert (select count(*) from public.debrief_mensagens) = 0 and (select count(*) from public.debrief_decisoes) = 0, 'apagou';
end $$;
rollback;

select 'Debrief: todos os testes passaram' as resultado;
