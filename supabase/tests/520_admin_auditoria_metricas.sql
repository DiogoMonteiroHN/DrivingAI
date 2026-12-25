-- Super Admin → Auditoria e Métricas: só o Super Admin com 2FA lê; piloto, anónimo e um admin
-- sem 2FA não chegam a nada; cada alteração no Super Admin fica registada (quem, quando, o
-- quê, antes/depois só do que mudou, sem segredos nem dados pessoais); ninguém muda nem apaga
-- o registo, salvo a retenção de 24 meses; as métricas só contam o que existe.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal2') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
-- Como o servidor (postgres) mas com a sessão de alguém (para escrever direto nas tabelas).
create function pg_temp.claims(u uuid, aal text default 'aal2') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', case when u is null then '' else json_build_object('sub', u, 'aal', aal)::text end, true);
end $$;
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
-- Últimas linhas de uma área (lidas como postgres).
-- security definer: o Super Admin já não lê a tabela direto (só pela função da página).
create function pg_temp.n(p_area text) returns int language sql security definer as $$
  select count(*)::int from public.admin_auditoria where area = p_area
$$;
create function pg_temp.aud() returns setof public.admin_auditoria language sql security definer as $$
  select * from public.admin_auditoria
$$;
create function pg_temp.ultima(p_area text) returns public.admin_auditoria language sql security definer as $$
  select * from public.admin_auditoria where area = p_area order by id desc limit 1
$$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.sqlstate(text), pg_temp.claims(uuid, text),
  pg_temp.n(text), pg_temp.ultima(text), pg_temp.aud() to public;

begin;
insert into auth.users (id, email) values
  ('00000000-0000-0000-0000-0000000520a1', 'chefe520@exemplo.pt'),
  ('00000000-0000-0000-0000-0000000520b1', 'piloto520@exemplo.pt'),
  ('00000000-0000-0000-0000-0000000520b2', 'beta520@exemplo.pt'),
  ('00000000-0000-0000-0000-0000000520b3', 'novo520@exemplo.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000520a1', 'Ana', 'Admin', '1980-01-01', 'adm_520'),
  ('00000000-0000-0000-0000-0000000520b1', 'Rui', 'Piloto', '1990-01-01', 'rui_520'),
  ('00000000-0000-0000-0000-0000000520b2', 'Bia', 'Beta', '1991-01-01', 'bia_520'),
  ('00000000-0000-0000-0000-0000000520b3', 'Rita', 'Nova', '1992-01-01', 'rita_520');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000520a1');

-- O servidor (sem sessão) a juntar um Super Admin: fica registado, com feito_por vazio.
do $$
declare a public.admin_auditoria;
begin
  a := pg_temp.ultima('super_admins');
  assert a.id is not null, 'novo super admin não registado';
  assert a.feito_por is null, 'super admin pelo servidor devia ter feito_por vazio';
  assert a.acao = 'criar', 'ação do super admin';
  assert a.utilizadores = array['00000000-0000-0000-0000-0000000520a1'::uuid], 'conta do super admin';
  assert not (a.depois ? 'user_id'), 'id da conta no depois do super admin';
end $$;

-- ---------------------------------------------------------------------------------------------
-- Permissões: grants mínimos.
do $$ begin
  assert not has_function_privilege('anon', 'public.admin_auditoria_lista(text, text, date, date, boolean, bigint, int)', 'execute'), 'anon executa a lista';
  assert not has_function_privilege('anon', 'public.admin_metricas()', 'execute'), 'anon executa métricas';
  assert not has_function_privilege('anon', 'public.apagar_auditoria_antiga()', 'execute'), 'anon apaga auditoria';
  assert not has_function_privilege('authenticated', 'public.apagar_auditoria_antiga()', 'execute'), 'authenticated apaga auditoria';
  assert has_function_privilege('service_role', 'public.apagar_auditoria_antiga()', 'execute'), 'servidor sem retenção';
  assert not has_function_privilege('authenticated', 'public.auditar_alteracao_admin()', 'execute'), 'authenticated chama o trigger';
  assert not has_function_privilege('anon', 'public.auditar_alteracao_admin()', 'execute'), 'anon chama o trigger';
  assert not has_function_privilege('service_role', 'public.auditar_alteracao_admin()', 'execute'), 'servidor chama o trigger';
  assert not has_function_privilege('authenticated', 'public.auditoria_resumir(jsonb)', 'execute'), 'authenticated chama resumir';
  assert not has_function_privilege('authenticated', 'public.admin_auditoria_protegida()', 'execute'), 'authenticated chama a proteção';
  assert has_function_privilege('authenticated', 'public.admin_metricas()', 'execute'), 'admin sem métricas';
  assert has_function_privilege('authenticated', 'public.admin_auditoria_lista(text, text, date, date, boolean, bigint, int)', 'execute'), 'admin sem lista';
  assert not has_table_privilege('anon', 'public.admin_auditoria', 'select'), 'anon lê a tabela';
  assert not has_table_privilege('authenticated', 'public.admin_auditoria', 'insert'), 'authenticated insere';
  assert not has_table_privilege('authenticated', 'public.admin_auditoria', 'update'), 'authenticated muda';
  assert not has_table_privilege('authenticated', 'public.admin_auditoria', 'delete'), 'authenticated apaga';
  assert not has_table_privilege('authenticated', 'public.admin_auditoria', 'truncate'), 'authenticated trunca';
  assert not has_table_privilege('service_role', 'public.admin_auditoria', 'insert'), 'servidor insere à mão';
  assert not has_table_privilege('service_role', 'public.admin_auditoria', 'update'), 'servidor muda';
  assert not has_table_privilege('service_role', 'public.admin_auditoria', 'delete'), 'servidor apaga';
  assert not has_table_privilege('service_role', 'public.admin_auditoria', 'truncate'), 'servidor trunca';
  assert not has_table_privilege('service_role', 'public.super_admins', 'truncate'), 'servidor trunca super_admins';
  assert not has_table_privilege('service_role', 'public.debrief_config', 'truncate'), 'servidor trunca debrief_config';
  assert not has_table_privilege('authenticated', 'public.linguas', 'truncate'), 'authenticated trunca línguas';
  assert (select relrowsecurity from pg_class where oid = 'public.admin_auditoria'::regclass), 'sem RLS';
  -- Funções security definer com search_path vazio.
  assert (select bool_and(p.prosecdef and p.proconfig = array['search_path=""'])
            from pg_proc p where p.oid in ('public.admin_metricas()'::regprocedure,
              'public.admin_auditoria_lista(text, text, date, date, boolean, bigint, int)'::regprocedure,
              'public.auditar_alteracao_admin()'::regprocedure, 'public.apagar_auditoria_antiga()'::regprocedure)),
    'função sem security definer ou search_path vazio';
