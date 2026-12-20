-- 4.1 Pagamentos (Stripe, PLANO §7E/§12; skill pagamentos-subscricoes).
-- O plano do piloto vem SÓ do webhook assinado do Stripe (função stripe-webhook, com o
-- service_role). Nada aqui é escrito pelo browser nem pelo piloto.
-- Idempotência: cada evento do Stripe fica registado na mesma transação em que se aplica;
-- o mesmo evento duas vezes não muda nada. Ordem: a função do servidor volta a ler a
-- subscrição ao Stripe e passa a hora dessa leitura; uma leitura mais antiga do que a
-- aplicada não sobrepõe.
-- Casos estranhos (duas subscrições da mesma conta, cliente ligado a outra conta, país de
-- faturação onde não vendemos) não são resolvidos sozinhos: ficam em pagamentos_anomalias
-- para o Super Admin ver.

alter table public.subscriptions
  add column stripe_subscription_id text unique check (stripe_subscription_id ~ '^sub_[A-Za-z0-9]{1,250}$'),
  add column stripe_customer_id text check (stripe_customer_id ~ '^cus_[A-Za-z0-9]{1,250}$'),
  add column periodo text check (periodo in ('mensal', 'anual')),
  add column cancelar_no_fim boolean not null default false,
  add column lido_stripe_em timestamptz;

-- Cliente do Stripe de cada conta (um só).
create table public.stripe_clientes (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  customer_id text not null unique check (customer_id ~ '^cus_[A-Za-z0-9]{1,250}$'),
  criado_em timestamptz not null default now()
);

-- Eventos já tratados (idempotência).
create table public.stripe_eventos (
  id text primary key check (id ~ '^evt_[A-Za-z0-9]{1,250}$'),
  tipo text not null check (length(tipo) between 1 and 100),
  resultado text not null check (resultado in ('aplicado', 'antigo', 'anomalia', 'ignorado')),
  recebido_em timestamptz not null default now()
);

create table public.pagamentos_anomalias (
  id bigint generated always as identity primary key,
  em timestamptz not null default now(),
  evento_id text check (evento_id ~ '^evt_[A-Za-z0-9]{1,250}$'),
  user_id uuid references public.profiles (id) on delete set null,
  motivo text not null check (motivo in ('duas_subscricoes', 'cliente_de_outra_conta', 'sem_conta',
    'pais_nao_vendavel', 'preco_desconhecido', 'subscricao_sem_conta', 'cliente_diferente',
    'pais_cartao', 'reembolso', 'disputa')),
  detalhe jsonb not null default '{}' check (pg_column_size(detalhe) < 4096),
  resolvida_em timestamptz
);
create index pagamentos_anomalias_abertas on public.pagamentos_anomalias (em) where resolvida_em is null;
-- A mesma anomalia do mesmo evento só uma vez (o Stripe repete eventos).
create unique index pagamentos_anomalias_evento on public.pagamentos_anomalias (evento_id, motivo);

alter table public.stripe_clientes enable row level security;
alter table public.stripe_eventos enable row level security;
alter table public.pagamentos_anomalias enable row level security;
revoke all on public.stripe_clientes, public.stripe_eventos, public.pagamentos_anomalias
  from public, anon, authenticated;

-- ---------------------------------------------------------------------------------------
-- Países onde se vende: os abertos na tabela de países (UE-27 e Brasil, abertos um a um
-- no Super Admin).
create function public.pais_vendavel(p_pais text) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.countries c where c.code = upper(p_pais) and c.estado = 'aberto')
$$;

-- Antes de abrir o pagamento: o piloto tem perfil, morada num país onde se vende e não
-- tem já uma subscrição em curso. Devolve 'ok', 'sem_perfil', 'pais' ou 'ja_tem', e o país.
create function public.pode_comprar(p_user uuid)
returns table (estado text, pais text)
language sql stable security definer set search_path = '' as $$
  select case
      when not exists (select 1 from public.profiles p where p.id = p_user) then 'sem_perfil'
      when exists (select 1 from public.subscriptions s where s.user_id = p_user
                   and s.estado in ('ativa', 'teste', 'pagamento_falhou')) then 'ja_tem'
      when a.pais is null or not public.pais_vendavel(a.pais) then 'pais'
      else 'ok' end,
    a.pais::text
  from (select 1) um
  left join public.addresses a on a.user_id = p_user
$$;

