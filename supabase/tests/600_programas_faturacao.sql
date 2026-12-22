-- Vendus e Moloni: credenciais no Vault, um só ligado, e nunca duas faturas da mesma compra.
\set ON_ERROR_STOP on
create function pg_temp.como(u uuid, nivel text) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', nivel, 'session_id', u)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin execute q; return null; exception when others then return sqlerrm; end $$;
grant execute on all functions in schema pg_temp to public;
begin;
insert into auth.users (id, email) values ('00000000-0000-0000-0000-0000000600a1', 'admin@x.pt'), ('00000000-0000-0000-0000-0000000600b2', 'b@x.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000600a1', 'Ana', 'A', '1990-01-01', 'ana_600'), ('00000000-0000-0000-0000-0000000600b2', 'Rui', 'B', '1990-01-01', 'rui_600');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000600a1');
insert into public.addresses (user_id, pais, rua, numero, localidade, regiao, codigo_postal) values ('00000000-0000-0000-0000-0000000600b2', 'PT', 'Rua A', '1', 'Lisboa', 'Lisboa', '1000-001');
insert into public.pagamentos_referencia (id, user_id, plano, periodo, valor_cents, metodo, fornecedor, modo, estado, pago_em) values
  ('LM000000000601', '00000000-0000-0000-0000-0000000600b2', 'pro', 'mensal', 1490, 'mbway', 'ifthenpay', 'real', 'pago', now()),
  ('LM000000000602', '00000000-0000-0000-0000-0000000600b2', 'pro', 'mensal', 1490, 'mbway', 'ifthenpay', 'teste', 'pago', now()),
  ('LM000000000603', '00000000-0000-0000-0000-0000000600b2', 'pro', 'mensal', 1490, 'mbway', 'ifthenpay', 'real', 'pago_sem_efeito', now());

-- Um piloto, e um Super Admin sem 2FA, não fazem nada.
select pg_temp.como('00000000-0000-0000-0000-0000000600b2', 'aal2');
do $$ begin
  assert pg_temp.erro($q$select public.definir_credencial_faturacao('vendus', 'api', 'chave-600')$q$) is not null;
  assert pg_temp.erro($q$select public.definir_programa_faturacao('vendus', false, null, '{}')$q$) is not null;
  assert pg_temp.erro($q$select public.marcar_fatura_cartao('in_600', 'FT 1')$q$) is not null;
  assert (select count(*) from public.admin_programas_faturacao()) = 0;
  assert pg_temp.erro('select * from public.programas_faturacao') is not null;
  assert pg_temp.erro('select * from public.faturas_emitidas') is not null;
  assert pg_temp.erro($q$select public.programa_faturacao('vendus')$q$) is not null;
  assert pg_temp.erro($q$select public.reservar_fatura('LM000000000601', 'vendus', 1490)$q$) is not null;
  assert pg_temp.erro($q$select public.compra_a_faturar('LM000000000601')$q$) is not null;
end $$;
reset role;
select pg_temp.como('00000000-0000-0000-0000-0000000600a1', 'aal1');
do $$ begin assert pg_temp.erro($q$select public.definir_credencial_faturacao('vendus', 'api', 'chave-600')$q$) is not null; end $$;
reset role;

select pg_temp.como('00000000-0000-0000-0000-0000000600a1', 'aal2');
do $$ begin
  perform public.definir_credencial_faturacao('vendus', 'api', 'chave-600');
  assert pg_temp.erro($q$select public.definir_credencial_faturacao('moloni', 'tokens', 'aaaaaa')$q$) is not null, 'a sessão não se escreve à mão';
  assert (select credenciais = array['api'] and not ligado from public.admin_programas_faturacao() where programa = 'vendus');
  assert pg_temp.erro($q$select public.definir_programa_faturacao('vendus', true, 'normal', '{"caixa":"1","pag_multibanco":"1","pag_mbway":"1","pag_cartao":"1"}')$q$) like '%por verificar%';
