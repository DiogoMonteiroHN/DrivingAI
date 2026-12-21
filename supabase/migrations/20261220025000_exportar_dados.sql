-- Exportar os meus dados (RGPD art. 15 e 20), pedido do Diogo a 21/12. Para o próprio: tudo
-- o que é dele, em JSON legível (uma chave por tabela), em partes.
--
-- Regras:
-- - Cada consulta filtra EXPLICITAMENTE pelo id do próprio (`where user_id = eu`), nunca
--   pela RLS: a RLS deixa ver voltas e sessões de colegas de equipa, e isso não é dele.
-- - Dados de outros pilotos nunca entram: nas equipas, só a própria pertença e o nome da
--   equipa (não os outros membros); nos setups públicos dele, só os totais (média e número de
--   avaliações, cópias), nunca quem avaliou; nos convites, só quantos aceitaram; nos avisos,
--   sem o nome público de quem entrou na equipa.
-- - Códigos de segurança não entram (não são "dados do piloto" e serviriam para ligar um
--   PC): app_links.device_hash/user_code/ip_hash e app_dispositivos.session_id.
-- - Ficheiros: as voltas e os clips vão como caminhos; a página dá links de descarga curtos
--   à parte (site, com a sessão do piloto).
-- - Só com entrada recente (15 min, métodos de entrada do `amr`, nunca o `totp`), com o 2FA
--   feito se o tiver, e no máximo 60 ficheiros por hora.
-- - Em partes (uma resposta da Vercel tem no máximo 4,5 MB; 3000 voltas dão ~10 MB): 'conta'
--   (tudo menos voltas e conversas), 'voltas' (200 voltas por página, com as medidas por
--   curva, o setup e o consumo de cada uma), 'conversas' (rádio e debrief de 20 sessões por
--   página) e 'ficheiros' (caminhos no Storage, 1000 por página). exportar_resumo() diz
--   quantas páginas há.
-- - Tabelas com o piloto que ficam de fora, de propósito: debrief_config, empresa,
--   voz_config, voz_modelo e linguas (só `atualizado_por`: configuração do Super Admin, não
--   dados do piloto); ids de Super Admin sem chave estrangeira (countries.aberto_por,
--   country_changes.feito_por, desafios_semanais.criado_por, campeonatos.criado_por); do
--   Auth, só o e-mail, as datas e se tem 2FA (nada de tokens nem identidades). O teste
--   430_exportar_dados.sql falha se aparecer uma tabela nova com CHAVE ESTRANGEIRA para o
--   piloto que não esteja na exportação nem nesta lista (colunas sem chave estrangeira ou
--   ligadas pelo e-mail, como country_waitlist, não as apanha: rever à mão).

create table public.exportacoes (
  id bigint generated always as identity primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  em timestamptz not null default now()
);
create index exportacoes_user on public.exportacoes (user_id, em desc);
alter table public.exportacoes enable row level security;
revoke all on public.exportacoes from public, anon, authenticated;

-- Entrou há pouco? (o método de entrada mais recente do `amr` do JWT, verificado pelo
-- PostgREST; o `totp` não conta: um 2FA inscrito numa sessão roubada não é uma entrada).
create function public.entrada_recente(p_segundos int) returns boolean
language sql stable set search_path = '' as $$
  select coalesce((
    select max((x ->> 'timestamp')::numeric)
    from jsonb_array_elements(case when jsonb_typeof(auth.jwt() -> 'amr') = 'array' then auth.jwt() -> 'amr' else '[]'::jsonb end) x
    where x ->> 'method' in ('otp', 'magiclink', 'password', 'oauth', 'email/signup', 'sso/saml', 'invite', 'recovery')
      and jsonb_typeof(x -> 'timestamp') = 'number'
  ) between extract(epoch from now()) - p_segundos and extract(epoch from now()) + 60, false)
$$;
revoke execute on function public.entrada_recente(int) from public, anon;
grant execute on function public.entrada_recente(int) to authenticated;

-- Verificações comuns: sessão, perfil, 2FA, entrada recente e limite (conta cada ficheiro).
create function public.exportar_verificar() returns uuid
language plpgsql volatile security definer set search_path = '' as $$
declare eu uuid := auth.uid();
begin
  if eu is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  if not exists (select 1 from public.profiles where id = eu) then raise exception 'perfil' using errcode = 'P0001'; end if;
  if coalesce(auth.jwt() ->> 'aal', 'aal1') <> 'aal2'
     and exists (select 1 from auth.mfa_factors f where f.user_id = eu and f.status = 'verified') then
    raise exception 'dois_passos' using errcode = 'P0001';
  end if;
  if not public.entrada_recente(15 * 60) then raise exception 'reentrar' using errcode = 'P0001'; end if;
  perform pg_advisory_xact_lock(hashtextextended('exportar:' || eu::text, 0));
  if (select count(*) from public.exportacoes where user_id = eu and em > now() - interval '1 hour') >= 60 then
    raise exception 'muitas' using errcode = 'P0001';
  end if;
  insert into public.exportacoes (user_id) values (eu);
  delete from public.exportacoes where user_id = eu and em < now() - interval '1 day';
  return eu;
