-- Apagar a conta (RGPD, art. 17.º), pedido do Diogo a 21/12. Quem apaga é a função
-- `apagar-conta` (service_role), sempre para o próprio utilizador do pedido; estas funções
-- só preparam e informam. A ordem na função: cancelar a subscrição no Stripe → preparar
-- (equipas e lista de espera) → apagar os ficheiros do Storage → apagar no Auth.
--
-- O que acontece a cada tabela quando o Auth apaga o utilizador (auth.users → profiles,
-- conferido migração a migração; o teste 420_apagar_conta.sql falha se aparecer uma
-- chave estrangeira nova para profiles/auth.users que não seja `cascade` ou `set null`):
-- - Apagadas em cascata (45 tabelas, contando profiles): profiles, addresses,
--   billing_details, public_profile_settings, subscriptions, team_members, sessions, laps,
--   corner_metrics, radio_messages, language_requests, licenses, license_events,
--   progress_rollups, super_admins, public_setups, setup_ratings, setup_copies, app_links,
--   app_dispositivos, driver_prefs, session_summaries, modulos_vistos, avisos, uso_voz,
--   lap_setups, debrief_mensagens, debrief_decisoes, debrief_pedidos, convites, convidados
--   (como convidado e como quem convidou), setup_sugestoes, desafio_participantes,
--   campeonato_participantes, campeonato_resultados_fechados, avaliacoes,
--   avaliacao_adiada, duelo_partilha, stripe_clientes, beta_inscricoes, beta_registo (as
--   linhas sobre o piloto), beta_feedback, lap_consumo, sessao_equipa; e o que depende
--   delas (ex.: avaliações de outros a um setup público do piloto).
-- - Ficam, sem o piloto (`set null`, 9 colunas): crash_reports.user_id (apagados aos 90
--   dias), pagamentos_anomalias.user_id (só ids do Stripe), convites_equipa.usado_por,
--   beta_registo.admin e `atualizado_por` de voz_config, voz_modelo, debrief_config,
--   empresa e linguas (configurações do Super Admin).
-- - avisos de colegas com o nome público do piloto ("X entrou na equipa"): apagados aqui.
-- - teams: a equipa de que é dono passa antes a outro membro (preparar_apagar_conta);
--   sem mais ninguém, é apagada. Nunca bloqueia o apagamento.
-- - Sem chave estrangeira: countries.aberto_por, country_changes.feito_por (registo
--   imutável), desafios_semanais.criado_por e campeonatos.criado_por guardam o id de um
--   Super Admin, que fica sem correspondência (já não identifica ninguém).
--   country_waitlist guarda só o e-mail: apagado aqui pelo e-mail da conta.
-- - Fora da base de dados: Storage laps/<uid>/ e clips/<uid>/ (a função apaga);
--   voz-cache (som sem identificação, fica); Stripe: o cliente e as faturas ficam
--   (obrigação legal de guardar faturas), a subscrição é cancelada.

-- Quem fica com a equipa: um membro atual, de preferência sem equipa própria; o mais
-- antigo na equipa (desempate pelo id, sempre o mesmo resultado).
create function public.sucessor_equipa(p_team uuid, p_dono uuid) returns uuid
language sql stable security definer set search_path = '' as $$
  select m.user_id
  from public.team_members m
  where m.team_id = p_team and m.left_at is null and m.user_id <> p_dono
  order by exists (select 1 from public.teams t where t.owner_id = m.user_id and t.id <> p_team),
           m.joined_at, m.user_id
  limit 1
$$;
revoke execute on function public.sucessor_equipa(uuid, uuid) from public, anon, authenticated;

-- O que se mostra ao piloto antes de apagar (só o próprio): o nome público a escrever, as
-- equipas de que é dono e quem fica com cada uma, e a subscrição.
create function public.apagar_conta_resumo() returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object(
    'nome_publico', (select p.nome_publico from public.profiles p where p.id = auth.uid()),
    'equipas', coalesce((
      select jsonb_agg(jsonb_build_object('nome', t.nome,
        'passa_para', (select p.nome_publico from public.profiles p
                       where p.id = public.sucessor_equipa(t.id, t.owner_id)))
        order by t.created_at, t.id)
      from public.teams t where t.owner_id = auth.uid()), '[]'::jsonb),
    'subscricao', (select jsonb_build_object('plano', s.plano, 'estado', s.estado, 'renova_em', s.renova_em)
                   from public.subscriptions s where s.user_id = auth.uid()
                     and s.estado in ('ativa', 'teste', 'pagamento_falhou'))
  )
  where auth.uid() is not null
