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
  assert pg_temp.erro($q$select public.substituir_fatura_anulada('in_600', 'FT 1')$q$) is not null;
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
insert into public.empresa (id, nif) values (true, 'PT 232 407 690') on conflict (id) do update set nif = excluded.nif;
select public.marcar_programa_faturacao('vendus', true, '232407690'), public.marcar_programa_faturacao('moloni', true, '232407690');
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

-- Atalhos: reservar e devolver só o resultado; o código da tentativa em curso; passar 3 minutos.
create function pg_temp.res(i text, p text) returns text language sql as $$ select public.reservar_fatura(i, p, 1490) ->> 'resultado' $$;
create function pg_temp.cod(i text) returns uuid language sql as $$ select tentativa from public.faturas_emitidas where id = i $$;
create function pg_temp.passar(i text) returns void language sql as $$ update public.faturas_emitidas set iniciada_em = now() - interval '3 minutes' where id = i $$;
create function pg_temp.liga(p text) returns void language sql as $$
  update public.programas_faturacao set ligado = false where programa <> p;
  update public.programas_faturacao set ligado = true, iva = 'normal', verificado_em = now(), nif_verificado = '232407690' where programa = p $$;

do $$ declare a uuid := '00000000-0000-0000-0000-0000000600a1'; v uuid; begin
  assert public.programa_faturacao() ->> 'programa' = 'moloni';
  assert public.programa_faturacao('vendus') -> 'credenciais' ->> 'api' = 'chave-600';
  -- Mudar o NIF da empresa deixa a conta por verificar.
  assert (public.programa_faturacao() ->> 'verificado')::boolean;
  update public.empresa set nif = '500000000';
  assert not (public.programa_faturacao() ->> 'verificado')::boolean;
  update public.empresa set nif = '232407690';
  -- Outro NIF desliga.
  perform public.marcar_programa_faturacao('moloni', false, '232407690');
  assert public.programa_faturacao() is null;
  assert public.compra_a_faturar('LM000000000601') ->> 'pais' = 'PT';
  assert public.compra_a_faturar('LM000000000602') is null and public.compra_a_faturar('LM000000000603') is null, 'de teste ou para devolver';
  assert pg_temp.erro($q$select public.reservar_fatura('LM000000000601', 'vendus', 1490)$q$) is not null, 'desligado não reserva';
  perform pg_temp.liga('vendus');
  -- A trava.
  assert pg_temp.erro($q$select public.reservar_fatura('LM000000000601', 'vendus', 1500)$q$) is not null, 'valor diferente';
  assert pg_temp.erro($q$select public.reservar_fatura('LM000000000602', 'vendus', 1490)$q$) is not null;
  assert pg_temp.res('LM000000000601', 'vendus') = 'ok';
  assert pg_temp.res('LM000000000601', 'vendus') = 'espera';
  v := pg_temp.cod('LM000000000601');
  assert public.confirmar_reserva_fatura('LM000000000601', v);
  -- A primeira ficou lenta: a segunda toma conta, e a primeira já não confirma nem fecha nada.
  perform pg_temp.passar('LM000000000601');
  assert pg_temp.res('LM000000000601', 'vendus') = 'procurar';
  assert not public.confirmar_reserva_fatura('LM000000000601', v);
  assert not public.fechar_fatura('LM000000000601', v, a, 'erro') and not public.fechar_fatura('LM000000000601', v, a, 'emitida', '1', 'FR X/1');
  v := pg_temp.cod('LM000000000601');
  assert public.fechar_fatura('LM000000000601', v, a, 'incerta', null, null, 'tempo');
  assert pg_temp.res('LM000000000601', 'vendus') = 'espera';
  -- Confirmar recomeça os 2 minutos.
  perform pg_temp.passar('LM000000000601');
  assert pg_temp.res('LM000000000601', 'vendus') = 'procurar';
  perform pg_temp.passar('LM000000000601');
  assert public.confirmar_reserva_fatura('LM000000000601', pg_temp.cod('LM000000000601'));
  assert pg_temp.res('LM000000000601', 'vendus') = 'espera';
  -- Por esclarecer num programa ou numa conta: não se emite noutro.
  perform pg_temp.passar('LM000000000601');
  perform pg_temp.liga('moloni');
  assert pg_temp.res('LM000000000601', 'moloni') = 'outro_programa';
  perform pg_temp.liga('vendus');
  update public.programas_faturacao set conta = gen_random_uuid() where programa = 'vendus';
  assert pg_temp.res('LM000000000601', 'vendus') = 'outro_programa';
  update public.faturas_emitidas f set conta = p.conta from public.programas_faturacao p where p.programa = 'vendus' and f.id = 'LM000000000601';
  assert pg_temp.res('LM000000000601', 'vendus') = 'procurar';
end $$;

