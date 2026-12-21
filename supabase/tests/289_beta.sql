-- 4.7 Beta fechada: inscrição, decisão do Super Admin (com registo), acesso às funções pagas
-- só enquanto ativo, feedback só para quem está na beta.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal2') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate || ':' || sqlerrm;
end $$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.erro(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000289a1'), ('00000000-0000-0000-0000-0000000289a2'),
  ('00000000-0000-0000-0000-0000000289ad');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000289a1', 'A', 'A', '1990-01-01', 'beta_ana'),
  ('00000000-0000-0000-0000-0000000289a2', 'B', 'B', '1990-01-01', 'beta_bruno'),
  ('00000000-0000-0000-0000-0000000289ad', 'S', 'S', '1990-01-01', 'beta_admin');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000289ad');

-- Sem acesso direto às tabelas.
select pg_temp.as_user('00000000-0000-0000-0000-0000000289a1');
do $$ begin
  assert pg_temp.erro('select * from public.beta_inscricoes') like '42501%', 'tabela fechada';
  assert pg_temp.erro('select * from public.beta_feedback') like '42501%', 'feedback fechado';
  assert pg_temp.erro('select * from public.beta_registo') like '42501%', 'registo fechado';
  assert pg_temp.erro('select public.na_beta(auth.uid())') like '42501%', 'na_beta interna';
  assert pg_temp.erro('select public.tem_plano_pago(auth.uid())') like '42501%', 'tem_plano_pago interna';
end $$;

-- Inscrição: consentimento obrigatório, jogos válidos, motivo limpo e curto.
do $$ begin
  assert pg_temp.erro($q$select public.inscrever_beta(array['f1-25'], '', false)$q$) like '%consentimento%', 'sem consentimento';
  assert pg_temp.erro($q$select public.inscrever_beta(array['gt7'], '', true)$q$) like '%jogos%', 'jogo inválido';
  assert pg_temp.erro($q$select public.inscrever_beta(array[]::text[], '', true)$q$) like '%jogos%', 'sem jogos';
  assert pg_temp.erro($q$select public.inscrever_beta(array['acc'], repeat('a', 501), true)$q$) like '%motivo%', 'motivo longo';
  assert pg_temp.erro($q$select public.inscrever_beta(array['acc'], E'ola\u202Eaaa', true)$q$) like '%motivo%', 'bidi';
  assert public.inscrever_beta(array['iracing', 'f1-25', 'f1-25'], '  quero ajudar  ', true) = 'pendente', 'inscrita';
  assert (select jogos = array['f1-25', 'iracing'] and motivo = 'quero ajudar' and estado = 'pendente'
    from public.minha_beta()), 'dados guardados sem repetidos';
  assert public.inscrever_beta(array['acc'], '', true) = 'pendente', 'pode corrigir enquanto pendente';
  assert (select jogos = array['acc'] from public.minha_beta()), 'corrigido';
  -- Ainda não está na beta: sem feedback.
  assert pg_temp.erro($q$select public.enviar_feedback_beta('app', 'olá')$q$) like '%fora%', 'pendente sem feedback';
  -- Não é admin.
  assert pg_temp.erro('select * from public.beta_lista()') like '42501%', 'piloto não lista';
  assert pg_temp.erro($q$select public.beta_decidir('beta_ana', 'ativo', current_date + 30)$q$) like '42501%', 'piloto não decide';
  assert pg_temp.erro('select * from public.beta_feedbacks()') like '42501%', 'piloto não vê feedback';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000289a2');
do $$ begin
  assert public.inscrever_beta(array['acc'], '', true) = 'pendente', 'bruno inscrito';
end $$;
reset role;

-- Admin sem 2FA não passa.
select pg_temp.as_user('00000000-0000-0000-0000-0000000289ad', 'aal1');
do $$ begin
  assert pg_temp.erro('select * from public.beta_lista()') like '42501%', 'admin sem 2FA';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000289ad');
do $$ begin
  assert (select count(*) from public.beta_lista('pendente')) = 2, 'dois pendentes';
  assert pg_temp.erro($q$select public.beta_decidir('beta_ana', 'ativo', current_date)$q$) like '%data%', 'data no passado';
  assert pg_temp.erro($q$select public.beta_decidir('beta_ana', 'ativo', current_date + 400)$q$) like '%data%', 'data longe';
  assert pg_temp.erro($q$select public.beta_decidir('beta_ana', 'pendente', null)$q$) like '%estado%', 'estado inválido';
  assert public.beta_decidir('BETA_ANA', 'ativo', current_date + 30), 'ana aceite';
  assert public.beta_decidir('beta_bruno', 'recusado', null), 'bruno recusado';
  assert not public.beta_decidir('ninguem', 'ativo', current_date + 30), 'nome inexistente';
  assert public.beta_decidir('beta_ana', 'ativo', current_date + 60), 'ana prolongada';
end $$;
reset role;
do $$ begin
  assert (select string_agg(acao, ',' order by id) from public.beta_registo) = 'ativo,recusado,prolongado', 'registo';
  assert (select count(*) from public.beta_registo where admin = '00000000-0000-0000-0000-0000000289ad') = 3, 'quem decidiu';
  assert public.tem_plano_pago('00000000-0000-0000-0000-0000000289a1'), 'ana tem as funções pagas';
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000289a2'), 'bruno não';
  assert (select count(*) from public.avisos where user_id = '00000000-0000-0000-0000-0000000289a1'
    and tipo = 'beta_decisao' and modulo = 'plano' and dados ->> 'estado' = 'ativo') = 2, 'aviso à ana (aceite e prolongada)';
  assert (select dados ->> 'estado' from public.avisos where user_id = '00000000-0000-0000-0000-0000000289a2'
    and tipo = 'beta_decisao') = 'recusado', 'aviso ao bruno';
  assert (select acesso_ate from public.beta_inscricoes where user_id = '00000000-0000-0000-0000-0000000289a1')
    = (((now() at time zone 'UTC')::date + 61)::timestamp at time zone 'UTC'), 'fim às 00:00 UTC do dia seguinte';
  -- Não toca nas subscrições.
  assert (select count(*) from public.subscriptions where user_id in
    ('00000000-0000-0000-0000-0000000289a1', '00000000-0000-0000-0000-0000000289a2')) = 0, 'sem subscrição';
end $$;

-- Recusado não pode reinscrever-se por cima.
select pg_temp.as_user('00000000-0000-0000-0000-0000000289a2');
do $$ begin
  assert public.inscrever_beta(array['f1-25'], '', true) = 'recusado', 'fica recusado';
  assert pg_temp.erro($q$select public.enviar_feedback_beta('app', 'olá')$q$) like '%fora%', 'recusado sem feedback';
  -- Decisão documentada: quem foi recusado pode sair e voltar a inscrever-se (fica por decidir).
  assert public.sair_beta(), 'bruno sai';
  assert public.inscrever_beta(array['f1-25'], '', true) = 'pendente', 'volta a pendente';
  assert public.sair_beta(), 'bruno sai outra vez';
end $$;
reset role;

-- Feedback: área e texto válidos, 10 por dia.
select pg_temp.as_user('00000000-0000-0000-0000-0000000289a1');
do $$ begin
  assert pg_temp.erro($q$select public.enviar_feedback_beta('preco', 'olá')$q$) like '%area%', 'área inválida';
  assert pg_temp.erro($q$select public.enviar_feedback_beta('app', '   ')$q$) like '%texto%', 'vazio';
  assert pg_temp.erro($q$select public.enviar_feedback_beta('app', repeat('a', 2001))$q$) like '%texto%', 'longo';
  for i in 1..10 loop perform public.enviar_feedback_beta('engenheiro', 'nota ' || i); end loop;
  assert pg_temp.erro($q$select public.enviar_feedback_beta('app', 'mais uma')$q$) like '%muitos%', 'limite diário';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000289ad');
do $$ declare f bigint; begin
  assert (select count(*) from public.beta_feedbacks()) = 10, 'admin vê feedback';
  select id into f from public.beta_feedbacks() limit 1;
  assert public.beta_feedback_visto(f), 'marcado';
  assert not public.beta_feedback_visto(f), 'só uma vez';
  assert (select count(*) from public.beta_feedbacks()) = 9, 'por ver';
  assert (select count(*) from public.beta_feedbacks(true)) = 10, 'todos';
  assert (select feedbacks from public.beta_lista() where nome_publico = 'beta_ana') = 10, 'contagem na lista';
end $$;
reset role;

-- Acesso acaba na data.
update public.beta_inscricoes set acesso_ate = now() - interval '1 minute'
where user_id = '00000000-0000-0000-0000-0000000289a1';
do $$ begin
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000289a1'), 'expirado';
end $$;
update public.beta_inscricoes set acesso_ate = now() + interval '1 day'
where user_id = '00000000-0000-0000-0000-0000000289a1';

-- Terminar tira o acesso.
select pg_temp.as_user('00000000-0000-0000-0000-0000000289ad');
do $$ begin
  assert public.beta_decidir('beta_ana', 'terminado', null), 'terminado';
end $$;
reset role;
do $$ begin
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000289a1'), 'terminado sem acesso';
end $$;

-- Sair apaga a inscrição; o registo fica.
select pg_temp.as_user('00000000-0000-0000-0000-0000000289a1');
do $$ begin
  assert public.sair_beta(), 'saiu';
  assert (select count(*) from public.minha_beta()) = 0, 'apagada';
  assert not public.sair_beta(), 'nada para apagar';
end $$;
reset role;
do $$ begin
  assert (select count(*) from public.beta_registo) = 4, 'registo fica';
  assert (select count(*) from public.beta_feedback where user_id = '00000000-0000-0000-0000-0000000289a1') = 0, 'feedback apagado ao sair';
end $$;
-- Apagar a conta apaga o registo dessa pessoa.
delete from public.profiles where id = '00000000-0000-0000-0000-0000000289a2';
do $$ begin
  assert (select count(*) from public.beta_registo) = 3, 'registo apaga-se com a conta';
end $$;

select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.erro($q$select public.inscrever_beta(array['acc'], '', true)$q$) like '42501%', 'anon';
  assert pg_temp.erro('select * from public.minha_beta()') like '42501%', 'anon minha';
end $$;
reset role;
rollback;
