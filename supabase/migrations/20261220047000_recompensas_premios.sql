-- Recompensas por convites (4.3) e prémios dos campeonatos (4.8) e do desafio semanal (4.9)
-- (PLANO §7D, §4.22, §4.23). Estrutura pronta, DESLIGADA por defeito: liga-se quando houver
-- pagamentos reais.
--
-- O que dá: só DIAS DE ACESSO PRO GRÁTIS (como a beta). Nada de dinheiro, cupões nem Stripe.
-- Nenhum valor vem preenchido: o Super Admin (com 2FA) escolhe quantos dias dá cada recompensa,
-- os limites e liga/desliga cada uma (recompensas_config, auditada em admin_auditoria pelo
-- trigger da 20261220042000, área 'recompensas'). Enquanto não forem escolhidos, não se pode
-- ligar.
--
-- Quem recebe (atribuir_recompensas(), no servidor, pg_cron de hora a hora; o Super Admin pode
-- correr à mão):
-- - convite: quem convidou (public.convidados) recebe uma vez por convidado, quando o convidado
--   tem uma subscrição PAGA ativa (estado 'ativa': não conta o período de teste, nem o lugar
--   numa equipa paga por outro) há pelo menos `dias_pagos_min` dias seguidos (mínimo 14: o
--   prazo de livre resolução na UE, PLANO §7D). Só contam convites registados depois de a
--   recompensa ser ligada (as subscrições de hoje são todas de teste, e as regras não mudam
--   para trás). Até `limite_30_dias` recompensas por pessoa em 30 dias (as que passam do
--   limite ficam à espera enquanto o convidado continuar a pagar; se ele deixar de pagar, ou
--   se a recompensa for desligada e voltar a ligar, perdem-se). Não conta se o e-mail do convidado for o mesmo do
--   de quem convidou depois de normalizado (maiúsculas, "+etiqueta" e, no Gmail, os pontos).
-- - campeonato: os `top_n` primeiros de cada ronda FECHADA (campeonato_resultados_fechados,
--   que vem de campeonato_voltas: já sem voltas suspeitas, 20261220040000) de um campeonato
--   cuja ronda começou depois de o prémio ser ligado (ou de as regras mudarem: regras_desde). Antes de dar, volta a confirmar que a
--   volta do resultado continua verificada (campeonato_voltas, não suspeita) e que o piloto
--   não saiu do campeonato; se não, esse lugar fica sem prémio (ninguém sobe: o resultado
--   fechado não muda). Desempate: o da ronda (quem enviou o tempo primeiro).
-- - desafio: os `top_n` primeiros de um desafio semanal já terminado (há mais de 1 hora) e
--   começado depois de o prémio ser ligado (ou de as regras mudarem), só com voltas verificadas (desafio_voltas, não
--   suspeitas) de quem entrou no desafio. Desempate como na classificação: quem enviou a
--   melhor volta primeiro (depois o id, para nunca haver dois no mesmo lugar).
-- - Uma ronda ou semana com menos de `min_participantes` pilotos classificados não dá prémios
--   (sempre mais do que top_n). Cada ronda/semana é decidida UMA vez (recompensas_eventos):
--   depois disso, nada muda (nem se alguém apagar uma volta e os outros subirem).
-- - Uma vez por pessoa e por evento (índices únicos). Cada recompensa começa quando acaba o
--   que o piloto já tem (dias ganhos, beta, período já pago da subscrição) ou agora. Fica registada (recompensas, com os dias, o início
--   e o fim) e avisa no sino (avisos, tipo 'recompensa', módulo 'plano').
-- - O piloto vê o que ganhou em minhas_recompensas() (sem nunca saber quem foi o convidado).
--
-- Acesso: tem_plano_pago passa a contar também os dias ganhos; meu_plano mostra 'oferta' (a
-- seguir à beta). plano_pago_real NÃO conta (não é pagamento).
--
-- ⚠️ Riscos que ficam (ver o PR): contas falsas que entram nos campeonatos/desafios para
-- chegar ao mínimo de participantes (cada uma precisa de voltas verificadas na pista e carro
-- certos); o mesmo cartão ou PC em duas contas (o Stripe e a app ainda não nos dão isso); as
-- voltas continuam escritas pela app com o token do piloto (4.5 apanha só o impossível).
--
-- Funções que esta migração muda (guardar antes; a reposição é o ficheiro indicado):
--   tem_plano_pago(uuid)              → 20261220018000 (mesma assinatura e permissões)
--   meu_plano()                       → 20261220018000 (mesma assinatura e permissões)
--   exportar_meus_dados(text, int)    → 20261220030000 (mesma assinatura e permissões)
-- Tabelas: subscriptions ganha paga_desde (+ trigger); avisos aceita o tipo 'recompensa'.

