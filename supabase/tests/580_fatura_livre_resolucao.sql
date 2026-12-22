-- Dados para a fatura e livre resolução dos pagamentos por referência.
\set ON_ERROR_STOP on
create function pg_temp.as_user(u uuid, aal text default 'aal2') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin execute q; return false; exception when others then return true; end $$;
grant execute on all functions in schema pg_temp to public;

begin;
do $$ begin
  assert public.nif_pt_valido('123456789') and public.nif_pt_valido('508025338') and public.nif_pt_valido('980000009');
  assert not public.nif_pt_valido('123456780') and not public.nif_pt_valido('400000000') and not public.nif_pt_valido('12345678')
    and not public.nif_pt_valido('') and not public.nif_pt_valido('12345678a') and public.nif_pt_valido(null) = false;
  -- Terça 22/12: o 14.º dia é terça 5/1. Sábado 19/12: 2/1 é sábado, passa para segunda 4/1.
  assert public.fim_livre_resolucao('2026-12-22 13:00+00') = '2027-01-05 23:59:59+00';
  assert public.fim_livre_resolucao('2026-12-19 13:00+00') = '2027-01-04 23:59:59+00';
  assert public.fim_livre_resolucao('2026-12-20 13:00+00') = '2027-01-04 23:59:59+00';
  -- 18/12: o 14.º dia é 1/1 (feriado, sexta), passa para segunda 4/1. 11/12: 25/12, passa para segunda 28/12.
  assert public.fim_livre_resolucao('2026-12-18 13:00+00') = '2027-01-04 23:59:59+00';
  assert public.fim_livre_resolucao('2026-12-11 13:00+00') = '2026-12-28 23:59:59+00';
  assert public.fim_livre_resolucao('2026-07-01 23:30+00') = '2026-07-16 22:59:59+00', 'dia de Lisboa no verão';
end $$;
insert into auth.users (id, email) values ('00000000-0000-0000-0000-0000000580a1', 'admin@x.pt'), ('00000000-0000-0000-0000-0000000580b2', 'b@x.pt'),
  ('00000000-0000-0000-0000-0000000580c3', 'c@x.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000580a1', 'Admin', 'A', '1990-01-01', 'admin_580'),
  ('00000000-0000-0000-0000-0000000580b2', 'Rui', 'Costa', '1990-01-01', 'rui_580'),
  ('00000000-0000-0000-0000-0000000580c3', 'Outro', 'C', '1990-01-01', 'outro_580');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000580a1');
insert into public.addresses (user_id, pais, rua, numero, localidade, regiao, codigo_postal)
  select id, 'PT', 'Rua A', '1', 'Lisboa', 'Lisboa', '1000-001' from public.profiles where nome_publico like '%\_580';
insert into public.pagamentos_referencia (id, user_id, plano, periodo, valor_cents, metodo, fornecedor, modo, estado, criado_em, pago_em) values
  ('LM000000058001', '00000000-0000-0000-0000-0000000580b2', 'pro', 'mensal', 1490, 'mbway', 'ifthenpay', 'real', 'pago', now() - interval '1 day', now() - interval '1 day'),
  ('LM000000058002', '00000000-0000-0000-0000-0000000580b2', 'pro', 'mensal', 1490, 'mbway', 'ifthenpay', 'real', 'pago', now() - interval '20 days', now() - interval '20 days'),
  ('LM000000058003', '00000000-0000-0000-0000-0000000580b2', 'pro', 'mensal', 1490, 'multibanco', 'eupago', 'teste', 'pago', now() - interval '2 days', now() - interval '2 days'),
  ('LM000000058004', '00000000-0000-0000-0000-0000000580b2', 'pro', 'mensal', 1490, 'multibanco', 'ifthenpay', 'real', 'pendente', now(), null);