$$;
revoke execute on function public.apagar_conta_resumo() from public, anon;
grant execute on function public.apagar_conta_resumo() to authenticated;

-- Para a função do servidor: o nome público (para conferir a confirmação), o cliente do
-- Stripe e a subscrição guardada. Só o service_role.
create function public.apagar_conta_estado(p_user uuid) returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object(
    'nome_publico', (select p.nome_publico from public.profiles p where p.id = p_user),
    'cliente', (select c.customer_id from public.stripe_clientes c where c.user_id = p_user),
    'subscricao', (select s.stripe_subscription_id from public.subscriptions s where s.user_id = p_user),
    'estado', (select s.estado from public.subscriptions s where s.user_id = p_user)
  )
$$;
revoke execute on function public.apagar_conta_estado(uuid) from public, anon, authenticated;
grant execute on function public.apagar_conta_estado(uuid) to service_role;

-- Antes de apagar no Auth: passa as equipas de que é dono (ou apaga-as se não houver mais
-- ninguém), apaga os avisos dos colegas com o nome dele e tira o e-mail da lista de espera
-- dos países. Pode repetir-se sem erro (a
-- segunda vez já não encontra nada). Só o service_role; a função do servidor passa o id do
-- utilizador autenticado do pedido, nunca um id vindo do corpo.
create function public.preparar_apagar_conta(p_user uuid) returns jsonb
language plpgsql volatile security definer set search_path = '' as $$
declare
  t record;
  novo uuid;
  feito jsonb := '[]'::jsonb;
  mail text := (select u.email from auth.users u where u.id = p_user);
  n int;
begin
  if p_user is null then
    raise exception 'sem utilizador' using errcode = '22023';
  end if;
  perform pg_advisory_xact_lock(hashtextextended('apagar-conta:' || p_user::text, 0));
  -- A mesma ordem de trancas que entrar_equipa (equipa primeiro).
  for t in select id from public.teams where owner_id = p_user order by created_at, id for update loop
    novo := public.sucessor_equipa(t.id, p_user);
    if novo is null then
      delete from public.teams where id = t.id;
      feito := feito || jsonb_build_object('equipa', t.id, 'acao', 'apagada');
    else
      update public.teams set owner_id = novo where id = t.id;
      update public.team_members set papel = 'dono' where team_id = t.id and user_id = novo;
      update public.team_members set papel = 'membro', left_at = coalesce(left_at, now())
        where team_id = t.id and user_id = p_user;
      feito := feito || jsonb_build_object('equipa', t.id, 'acao', 'passou', 'para', novo);
    end if;
  end loop;
  -- Os avisos dos colegas que mostram o nome público do piloto ("X entrou na equipa").
  delete from public.avisos a
  where a.tipo = 'equipa_entrou'
    and lower(a.dados ->> 'nome') = lower((select p.nome_publico from public.profiles p where p.id = p_user));
  n := 0;
  if mail is not null and mail <> '' then
    delete from public.country_waitlist w where lower(w.email) = lower(mail);
    get diagnostics n = row_count;
  end if;
  return jsonb_build_object('equipas', feito, 'lista_espera', n);
end $$;
revoke execute on function public.preparar_apagar_conta(uuid) from public, anon, authenticated;
grant execute on function public.preparar_apagar_conta(uuid) to service_role;

-- Ficheiros que ainda faltam apagar no Storage (laps/<uid>/… e clips/<uid>/…), aos
-- bocados. A função apaga-os pela API do Storage (nunca diretamente na tabela, que deixaria
-- os ficheiros) e volta a pedir até não haver nenhum.
create function public.ficheiros_da_conta(p_user uuid, p_limite int) returns table (bucket text, nome text)
language sql stable security definer set search_path = '' as $$
  select o.bucket_id, o.name
  from storage.objects o
  where p_user is not null and o.bucket_id in ('laps', 'clips')
    and starts_with(o.name, p_user::text || '/')
  order by o.bucket_id, o.name
  limit least(greatest(coalesce(p_limite, 100), 1), 1000)
$$;
revoke execute on function public.ficheiros_da_conta(uuid, int) from public, anon, authenticated;
grant execute on function public.ficheiros_da_conta(uuid, int) to service_role;