-- ---------------------------------------------------------------------------------------
-- Há quanto tempo a subscrição está paga (estado 'ativa' seguido). Escrita só pelo trigger.
alter table public.subscriptions add column paga_desde timestamptz;
-- As que já estão ativas contam a partir de agora (nunca para trás).
update public.subscriptions set paga_desde = now() where estado = 'ativa';

create function public.marcar_paga_desde() returns trigger
language plpgsql set search_path = '' as $$
begin
  if new.estado = 'ativa' then
    new.paga_desde := case when tg_op = 'UPDATE' and old.estado = 'ativa' and old.paga_desde is not null
                           then old.paga_desde else now() end;
  else
    new.paga_desde := null;
  end if;
  return new;
end $$;
revoke execute on function public.marcar_paga_desde() from public, anon, authenticated, service_role;
create trigger subscriptions_paga_desde before insert or update on public.subscriptions
  for each row execute function public.marcar_paga_desde();

-- ---------------------------------------------------------------------------------------
-- Configuração (uma linha por tipo). Só pelas funções do Super Admin; auditada.
create table public.recompensas_config (
  tipo text primary key check (tipo in ('convite', 'campeonato', 'desafio')),
  ligado boolean not null default false,
  ligado_desde timestamptz,
  -- Desde quando valem as regras atuais (ligar ou mudar dias/top/mínimo). Campeonatos e desafio:
  -- só eventos começados depois disto (as regras nunca mudam a meio nem para trás).
  regras_desde timestamptz,
  dias smallint check (dias between 1 and 365),
  top_n smallint check (top_n between 1 and 10),
  min_participantes smallint check (min_participantes between 2 and 10000),
  limite_30_dias smallint check (limite_30_dias between 1 and 100),
  dias_pagos_min smallint check (dias_pagos_min between 14 and 90),
  -- Quem mudou fica em admin_auditoria (não aqui).
  atualizado_em timestamptz not null default now(),
  check (ligado = (ligado_desde is not null)),
  check (ligado = (regras_desde is not null)),
  check (case when tipo = 'convite' then top_n is null and min_participantes is null
              else limite_30_dias is null and dias_pagos_min is null end),
  check (min_participantes is null or top_n is null or min_participantes > top_n),
  -- Só liga com tudo escolhido.
  check (not ligado or (dias is not null and case when tipo = 'convite'
           then limite_30_dias is not null and dias_pagos_min is not null
           else top_n is not null and min_participantes is not null end))
);
alter table public.recompensas_config enable row level security;
revoke all on public.recompensas_config from public, anon, authenticated;
insert into public.recompensas_config (tipo, dias_pagos_min) values ('convite', 14), ('campeonato', null), ('desafio', null);

-- ligado_desde: a hora em que foi ligado (desligar apaga-a; voltar a ligar recomeça).
-- regras_desde: também recomeça quando, ligado, mudam os dias, o top ou o mínimo.
create function public.recompensas_config_antes() returns trigger
language plpgsql set search_path = '' as $$
begin
  if new.ligado and not coalesce(old.ligado, false) then
    new.ligado_desde := now();
  elsif not new.ligado then
    new.ligado_desde := null;
  else
    new.ligado_desde := old.ligado_desde;
  end if;
  if not new.ligado then
    new.regras_desde := null;
  elsif not coalesce(old.ligado, false)
        or (new.dias, new.top_n, new.min_participantes) is distinct from (old.dias, old.top_n, old.min_participantes) then
    new.regras_desde := now();
  else
    new.regras_desde := old.regras_desde;
  end if;
  new.atualizado_em := now();
  return new;
end $$;
revoke execute on function public.recompensas_config_antes() from public, anon, authenticated, service_role;
create trigger recompensas_config_antes before update on public.recompensas_config
  for each row execute function public.recompensas_config_antes();