end $$;

-- Piloto normal: nada.
select pg_temp.as_user('00000000-0000-0000-0000-0000000520b1');
do $$ begin
  assert pg_temp.sqlstate('select public.admin_metricas()') = '42501', 'piloto lê métricas';
  assert pg_temp.sqlstate('select * from public.admin_auditoria_lista()') = '42501', 'piloto lê a auditoria (lista)';
  assert pg_temp.sqlstate($q$select * from public.admin_auditoria_lista('linguas')$q$) = '42501', 'piloto filtra a auditoria';
  assert not exists (select 1 from public.admin_auditoria), 'piloto lê a tabela de auditoria';
  assert pg_temp.sqlstate('select public.apagar_auditoria_antiga()') = '42501', 'piloto corre a retenção';
  assert pg_temp.sqlstate($q$insert into public.admin_auditoria (feito_por, acao, area) values (auth.uid(), 'mudar', 'linguas')$q$) = '42501', 'piloto escreve auditoria';
  assert pg_temp.sqlstate('delete from public.admin_auditoria') = '42501', 'piloto apaga auditoria';
  assert pg_temp.sqlstate($q$update public.admin_auditoria set alvo = 'x'$q$) = '42501', 'piloto muda auditoria';
  assert pg_temp.sqlstate('truncate public.admin_auditoria') = '42501', 'piloto trunca auditoria';
  assert pg_temp.sqlstate($q$select public.auditoria_resumir('"x"')$q$) = '42501', 'piloto chama resumir';
  assert pg_temp.sqlstate($q$select public.definir_precos_custos(1, 1)$q$) = '42501', 'piloto muda preços';
  assert pg_temp.sqlstate($q$select public.criar_lingua('it-IT', 'it', 'Italiano')$q$) = '42501', 'piloto cria língua';
end $$;
reset role;

-- Anónimo: nada.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate('select public.admin_metricas()') = '42501', 'anon lê métricas';
  assert pg_temp.sqlstate('select * from public.admin_auditoria_lista()') = '42501', 'anon lê a auditoria';
  assert pg_temp.sqlstate('select 1 from public.admin_auditoria') = '42501', 'anon lê a tabela';
  assert pg_temp.sqlstate('select public.apagar_auditoria_antiga()') = '42501', 'anon corre a retenção';
  assert pg_temp.sqlstate($q$insert into public.admin_auditoria (feito_por, acao) values (null, 'mudar')$q$) = '42501', 'anon escreve';
end $$;
reset role;

-- Super Admin SEM 2FA (aal1): nada, e nada se regista.
select pg_temp.as_user('00000000-0000-0000-0000-0000000520a1', 'aal1');
do $$ begin
  assert pg_temp.sqlstate('select public.admin_metricas()') = '42501', 'admin sem 2FA lê métricas';
  assert pg_temp.sqlstate('select * from public.admin_auditoria_lista()') = '42501', 'admin sem 2FA lê a auditoria';
  assert not exists (select 1 from public.admin_auditoria), 'admin sem 2FA lê a tabela';
  assert pg_temp.sqlstate($q$select public.definir_precos_custos(1, 1)$q$) = '42501', 'admin sem 2FA muda preços';
end $$;
reset role;
select pg_temp.claims('00000000-0000-0000-0000-0000000520a1', 'aal1');
update public.custos_precos set eur_por_gb_mes = 9 where id;
do $$ begin
  assert pg_temp.n('custos') = 0, 'alteração sem 2FA ficou registada como Super Admin';
end $$;
update public.custos_precos set eur_por_gb_mes = null where id;
select pg_temp.claims(null);
-- Piloto a escrever (como o servidor faria por ele): não é do Super Admin, não se regista.
select pg_temp.claims('00000000-0000-0000-0000-0000000520b1');
insert into public.beta_inscricoes (user_id, jogos, motivo, consentimento_em)
  values ('00000000-0000-0000-0000-0000000520b2', array['f1-25'], 'Quero testar: o meu segredo 520', now());
do $$ begin
  assert pg_temp.n('beta') = 0, 'inscrição de piloto ficou registada';
end $$;
select pg_temp.claims(null);

-- ---------------------------------------------------------------------------------------------
-- Super Admin com 2FA: cada alteração fica registada.
select pg_temp.as_user('00000000-0000-0000-0000-0000000520a1');