select pg_temp.as_user('00000000-0000-0000-0000-0000000580b2', 'aal1');
do $$ begin
  assert public.guardar_dados_fatura('123456780') = 'nif' and public.guardar_dados_fatura('PT 123 456 789', 'X') = 'nome';
  assert public.guardar_dados_fatura('', 'Costa Lda') = 'nif', 'nome sem NIF não se perde em silêncio';
  assert public.guardar_dados_fatura('PT 123 456 789', '  Costa   Lda. ') = 'ok';
  assert (select (numero, nome, tipo) = ('123456789', 'Costa Lda.', 'NIF') from public.billing_details);
  assert public.guardar_dados_fatura('508025338', '') = 'ok';
  assert (select nome is null from public.billing_details);
  assert pg_temp.fails($q$insert into public.billing_details (user_id, tipo, numero, validado_por) values (auth.uid(), 'NIF', '1', 'digito')$q$);
  assert pg_temp.fails($q$select public.marcar_fatura_referencia('LM000000058001', 'FT 1/1')$q$);
  assert (select count(*) from public.admin_faturas()) = 0;
  -- Livre resolução: só dos pagos, no prazo e uma vez.
  assert (select resolucao_ate is not null from public.meus_pagamentos_referencia() where id = 'LM000000058001');
  assert (select count(*) from public.meus_pagamentos_referencia() where resolucao_ate is not null) = 2;
  assert public.pedir_livre_resolucao('LM000000058001', 'lixo') = 'email';
  assert public.pedir_livre_resolucao('LM000000058002', 'b@x.pt') = 'prazo';
  assert public.pedir_livre_resolucao('LM000000058004', 'b@x.pt') = 'nao_existe';
  assert public.pedir_livre_resolucao('LM000000058001', ' B@x.pt ') = 'ok';
  assert public.pedir_livre_resolucao('LM000000058001', 'b@x.pt') = 'repetido';
  assert (select resolucao_em is not null and resolucao_ate is null from public.meus_pagamentos_referencia() where id = 'LM000000058001');
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000580c3');
do $$ begin assert public.pedir_livre_resolucao('LM000000058003', 'c@x.pt') = 'nao_existe', 'de outro piloto'; end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select public.pedir_livre_resolucao('LM000000058003', 'c@x.pt')$q$) and pg_temp.fails($q$select public.guardar_dados_fatura('')$q$);
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000580a1');
do $$ declare a record; begin
  assert (select count(*) from public.admin_faturas()) = 2, 'só os pagos a sério';
  select * into a from public.admin_faturas() where id = 'LM000000058001';
  assert a.nome = 'Rui Costa' and a.nif = '508025338' and a.email = 'b@x.pt' and a.morada like 'Rua A 1, 1000-001 Lisboa, %';
  assert public.marcar_fatura_referencia('LM000000058001', ' FT 2026/12 ') and not public.marcar_fatura_referencia('LM000000058003', 'FT 1');
  assert pg_temp.fails($q$select public.marcar_fatura_referencia('LM000000058002', '<b>')$q$);
  assert (select fatura_numero = 'FT 2026/12' and fatura_em is not null from public.admin_faturas() where id = 'LM000000058001');
  select * into a from public.anomalias_pagamento() where motivo = 'livre_resolucao';
  assert a.detalhe ->> 'email' = 'b@x.pt' and a.detalhe ->> 'pedido' = 'LM000000058001' and a.detalhe ? 'devolver_ate';
  assert public.resolver_anomalia_pagamento(a.id);
  assert (select count(*) from public.avisos where tipo = 'livre_resolucao' and modulo = 'admin') = 1, 'aviso no sino';
  assert pg_temp.fails($q$select public.marcar_fatura_referencia('LM000000058002', 'ft 2026/12')$q$), 'número repetido';
  assert (select not detalhe ? 'email' from public.anomalias_pagamento(true) where motivo = 'livre_resolucao');
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000580a1', 'aal1');
do $$ begin
  assert (select count(*) from public.admin_faturas()) = 0 and pg_temp.fails($q$select public.marcar_fatura_referencia('LM000000058001', 'FT 1')$q$);
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000580b2', 'aal1');
do $$ begin assert public.guardar_dados_fatura('') = 'apagado'; assert not exists (select 1 from public.billing_details); end $$;
do $$ begin assert public.guardar_dados_fatura('508025338', 'Costa Lda') = 'ok'; end $$;
reset role;
-- Apagar a conta: a compra por faturar fica com os dados; a já faturada e as de teste não.
do $$ begin
  perform public.preparar_apagar_conta('00000000-0000-0000-0000-0000000580b2');
  delete from auth.users where id = '00000000-0000-0000-0000-0000000580b2';
  assert (select array_agg(id) from public.pagamentos_referencia where fatura_dados is not null) = array['LM000000058002'];
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000580a1');
do $$ begin
  assert (select (nome, nif, email) = ('Costa Lda', '508025338', 'b@x.pt') and morada like 'Rua A 1%' from public.admin_faturas() where id = 'LM000000058002');
  assert (select nome is null from public.admin_faturas() where id = 'LM000000058001');
  assert public.marcar_fatura_referencia('LM000000058002', 'FT 2026/13');
  assert (select nome is null and nif is null from public.admin_faturas() where id = 'LM000000058002'), 'faturada: dados apagados';
end $$;
reset role;
rollback;
select 'Fatura e livre resolução: todos os testes passaram' as resultado;
