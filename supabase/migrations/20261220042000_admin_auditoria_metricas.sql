-- Super Admin → Auditoria e Métricas (PLANO §7E: "Segurança: registo de auditoria de cada
-- alteração" e "Métricas: utilizadores, conversões, receita, churn, custos de IA, saúde do
-- sistema").
--
-- Auditoria
-- - Uma só tabela, public.admin_auditoria, a mesma do passo "Países e Utilizadores"
--   (20261220039000, ramo passo/admin-paises-utilizadores): se essa migração já correu, aqui
--   só se alarga (colunas area/antes/depois e mais ações); se ainda não, cria-se igual.
--   ⚠️ Ordem: a 20261220039000 aplica-se ANTES desta (o create table dela não tem "if not
--   exists").
-- - Cada alteração feita por um Super Admin (com 2FA) nas tabelas do Super Admin fica
--   registada por um trigger: quem, quando, o quê (área e registo) e o antes/depois só das
--   colunas que mudaram, resumido (textos cortados a 120 caracteres, listas e objetos grandes
--   só com o tamanho). Assim nenhuma função existente muda e uma função nova que escreva
--   nestas tabelas fica auditada sem se lembrar disso.
-- - Nunca segredos: as chaves vão para o Vault (não há trigger lá); das tabelas só sai a
--   hora a que a chave/código mudou (chave_em, token_em), nunca token_sha256. Sem dados
--   pessoais: das tabelas de pilotos (beta, avaliações, anomalias) só entram as colunas de
--   decisão (estado, datas, publicar); o id da conta vai para "utilizadores" (para responder
--   "quem mexeu na minha conta?"), não para o texto.
-- - super_admins regista-se sempre, também quando é o servidor (feito_por vazio = servidor).
-- - Ninguém muda nem apaga linhas (nem o Super Admin nem o servidor). Única exceção, a
--   retenção: apagar_auditoria_antiga() apaga as linhas com mais de 24 meses (pg_cron, todos
--   os dias). Decisão do Claude (a mais conservadora que cobre um ano fiscal e uma
--   reclamação); o Diogo pode mudar o prazo.
-- - Leitura: só admin_auditoria_lista(), só Super Admin com 2FA, com filtros e páginas.
--
-- Métricas
-- - admin_metricas(): só contagens agregadas que a base de dados tem (sem ids, nomes nem
--   e-mails). Sem projeções. A receita fica vazia: o webhook do Stripe guarda o estado das
--   subscrições, não valores pagos (e só corre em modo de teste).

-- ---------------------------------------------------------------------------------------------
-- Tabela (igual à da 20261220039000, se ainda não existir).
create table if not exists public.admin_auditoria (
  id bigint generated always as identity primary key,
  feito_por uuid not null,
  acao text not null check (acao in ('pesquisar_utilizadores', 'ver_utilizador', 'notas_pais')),
  alvo text check (length(alvo) <= 40),
  termo_sha256 text check (termo_sha256 ~ '^[0-9a-f]{64}$'),
  utilizadores uuid[] not null default '{}' check (cardinality(utilizadores) <= 50),
  feito_em timestamptz not null default now()
);
create index if not exists admin_auditoria_feito_em on public.admin_auditoria (feito_em desc);
create index if not exists admin_auditoria_utilizadores on public.admin_auditoria using gin (utilizadores);
alter table public.admin_auditoria enable row level security;
revoke all on public.admin_auditoria from public, anon, authenticated;
do $$
begin
  if not exists (select 1 from pg_policies where schemaname = 'public' and tablename = 'admin_auditoria'
                   and policyname = 'auditoria: super admin lê') then
    create policy "auditoria: super admin lê" on public.admin_auditoria for select to authenticated
      using ((select public.is_super_admin()));
  end if;
end $$;

-- Ninguém escreve à mão, nem o servidor (service_role): só os triggers e as funções security
-- definer. Ler: só pela admin_auditoria_lista (que esconde os ids das contas e o resumo das
-- pesquisas); a leitura direta da tabela (da 20261220039000) deixa de existir.
revoke all on public.admin_auditoria from service_role;
revoke select on public.admin_auditoria from authenticated;

-- A hora é sempre a do momento (ninguém escreve linhas com data antiga).
create function public.admin_auditoria_agora() returns trigger
language plpgsql set search_path = '' as $$
begin
  new.feito_em := now();
  return new;
end $$;
revoke execute on function public.admin_auditoria_agora() from public, anon, authenticated, service_role;
create trigger admin_auditoria_agora before insert on public.admin_auditoria
  for each row execute function public.admin_auditoria_agora();

-- Alargar: mais ações, área, antes/depois. feito_por vazio = o servidor (só em super_admins).
alter table public.admin_auditoria alter column feito_por drop not null;
alter table public.admin_auditoria drop constraint if exists admin_auditoria_acao_check;
alter table public.admin_auditoria add constraint admin_auditoria_acao_check
  check (acao in ('pesquisar_utilizadores', 'ver_utilizador', 'notas_pais', 'criar', 'mudar', 'apagar'));
alter table public.admin_auditoria
  add column if not exists area text check (area ~ '^[a-z_]{2,40}$'),
  add column if not exists antes jsonb check (pg_column_size(antes) < 8192),
  add column if not exists depois jsonb check (pg_column_size(depois) < 8192);
alter table public.admin_auditoria drop constraint if exists admin_auditoria_feito_por_check;
alter table public.admin_auditoria add constraint admin_auditoria_feito_por_check
  check (feito_por is not null or coalesce(area, '') = 'super_admins');
create index if not exists admin_auditoria_area on public.admin_auditoria (area, feito_em desc);

-- Proteção: nunca se muda; só se apaga pela retenção (linhas com mais de 24 meses, dentro de
-- apagar_auditoria_antiga()). Substitui o trigger registo_imutavel da 20261220039000.
create function public.admin_auditoria_protegida() returns trigger
language plpgsql set search_path = '' as $$
begin
  if tg_op = 'DELETE' and current_setting('lapsmate.retencao_auditoria', true) = 'sim'
     and old.feito_em < now() - interval '24 months' then
    return old;
  end if;
  raise exception 'o registo de auditoria não se muda nem se apaga' using errcode = 'insufficient_privilege';
end $$;
revoke execute on function public.admin_auditoria_protegida() from public, anon, authenticated, service_role;
drop trigger if exists admin_auditoria_imutavel on public.admin_auditoria;
create trigger admin_auditoria_imutavel before update or delete on public.admin_auditoria
  for each row execute function public.admin_auditoria_protegida();
-- truncate não dispara triggers de linha: fechado à parte.
create trigger admin_auditoria_sem_truncate before truncate on public.admin_auditoria
  for each statement execute function public.admin_auditoria_protegida();

create function public.apagar_auditoria_antiga() returns int
language plpgsql security definer set search_path = '' as $$
declare n int;
begin
  perform set_config('lapsmate.retencao_auditoria', 'sim', true);
  delete from public.admin_auditoria a where a.feito_em < now() - interval '24 months';
  get diagnostics n = row_count;
  perform set_config('lapsmate.retencao_auditoria', '', true);
  return n;
end $$;
revoke execute on function public.apagar_auditoria_antiga() from public, anon, authenticated;
grant execute on function public.apagar_auditoria_antiga() to service_role;

do $$
begin
  if exists (select 1 from pg_available_extensions where name = 'pg_cron') then
    create extension if not exists pg_cron;
    execute $c$select cron.schedule('apagar-auditoria-antiga', '29 3 * * *',
      'select public.apagar_auditoria_antiga()')$c$;
  end if;
exception when others then
  raise warning 'pg_cron indisponível: agendar apagar_auditoria_antiga() à mão';
end $$;

-- ---------------------------------------------------------------------------------------------
-- Resumo de um valor: textos até 120 caracteres; listas/objetos grandes só com o tamanho.
create function public.auditoria_resumir(v jsonb) returns jsonb
language sql immutable set search_path = '' as $$
  select case
    when jsonb_typeof(v) = 'string' and char_length(v #>> '{}') > 120
      then to_jsonb(left(v #>> '{}', 120) || '…')
    when jsonb_typeof(v) in ('object', 'array') and char_length(v::text) > 300
      then to_jsonb('(' || char_length(v::text) || ' caracteres)')
    else v
  end
$$;
revoke execute on function public.auditoria_resumir(jsonb) from public, anon, authenticated;

-- Trigger genérico. Argumentos: área; colunas da chave (separadas por vírgula, '' = tabela de
-- uma linha); coluna com o id da conta ('' = nenhuma); colunas a esconder; colunas a mostrar
-- (se não for '', só estas entram, além da chave).
create function public.auditar_alteracao_admin() returns trigger
language plpgsql security definer set search_path = '' as $$
declare
  v_area text := tg_argv[0];
  v_chave text[] := coalesce(string_to_array(nullif(tg_argv[1], ''), ','), '{}');
  v_col_conta text := nullif(tg_argv[2], '');
  v_esconder text[] := array['atualizado_por', 'atualizado_em', 'criado_por', 'aberto_por']
                       || coalesce(string_to_array(nullif(tg_argv[3], ''), ','), '{}');
  v_mostrar text[] := string_to_array(nullif(tg_argv[4], ''), ',');
  quem uuid := (select auth.uid());
  velho jsonb := case when tg_op <> 'INSERT' then to_jsonb(old) end;
  novo jsonb := case when tg_op <> 'DELETE' then to_jsonb(new) end;
  linha jsonb := coalesce(novo, velho);
  v_antes jsonb;
  v_depois jsonb;
  v_alvo text;
  v_contas uuid[] := '{}';
begin
  -- Só o que um Super Admin (com 2FA) faz. super_admins: sempre (também o servidor).
  if v_area <> 'super_admins' and (quem is null or not public.is_super_admin()) then
    return null;
  end if;
  if v_col_conta is not null then
    v_esconder := v_esconder || v_col_conta;
    if linha ->> v_col_conta is not null then
      v_contas := array[(linha ->> v_col_conta)::uuid];
    end if;
  end if;

  select jsonb_object_agg(e.key, public.auditoria_resumir(e.value)) into v_antes
    from jsonb_each(velho) e
   where e.key <> all (v_esconder) and (v_mostrar is null or e.key = any (v_mostrar || v_chave))
     and (tg_op <> 'UPDATE' or e.value is distinct from novo -> e.key);
  select jsonb_object_agg(e.key, public.auditoria_resumir(e.value)) into v_depois
    from jsonb_each(novo) e
   where e.key <> all (v_esconder) and (v_mostrar is null or e.key = any (v_mostrar || v_chave))
     and (tg_op <> 'UPDATE' or e.value is distinct from velho -> e.key);
  -- Gravar o mesmo valor (ou só a hora/autor) não é uma alteração.
  if tg_op = 'UPDATE' and v_antes is null and v_depois is null then
    return null;
  end if;

  select left(string_agg(linha ->> k, '/' order by o), 40) into v_alvo
    from unnest(v_chave) with ordinality as c(k, o);

  insert into public.admin_auditoria (feito_por, acao, area, alvo, antes, depois, utilizadores)
  values (quem, case tg_op when 'INSERT' then 'criar' when 'UPDATE' then 'mudar' else 'apagar' end,
          v_area, v_alvo, v_antes, v_depois, v_contas);
  return null;
end $$;
revoke execute on function public.auditar_alteracao_admin() from public, anon, authenticated, service_role;

-- As tabelas que o Super Admin muda (Línguas, Países, Desafios, Campeonatos, Beta, Dados da
-- empresa, Voz, IA, Custos, Pagamentos, Avaliações) e a lista de Super Admins.
create trigger auditoria_linguas after insert or update or delete on public.linguas
  for each row execute function public.auditar_alteracao_admin('linguas', 'codigo', '', '', '');
create trigger auditoria_paises after update of estado on public.countries
  for each row execute function public.auditar_alteracao_admin('paises', 'code', '', '', 'estado');
create trigger auditoria_desafios after insert or update or delete on public.desafios_semanais
  for each row execute function public.auditar_alteracao_admin('desafios', 'semana', '', 'id', '');
create trigger auditoria_campeonatos after insert or update or delete on public.campeonatos
  for each row execute function public.auditar_alteracao_admin('campeonatos', 'id', '', '', '');
create trigger auditoria_campeonato_rondas after insert or update or delete on public.campeonato_rondas
  for each row execute function public.auditar_alteracao_admin('campeonato_rondas', 'campeonato_id,numero', '', '', '');
create trigger auditoria_beta after insert or update or delete on public.beta_inscricoes
  for each row execute function public.auditar_alteracao_admin('beta', '', 'user_id', '', 'estado,acesso_ate,decidido_em');
create trigger auditoria_beta_feedback after update of visto_em on public.beta_feedback
  for each row execute function public.auditar_alteracao_admin('beta_feedback', 'id', 'user_id', '', 'visto_em');
create trigger auditoria_empresa after insert or update or delete on public.empresa
  for each row execute function public.auditar_alteracao_admin('empresa', '', '', 'id', '');
create trigger auditoria_voz after insert or update or delete on public.voz_config
  for each row execute function public.auditar_alteracao_admin('voz', 'lingua', '', '', '');
create trigger auditoria_voz_modelo after insert or update or delete on public.voz_modelo
  for each row execute function public.auditar_alteracao_admin('voz_modelo', '', '', 'id', '');
create trigger auditoria_ia after insert or update or delete on public.debrief_config
  for each row execute function public.auditar_alteracao_admin('ia', '', '', 'id,token_sha256', '');
create trigger auditoria_custos after insert or update or delete on public.custos_precos
  for each row execute function public.auditar_alteracao_admin('custos', '', '', 'id', '');
create trigger auditoria_pagamentos after update of resolvida_em on public.pagamentos_anomalias
  for each row execute function public.auditar_alteracao_admin('pagamentos', 'id', 'user_id', '', 'motivo,resolvida_em');
create trigger auditoria_avaliacoes after insert or update or delete on public.avaliacoes_revistas
  for each row execute function public.auditar_alteracao_admin('avaliacoes', '', 'user_id', '', 'publicar,consentimento_em');
create trigger auditoria_super_admins after insert or update or delete on public.super_admins
  for each row execute function public.auditar_alteracao_admin('super_admins', '', 'user_id', '', 'criado_em');

-- truncate salta os triggers de linha: ninguém trunca as tabelas auditadas.
revoke truncate on public.linguas, public.countries, public.desafios_semanais, public.campeonatos,
  public.campeonato_rondas, public.beta_inscricoes, public.beta_feedback, public.empresa, public.voz_config,
  public.voz_modelo, public.debrief_config, public.custos_precos, public.pagamentos_anomalias,
  public.avaliacoes_revistas, public.super_admins
  from public, anon, authenticated, service_role;

-- ---------------------------------------------------------------------------------------------
-- Página Auditoria: as linhas mais recentes primeiro, com filtros; páginas pelo id (p_antes_de).
-- Devolve o número de contas afetadas, não os ids; nunca o resumo da pesquisa (termo_sha256).
create function public.admin_auditoria_lista(
  p_area text default null,
  p_acao text default null,
  p_desde date default null,
  p_ate date default null,
  p_so_meu boolean default false,
  p_antes_de bigint default null,
  p_limite int default 50
)
returns table (
  id bigint, feito_em timestamptz, feito_por_nome text, pelo_servidor boolean, acao text, area text,
  alvo text, antes jsonb, depois jsonb, contas int
)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin (com 2FA)' using errcode = 'insufficient_privilege';
  end if;
  if (p_area is not null and p_area !~ '^[a-z_]{2,40}$')
     or (p_acao is not null and p_acao !~ '^[a-z_]{2,40}$')
     or (p_desde is not null and p_ate is not null and p_ate < p_desde) then
    raise exception 'filtro inválido' using errcode = '22023';
  end if;
  return query
  select a.id, a.feito_em, p.nome_publico, a.feito_por is null, a.acao,
         coalesce(a.area, case a.acao when 'notas_pais' then 'paises' else 'utilizadores' end),
         a.alvo, a.antes, a.depois, cardinality(a.utilizadores)
    from public.admin_auditoria a
    left join public.profiles p on p.id = a.feito_por
   where (p_area is null or coalesce(a.area, case a.acao when 'notas_pais' then 'paises' else 'utilizadores' end) = p_area)
     and (p_acao is null or a.acao = p_acao)
     and (p_desde is null or a.feito_em >= p_desde::timestamp at time zone 'utc')
     and (p_ate is null or a.feito_em < (p_ate + 1)::timestamp at time zone 'utc')
     and (not coalesce(p_so_meu, false) or a.feito_por = (select auth.uid()))
     and (p_antes_de is null or a.id < p_antes_de)
   order by a.id desc
   limit least(greatest(coalesce(p_limite, 50), 1), 200);
end $$;
revoke execute on function public.admin_auditoria_lista(text, text, date, date, boolean, bigint, int) from public, anon;
grant execute on function public.admin_auditoria_lista(text, text, date, date, boolean, bigint, int) to authenticated;

-- ---------------------------------------------------------------------------------------------
-- Página Métricas: tudo numa chamada, só contagens (dias e semanas UTC). Nada inventado: o que
-- a base de dados não tem volta null (a página mostra "sem dados").
create function public.admin_metricas() returns jsonb
language plpgsql stable security definer set search_path = '' as $$
declare
  hoje date := (now() at time zone 'utc')::date;
  dia0 date := hoje - 29;                                    -- últimos 30 dias
  sem0 date := date_trunc('week', hoje)::date - 7 * 11;     -- últimas 12 semanas (segunda-feira)
  t0 timestamptz;
  pr public.custos_precos%rowtype;
  r jsonb;
  v_bytes bigint;
  v_chars bigint;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin (com 2FA)' using errcode = 'insufficient_privilege';
  end if;
  t0 := sem0::timestamp at time zone 'utc';
  select * into pr from public.custos_precos where id;
  select coalesce(sum(case when o.metadata ->> 'size' ~ '^[0-9]{1,15}$' then (o.metadata ->> 'size')::bigint else 0 end), 0)
    into v_bytes from storage.objects o where o.bucket_id = 'laps';
  select coalesce(sum(u.caracteres), 0) into v_chars from public.uso_voz u where u.dia >= dia0;

  select jsonb_build_object(
    'gerado_em', now(),
    'utilizadores', jsonb_build_object(
      'total', (select count(*) from public.profiles),
      'por_dia', (select jsonb_agg(jsonb_build_object('dia', d, 'n',
                    (select count(*) from public.profiles p
                      where p.created_at >= d::timestamp at time zone 'utc'
                        and p.created_at < (d + 1)::timestamp at time zone 'utc')) order by d)
                    from generate_series(dia0, hoje, interval '1 day') g(x), lateral (select g.x::date as d) z),
      'por_semana', (select jsonb_agg(jsonb_build_object('semana', s, 'n',
                    (select count(*) from public.profiles p
                      where p.created_at >= s::timestamp at time zone 'utc'
                        and p.created_at < (s + 7)::timestamp at time zone 'utc')) order by s)
                    from generate_series(sem0, hoje, interval '7 days') g(x), lateral (select g.x::date as s) z)
    ),
    'atividade', jsonb_build_object(
      'ativos_7_dias', (select count(distinct x.user_id) from public.sessions x where x.created_at >= now() - interval '7 days'),
      'ativos_30_dias', (select count(distinct x.user_id) from public.sessions x where x.created_at >= now() - interval '30 days'),
      'sessoes_total', (select count(*) from public.sessions),
      'voltas_total', (select count(*) from public.laps),
      'por_semana', (select jsonb_agg(jsonb_build_object('semana', s,
                       'ativos', (select count(distinct x.user_id) from public.sessions x
                                   where x.created_at >= s::timestamp at time zone 'utc'
                                     and x.created_at < (s + 7)::timestamp at time zone 'utc'),
                       'sessoes', (select count(*) from public.sessions x
                                   where x.created_at >= s::timestamp at time zone 'utc'
                                     and x.created_at < (s + 7)::timestamp at time zone 'utc'),
                       -- Pela data da sessão (laps.criado_em das voltas antigas é a da migração 009000).
                       'voltas', (select count(*) from public.laps l join public.sessions x on x.id = l.session_id
                                   where x.created_at >= s::timestamp at time zone 'utc'
                                     and x.created_at < (s + 7)::timestamp at time zone 'utc')) order by s)
                     from generate_series(sem0, hoje, interval '7 days') g(x), lateral (select g.x::date as s) z)
    ),
    'subscricoes', jsonb_build_object(
      'por_estado', (select coalesce(jsonb_agg(jsonb_build_object('estado', q.estado, 'plano', q.plano,
                       'periodo', q.periodo, 'n', q.n) order by q.estado, q.plano, q.periodo), '[]'::jsonb)
                     from (select s.estado, s.plano, s.periodo, count(*) as n from public.subscriptions s
                            group by 1, 2, 3) q),
      'a_cancelar_no_fim', (select count(*) from public.subscriptions s
                              where s.cancelar_no_fim and s.estado in ('ativa', 'teste')),
      'canceladas', (select count(*) from public.subscriptions s where s.estado = 'cancelada'),
      -- O stripe-webhook só aplica eventos de teste (recusa livemode): tudo o que há aqui é de
      -- teste. Mudar quando os pagamentos reais forem ligados.
      'modo_teste', true
    ),
    'beta', jsonb_build_object(
      'por_estado', (select coalesce(jsonb_object_agg(q.estado, q.n), '{}'::jsonb)
                     from (select b.estado, count(*) as n from public.beta_inscricoes b group by 1) q),
      -- Conversão: quem passou pela beta (ativo ou terminado) e hoje paga (subscrição ativa,
      -- sem contar o período de teste, ou lugar pago numa equipa).
      'passaram', (select count(*) from public.beta_inscricoes b where b.estado in ('ativo', 'terminado')),
      'convertidos', (select count(*) from public.beta_inscricoes b
                       where b.estado in ('ativo', 'terminado')
                         and (exists (select 1 from public.subscriptions s where s.user_id = b.user_id and s.estado = 'ativa')
                              or public.tem_lugar_pago_equipa(b.user_id)))
    ),
    -- O webhook do Stripe não guarda valores pagos: sem receita (nunca estimada).
    'receita', null,
    -- Espaço: o que está guardado agora (custo de um mês); voz: os últimos 30 dias.
    'custos_30_dias', jsonb_build_object(
      'bytes_voltas', v_bytes,
      'caracteres_voz', v_chars,
      'eur_armazenamento_mes', round(v_bytes / 1e9 * pr.eur_por_gb_mes, 2),
      'eur_voz', round(v_chars / 1000.0 * pr.eur_por_mil_caracteres, 2)
    ),
    'saude', jsonb_build_object(
      'relatorios_erro_7_dias', (select count(*) from public.crash_reports c where c.created_at >= now() - interval '7 days'),
      'anomalias_pagamento_abertas', (select count(*) from public.pagamentos_anomalias a where a.resolvida_em is null),
      'eventos_stripe_7_dias', (select coalesce(jsonb_object_agg(q.resultado, q.n), '{}'::jsonb)
                                 from (select e.resultado, count(*) as n from public.stripe_eventos e
                                        where e.recebido_em >= now() - interval '7 days' group by 1) q)
    )
  ) into r;
  return r;
end $$;
revoke execute on function public.admin_metricas() from public, anon;
grant execute on function public.admin_metricas() to authenticated;