-- Custos.
select public.definir_precos_custos(0.021, 0.3);
do $$
declare a public.admin_auditoria;
begin
  a := pg_temp.ultima('custos');
  assert pg_temp.n('custos') = 1, 'custos: uma linha';
  assert a.feito_por = '00000000-0000-0000-0000-0000000520a1', 'custos: quem';
  assert a.acao = 'mudar', 'custos: ação';
  assert a.feito_em <= now() and a.feito_em > now() - interval '1 minute', 'custos: quando';
  assert a.antes = '{"eur_por_gb_mes": null, "eur_por_mil_caracteres": null}'::jsonb, 'custos: antes ' || a.antes::text;
  assert a.depois = '{"eur_por_gb_mes": 0.0210, "eur_por_mil_caracteres": 0.3000}'::jsonb, 'custos: depois ' || a.depois::text;
  assert a.alvo is null, 'custos: alvo de tabela de uma linha';
end $$;
-- O mesmo valor outra vez não é uma alteração.
select public.definir_precos_custos(0.021, 0.3);
do $$ begin
  assert pg_temp.n('custos') = 1, 'gravar o mesmo valor ficou registado';
end $$;

-- Línguas: criar e mudar o estado.
select public.criar_lingua('it-IT', 'it', 'Italiano');
select public.definir_estado_lingua('it-IT', 'beta');
do $$
declare a public.admin_auditoria;
begin
  assert pg_temp.n('linguas') = 2, 'línguas: duas linhas';
  a := pg_temp.ultima('linguas');
  assert a.acao = 'mudar' and a.alvo = 'it-IT', 'línguas: ação/alvo';
  assert a.antes = '{"estado": "em-preparacao"}'::jsonb, 'línguas: antes ' || a.antes::text;
  assert a.depois = '{"estado": "beta"}'::jsonb, 'línguas: depois';
  assert exists (select 1 from pg_temp.aud() where area = 'linguas' and acao = 'criar'
                   and depois ->> 'nome' = 'Italiano' and antes is null), 'línguas: criar';
  assert not exists (select 1 from pg_temp.aud() where area = 'linguas' and (depois ? 'atualizado_por' or depois ? 'atualizado_em')),
    'línguas: autor/hora no depois';
end $$;

-- Países (fora da UE).
select public.mudar_estado_pais('GB', 'espera');
do $$
declare a public.admin_auditoria;
begin
  a := pg_temp.ultima('paises');
  assert pg_temp.n('paises') = 1, 'países: uma linha';
  assert a.alvo = 'GB' and a.acao = 'mudar', 'países: alvo';
  assert a.antes = '{"estado": "fechado"}'::jsonb and a.depois = '{"estado": "espera"}'::jsonb, 'países: antes/depois';
end $$;

-- Dados da empresa: textos longos resumidos.
select public.definir_empresa('LapsMate 520', '123456789', repeat('Rua comprida ', 20), 'geral@exemplo.pt', 'rgpd@exemplo.pt', 'Centro de Arbitragem');
do $$
declare a public.admin_auditoria;
begin
  a := pg_temp.ultima('empresa');
  assert pg_temp.n('empresa') = 1, 'empresa: uma linha';
  assert a.depois ->> 'nome' = 'LapsMate 520', 'empresa: nome';
  assert char_length(a.depois ->> 'morada') = 121 and a.depois ->> 'morada' like '%…', 'empresa: morada não resumida';
  assert not (a.depois ? 'id'), 'empresa: id da linha única';
end $$;

-- Voz: voz por língua, modelo e chave (a chave nunca aparece).
select public.definir_voz_lingua('pt-PT', 'Voz520abcdEF', 'Engenheiro');
select public.definir_modelo_voz('eleven_v3');
select public.definir_chave_elevenlabs('ChaveSecreta520ElevenLabsXYZ');
do $$
declare a public.admin_auditoria;
begin
  assert pg_temp.n('voz') = 1, 'voz: uma linha';
  a := pg_temp.ultima('voz');
  assert a.alvo = 'pt-PT' and a.depois ->> 'voz_id' = 'Voz520abcdEF', 'voz: depois';
  assert pg_temp.n('voz_modelo') = 2, 'voz_modelo: modelo e chave';
  a := pg_temp.ultima('voz_modelo');
  assert a.depois ? 'chave_em' and not (a.depois ? 'modelo'), 'chave: só a hora muda';
  assert not exists (select 1 from pg_temp.aud()
                      where coalesce(antes::text, '') || coalesce(depois::text, '') like '%ChaveSecreta520%'),
    'a chave da ElevenLabs foi para o registo';
end $$;

-- IA: chave da Anthropic, código do servidor e modelo (nunca a chave nem o sha256 do código).
select public.definir_chave_anthropic('sk-ant-segredo520abcdefghijklmnop');
create temp table token520 as select public.gerar_token_debrief() as t;
select public.definir_modelo_debrief('claude-opus-5-6');
do $$
declare a public.admin_auditoria;
begin
  assert pg_temp.n('ia') = 3, 'ia: três linhas, deu ' || pg_temp.n('ia');
  assert not exists (select 1 from pg_temp.aud() where area = 'ia' and (antes ? 'token_sha256' or depois ? 'token_sha256')),
    'ia: sha256 do código no registo';
  assert not exists (select 1 from pg_temp.aud()
                      where coalesce(antes::text, '') || coalesce(depois::text, '') like '%sk-ant-%'), 'ia: chave no registo';
  assert not exists (select 1 from pg_temp.aud(), token520
                      where coalesce(antes::text, '') || coalesce(depois::text, '') like '%' || t || '%'), 'ia: código no registo';
  assert exists (select 1 from pg_temp.aud() where area = 'ia' and depois ? 'token_em'), 'ia: código gerado sem registo';
  a := pg_temp.ultima('ia');
  assert a.depois = '{"modelo": "claude-opus-5-6"}'::jsonb, 'ia: modelo ' || a.depois::text;