end $$;
revoke execute on function public.exportar_verificar() from public, anon, authenticated;

-- Quantas páginas tem cada parte (só contagens do próprio; não conta para o limite).
create function public.exportar_resumo() returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object(
    'voltas', ceil((select count(*) from public.laps where user_id = auth.uid()) / 200.0)::int,
    'conversas', ceil((select count(*) from public.sessions where user_id = auth.uid()) / 20.0)::int,
    'ficheiros', greatest(1, ceil((select count(*) from public.laps where user_id = auth.uid() and ficheiro_storage is not null) / 1000.0)::int))
  where auth.uid() is not null
$$;
revoke execute on function public.exportar_resumo() from public, anon;
grant execute on function public.exportar_resumo() to authenticated;

create function public.exportar_meus_dados(p_parte text default 'conta', p_pagina int default 0) returns jsonb
language plpgsql volatile security definer set search_path = '' as $$
declare
  eu uuid;
  r jsonb;
  pag int := greatest(coalesce(p_pagina, 0), 0);
begin
  if p_parte is null or p_parte not in ('conta', 'voltas', 'conversas', 'ficheiros') or pag > 100000 then
    raise exception 'pedido' using errcode = '22023';
  end if;
  eu := public.exportar_verificar();

  if p_parte = 'conta' then
      select jsonb_build_object(
      'formato', 'lapsmate-exportacao-1',
      'parte', 'conta',
      'exportado_em', now(),
      'conta', (select jsonb_build_object('id', u.id, 'email', u.email, 'criada_em', u.created_at, 'ultima_entrada', u.last_sign_in_at,
                 'dois_passos', exists (select 1 from auth.mfa_factors f where f.user_id = u.id and f.status = 'verified'))
               from auth.users u where u.id = eu),
      'profiles', (select to_jsonb(p) from public.profiles p where p.id = eu),
      'addresses', (select to_jsonb(a) - 'user_id' from public.addresses a where a.user_id = eu),
      'billing_details', (select to_jsonb(b) - 'user_id' from public.billing_details b where b.user_id = eu),
      'public_profile_settings', (select to_jsonb(s) - 'user_id' from public.public_profile_settings s where s.user_id = eu),
      'driver_prefs', (select to_jsonb(d) - 'user_id' from public.driver_prefs d where d.user_id = eu),
      'licenses', (select to_jsonb(l) - 'user_id' from public.licenses l where l.user_id = eu),
      'license_events', coalesce((select jsonb_agg(to_jsonb(e) - 'user_id' order by e.criado_em, e.id) from public.license_events e where e.user_id = eu), '[]'),
      'progress_rollups', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.inicio, x.periodo, x.pista, x.carro, x.condicao) from public.progress_rollups x where x.user_id = eu), '[]'),
      'sessions', coalesce((select jsonb_agg(to_jsonb(s) - 'user_id' order by s.created_at, s.id) from public.sessions s where s.user_id = eu), '[]'),
      'session_summaries', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.criado_em, x.id) from public.session_summaries x where x.user_id = eu), '[]'),
      'sessao_equipa', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.session_id) from public.sessao_equipa x where x.user_id = eu), '[]'),
      'setup_sugestoes', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.created_at) from public.setup_sugestoes x where x.user_id = eu), '[]'),
      'debrief_decisoes', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.created_at, x.id) from public.debrief_decisoes x where x.user_id = eu), '[]'),
      'debrief_pedidos', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.criado_em, x.id) from public.debrief_pedidos x where x.user_id = eu), '[]'),
      'clips', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.created_at, x.id) from public.clips x where x.user_id = eu), '[]'),
      'public_setups', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.criado_em, x.id) from public.public_setups x where x.user_id = eu), '[]'),
      'setup_ratings', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.criado_em) from public.setup_ratings x where x.user_id = eu), '[]'),
      'setups_criados', coalesce((select jsonb_agg(x.criado_em order by x.criado_em) from public.setups_criados x where x.user_id = eu), '[]'),
      'setup_copies', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.criado_em) from public.setup_copies x where x.user_id = eu), '[]'),
      'desafio_participantes', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.entrou_em) from public.desafio_participantes x where x.user_id = eu), '[]'),
      'campeonato_participantes', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.entrou_em) from public.campeonato_participantes x where x.user_id = eu), '[]'),
      'campeonato_resultados_fechados', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.campeonato_id, x.numero) from public.campeonato_resultados_fechados x where x.user_id = eu), '[]')
    ) || jsonb_build_object(
      'avaliacoes', (select to_jsonb(x) - 'user_id' from public.avaliacoes x where x.user_id = eu),
      'avaliacao_adiada', (select to_jsonb(x) - 'user_id' from public.avaliacao_adiada x where x.user_id = eu),
      'beta_inscricoes', (select to_jsonb(x) - 'user_id' from public.beta_inscricoes x where x.user_id = eu),
      'beta_feedback', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.em, x.id) from public.beta_feedback x where x.user_id = eu), '[]'),
      -- As decisões sobre a beta dele, sem quem decidiu.
      'beta_registo', coalesce((select jsonb_agg(jsonb_build_object('em', x.em, 'acao', x.acao, 'acesso_ate', x.acesso_ate) order by x.em, x.id)
                                from public.beta_registo x where x.piloto_id = eu), '[]'),
      'convites', (select to_jsonb(x) - 'user_id' from public.convites x where x.user_id = eu),
      -- Quem ele convidou: só quantos (como na página); se foi convidado: só quando.
      'convidados', jsonb_build_object(
        'convidei', (select count(*) from public.convidados x where x.convidou = eu),
        'fui_convidado_em', (select x.em from public.convidados x where x.convidado = eu)),
      -- Equipas: a pertença dele e o nome da equipa, nunca os outros membros.
      'team_members', coalesce((select jsonb_agg(jsonb_build_object('equipa', t.nome, 'papel', m.papel, 'entrou_em', m.joined_at, 'saiu_em', m.left_at) order by m.joined_at)
                                from public.team_members m join public.teams t on t.id = m.team_id where m.user_id = eu), '[]'),
      'teams', coalesce((select jsonb_agg(jsonb_build_object('nome', t.nome, 'lugares', t.lugares, 'criada_em', t.created_at) order by t.created_at)
                         from public.teams t where t.owner_id = eu), '[]'),
      'convites_equipa', coalesce((select jsonb_agg(jsonb_build_object('equipa', t.nome, 'usado_em', c.usado_em) order by c.usado_em)
                                   from public.convites_equipa c join public.teams t on t.id = c.team_id where c.usado_por = eu), '[]'),
      'duelo_partilha', coalesce((select jsonb_agg(jsonb_build_object('equipa', t.nome, 'desde', d.criado_em) order by d.criado_em)
                                  from public.duelo_partilha d join public.teams t on t.id = d.team_id where d.user_id = eu), '[]'),
      'subscriptions', (select to_jsonb(x) - 'user_id' from public.subscriptions x where x.user_id = eu),
      'stripe_clientes', (select to_jsonb(x) - 'user_id' from public.stripe_clientes x where x.user_id = eu),
      -- Só quando e o motivo: o detalhe pode ter ids do Stripe de outra conta
      -- ('cliente_de_outra_conta') e são notas internas.
      'pagamentos_anomalias', coalesce((select jsonb_agg(jsonb_build_object('em', x.em, 'motivo', x.motivo, 'resolvida_em', x.resolvida_em) order by x.em, x.id)
                                        from public.pagamentos_anomalias x where x.user_id = eu), '[]'),
      'app_dispositivos', coalesce((select jsonb_agg(jsonb_build_object('pais', x.pais, 'versao_app', x.versao_app, 'ligado_em', x.ligado_em) order by x.ligado_em)
                                    from public.app_dispositivos x where x.user_id = eu), '[]'),
      'app_links', coalesce((select jsonb_agg(jsonb_build_object('pais', x.pais, 'versao_app', x.versao_app, 'criado_em', x.criado_em, 'confirmado_em', x.confirmado_em) order by x.criado_em)
                             from public.app_links x where x.user_id = eu), '[]'),
      'crash_reports', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.created_at, x.id) from public.crash_reports x where x.user_id = eu), '[]'),
      'uso_voz', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.dia) from public.uso_voz x where x.user_id = eu), '[]'),
      -- Avisos sem o nome de outros pilotos ("X entrou na equipa").
      'avisos', coalesce((select jsonb_agg(jsonb_set(to_jsonb(x) - 'user_id', '{dados}', x.dados - 'nome') order by x.criado_em, x.id)
                          from public.avisos x where x.user_id = eu), '[]'),
      'modulos_vistos', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.modulo) from public.modulos_vistos x where x.user_id = eu), '[]'),
      'language_requests', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.created_at, x.id) from public.language_requests x where x.user_id = eu), '[]'),
      'super_admins', (select to_jsonb(x) - 'user_id' from public.super_admins x where x.user_id = eu),
      'exportacoes', coalesce((select jsonb_agg(x.em order by x.em) from public.exportacoes x where x.user_id = eu), '[]'),
      'country_waitlist', coalesce((select jsonb_agg(jsonb_build_object('pais', w.country, 'criado_em', w.created_at) order by w.created_at)
                                    from public.country_waitlist w
                                    where lower(w.email) = lower((select u.email from auth.users u where u.id = eu))), '[]')
    ) into r;
  elsif p_parte = 'voltas' then
    with v as (
      select l.* from public.laps l where l.user_id = eu
      order by l.session_id, l.numero limit 200 offset pag * 200
    )
    select jsonb_build_object(
      'formato', 'lapsmate-exportacao-1', 'parte', 'voltas', 'pagina', pag,
      'sessions', coalesce((select jsonb_agg(jsonb_build_object('id', s.id, 'created_at', s.created_at, 'jogo', s.jogo, 'pista', s.pista,
                              'carro', s.carro, 'tipo_sessao', s.tipo_sessao) order by s.created_at, s.id)
                            from public.sessions s where s.user_id = eu and s.id in (select session_id from v)), '[]'),
      'laps', coalesce((select jsonb_agg(to_jsonb(v) - 'user_id' order by v.session_id, v.numero) from v), '[]'),
      'corner_metrics', coalesce((select jsonb_agg(to_jsonb(c) - 'user_id' order by c.lap_id, c.curva)
                                  from public.corner_metrics c where c.user_id = eu and c.lap_id in (select id from v)), '[]'),
      'lap_setups', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.lap_id)
                              from public.lap_setups x where x.user_id = eu and x.lap_id in (select id from v)), '[]'),
      'lap_consumo', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.lap_id)
                               from public.lap_consumo x where x.user_id = eu and x.lap_id in (select id from v)), '[]')
    ) into r;
  elsif p_parte = 'conversas' then
    with s as (
      select id from public.sessions where user_id = eu order by created_at, id limit 20 offset pag * 20
    )
    select jsonb_build_object(
      'formato', 'lapsmate-exportacao-1', 'parte', 'conversas', 'pagina', pag,
      'radio_messages', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.enviado_em, x.id)
                                  from public.radio_messages x where x.user_id = eu and x.session_id in (select id from s)), '[]'),
      'debrief_mensagens', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.created_at, x.id)
                                     from public.debrief_mensagens x where x.user_id = eu and x.session_id in (select id from s)), '[]')
    ) into r;
  else
    select jsonb_build_object(
      'formato', 'lapsmate-exportacao-1', 'parte', 'ficheiros', 'pagina', pag,
      'laps', coalesce((select jsonb_agg(f.ficheiro_storage order by f.ficheiro_storage) from (
                 select l.ficheiro_storage from public.laps l where l.user_id = eu and l.ficheiro_storage is not null
                 order by l.ficheiro_storage limit 1000 offset pag * 1000) f), '[]'),
      -- Só os clips com ficheiro enviado (os reservados ou apagados não têm ficheiro).
      'clips', case when pag = 0 then coalesce((select jsonb_agg(c.id order by c.created_at, c.id)
                 from public.clips c where c.user_id = eu and c.estado = 'enviado'), '[]') else '[]' end
    ) into r;
  end if;
  return r;