-- Liga a conta ao cliente do Stripe (uma vez). Devolve o cliente que fica ligado; se a
-- conta já tinha outro, devolve esse (o novo não fica ligado).
create function public.ligar_cliente_stripe(p_user uuid, p_customer text) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare v text;
begin
  insert into public.stripe_clientes (user_id, customer_id) values (p_user, p_customer)
  on conflict (user_id) do nothing;
  select customer_id into v from public.stripe_clientes where user_id = p_user;
  return v;
end $$;

create function public.cliente_stripe(p_user uuid) returns text
language sql stable security definer set search_path = '' as $$
  select customer_id from public.stripe_clientes where user_id = p_user
$$;

create function public.registar_anomalia_pagamento(p_evento text, p_user uuid, p_motivo text, p_detalhe jsonb)
returns void language sql volatile security definer set search_path = '' as $$
  insert into public.pagamentos_anomalias (evento_id, user_id, motivo, detalhe)
  values (p_evento, (select id from public.profiles where id = p_user), p_motivo, coalesce(p_detalhe, '{}'))
  on conflict (evento_id, motivo) do nothing
$$;

-- Regista um evento sem efeito (tipos que não mudam o plano). true se é novo.
create function public.registar_evento_stripe(p_evento text, p_tipo text, p_resultado text)
returns boolean language plpgsql volatile security definer set search_path = '' as $$
begin
  insert into public.stripe_eventos (id, tipo, resultado) values (p_evento, p_tipo, p_resultado)
  on conflict (id) do nothing;
  return found;
end $$;

-- Aplica o estado de uma subscrição lido ao Stripe. Devolve 'aplicado', 'repetido',
-- 'antigo' ou 'anomalia'. Um evento de cada vez por conta (trinco), para que duas entregas
-- em paralelo não se sobreponham. Plano e período nulos só para descer (cancelada ou
-- pagamento em falta) uma subscrição cujo preço já não reconhecemos: mantém os atuais.
create function public.aplicar_subscricao_stripe(
  p_evento text, p_tipo text, p_user uuid, p_customer text, p_sub text, p_estado text,
  p_plano text, p_periodo text, p_renova_em timestamptz, p_cancelar_no_fim boolean, p_lido_em timestamptz
) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare
  atual public.subscriptions;
  dono uuid;
  v_res text := 'aplicado';
begin
  if p_estado not in ('ativa', 'teste', 'pagamento_falhou', 'cancelada')
     or (p_plano is null) <> (p_periodo is null)
     or (p_plano is not null and (p_plano not in ('pro', 'equipa') or p_periodo not in ('mensal', 'anual')))
     or (p_plano is null and p_estado in ('ativa', 'teste')) then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  if p_user is not null then
    perform pg_advisory_xact_lock(hashtextextended('subscricao:' || p_user::text, 0));
  end if;
  -- Idempotência: o mesmo evento só conta uma vez.
  insert into public.stripe_eventos (id, tipo, resultado) values (p_evento, p_tipo, 'aplicado')
  on conflict (id) do nothing;
  if not found then
    return 'repetido';
  end if;

  if p_user is null or not exists (select 1 from public.profiles where id = p_user) then
    v_res := 'anomalia';
    insert into public.pagamentos_anomalias (evento_id, motivo, detalhe)
    values (p_evento, 'sem_conta', jsonb_build_object('subscricao', p_sub, 'cliente', p_customer));
  else
    -- O cliente tem de ser o desta conta (ou ainda não estar ligado a nenhuma).
    select user_id into dono from public.stripe_clientes where customer_id = p_customer;
    if dono is null and exists (select 1 from public.stripe_clientes where user_id = p_user) then
      -- A conta já tem outro cliente: o portal abriria o antigo e o piloto não geria esta.
      v_res := 'anomalia';
      insert into public.pagamentos_anomalias (evento_id, user_id, motivo, detalhe)
      values (p_evento, p_user, 'cliente_diferente', jsonb_build_object('subscricao', p_sub, 'cliente', p_customer));
    elsif dono is not null and dono <> p_user then
      v_res := 'anomalia';
      insert into public.pagamentos_anomalias (evento_id, user_id, motivo, detalhe)
      values (p_evento, p_user, 'cliente_de_outra_conta', jsonb_build_object('subscricao', p_sub, 'cliente', p_customer));
    else
      perform public.ligar_cliente_stripe(p_user, p_customer);
      select * into atual from public.subscriptions where user_id = p_user for update;
      if found and atual.stripe_subscription_id is distinct from p_sub then
        if p_estado = 'cancelada' then
          -- Uma subscrição antiga a acabar não mexe na que está em vigor.
          v_res := 'antigo';
        elsif atual.estado in ('ativa', 'teste', 'pagamento_falhou') then
          v_res := 'anomalia';
          insert into public.pagamentos_anomalias (evento_id, user_id, motivo, detalhe)
          values (p_evento, p_user, 'duas_subscricoes',
            jsonb_build_object('em_vigor', atual.stripe_subscription_id, 'nova', p_sub));
        end if;
      elsif found and atual.lido_stripe_em is not null and atual.lido_stripe_em > p_lido_em then
        v_res := 'antigo';
      elsif p_plano is null and not found then
        -- Descer sem saber o plano, e não há nada para descer.
        v_res := 'antigo';
      end if;
      if v_res = 'aplicado' then
        insert into public.subscriptions (user_id, fornecedor, estado, plano, renova_em,
          stripe_subscription_id, stripe_customer_id, periodo, cancelar_no_fim, lido_stripe_em)
        values (p_user, 'stripe', p_estado, coalesce(p_plano, atual.plano), p_renova_em, p_sub, p_customer,
          coalesce(p_periodo, atual.periodo), coalesce(p_cancelar_no_fim, false), p_lido_em)
        on conflict (user_id) do update set
          estado = excluded.estado, plano = excluded.plano, renova_em = excluded.renova_em,
          stripe_subscription_id = excluded.stripe_subscription_id,
          stripe_customer_id = excluded.stripe_customer_id, periodo = excluded.periodo,
          cancelar_no_fim = excluded.cancelar_no_fim, lido_stripe_em = excluded.lido_stripe_em
        where public.subscriptions.lido_stripe_em is null
          or public.subscriptions.lido_stripe_em <= excluded.lido_stripe_em;
        if not found then
          v_res := 'antigo';
        else
          update public.profiles
            set plano = case when p_estado in ('ativa', 'teste') then coalesce(p_plano, atual.plano) else 'gratis' end
            where id = p_user;
        end if;
      end if;
    end if;
  end if;
  update public.stripe_eventos set resultado = v_res where id = p_evento;
  return v_res;