create trigger auditoria_recompensas after insert or update or delete on public.recompensas_config
  for each row execute function public.auditar_alteracao_admin('recompensas', 'tipo', '', '', '');
revoke truncate on public.recompensas_config from public, anon, authenticated, service_role;

-- ---------------------------------------------------------------------------------------
-- Recompensas dadas (o registo). Apagam-se com a conta de quem as recebeu.
create table public.recompensas (
  id bigint generated always as identity primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  tipo text not null check (tipo in ('convite', 'campeonato', 'desafio')),
  -- O evento (sem chaves estrangeiras para o campeonato/desafio: o registo fica mesmo que o
  -- evento seja apagado; o convidado sai se apagar a conta).
  convidado uuid references public.profiles (id) on delete set null,
  campeonato_id bigint,
  ronda smallint,
  desafio_id bigint,
  posicao smallint check (posicao between 1 and 10),
  -- Nome do campeonato / semana do desafio, no momento (para o piloto ver mesmo que mude).
  descricao text check (length(descricao) <= 80),
  dias smallint not null check (dias between 1 and 365),
  inicio timestamptz not null,
  ate timestamptz not null,
  criado_em timestamptz not null default now(),
  check (ate > inicio),
  check (tipo <> 'convite' or (campeonato_id is null and desafio_id is null and posicao is null)),
  check (tipo <> 'campeonato' or (campeonato_id is not null and ronda is not null and posicao is not null
                                  and desafio_id is null and convidado is null)),
  check (tipo <> 'desafio' or (desafio_id is not null and posicao is not null
                               and campeonato_id is null and ronda is null and convidado is null)),
  check (convidado is null or convidado <> user_id)
);
-- Uma vez por pessoa e por evento (o convidado dá uma recompensa, a quem o convidou).
create unique index recompensas_convite on public.recompensas (convidado) where tipo = 'convite';
create unique index recompensas_campeonato on public.recompensas (user_id, campeonato_id, ronda) where tipo = 'campeonato';
create unique index recompensas_desafio on public.recompensas (user_id, desafio_id) where tipo = 'desafio';
create index recompensas_user_ate on public.recompensas (user_id, ate desc);
create index recompensas_criado_em on public.recompensas (criado_em desc);
alter table public.recompensas enable row level security;
revoke all on public.recompensas from public, anon, authenticated;

-- Cada ronda/semana decide-se uma vez (também as que não dão prémio, com o motivo).
create table public.recompensas_eventos (
  tipo text not null check (tipo in ('campeonato', 'desafio')),
  ref text not null check (ref ~ '^[0-9]{1,19}(:[0-9]{1,2})?$'),
  decidido_em timestamptz not null default now(),
  participantes int not null check (participantes >= 0),
  premiados int not null check (premiados >= 0),
  motivo text check (motivo in ('poucos_participantes')),
  primary key (tipo, ref)
);
alter table public.recompensas_eventos enable row level security;
revoke all on public.recompensas_eventos from public, anon, authenticated;

-- Aviso no sino.
alter table public.avisos drop constraint avisos_tipo_check,
  add constraint avisos_tipo_check check (tipo in ('licenca_nivel', 'pc_ligado', 'equipa_entrou', 'beta_decisao', 'recompensa'));

-- ---------------------------------------------------------------------------------------
-- Internas

-- E-mail para comparar contas: minúsculas, sem "+etiqueta"; no Gmail também sem pontos.
create function public.email_normalizado(p text) returns text
language sql immutable set search_path = '' as $$
  select case when p is null or position('@' in p) = 0 then null else
    (select case when d in ('gmail.com', 'googlemail.com') then replace(l, '.', '') || '@gmail.com' else l || '@' || d end
       from (select split_part(split_part(lower(btrim(p)), '@', 1), '+', 1) as l,
                    split_part(lower(btrim(p)), '@', 2) as d) x)
  end
$$;
revoke execute on function public.email_normalizado(text) from public, anon, authenticated;

-- Até quando o piloto tem Pro por recompensas (null = nenhuma a correr agora; uma que só
-- começa depois do período já pago ainda não conta).
create function public.recompensa_pro_ate(p_user uuid) returns timestamptz
language sql stable security definer set search_path = '' as $$
  select max(r.ate) from public.recompensas r where r.user_id = p_user
  having bool_or(r.inicio <= now() and r.ate > now())
$$;
revoke execute on function public.recompensa_pro_ate(uuid) from public, anon, authenticated;

