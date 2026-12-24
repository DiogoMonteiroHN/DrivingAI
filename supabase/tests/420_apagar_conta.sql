-- Apagar a conta (RGPD): o que acontece na base de dados. A parte do Stripe e do Storage
-- (API) testa-se na função (supabase/functions/apagar-conta/handler.test.ts).
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.fails(text) to public;

-- 1. Nenhuma tabela bloqueia o apagamento nem fica com o id do piloto: todas as chaves
--    estrangeiras para profiles/auth.users são `cascade` ou `set null`, e as `set null` são
--    só estas (decididas). Uma tabela nova que não siga isto faz falhar o teste.
do $$
declare
  fora text;
  nulas text;
begin
  select string_agg(c.conrelid::regclass::text, ', ') into fora
  from pg_constraint c
  where c.contype = 'f' and c.confrelid in ('public.profiles'::regclass, 'auth.users'::regclass)
    and c.confdeltype not in ('c', 'n');
  assert fora is null, 'chave estrangeira que bloqueia o apagamento da conta: ' || fora;

  select string_agg(c.conrelid::regclass::text || '.' || a.attname, ',' order by c.conrelid::regclass::text || '.' || a.attname) into nulas
  from pg_constraint c join pg_attribute a on a.attrelid = c.conrelid and a.attnum = any (c.conkey)
  where c.contype = 'f' and c.confrelid in ('public.profiles'::regclass, 'auth.users'::regclass)
    and c.confdeltype = 'n';
  assert nulas = 'beta_convites.criado_por,beta_registo.admin,chamada_config.atualizado_por,convites_equipa.usado_por,crash_reports.user_id,debrief_config.atualizado_por,'
    || 'empresa.atualizado_por,linguas.atualizado_por,pagamentos_anomalias.user_id,pagamentos_referencia.user_id,recompensas.convidado,voz_config.atualizado_por,voz_modelo.atualizado_por',
    'colunas set null mudaram (rever o que fica depois de apagar a conta): ' || nulas;
end $$;

-- 2. Colunas uuid sem chave estrangeira (não se apagam sozinhas): só as conhecidas.
do $$
declare v text;
begin
  select string_agg(c.table_name || '.' || c.column_name, ',' order by c.table_name || '.' || c.column_name) into v
  from information_schema.columns c
  join pg_tables t on t.schemaname = c.table_schema and t.tablename = c.table_name
  where c.table_schema = 'public' and c.data_type = 'uuid'
    and not exists (
      select 1 from pg_constraint k join pg_attribute a on a.attrelid = k.conrelid and a.attnum = any (k.conkey)
      where k.contype in ('f', 'p') and k.conrelid = format('public.%I', c.table_name)::regclass and a.attname = c.column_name);
  -- faturas_emitidas.* e programas_faturacao.conta são códigos nossos (tentativa e conta do programa), não de pessoas.
  assert v = 'admin_auditoria.feito_por,app_dispositivos.session_id,campeonatos.criado_por,countries.aberto_por,country_changes.feito_por,desafios_semanais.criado_por,faturas_emitidas.conta,faturas_emitidas.tentativa,metodos_pagamento_pais.atualizado_por,pais_notas.atualizado_por,precos_planos.criado_por,programas_faturacao.conta,super_admins.fator',
    'coluna uuid nova sem chave estrangeira (decidir o que acontece ao apagar a conta): ' || v;
end $$;

-- 3. Permissões: só o servidor prepara, lista ficheiros e lê o estado; o piloto só vê o resumo.
do $$ begin
  assert not has_function_privilege('authenticated', 'public.preparar_apagar_conta(uuid)', 'execute');
  assert not has_function_privilege('anon', 'public.preparar_apagar_conta(uuid)', 'execute');
  assert not has_function_privilege('authenticated', 'public.ficheiros_da_conta(uuid, int)', 'execute');
  assert not has_function_privilege('authenticated', 'public.apagar_conta_estado(uuid)', 'execute');
  assert not has_function_privilege('authenticated', 'public.sucessor_equipa(uuid, uuid)', 'execute');
  assert not has_function_privilege('anon', 'public.apagar_conta_resumo()', 'execute');
  assert has_function_privilege('authenticated', 'public.apagar_conta_resumo()', 'execute');
  assert has_function_privilege('service_role', 'public.preparar_apagar_conta(uuid)', 'execute');
  assert has_function_privilege('service_role', 'public.ficheiros_da_conta(uuid, int)', 'execute');
  assert has_function_privilege('service_role', 'public.apagar_conta_estado(uuid)', 'execute');