end $$;

-- Desafio semanal: criar, mudar e apagar.
select public.definir_desafio_semanal((date_trunc('week', now() at time zone 'utc')::date + 14), 'f1-25', 'Monza', 'F1', 'seco', 60000);
select public.definir_desafio_semanal((date_trunc('week', now() at time zone 'utc')::date + 14), 'f1-25', 'Spa', 'F1', 'seco', 60000);
select public.apagar_desafio_semanal((date_trunc('week', now() at time zone 'utc')::date + 14));
do $$
declare a public.admin_auditoria;
begin
  assert pg_temp.n('desafios') = 3, 'desafios: três linhas';
  a := pg_temp.ultima('desafios');
  assert a.acao = 'apagar' and a.depois is null and a.antes ->> 'pista' = 'Spa', 'desafios: apagar';
  assert a.alvo = (date_trunc('week', now() at time zone 'utc')::date + 14)::text, 'desafios: alvo = semana';
  assert exists (select 1 from pg_temp.aud() where area = 'desafios' and acao = 'mudar'
                   and antes = '{"pista": "Monza"}'::jsonb and depois = '{"pista": "Spa"}'::jsonb), 'desafios: mudar só a pista';
  assert not exists (select 1 from pg_temp.aud() where area = 'desafios' and (depois ? 'criado_por' or antes ? 'criado_por')),
    'desafios: criado_por no registo';
end $$;

-- Campeonato e ronda (apagar o campeonato regista as rondas que caem com ele).
create temp table camp520 as
  select public.criar_campeonato('Taça 520', 'f1-25', 'F1', array['PT'], null, null, array[25, 18], 3) as id;
select public.definir_ronda_campeonato((select id from camp520), 1, 'Portimão', 'seco', now() + interval '2 days', now() + interval '3 days', 60000);
select public.apagar_campeonato((select id from camp520));
do $$
declare cid text := (select id::text from camp520);
begin
  assert exists (select 1 from pg_temp.aud() where area = 'campeonatos' and acao = 'criar' and alvo = cid
                   and depois ->> 'nome' = 'Taça 520'), 'campeonatos: criar';
  assert exists (select 1 from pg_temp.aud() where area = 'campeonatos' and acao = 'apagar' and alvo = cid),
    'campeonatos: apagar';
  assert exists (select 1 from pg_temp.aud() where area = 'campeonato_rondas' and acao = 'criar' and alvo = cid || '/1'),
    'rondas: criar';
  assert exists (select 1 from pg_temp.aud() where area = 'campeonato_rondas' and acao = 'apagar' and alvo = cid || '/1'),
    'rondas: apagar em cascata';
end $$;

-- Beta: decidir (sem o motivo nem os jogos do piloto; a conta vai para "utilizadores").
select public.beta_decidir('bia_520', 'ativo', ((now() at time zone 'utc')::date + 30));
do $$
declare a public.admin_auditoria;
begin
  assert pg_temp.n('beta') = 1, 'beta: uma linha';
  a := pg_temp.ultima('beta');
  assert a.acao = 'mudar' and a.depois ->> 'estado' = 'ativo' and a.antes ->> 'estado' = 'pendente', 'beta: estado';
  assert a.depois ? 'acesso_ate', 'beta: acesso_ate';
  assert a.utilizadores = array['00000000-0000-0000-0000-0000000520b2'::uuid], 'beta: conta';
  assert not (a.depois ? 'motivo' or a.depois ? 'jogos' or a.depois ? 'user_id' or a.antes ? 'motivo'), 'beta: dados pessoais';
  assert (a.antes::text || a.depois::text) not like '%segredo 520%', 'beta: motivo no registo';
  assert a.alvo is null, 'beta: alvo devia estar vazio';
end $$;

-- Feedback da beta visto: só a hora, nunca o texto.
reset role;
insert into public.beta_feedback (user_id, area, texto) values ('00000000-0000-0000-0000-0000000520b2', 'app', 'Texto privado 520');
create temp table fb520 as select max(id) as id from public.beta_feedback;
grant select on fb520 to public;
select pg_temp.as_user('00000000-0000-0000-0000-0000000520a1');
select public.beta_feedback_visto((select id from fb520));
do $$
declare a public.admin_auditoria;
begin
  a := pg_temp.ultima('beta_feedback');
  assert a.id is not null and a.depois ? 'visto_em', 'feedback: visto';
  assert (coalesce(a.antes::text, '') || a.depois::text) not like '%Texto privado%', 'feedback: texto no registo';
  assert not (a.depois ? 'area'), 'feedback: só visto_em';
end $$;

-- Pagamentos: resolver uma anomalia (sem o detalhe do Stripe).
reset role;
insert into public.pagamentos_anomalias (evento_id, user_id, motivo, detalhe)
  values ('evt_520abc', '00000000-0000-0000-0000-0000000520b1', 'reembolso', '{"cus": "cus_segredo520"}');