-- Dá uma recompensa (se ainda não foi dada para este evento) e avisa. Devolve true se deu.
create function public.recompensa_dar(p_user uuid, p_tipo text, p_dias int, p_convidado uuid,
  p_campeonato bigint, p_ronda smallint, p_desafio bigint, p_posicao int, p_descricao text) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
declare
  ini timestamptz;
  novo bigint;
begin
  if p_user is null or p_dias is null or p_dias not between 1 and 365 then
    return false;
  end if;
  -- Um piloto de cada vez (as datas somam-se).
  perform pg_advisory_xact_lock(hashtextextended('recompensa:' || p_user::text, 0));
  if not exists (select 1 from public.profiles p where p.id = p_user) then
    return false;
  end if;
  -- Começa quando acabar o que já tem: dias ganhos antes, a beta e o período já pago da
  -- subscrição (renova_em). Se a subscrição renovar, os dias correm em paralelo com o novo
  -- período (dar crédito no Stripe fica para quando houver pagamentos reais).
  ini := greatest(now(),
    coalesce((select max(r.ate) from public.recompensas r where r.user_id = p_user), now()),
    coalesce((select b.acesso_ate from public.beta_inscricoes b
              where b.user_id = p_user and b.estado = 'ativo' and b.acesso_ate > now()), now()),
    coalesce((select s.renova_em from public.subscriptions s
              where s.user_id = p_user and s.estado in ('ativa', 'teste') and s.renova_em < now() + interval '2 years'), now()));
  insert into public.recompensas (user_id, tipo, convidado, campeonato_id, ronda, desafio_id, posicao, descricao, dias, inicio, ate)
  values (p_user, p_tipo, p_convidado, p_campeonato, p_ronda, p_desafio, p_posicao, left(p_descricao, 80),
          p_dias, ini, ini + make_interval(days => p_dias))
  on conflict do nothing
  returning id into novo;
  if novo is null then
    return false;
  end if;
  perform public.criar_aviso(p_user, 'recompensa', 'plano',
    jsonb_strip_nulls(jsonb_build_object('tipo', p_tipo, 'dias', p_dias, 'posicao', p_posicao)));
  return true;
end $$;
revoke execute on function public.recompensa_dar(uuid, text, int, uuid, bigint, smallint, bigint, int, text)
  from public, anon, authenticated, service_role;

-- ---------------------------------------------------------------------------------------
-- Atribuir (servidor). Com tudo desligado não faz nada. Devolve quantas deu.
create function public.atribuir_recompensas() returns int
language plpgsql volatile security definer set search_path = '' as $$
declare
  cfg public.recompensas_config;
  r record;
  w record;
  n int := 0;
  nparts int;
  nprem int;
  ids uuid[];