end $$;

-- Dados: Ana (a) é dona da Equipa A com Carla (c, entrou primeiro, já é dona da Equipa C),
-- Bruno (b) e Duarte (d, saiu). Eva (e) é dona sozinha da Equipa E.
begin;
insert into auth.users (id, email) values
  ('00000000-0000-0000-0000-0000000042a0', 'Ana.Apagar@Exemplo.pt'),
  ('00000000-0000-0000-0000-0000000042b0', 'bruno@exemplo.pt'),
  ('00000000-0000-0000-0000-0000000042c0', 'carla@exemplo.pt'),
  ('00000000-0000-0000-0000-0000000042d0', 'duarte@exemplo.pt'),
  ('00000000-0000-0000-0000-0000000042e0', 'eva@exemplo.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000042a0', 'Ana', 'A', '1990-01-01', 'ana_apaga'),
  ('00000000-0000-0000-0000-0000000042b0', 'Bruno', 'B', '1990-01-01', 'bruno_fica'),
  ('00000000-0000-0000-0000-0000000042c0', 'Carla', 'C', '1990-01-01', 'carla_fica'),
  ('00000000-0000-0000-0000-0000000042d0', 'Duarte', 'D', '1990-01-01', 'duarte_saiu'),
  ('00000000-0000-0000-0000-0000000042e0', 'Eva', 'E', '1990-01-01', 'eva_sozinha');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles
where id::text like '00000000-0000-0000-0000-0000000042_0';
insert into public.teams (id, nome, owner_id, created_at) values
  ('00000000-0000-0000-0000-0000000042fa', 'Equipa A', '00000000-0000-0000-0000-0000000042a0', now() - interval '3 days'),
  ('00000000-0000-0000-0000-0000000042fc', 'Equipa C', '00000000-0000-0000-0000-0000000042c0', now() - interval '3 days'),
  ('00000000-0000-0000-0000-0000000042fe', 'Equipa E', '00000000-0000-0000-0000-0000000042e0', now() - interval '3 days');
insert into public.team_members (team_id, user_id, papel, joined_at, left_at) values
  ('00000000-0000-0000-0000-0000000042fa', '00000000-0000-0000-0000-0000000042a0', 'dono', now() - interval '3 days', null),
  ('00000000-0000-0000-0000-0000000042fa', '00000000-0000-0000-0000-0000000042d0', 'membro', now() - interval '3 days', now() - interval '1 day'),
  ('00000000-0000-0000-0000-0000000042fa', '00000000-0000-0000-0000-0000000042c0', 'membro', now() - interval '2 days', null),
  ('00000000-0000-0000-0000-0000000042fa', '00000000-0000-0000-0000-0000000042b0', 'membro', now() - interval '1 day', null),
  ('00000000-0000-0000-0000-0000000042fc', '00000000-0000-0000-0000-0000000042c0', 'dono', now() - interval '3 days', null),
  ('00000000-0000-0000-0000-0000000042fe', '00000000-0000-0000-0000-0000000042e0', 'dono', now() - interval '3 days', null);
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000042a1', '00000000-0000-0000-0000-0000000042a0', 'f1-25', 2026, 'pista:5', 'f1', 'treino'),
  ('00000000-0000-0000-0000-0000000042b1', '00000000-0000-0000-0000-0000000042b0', 'f1-25', 2026, 'pista:5', 'f1', 'treino');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-0000000042a1', '00000000-0000-0000-0000-0000000042a0', 1, 90000, true),
  ('00000000-0000-0000-0000-0000000042a1', '00000000-0000-0000-0000-0000000042a0', 2, 90500, true),
  ('00000000-0000-0000-0000-0000000042b1', '00000000-0000-0000-0000-0000000042b0', 1, 91000, true);
insert into public.radio_messages (session_id, user_id, origem, texto) values
  ('00000000-0000-0000-0000-0000000042a1', '00000000-0000-0000-0000-0000000042a0', 'piloto', 'só da Ana');
insert into public.subscriptions (user_id, fornecedor, estado, plano, stripe_subscription_id, stripe_customer_id) values
  ('00000000-0000-0000-0000-0000000042a0', 'stripe', 'ativa', 'equipa', 'sub_AnaApagar1', 'cus_AnaApagar1');
insert into public.stripe_clientes (user_id, customer_id) values ('00000000-0000-0000-0000-0000000042a0', 'cus_AnaApagar1');
insert into public.crash_reports (device_id, user_id, versao, relatorio) values
  (repeat('cd', 16), '00000000-0000-0000-0000-0000000042a0', '0.1.0', '{}');