create temp table an520 as select max(id) as id from public.pagamentos_anomalias;
grant select on an520 to public;
select pg_temp.as_user('00000000-0000-0000-0000-0000000520a1');
select public.resolver_anomalia_pagamento((select id from an520));
do $$
declare a public.admin_auditoria;
begin
  a := pg_temp.ultima('pagamentos');
  assert a.id is not null and a.depois ? 'resolvida_em' and a.antes ? 'resolvida_em', 'pagamentos: resolvida';
  assert (coalesce(a.antes::text, '') || a.depois::text) not like '%cus_segredo520%', 'pagamentos: detalhe no registo';
  assert (coalesce(a.antes::text, '') || a.depois::text) not like '%evt_520%', 'pagamentos: evento no registo';
  assert a.utilizadores = array['00000000-0000-0000-0000-0000000520b1'::uuid], 'pagamentos: conta';
end $$;

-- ---------------------------------------------------------------------------------------------
-- A lista (o que a página mostra) e os filtros.
do $$
declare
  n int;
  primeiro bigint;
  r record;
begin
  select count(*) into n from public.admin_auditoria_lista(p_limite => 200);
  assert n = (select count(*) from pg_temp.aud()), 'lista: tudo ' || n;
  assert (select count(*) from public.admin_auditoria_lista(p_area => 'linguas')) = 2, 'lista: filtro área';
  assert (select count(*) from public.admin_auditoria_lista(p_acao => 'apagar')) >= 3, 'lista: filtro ação';
  assert (select bool_and(acao = 'apagar') from public.admin_auditoria_lista(p_acao => 'apagar')), 'lista: filtro ação mistura';
  assert (select count(*) from public.admin_auditoria_lista(p_desde => (now() at time zone 'utc')::date + 1)) = 0, 'lista: desde amanhã';
  assert (select count(*) from public.admin_auditoria_lista(p_ate => (now() at time zone 'utc')::date - 1)) = 0, 'lista: até ontem';
  assert (select count(*) from public.admin_auditoria_lista(p_desde => (now() at time zone 'utc')::date,
                                                            p_ate => (now() at time zone 'utc')::date, p_limite => 200)) = n,
    'lista: hoje';
  assert (select count(*) from public.admin_auditoria_lista(p_limite => 3)) = 3, 'lista: limite';
  assert (select count(*) from public.admin_auditoria_lista(p_limite => 100000)) <= 200, 'lista: limite máximo';
  assert (select count(*) from public.admin_auditoria_lista(p_limite => -5)) = 1, 'lista: limite mínimo';
  select max(id) into primeiro from public.admin_auditoria_lista(p_limite => 1);
  assert primeiro = (select max(id) from pg_temp.aud()), 'lista: mais recente primeiro';
  assert (select count(*) from public.admin_auditoria_lista(p_antes_de => primeiro, p_limite => 200)) = n - 1, 'lista: página seguinte';
  assert (select bool_and(id < primeiro) from public.admin_auditoria_lista(p_antes_de => primeiro)), 'lista: página sem repetir';
  -- Só as minhas: tudo menos o super admin criado pelo servidor.
  assert (select count(*) from public.admin_auditoria_lista(p_so_meu => true, p_limite => 200)) = n - 1, 'lista: só as minhas';
  select * into r from public.admin_auditoria_lista(p_area => 'super_admins');
  assert r.pelo_servidor and r.feito_por_nome is null and r.contas = 1, 'lista: pelo servidor';
  select * into r from public.admin_auditoria_lista(p_area => 'custos');
  assert r.feito_por_nome = 'adm_520' and not r.pelo_servidor, 'lista: nome de quem fez';
  assert pg_temp.sqlstate($q$select * from public.admin_auditoria_lista(p_area => 'x; drop')$q$) = '22023', 'lista: área inválida';
  assert pg_temp.sqlstate($q$select * from public.admin_auditoria_lista(p_acao => 'A B')$q$) = '22023', 'lista: ação inválida';
  assert pg_temp.sqlstate($q$select * from public.admin_auditoria_lista(p_desde => '2026-12-10', p_ate => '2026-12-01')$q$) = '22023',
    'lista: período ao contrário';
  assert (select count(*) from public.admin_auditoria_lista(p_area => 'nada_disto')) = 0, 'lista: área desconhecida';
end $$;
-- A lista não devolve o resumo da pesquisa nem os ids das contas.
do $$ begin
  assert not exists (select 1 from information_schema.routines r
                       join information_schema.parameters p on p.specific_name = r.specific_name
                      where r.routine_name = 'admin_auditoria_lista' and p.parameter_mode = 'OUT'
                        and p.parameter_name in ('termo_sha256', 'utilizadores', 'feito_por')), 'lista devolve dados a mais';
end $$;

-- O Super Admin lê a tabela (RLS), mas não muda nem apaga.
do $$ begin
  assert exists (select 1 from public.admin_auditoria), 'admin não lê a tabela (RLS)';
  assert pg_temp.sqlstate($q$update public.admin_auditoria set alvo = 'x'$q$) = '42501', 'admin muda o registo';
  assert pg_temp.sqlstate('delete from public.admin_auditoria') = '42501', 'admin apaga o registo';
  assert pg_temp.sqlstate($q$insert into public.admin_auditoria (feito_por, acao, area) values (auth.uid(), 'mudar', 'linguas')$q$) = '42501',
    'admin escreve no registo à mão';
  assert pg_temp.sqlstate('select public.apagar_auditoria_antiga()') = '42501', 'admin corre a retenção';
end $$;
reset role;