-- À mão: não por cima de um pedido a meio; tirar o número repõe a tentativa que havia.
select pg_temp.como('00000000-0000-0000-0000-0000000600a1', 'aal2');
do $$ begin assert not public.marcar_fatura_referencia('LM000000000601', 'FT 9'), 'pedido a meio'; end $$;
reset role;
select pg_temp.passar('LM000000000601');
select pg_temp.como('00000000-0000-0000-0000-0000000600a1', 'aal2');
do $$ begin
  assert public.marcar_fatura_referencia('LM000000000601', 'FT 9');
  assert (select fatura_numero = 'FT 9' and (emissao ->> 'manual')::boolean from public.admin_faturas() where id = 'LM000000000601');
  assert pg_temp.erro($q$select public.marcar_fatura_cartao('in_600c', 'ft 9')$q$) is not null, 'o mesmo número num cartão';
  assert public.marcar_fatura_referencia('LM000000000601', '');
  assert (select fatura_numero is null and emissao ->> 'estado' = 'incerta' and emissao ->> 'programa' = 'vendus' from public.admin_faturas() where id = 'LM000000000601');
  assert public.marcar_fatura_referencia('LM000000000603', 'FT 8') and public.marcar_fatura_referencia('LM000000000603', '');
  assert (select emissao is null from public.admin_faturas() where id = 'LM000000000603');
end $$;
reset role;

do $$ declare a uuid := '00000000-0000-0000-0000-0000000600a1'; begin
  perform pg_temp.liga('moloni');
  assert pg_temp.res('LM000000000601', 'moloni') = 'outro_programa', 'a tentativa no Vendus não se esqueceu';
  perform pg_temp.liga('vendus');
  assert pg_temp.res('LM000000000601', 'vendus') = 'procurar';
  assert public.fechar_fatura('LM000000000601', pg_temp.cod('LM000000000601'), a, 'emitida', '77', 'FR A/1', null, true);
  assert not public.fechar_fatura('LM000000000601', pg_temp.cod('LM000000000601'), a, 'erro'), 'já fechada';
  assert pg_temp.res('LM000000000601', 'vendus') = 'emitida';
  assert (select fatura_numero = 'FR A/1' and fatura_em is not null from public.pagamentos_referencia where id = 'LM000000000601');
  assert (select count(*) = 1 from public.admin_auditoria where alvo = 'LM000000000601' and depois ->> 'fatura' = 'FR A/1');
  -- Recusada pode repetir-se logo, também no outro programa.
  assert pg_temp.res('in_600a', 'vendus') = 'ok';
  assert public.fechar_fatura('in_600a', pg_temp.cod('in_600a'), a, 'erro', null, null, 'caixa fechada');
  perform pg_temp.liga('moloni');
  assert pg_temp.res('in_600a', 'moloni') = 'ok';
end $$;
-- Emitida pelo programa: o número não se muda nem se tira à mão.
select pg_temp.como('00000000-0000-0000-0000-0000000600a1', 'aal2');
do $$ begin
  assert not public.marcar_fatura_referencia('LM000000000601', '') and not public.marcar_fatura_referencia('LM000000000601', 'FT 7');
  assert (select (emissao ->> 'valor_difere')::boolean from public.admin_faturas() where id = 'LM000000000601');
  -- Anulada no programa: só por ação própria, com número novo, e o antigo fica na auditoria.
  assert not public.substituir_fatura_anulada('LM000000000601', 'fr a/1') and not public.substituir_fatura_anulada('in_600a', 'FT 6');
  assert pg_temp.erro($q$select public.substituir_fatura_anulada('LM000000000601', ' ')$q$) is not null;
  assert public.substituir_fatura_anulada('LM000000000601', 'FR A/2');
  assert (select fatura_numero = 'FR A/2' and (emissao ->> 'manual')::boolean from public.admin_faturas() where id = 'LM000000000601');
  assert not public.marcar_fatura_cartao('in_600a', 'FT 9'), 'pedido a meio';
  assert public.marcar_fatura_cartao('in_600b', 'FT 10') and public.marcar_fatura_cartao('in_600b', 'FT 11');
  assert pg_temp.erro($q$select public.marcar_fatura_cartao('in_600c', 'ft 11')$q$) is not null, 'número repetido';
end $$;
reset role;
do $$ begin
  assert (select antes ->> 'fatura' = 'FR A/1' and depois ->> 'fatura' = 'FR A/2' from public.admin_auditoria where alvo = 'LM000000000601' and depois ? 'anulada');
  assert pg_temp.res('LM000000000601', 'moloni') = 'emitida';
  assert pg_temp.res('in_600b', 'moloni') = 'emitida';
  assert public.estado_faturas(array['in_600b', 'in_x']) -> 'in_600b' ->> 'numero' = 'FT 11';
end $$;
-- Trocar de empresa no Moloni larga as escolhas da antiga e desliga.
select pg_temp.como('00000000-0000-0000-0000-0000000600a1', 'aal2');
do $$ begin
  assert public.definir_programa_faturacao('moloni', true, 'isento', '{"empresa":"2","serie":"1","unidade":"1","prazo":"1","pag_multibanco":"1","pag_mbway":"1","pag_cartao":"1"}') = 'escolher';
  assert (select opcoes = '{"empresa":"2"}' and not ligado from public.admin_programas_faturacao() where programa = 'moloni');
end $$;
reset role;
rollback;