end $$;
revoke execute on function public.exportar_meus_dados(text, int) from public, anon;
grant execute on function public.exportar_meus_dados(text, int) to authenticated;

-- ---------------------------------------------------------------------------------------
-- O meu perfil: aviso antes de mudar a região da morada (campeonatos regionais, 4.8 do A10,
-- migração 20261220028000). A região fica guardada ao entrar; quem muda a morada para outra
-- região deixa de pontuar nas rondas abertas. Esta função diz em que campeonatos regionais
-- com rondas por acabar o piloto está, para a página o avisar. plpgsql: as tabelas das
-- regiões vêm numa migração com número maior (lidas só quando a função corre).
create function public.meus_regionais_ativos() returns table (campeonato text, regiao text)
language plpgsql stable security definer set search_path = '' as $$
declare u uuid := (select auth.uid());
begin
  if u is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  return query
  select c.nome, r.nome
  from public.campeonato_participantes p
  join public.campeonatos c on c.id = p.campeonato_id
  join public.regioes r on r.pais = c.regiao_pais and r.codigo = c.regiao
  where p.user_id = u and p.saiu_em is null and c.regiao is not null
    and exists (select 1 from public.campeonato_rondas d where d.campeonato_id = c.id and d.fim > now())
  order by c.nome;
end $$;
revoke execute on function public.meus_regionais_ativos() from public, anon;
grant execute on function public.meus_regionais_ativos() to authenticated;