-- ---------------------------------------------------------------------------------------------
-- Imutável também para o servidor; só a retenção de 24 meses apaga.
-- Ninguém escreve uma linha com data antiga: a hora é sempre a de agora.
insert into public.admin_auditoria (feito_por, acao, area, alvo, feito_em) values
  ('00000000-0000-0000-0000-0000000520a1', 'mudar', 'linguas', 'antiga?', now() - interval '25 months');
do $$ begin
  assert (select feito_em from public.admin_auditoria where alvo = 'antiga?') = now(), 'linha com data antiga';
end $$;
-- Para testar a retenção, linhas antigas a sério (só neste teste, desligando a hora forçada).
alter table public.admin_auditoria disable trigger admin_auditoria_agora;
insert into public.admin_auditoria (feito_por, acao, area, alvo, feito_em) values
  ('00000000-0000-0000-0000-0000000520a1', 'mudar', 'linguas', 'velha', now() - interval '25 months'),
  ('00000000-0000-0000-0000-0000000520a1', 'mudar', 'linguas', 'quase', now() - interval '23 months');
alter table public.admin_auditoria enable trigger admin_auditoria_agora;
do $$ begin
  assert pg_temp.sqlstate($q$update public.admin_auditoria set alvo = 'y' where alvo = 'velha'$q$) = '42501', 'servidor muda o registo';
  assert pg_temp.sqlstate($q$delete from public.admin_auditoria where alvo = 'quase'$q$) = '42501', 'servidor apaga o registo';
  assert pg_temp.sqlstate($q$delete from public.admin_auditoria where alvo = 'velha'$q$) = '42501', 'servidor apaga fora da retenção';
  assert pg_temp.sqlstate('truncate public.admin_auditoria') = '42501', 'servidor trunca o registo';
  -- Mesmo com a marca da retenção, uma linha recente não se apaga.
  perform set_config('lapsmate.retencao_auditoria', 'sim', true);
  assert pg_temp.sqlstate($q$delete from public.admin_auditoria where alvo = 'quase'$q$) = '42501', 'marca da retenção apaga linha recente';
  perform set_config('lapsmate.retencao_auditoria', '', true);
end $$;
set local role service_role;
do $$ begin
  assert pg_temp.sqlstate($q$delete from public.admin_auditoria where alvo = 'velha'$q$) = '42501', 'service_role apaga direto';
  assert pg_temp.sqlstate($q$insert into public.admin_auditoria (feito_por, acao, area) values ('00000000-0000-0000-0000-0000000520b1', 'apagar', 'ia')$q$) = '42501',
    'service_role forja uma linha';
  assert pg_temp.sqlstate($q$update public.admin_auditoria set alvo = 'x'$q$) = '42501', 'service_role muda';
  assert pg_temp.sqlstate('truncate public.admin_auditoria') = '42501', 'service_role trunca';
  perform set_config('lapsmate.retencao_auditoria', 'sim', true);
  assert pg_temp.sqlstate($q$delete from public.admin_auditoria where alvo = 'velha'$q$) = '42501', 'service_role apaga com a marca';
  perform set_config('lapsmate.retencao_auditoria', '', true);
  assert public.apagar_auditoria_antiga() = 1, 'retenção: devia apagar 1';
end $$;
reset role;
do $$ begin
  assert not exists (select 1 from public.admin_auditoria where alvo = 'velha'), 'retenção não apagou a velha';
  assert exists (select 1 from public.admin_auditoria where alvo = 'quase'), 'retenção apagou a recente';
  assert exists (select 1 from public.admin_auditoria where area = 'custos'), 'retenção apagou o resto';
  assert coalesce(current_setting('lapsmate.retencao_auditoria', true), '') = '', 'marca da retenção ficou ligada';
  assert pg_temp.sqlstate($q$delete from public.admin_auditoria where alvo = 'quase'$q$) = '42501', 'depois da retenção apaga';
  -- Formas inválidas.
  assert pg_temp.sqlstate($q$insert into public.admin_auditoria (feito_por, acao) values (null, 'mudar')$q$) = '23514',
    'linha sem autor fora de super_admins';
  assert pg_temp.sqlstate($q$insert into public.admin_auditoria (feito_por, acao) values ('00000000-0000-0000-0000-0000000520a1', 'outra')$q$) = '23514',
    'ação desconhecida';
  assert pg_temp.sqlstate($q$insert into public.admin_auditoria (feito_por, acao, area) values ('00000000-0000-0000-0000-0000000520a1', 'mudar', 'Área!')$q$) = '23514',
    'área inválida';
  -- As ações do passo Países e Utilizadores continuam válidas.
  assert pg_temp.sqlstate($q$insert into public.admin_auditoria (feito_por, acao, alvo) values ('00000000-0000-0000-0000-0000000520a1', 'notas_pais', 'PT')$q$) is null,
    'ação notas_pais recusada';
end $$;
-- Linhas antigas sem área (pesquisa/ficha/notas) aparecem com a área certa.
select pg_temp.as_user('00000000-0000-0000-0000-0000000520a1');
do $$ begin
  assert exists (select 1 from public.admin_auditoria_lista(p_area => 'paises') where acao = 'notas_pais' and alvo = 'PT'),
    'notas_pais sem área não aparece em países';
end $$;
reset role;

