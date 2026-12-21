-- Exportar os meus dados (RGPD art. 15 e 20), pedido do Diogo a 21/12. Uma só função, para
-- o próprio: tudo o que é dele, numa estrutura JSON legível (uma chave por tabela).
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
--   feito se o tiver, e no máximo 5 exportações por hora.
-- - Tabelas com o piloto que ficam de fora, de propósito: debrief_config, empresa,
--   voz_config, voz_modelo e linguas (só `atualizado_por`: configuração do Super Admin, não
--   dados do piloto). O teste 430_exportar_dados.sql falha se aparecer uma tabela nova com
--   ligação ao piloto que não esteja na exportação nem nesta lista.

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

create function public.exportar_meus_dados() returns jsonb
language plpgsql volatile security definer set search_path = '' as $$
declare
  eu uuid := auth.uid();
  r jsonb;
begin
  if eu is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  if not exists (select 1 from public.profiles where id = eu) then raise exception 'perfil' using errcode = 'P0001'; end if;
  if coalesce(auth.jwt() ->> 'aal', 'aal1') <> 'aal2'
     and exists (select 1 from auth.mfa_factors f where f.user_id = eu and f.status = 'verified') then
    raise exception 'dois_passos' using errcode = 'P0001';
  end if;
  if not public.entrada_recente(15 * 60) then raise exception 'reentrar' using errcode = 'P0001'; end if;
  perform pg_advisory_xact_lock(hashtextextended('exportar:' || eu::text, 0));
  if (select count(*) from public.exportacoes where user_id = eu and em > now() - interval '1 hour') >= 5 then
    raise exception 'muitas' using errcode = 'P0001';
  end if;
  insert into public.exportacoes (user_id) values (eu);
  delete from public.exportacoes where user_id = eu and em < now() - interval '1 day';

  select jsonb_build_object(
    'formato', 'lapsmate-exportacao-1',
    'exportado_em', now(),
    'conta', jsonb_build_object('id', eu, 'email', (select u.email from auth.users u where u.id = eu)),
    'profiles', (select to_jsonb(p) from public.profiles p where p.id = eu),
    'addresses', (select to_jsonb(a) - 'user_id' from public.addresses a where a.user_id = eu),
    'billing_details', (select to_jsonb(b) - 'user_id' from public.billing_details b where b.user_id = eu),
    'public_profile_settings', (select to_jsonb(s) - 'user_id' from public.public_profile_settings s where s.user_id = eu),
    'driver_prefs', (select to_jsonb(d) - 'user_id' from public.driver_prefs d where d.user_id = eu),
    'licenses', (select to_jsonb(l) - 'user_id' from public.licenses l where l.user_id = eu),
    'license_events', coalesce((select jsonb_agg(to_jsonb(e) - 'user_id' order by e.criado_em, e.id) from public.license_events e where e.user_id = eu), '[]'),
    'progress_rollups', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.inicio, x.periodo, x.pista, x.carro, x.condicao) from public.progress_rollups x where x.user_id = eu), '[]'),
    'sessions', coalesce((select jsonb_agg(to_jsonb(s) - 'user_id' order by s.created_at, s.id) from public.sessions s where s.user_id = eu), '[]'),
    'laps', coalesce((select jsonb_agg(to_jsonb(l) - 'user_id' order by l.session_id, l.numero) from public.laps l where l.user_id = eu), '[]'),
    'corner_metrics', coalesce((select jsonb_agg(to_jsonb(c) - 'user_id' order by c.lap_id, c.curva) from public.corner_metrics c where c.user_id = eu), '[]'),
    'lap_setups', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.lap_id) from public.lap_setups x where x.user_id = eu), '[]'),
    'lap_consumo', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.lap_id) from public.lap_consumo x where x.user_id = eu), '[]'),
    'session_summaries', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.criado_em, x.id) from public.session_summaries x where x.user_id = eu), '[]'),
    'sessao_equipa', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.session_id) from public.sessao_equipa x where x.user_id = eu), '[]'),
    'setup_sugestoes', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.created_at) from public.setup_sugestoes x where x.user_id = eu), '[]'),
    'radio_messages', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.enviado_em, x.id) from public.radio_messages x where x.user_id = eu), '[]'),
    'debrief_mensagens', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.created_at, x.id) from public.debrief_mensagens x where x.user_id = eu), '[]'),
    'debrief_decisoes', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.created_at, x.id) from public.debrief_decisoes x where x.user_id = eu), '[]'),
    'debrief_pedidos', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.criado_em, x.id) from public.debrief_pedidos x where x.user_id = eu), '[]'),
    'clips', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.created_at, x.id) from public.clips x where x.user_id = eu), '[]'),
    'public_setups', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.criado_em, x.id) from public.public_setups x where x.user_id = eu), '[]'),
    'setup_ratings', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.criado_em) from public.setup_ratings x where x.user_id = eu), '[]'),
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
    'pagamentos_anomalias', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.em, x.id) from public.pagamentos_anomalias x where x.user_id = eu), '[]'),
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
  return r;
end $$;
revoke execute on function public.exportar_meus_dados() from public, anon;
grant execute on function public.exportar_meus_dados() to authenticated;