begin
  -- Uma corrida de cada vez (pg_cron e o botão do Super Admin).
  if not pg_try_advisory_xact_lock(hashtextextended('atribuir_recompensas', 0)) then
    return 0;
  end if;

  -- Convites.
  select * into cfg from public.recompensas_config where tipo = 'convite' and ligado;
  if found then
    for r in
      select c.convidou, c.convidado
      from public.convidados c
      join public.subscriptions s on s.user_id = c.convidado
      join auth.users ui on ui.id = c.convidado
      join auth.users uo on uo.id = c.convidou
      where c.em >= cfg.ligado_desde
        and s.estado = 'ativa' and s.paga_desde is not null
        and s.paga_desde <= now() - make_interval(days => cfg.dias_pagos_min)
        -- Sem e-mail num dos lados não se pode comparar: não conta (o mais conservador).
        and public.email_normalizado(ui.email) is not null and public.email_normalizado(uo.email) is not null
        and public.email_normalizado(ui.email) <> public.email_normalizado(uo.email)
        and not exists (select 1 from public.recompensas x where x.tipo = 'convite' and x.convidado = c.convidado)
      order by s.paga_desde, c.convidado
      limit 1000
    loop
      if (select count(*) from public.recompensas x
          where x.user_id = r.convidou and x.tipo = 'convite' and x.criado_em > now() - interval '30 days')
         >= cfg.limite_30_dias then
        continue;
      end if;
      if public.recompensa_dar(r.convidou, 'convite', cfg.dias, r.convidado, null, null, null, null, null) then
        n := n + 1;
      end if;
    end loop;
  end if;

  -- Campeonatos: rondas fechadas, começadas depois de ligar, ainda por decidir.
  select * into cfg from public.recompensas_config where tipo = 'campeonato' and ligado;
  if found then
    for w in
      select rr.campeonato_id, rr.numero, c.nome
      from public.campeonato_rondas rr
      join public.campeonatos c on c.id = rr.campeonato_id
      where rr.fechada_em is not null and rr.inicio >= cfg.regras_desde and rr.fim <= now() - interval '1 hour'
        and not exists (select 1 from public.recompensas_eventos e
                        where e.tipo = 'campeonato' and e.ref = rr.campeonato_id || ':' || rr.numero)
      order by rr.fim
      limit 50
    loop
      select count(*) into nparts from public.campeonato_resultados_fechados f
      where f.campeonato_id = w.campeonato_id and f.numero = w.numero;
      nprem := 0;
      if nparts >= cfg.min_participantes then
        for r in
          -- As voltas do campeonato leem-se uma vez por ronda (não uma por premiado).
          with v as materialized (
            select x.user_id, x.tempo_ms from public.campeonato_voltas(w.campeonato_id) x
            where x.numero = w.numero and not x.suspeita
          )
          select f.user_id, f.posicao
          from public.campeonato_resultados_fechados f
          join public.campeonato_participantes p
            on p.campeonato_id = f.campeonato_id and p.user_id = f.user_id and p.saiu_em is null
          where f.campeonato_id = w.campeonato_id and f.numero = w.numero and f.posicao <= cfg.top_n
            and exists (select 1 from v where v.user_id = f.user_id and v.tempo_ms = f.melhor_ms)
          order by f.posicao
        loop
          if public.recompensa_dar(r.user_id, 'campeonato', cfg.dias, null, w.campeonato_id, w.numero, null,
                                   r.posicao, w.nome) then
            nprem := nprem + 1;
          end if;
        end loop;
      end if;
      insert into public.recompensas_eventos (tipo, ref, participantes, premiados, motivo)
      values ('campeonato', w.campeonato_id || ':' || w.numero, nparts, nprem,
              case when nparts < cfg.min_participantes then 'poucos_participantes' end);
      n := n + nprem;
    end loop;
  end if;

  -- Desafio semanal: semanas acabadas há mais de 1 hora, começadas depois de ligar.
  select * into cfg from public.recompensas_config where tipo = 'desafio' and ligado;
  if found then
    for w in
      select d.id, d.semana
      from public.desafios_semanais d
      where public.desafio_inicio(d.semana) >= cfg.regras_desde
        and public.desafio_fim(d.semana) <= now() - interval '1 hour'
        and not exists (select 1 from public.recompensas_eventos e where e.tipo = 'desafio' and e.ref = d.id::text)
      order by d.semana
      limit 10
    loop
      with v as (
        select x.user_id, x.tempo_ms, x.quando from public.desafio_voltas(w.id) x
        join public.desafio_participantes p on p.desafio_id = w.id and p.user_id = x.user_id
        where not x.suspeita
      ),
      melhor as (select v.user_id, min(v.tempo_ms) as melhor from v group by v.user_id),
      quando as (
        select m.user_id, m.melhor, min(v.quando) as quando
        from melhor m join v on v.user_id = m.user_id and v.tempo_ms = m.melhor
        group by m.user_id, m.melhor
      )
      -- A mesma ordem da classificação (classificacao_desafio_semanal), depois o id.
      select coalesce(array_agg(q.user_id order by q.melhor, q.quando, pr.nome_publico, q.user_id), '{}') into ids
      from quando q join public.profiles pr on pr.id = q.user_id;
      nparts := cardinality(ids);
      nprem := 0;
      if nparts >= cfg.min_participantes then
        for i in 1 .. least(cfg.top_n, nparts) loop
          if public.recompensa_dar(ids[i], 'desafio', cfg.dias, null, null, null, w.id, i,
                                   to_char(w.semana, 'YYYY-MM-DD')) then
            nprem := nprem + 1;
          end if;
        end loop;
      end if;
      insert into public.recompensas_eventos (tipo, ref, participantes, premiados, motivo)
      values ('desafio', w.id::text, nparts, nprem,
              case when nparts < cfg.min_participantes then 'poucos_participantes' end);
      n := n + nprem;
    end loop;
  end if;
  return n;