-- Resumir.
do $$ begin
  assert public.auditoria_resumir('"curto"') = '"curto"', 'resumir: curto';
  assert char_length(public.auditoria_resumir(to_jsonb(repeat('a', 500))) #>> '{}') = 121, 'resumir: texto';
  assert public.auditoria_resumir(to_jsonb(array_fill(1, array[200]))) #>> '{}' like '(% caracteres)', 'resumir: lista grande';
  assert public.auditoria_resumir('[1, 2]') = '[1, 2]', 'resumir: lista pequena';
  assert public.auditoria_resumir('42') = '42', 'resumir: número';
  assert public.auditoria_resumir('null') = 'null', 'resumir: null';
end $$;

-- Todas as tabelas do Super Admin têm o trigger.
do $$ begin
  assert (select count(*) from pg_trigger t where t.tgfoid = 'public.auditar_alteracao_admin()'::regprocedure) = 21,
    'número de tabelas auditadas: ' || (select count(*) from pg_trigger t where t.tgfoid = 'public.auditar_alteracao_admin()'::regprocedure);
  assert exists (select 1 from pg_trigger where tgrelid = 'public.empresa'::regclass and tgname = 'auditoria_empresa'), 'empresa sem trigger';
  assert exists (select 1 from pg_trigger where tgrelid = 'public.super_admins'::regclass and tgname = 'auditoria_super_admins'), 'super_admins sem trigger';
  assert exists (select 1 from pg_trigger where tgrelid = 'public.debrief_config'::regclass and tgname = 'auditoria_ia'), 'ia sem trigger';
  assert exists (select 1 from pg_trigger where tgrelid = 'public.chamada_config'::regclass and tgname = 'auditoria_chamada'), 'conversa por voz sem trigger';
  assert exists (select 1 from pg_trigger where tgrelid = 'public.recompensas_config'::regclass and tgname = 'auditoria_recompensas'), 'recompensas sem trigger';
end $$;

-- ---------------------------------------------------------------------------------------------
-- Métricas: só contagens reais. Compara antes/depois de juntar dados conhecidos.
select pg_temp.as_user('00000000-0000-0000-0000-0000000520a1');
create temp table m0 as select public.admin_metricas() as m;
reset role;
do $$ begin
  assert (select m -> 'receita' from m0) = 'null'::jsonb, 'receita inventada';
  assert (select (m -> 'subscricoes' ->> 'modo_teste')::boolean from m0), 'sem aviso do modo de teste';
  assert (select jsonb_array_length(m -> 'utilizadores' -> 'por_dia') from m0) = 30, 'por_dia: 30 dias';
  assert (select jsonb_array_length(m -> 'utilizadores' -> 'por_semana') from m0) = 12, 'por_semana: 12 semanas';
  assert (select jsonb_array_length(m -> 'atividade' -> 'por_semana') from m0) = 12, 'atividade: 12 semanas';
  assert (select (m -> 'utilizadores' -> 'por_dia' -> 29 ->> 'dia')::date from m0) = (now() at time zone 'utc')::date, 'por_dia acaba hoje';
  assert (select extract(isodow from (m -> 'utilizadores' -> 'por_semana' -> 0 ->> 'semana')::date) from m0) = 1, 'semana começa à segunda';
  assert (select (m -> 'custos_30_dias' ->> 'eur_voz') is not null from m0), 'custo da voz com preço';
  -- Sem dados pessoais: nem ids, nem e-mails, nem nomes.
  assert (select m::text from m0) not like '%@%', 'métricas com e-mail';
  assert (select m::text from m0) not like '%0000-0000-0000%', 'métricas com ids';
  assert (select m::text from m0) not like '%_520%', 'métricas com nomes';
end $$;

-- Dados conhecidos: 1 conta nova hoje e outra há 10 dias, sessões e voltas, subscrições, beta.
update public.profiles set created_at = now() - interval '10 days' where id = '00000000-0000-0000-0000-0000000520b3';
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-00000052a001', '00000000-0000-0000-0000-0000000520b1', 'f1-25', 2025, 'Monza', 'F1', 'treino'),
  ('00000000-0000-0000-0000-00000052a002', '00000000-0000-0000-0000-0000000520b1', 'f1-25', 2025, 'Spa', 'F1', 'treino'),
  ('00000000-0000-0000-0000-00000052a003', '00000000-0000-0000-0000-0000000520b2', 'f1-25', 2025, 'Spa', 'F1', 'corrida');
update public.sessions set created_at = now() - interval '20 days' where id = '00000000-0000-0000-0000-00000052a003';
insert into public.laps (session_id, user_id, numero, tempo_ms) values
  ('00000000-0000-0000-0000-00000052a001', '00000000-0000-0000-0000-0000000520b1', 1, 80000),
  ('00000000-0000-0000-0000-00000052a001', '00000000-0000-0000-0000-0000000520b1', 2, 79000),
  ('00000000-0000-0000-0000-00000052a002', '00000000-0000-0000-0000-0000000520b1', 1, 81000);
insert into public.subscriptions (user_id, fornecedor, estado, plano, periodo, cancelar_no_fim) values
  ('00000000-0000-0000-0000-0000000520b2', 'stripe', 'ativa', 'pro', 'mensal', true),
  ('00000000-0000-0000-0000-0000000520b1', 'stripe', 'cancelada', 'pro', 'anual', false);
insert into public.uso_voz (user_id, dia, caracteres) values
  ('00000000-0000-0000-0000-0000000520b1', (now() at time zone 'utc')::date, 1000),
  ('00000000-0000-0000-0000-0000000520b1', (now() at time zone 'utc')::date - 40, 5000);
insert into public.crash_reports (device_id, versao, relatorio) values (repeat('a', 32), '1.0', '{}');
-- Conversas por voz: este mês, uma por acertar e uma que não chegou a ser; a do mês passado não conta.
insert into public.debrief_chamadas (user_id, lingua, estado, mes, prazo, segundos_reservados, eur_reservados, aviso_versao, aviso_em)
select '00000000-0000-0000-0000-0000000520b1', 'pt-PT', estado, (date_trunc('month', now() at time zone 'utc') - atras)::date, now(), 600, 1.1, '1', now()
from (values ('terminada', interval '0'), ('sem_efeito', interval '0'), ('liquidada', interval '1 month')) x (estado, atras);
insert into public.uso_chamada_total (mes, segundos, eur)
select (date_trunc('month', now() at time zone 'utc') - atras)::date, segundos, eur from (values (interval '0', 600, 1.1), (interval '1 month', 300, 0.5)) x (atras, segundos, eur);

select pg_temp.as_user('00000000-0000-0000-0000-0000000520a1');
create temp table m1 as select public.admin_metricas() as m;
reset role;
create temp table d as
  select m1.m as a, m0.m as b from m1, m0;
create function pg_temp.dif(caminho text[]) returns bigint language sql as $$
  select coalesce((a #>> caminho)::bigint, 0) - coalesce((b #>> caminho)::bigint, 0) from d
$$;
do $$ begin
  -- Utilizadores: a conta de há 10 dias saiu de hoje.
  assert pg_temp.dif('{utilizadores,total}') = 0, 'total mudou sem contas novas';
  assert pg_temp.dif('{utilizadores,por_dia,29,n}') = -1, 'hoje devia ter menos 1 conta';
  assert pg_temp.dif('{utilizadores,por_dia,19,n}') = 1, 'há 10 dias devia ter mais 1 conta';
  -- Atividade.
  assert pg_temp.dif('{atividade,sessoes_total}') = 3, 'sessões totais';
  assert pg_temp.dif('{atividade,voltas_total}') = 3, 'voltas totais';
  assert pg_temp.dif('{atividade,ativos_7_dias}') = 1, 'ativos 7 dias';
  assert pg_temp.dif('{atividade,ativos_30_dias}') = 2, 'ativos 30 dias';
  assert pg_temp.dif('{atividade,por_semana,11,sessoes}') = 2, 'sessões esta semana';
  assert pg_temp.dif('{atividade,por_semana,11,voltas}') = 3, 'voltas esta semana';
  assert pg_temp.dif('{atividade,por_semana,11,ativos}') = 1, 'ativos esta semana';
  -- Subscrições e churn.
  assert pg_temp.dif('{subscricoes,canceladas}') = 1, 'canceladas';
  assert pg_temp.dif('{subscricoes,a_cancelar_no_fim}') = 1, 'a cancelar no fim';
  assert (select count(*) from d, jsonb_array_elements(a -> 'subscricoes' -> 'por_estado') e
            where e ->> 'estado' = 'ativa' and e ->> 'plano' = 'pro' and e ->> 'periodo' = 'mensal') = 1, 'por estado';
  -- Beta → pago: a Bia (beta ativa) paga.
  -- (A beta da Bia foi aprovada antes da primeira leitura; a subscrição veio depois.)
  assert pg_temp.dif('{beta,passaram}') = 0, 'beta passaram mudou sem decisões';
  assert (select (a #>> '{beta,passaram}')::int from d) >= 1, 'beta passaram';
  assert pg_temp.dif('{beta,convertidos}') = 1, 'beta convertidos';
  assert (select (a #>> '{beta,por_estado,ativo}')::int from d) >= 1, 'beta por estado';
  -- Custos: só a voz dos últimos 30 dias, com o preço (0,3 € por mil).
  assert pg_temp.dif('{custos_30_dias,caracteres_voz}') = 1000, 'caracteres de voz (30 dias)';
  assert (select (a #>> '{custos_30_dias,eur_voz}')::numeric - coalesce((b #>> '{custos_30_dias,eur_voz}')::numeric, 0) from d) = 0.30,
    'custo da voz';
  -- Conversas por voz: segundos, euros e tetos deste mês.
  assert (select b -> 'chamadas_mes' from d) = '{"segundos": 0, "eur": 0, "chamadas": 0, "teto_segundos": 900, "teto_eur": 25.00}', (select b ->> 'chamadas_mes' from d);
  assert (select a -> 'chamadas_mes' from d) = '{"segundos": 600, "eur": 1.1, "chamadas": 1, "teto_segundos": 900, "teto_eur": 25.00}', (select a ->> 'chamadas_mes' from d);
  -- Saúde.
  assert pg_temp.dif('{saude,relatorios_erro_7_dias}') = 1, 'relatórios de erro';
  assert pg_temp.dif('{saude,anomalias_pagamento_abertas}') = 0, 'anomalias abertas (a do teste está resolvida)';
  assert (select a -> 'receita' from d) = 'null'::jsonb, 'receita apareceu';
end $$;

-- Sem preços, o custo fica vazio (nunca 0 inventado).
update public.custos_precos set eur_por_gb_mes = null, eur_por_mil_caracteres = null where id;
select pg_temp.as_user('00000000-0000-0000-0000-0000000520a1');
do $$ begin
  assert (public.admin_metricas() #> '{custos_30_dias,eur_voz}') = 'null'::jsonb, 'custo sem preço';
  assert (public.admin_metricas() #> '{custos_30_dias,eur_armazenamento_mes}') = 'null'::jsonb, 'armazenamento sem preço';
end $$;
reset role;

rollback;

select 'Auditoria e métricas do Super Admin: todos os testes passaram' as resultado;