end $$;

revoke execute on function public.pais_vendavel(text) from public, anon, authenticated;
revoke execute on function public.pode_comprar(uuid) from public, anon, authenticated;
revoke execute on function public.ligar_cliente_stripe(uuid, text) from public, anon, authenticated;
revoke execute on function public.cliente_stripe(uuid) from public, anon, authenticated;
revoke execute on function public.registar_anomalia_pagamento(text, uuid, text, jsonb) from public, anon, authenticated;
revoke execute on function public.registar_evento_stripe(text, text, text) from public, anon, authenticated;
revoke execute on function public.aplicar_subscricao_stripe(text, text, uuid, text, text, text, text, text, timestamptz, boolean, timestamptz) from public, anon, authenticated;
grant execute on function public.pais_vendavel(text) to service_role;
grant execute on function public.pode_comprar(uuid) to service_role;
grant execute on function public.ligar_cliente_stripe(uuid, text) to service_role;
grant execute on function public.cliente_stripe(uuid) to service_role;
grant execute on function public.registar_anomalia_pagamento(text, uuid, text, jsonb) to service_role;
grant execute on function public.registar_evento_stripe(text, text, text) to service_role;
grant execute on function public.aplicar_subscricao_stripe(text, text, uuid, text, text, text, text, text, timestamptz, boolean, timestamptz) to service_role;
grant select, insert, update, delete on public.stripe_clientes, public.stripe_eventos, public.pagamentos_anomalias to service_role;

-- ---------------------------------------------------------------------------------------
-- Super Admin: ver as anomalias e marcá-las como resolvidas (precisa de 2FA: is_super_admin).
create function public.anomalias_pagamento(p_todas boolean default false)
returns table (id bigint, em timestamptz, motivo text, nome_publico text, detalhe jsonb, resolvida_em timestamptz)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  return query
    select a.id, a.em, a.motivo, p.nome_publico, a.detalhe, a.resolvida_em
    from public.pagamentos_anomalias a
    left join public.profiles p on p.id = a.user_id
    where p_todas or a.resolvida_em is null
    order by a.em desc
    limit 200;
end $$;

create function public.resolver_anomalia_pagamento(p_id bigint) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  update public.pagamentos_anomalias set resolvida_em = now() where id = p_id and resolvida_em is null;
  return found;
end $$;

revoke execute on function public.anomalias_pagamento(boolean) from public, anon;
revoke execute on function public.resolver_anomalia_pagamento(bigint) from public, anon;
grant execute on function public.anomalias_pagamento(boolean) to authenticated;
grant execute on function public.resolver_anomalia_pagamento(bigint) to authenticated;