end $$;
revoke execute on function public.atribuir_recompensas() from public, anon, authenticated;
grant execute on function public.atribuir_recompensas() to service_role;

do $$
begin
  if exists (select 1 from pg_available_extensions where name = 'pg_cron') then
    create extension if not exists pg_cron;
    execute $c$select cron.schedule('atribuir-recompensas', '41 * * * *',
      'select public.atribuir_recompensas()')$c$;
  end if;
exception when others then
  raise warning 'pg_cron indisponível: correr atribuir_recompensas() à mão (Super Admin → Recompensas)';
end $$;

-- ---------------------------------------------------------------------------------------
-- Acesso Pro: também os dias ganhos (a seguir à beta). plano_pago_real não muda.
create or replace function public.tem_plano_pago(p_user uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select public.plano_pago_real(p_user) or public.na_beta(p_user)
      or public.recompensa_pro_ate(p_user) is not null
$$;

create or replace function public.meu_plano() returns text
language sql stable security definer set search_path = '' as $$
  select coalesce(
    (select s.plano from public.subscriptions s
      where s.user_id = auth.uid() and s.estado in ('ativa', 'teste', 'pagamento_falhou')),
    case when public.tem_lugar_pago_equipa(auth.uid()) then 'equipa' end,
    case when public.na_beta(auth.uid()) then 'beta' end,
    case when public.recompensa_pro_ate(auth.uid()) is not null then 'oferta' end,
    'gratis')
  where auth.uid() is not null
$$;

-- ---------------------------------------------------------------------------------------
-- Piloto: o que ganhou (sem nunca dizer quem foi o convidado).
create function public.minhas_recompensas()
returns table (tipo text, dias int, inicio timestamptz, ate timestamptz, criado_em timestamptz,
  posicao int, ronda int, descricao text)
language plpgsql stable security definer set search_path = '' as $$
begin
  if auth.uid() is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  return query
    select r.tipo, r.dias::int, r.inicio, r.ate, r.criado_em, r.posicao::int, r.ronda::int, r.descricao
    from public.recompensas r where r.user_id = auth.uid()
    order by r.criado_em desc, r.id desc
    limit 200;
end $$;
revoke execute on function public.minhas_recompensas() from public, anon;
grant execute on function public.minhas_recompensas() to authenticated;

-- Com sessão: as recompensas ligadas e as regras (para o piloto saber antes de competir ou
-- convidar). Sem nada sobre quem recebeu.
create function public.recompensas_publicas()
returns table (tipo text, dias int, top_n int, min_participantes int, limite_30_dias int,
  dias_pagos_min int, ligado_desde timestamptz)
language plpgsql stable security definer set search_path = '' as $$
begin
  if auth.uid() is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  return query
    select c.tipo, c.dias::int, c.top_n::int, c.min_participantes::int, c.limite_30_dias::int,
           c.dias_pagos_min::int,
           -- Convites: desde que ligou; campeonatos e desafio: desde as regras atuais.
           case when c.tipo = 'convite' then c.ligado_desde else c.regras_desde end
    from public.recompensas_config c where c.ligado;
end $$;
revoke execute on function public.recompensas_publicas() from public, anon;
grant execute on function public.recompensas_publicas() to authenticated;

-- ---------------------------------------------------------------------------------------
-- Super Admin (com 2FA: is_super_admin)

create function public.recompensas_admin_config()
returns table (tipo text, ligado boolean, ligado_desde timestamptz, regras_desde timestamptz, dias int, top_n int,
  min_participantes int, limite_30_dias int, dias_pagos_min int, atualizado_em timestamptz)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  return query
    select c.tipo, c.ligado, c.ligado_desde, c.regras_desde, c.dias::int, c.top_n::int, c.min_participantes::int,
           c.limite_30_dias::int, c.dias_pagos_min::int, c.atualizado_em
    from public.recompensas_config c order by array_position(array['convite', 'campeonato', 'desafio'], c.tipo);
end $$;

-- Muda uma recompensa. Os campos que não se aplicam ao tipo têm de vir vazios. Ligar sem
-- todos os valores dá erro 'incompleto'.
create function public.recompensas_definir(p_tipo text, p_ligado boolean, p_dias int, p_top_n int,
  p_min_participantes int, p_limite_30_dias int, p_dias_pagos_min int) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  if p_tipo is null or p_tipo not in ('convite', 'campeonato', 'desafio') or p_ligado is null then
    raise exception 'tipo' using errcode = 'P0001';
  end if;
  if (p_dias is not null and p_dias not between 1 and 365)
     or (p_top_n is not null and p_top_n not between 1 and 10)
     or (p_min_participantes is not null and p_min_participantes not between 2 and 10000)
     or (p_limite_30_dias is not null and p_limite_30_dias not between 1 and 100)
     or (p_dias_pagos_min is not null and p_dias_pagos_min not between 14 and 90) then
    raise exception 'valores' using errcode = 'P0001';
  end if;
  if p_tipo = 'convite' and (p_top_n is not null or p_min_participantes is not null) then
    raise exception 'valores' using errcode = 'P0001';
  end if;
  if p_tipo <> 'convite' and (p_limite_30_dias is not null or p_dias_pagos_min is not null) then
    raise exception 'valores' using errcode = 'P0001';
  end if;
  if p_min_participantes is not null and p_top_n is not null and p_min_participantes <= p_top_n then
    raise exception 'participantes' using errcode = 'P0001';
  end if;
  if p_ligado and (p_dias is null or case when p_tipo = 'convite'
                     then p_limite_30_dias is null or p_dias_pagos_min is null
                     else p_top_n is null or p_min_participantes is null end) then
    raise exception 'incompleto' using errcode = 'P0001';
  end if;
  update public.recompensas_config set ligado = p_ligado, dias = p_dias, top_n = p_top_n,
    min_participantes = p_min_participantes, limite_30_dias = p_limite_30_dias,
    dias_pagos_min = p_dias_pagos_min
  where tipo = p_tipo;
  return found;
end $$;

-- Correr a atribuição agora (o mesmo que o pg_cron).
create function public.recompensas_atribuir_agora() returns int
language plpgsql volatile security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  return public.atribuir_recompensas();
end $$;

-- As últimas recompensas dadas (nome público de quem recebeu; nunca o convidado).
create function public.recompensas_lista_admin()
returns table (criado_em timestamptz, nome_publico text, tipo text, dias int, posicao int, ronda int,
  descricao text, ate timestamptz)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  return query
    select r.criado_em, p.nome_publico, r.tipo, r.dias::int, r.posicao::int, r.ronda::int, r.descricao, r.ate
    from public.recompensas r join public.profiles p on p.id = r.user_id
    order by r.criado_em desc, r.id desc
    limit 200;
end $$;

-- Rondas/semanas já decididas (com quantos participantes e se deram prémio).
create function public.recompensas_eventos_admin()
returns table (tipo text, ref text, decidido_em timestamptz, participantes int, premiados int, motivo text)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  return query
    select e.tipo, e.ref, e.decidido_em, e.participantes, e.premiados, e.motivo
    from public.recompensas_eventos e order by e.decidido_em desc limit 200;
end $$;

do $$
declare f text;
begin
  foreach f in array array['recompensas_admin_config()',
    'recompensas_definir(text, boolean, int, int, int, int, int)', 'recompensas_atribuir_agora()',
    'recompensas_lista_admin()', 'recompensas_eventos_admin()'] loop
    execute format('revoke execute on function public.%s from public, anon', f);
    execute format('grant execute on function public.%s to authenticated', f);
  end loop;
end $$;

-- ---------------------------------------------------------------------------------------
-- Exportar os meus dados: igual à 20261220030000, mais as recompensas recebidas.
create or replace function public.exportar_meus_dados(p_parte text default 'conta', p_pagina int default 0) returns jsonb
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
      'volta_aberta_pedidos', coalesce((select jsonb_agg(x.criado_em order by x.criado_em) from public.volta_aberta_pedidos x where x.user_id = eu), '[]'),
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
      -- Recompensas e prémios recebidos (dias de Pro), sem quem foi o convidado.
      'recompensas', coalesce((select jsonb_agg(jsonb_build_object('tipo', x.tipo, 'dias', x.dias, 'inicio', x.inicio,
                       'ate', x.ate, 'criado_em', x.criado_em, 'posicao', x.posicao, 'ronda', x.ronda,
                       'descricao', x.descricao) order by x.criado_em, x.id)
                     from public.recompensas x where x.user_id = eu), '[]'),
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