insert into public.country_waitlist (email, country) values ('ana.apagar@exemplo.pt', 'US'), ('outra@exemplo.pt', 'US');
-- Avisos: dos colegas sobre a Ana (apagam-se) e um de outro tipo (fica).
insert into public.avisos (user_id, tipo, modulo, dados) values
  ('00000000-0000-0000-0000-0000000042b0', 'equipa_entrou', 'equipa', '{"nome": "Ana_Apaga"}'),
  ('00000000-0000-0000-0000-0000000042b0', 'equipa_entrou', 'equipa', '{"nome": "carla_fica"}'),
  ('00000000-0000-0000-0000-0000000042b0', 'pc_ligado', 'pcs', '{}');
-- Ficheiros (no Storage a sério a função apaga-os pela API; aqui só se lista).
insert into storage.objects (bucket_id, name) values
  ('laps', '00000000-0000-0000-0000-0000000042a0/00000000-0000-0000-0000-0000000042a1/1.zst'),
  ('laps', '00000000-0000-0000-0000-0000000042a0/00000000-0000-0000-0000-0000000042a1/2.zst'),
  ('clips', '00000000-0000-0000-0000-0000000042a0/c1.mp4'),
  ('laps', '00000000-0000-0000-0000-0000000042b0/00000000-0000-0000-0000-0000000042b1/1.zst'),
  ('voz-cache', '00000000-0000-0000-0000-0000000042a0/nao-e-da-conta.ogg');

-- 4. O resumo que a Ana vê: o nome a escrever, quem fica com a equipa (o Bruno: a Carla
--    entrou antes mas já tem equipa) e a subscrição. Ninguém mais vê o resumo dela.
select pg_temp.as_user('00000000-0000-0000-0000-0000000042a0');
do $$
declare r jsonb := public.apagar_conta_resumo();
begin
  assert r ->> 'nome_publico' = 'ana_apaga', 'nome público: ' || r::text;
  assert r -> 'equipas' = '[{"nome": "Equipa A", "passa_para": "bruno_fica"}]'::jsonb, 'equipas: ' || r::text;
  assert r -> 'subscricao' ->> 'plano' = 'equipa' and r -> 'subscricao' ->> 'estado' = 'ativa', 'subscrição: ' || r::text;
  assert pg_temp.fails($q$select public.preparar_apagar_conta('00000000-0000-0000-0000-0000000042a0')$q$), 'o piloto não prepara';
  assert pg_temp.fails($q$select * from public.ficheiros_da_conta('00000000-0000-0000-0000-0000000042a0', 10)$q$), 'o piloto não lista';
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select public.apagar_conta_resumo()$q$), 'anónimo não vê resumo';
end $$;
reset role;

-- 5. Ficheiros: só laps/<uid>/ e clips/<uid>/ do próprio, aos bocados.
do $$ begin
  assert (select count(*) from public.ficheiros_da_conta('00000000-0000-0000-0000-0000000042a0', 100)) = 3, 'três ficheiros da Ana';
  assert (select count(*) from public.ficheiros_da_conta('00000000-0000-0000-0000-0000000042a0', 2)) = 2, 'limite';
  assert not exists (select 1 from public.ficheiros_da_conta('00000000-0000-0000-0000-0000000042a0', 100) f
                     where f.bucket = 'voz-cache' or f.nome like '%42b0%'), 'nada de outros nem de outros buckets';
  assert (select count(*) from public.ficheiros_da_conta(null, 100)) = 0, 'sem utilizador, nada';
end $$;

-- 6. Estado para a função: nome público, cliente e subscrição.
do $$
declare r jsonb := public.apagar_conta_estado('00000000-0000-0000-0000-0000000042a0');
begin
  assert r = '{"nome_publico": "ana_apaga", "cliente": "cus_AnaApagar1", "subscricao": "sub_AnaApagar1", "estado": "ativa"}'::jsonb, r::text;
end $$;

-- 7. Preparar: a equipa passa ao Bruno, o e-mail sai da lista de espera (sem olhar a
--    maiúsculas), os avisos com o nome dela apagam-se; repetir não faz nada.
do $$
declare
  r jsonb;
  outros bigint := (select count(*) from public.avisos where lower(dados ->> 'nome') is distinct from 'ana_apaga');