end $$;
reset role;
select public.marcar_programa_faturacao('vendus', true), public.marcar_programa_faturacao('moloni', true);
select pg_temp.como('00000000-0000-0000-0000-0000000600a1', 'aal2');
do $$ begin
  assert pg_temp.erro($q$select public.definir_programa_faturacao('vendus', true, 'normal', '{"caixa":"1"}')$q$) like '%faltam escolhas%';
  assert pg_temp.erro($q$select public.definir_programa_faturacao('vendus', true, null, '{"caixa":"1","pag_multibanco":"1","pag_mbway":"1","pag_cartao":"1"}')$q$) like '%faltam escolhas%';
  assert pg_temp.erro($q$select public.definir_programa_faturacao('vendus', false, null, '{"x":"1"}')$q$) like '%inválidos%';
  assert pg_temp.erro($q$select public.definir_programa_faturacao('vendus', false, null, '{"caixa":null}')$q$) like '%inválidos%';
  perform public.definir_programa_faturacao('vendus', true, 'normal', '{"caixa":"1","pag_multibanco":"1","pag_mbway":"1","pag_cartao":"1"}');
  perform public.definir_programa_faturacao('moloni', true, 'isento', '{"empresa":"1","serie":"1","unidade":"1","prazo":"1","pag_multibanco":"1","pag_mbway":"1","pag_cartao":"1"}');
  assert (select array_agg(programa) = array['moloni'] from public.admin_programas_faturacao() where ligado), 'só um ligado';
end $$;
reset role;

do $$ begin
  assert public.programa_faturacao() ->> 'programa' = 'moloni';
  assert public.programa_faturacao('vendus') -> 'credenciais' ->> 'api' = 'chave-600';
  -- Outro NIF desliga; trocar a credencial também.
  perform public.marcar_programa_faturacao('moloni', false);
  assert public.programa_faturacao() is null;
  assert public.compra_a_faturar('LM000000000601') ->> 'pais' = 'PT';
  assert public.compra_a_faturar('LM000000000602') is null and public.compra_a_faturar('LM000000000603') is null, 'de teste ou para devolver';
  -- A trava.
  assert pg_temp.erro($q$select public.reservar_fatura('LM000000000601', 'vendus', 1500)$q$) is not null, 'valor diferente';
  assert pg_temp.erro($q$select public.reservar_fatura('LM000000000602', 'vendus', 1490)$q$) is not null;
  assert public.reservar_fatura('LM000000000601', 'vendus', 1490) = 'ok';
  assert public.reservar_fatura('LM000000000601', 'vendus', 1490) = 'espera';
  assert public.fechar_fatura('LM000000000601', '00000000-0000-0000-0000-0000000600a1', 'incerta', null, null, 'tempo');
  assert public.reservar_fatura('LM000000000601', 'vendus', 1490) = 'espera';
  update public.faturas_emitidas set iniciada_em = now() - interval '3 minutes' where id = 'LM000000000601';
  assert public.reservar_fatura('LM000000000601', 'moloni', 1490) = 'outro_programa';
  assert public.reservar_fatura('LM000000000601', 'vendus', 1490) = 'procurar';
  assert public.fechar_fatura('LM000000000601', '00000000-0000-0000-0000-0000000600a1', 'emitida', '77', 'FR A/1');
  assert not public.fechar_fatura('LM000000000601', '00000000-0000-0000-0000-0000000600a1', 'erro'), 'já fechada';
  assert public.reservar_fatura('LM000000000601', 'vendus', 1490) = 'emitida';
  assert (select fatura_numero = 'FR A/1' and fatura_em is not null from public.pagamentos_referencia where id = 'LM000000000601');
  assert (select count(*) = 1 from public.admin_auditoria where alvo = 'LM000000000601' and depois ->> 'fatura' = 'FR A/1');
  -- Recusada pode repetir-se logo.
  assert public.reservar_fatura('in_600a', 'vendus', 1490) = 'ok';
  assert public.fechar_fatura('in_600a', '00000000-0000-0000-0000-0000000600a1', 'erro', null, null, 'caixa fechada');
  assert public.reservar_fatura('in_600a', 'moloni', 1490) = 'ok';
end $$;
-- Tirar o número à mão não deixa emitir outra vez.
select pg_temp.como('00000000-0000-0000-0000-0000000600a1', 'aal2');
do $$ begin
  assert public.marcar_fatura_referencia('LM000000000601', '');
  assert not public.marcar_fatura_cartao('in_600a', 'FT 9'), 'pedido a meio';
  assert public.marcar_fatura_cartao('in_600b', 'FT 10') and public.marcar_fatura_cartao('in_600b', 'FT 11');
  assert pg_temp.erro($q$select public.marcar_fatura_cartao('in_600c', 'ft 11')$q$) is not null, 'número repetido';
end $$;
reset role;
do $$ begin
  assert public.reservar_fatura('LM000000000601', 'vendus', 1490) = 'emitida';
  assert public.reservar_fatura('in_600b', 'vendus', 1490) = 'emitida';
  assert public.estado_faturas(array['in_600b', 'in_x']) -> 'in_600b' ->> 'numero' = 'FT 11';
end $$;
rollback;