begin
  assert exists (select 1 from public.avisos where dados ->> 'nome' = 'Ana_Apaga'), 'há avisos com o nome dela';
  r := public.preparar_apagar_conta('00000000-0000-0000-0000-0000000042a0');
  assert r -> 'equipas' = '[{"equipa": "00000000-0000-0000-0000-0000000042fa", "acao": "passou", "para": "00000000-0000-0000-0000-0000000042b0"}]'::jsonb, r::text;
  assert (r ->> 'lista_espera')::int = 1, r::text;
  assert (select owner_id from public.teams where id = '00000000-0000-0000-0000-0000000042fa') = '00000000-0000-0000-0000-0000000042b0';
  assert (select papel from public.team_members where team_id = '00000000-0000-0000-0000-0000000042fa'
          and user_id = '00000000-0000-0000-0000-0000000042b0') = 'dono';
  assert (select papel = 'membro' and left_at is not null from public.team_members
          where team_id = '00000000-0000-0000-0000-0000000042fa' and user_id = '00000000-0000-0000-0000-0000000042a0');
  assert (select count(*) from public.country_waitlist where email = 'outra@exemplo.pt') = 1, 'outros e-mails ficam';
  assert (select count(*) from public.avisos) = outros, format('só os avisos com o nome dela saem: %s em vez de %s', (select count(*) from public.avisos), outros);
  assert not exists (select 1 from public.avisos where dados ->> 'nome' ilike 'ana_apaga');
  r := public.preparar_apagar_conta('00000000-0000-0000-0000-0000000042a0');
  assert r = '{"equipas": [], "lista_espera": 0, "convites_beta": 0}'::jsonb, 'repetir: ' || r::text;
end $$;

-- 8. Apagar no Auth (o que a função faz no fim): tudo o que é da Ana desaparece, a equipa
--    fica com o Bruno e a Carla, o relatório de erro fica sem dono, nada dos outros muda.
delete from auth.users where id = '00000000-0000-0000-0000-0000000042a0';
do $$
declare
  k record;
  n bigint;
begin
  for k in
    select c.conrelid::regclass as tabela, a.attname as coluna
    from pg_constraint c join pg_attribute a on a.attrelid = c.conrelid and a.attnum = any (c.conkey)
    where c.contype = 'f' and c.confrelid in ('public.profiles'::regclass, 'auth.users'::regclass)
  loop
    execute format('select count(*) from %s where %I = %L', k.tabela, k.coluna, '00000000-0000-0000-0000-0000000042a0') into n;
    assert n = 0, format('%s.%s ainda tem a Ana', k.tabela, k.coluna);
  end loop;
  assert (select count(*) from public.team_members where team_id = '00000000-0000-0000-0000-0000000042fa' and left_at is null) = 2;
  assert (select count(*) from public.crash_reports where device_id = repeat('cd', 16) and user_id is null) = 1;
  assert (select count(*) from public.laps where user_id = '00000000-0000-0000-0000-0000000042b0') = 1, 'voltas do Bruno ficam';
  assert (select count(*) from public.sessions where user_id = '00000000-0000-0000-0000-0000000042b0') = 1;
end $$;

-- 9. Dona sozinha: a equipa é apagada. Sem outra saída, a equipa passa a quem já é dono de
--    outra (a Carla), em vez de se apagar com os membros lá dentro.
do $$
declare r jsonb;
begin
  r := public.preparar_apagar_conta('00000000-0000-0000-0000-0000000042e0');
  assert r -> 'equipas' -> 0 ->> 'acao' = 'apagada', r::text;
  assert not exists (select 1 from public.teams where id = '00000000-0000-0000-0000-0000000042fe');
  -- Equipa A agora é do Bruno, com a Carla (dona da Equipa C) como único outro membro.
  r := public.preparar_apagar_conta('00000000-0000-0000-0000-0000000042b0');
  assert r -> 'equipas' -> 0 ->> 'para' = '00000000-0000-0000-0000-0000000042c0', r::text;
  assert (select count(*) from public.teams where owner_id = '00000000-0000-0000-0000-0000000042c0') = 2;
end $$;
rollback;

-- 10. R1 (10_rls.sql) continua: apagar o dono sem preparar também não falha (cascata).
begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000042f0');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000042f0', 'Fred', 'F', '1990-01-01', 'fred_dono');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
values ('00000000-0000-0000-0000-0000000042f0', 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT');
insert into public.teams (nome, owner_id) values ('Equipa F', '00000000-0000-0000-0000-0000000042f0');
do $$ begin
  assert not pg_temp.fails($q$delete from auth.users where id = '00000000-0000-0000-0000-0000000042f0'$q$), 'R1';
end $$;
rollback;

select 'Apagar a conta: todos os testes passaram';
