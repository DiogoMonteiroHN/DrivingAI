-- Preços dos planos e métodos de pagamento por país, mudados no Super Admin (PLANO §7E).
--
-- Preços:
-- - A base de dados é a fonte do VALOR. Cada preço novo cria, pela função `pagamentos` (que tem
--   a chave do Stripe), um preço igual no Stripe; o código desse preço fica em `stripe_preco`.
--   O site mostra o valor daqui (que o Stripe não deixa mudar depois de criado), por isso o que
--   se mostra é o que se cobra.
-- - Os preços nunca se mudam nem se apagam: um valor novo é uma linha nova e a anterior fica
--   desativada (histórico, e o webhook continua a reconhecer quem paga o preço antigo; no Stripe
--   quem já paga fica no seu preço).
-- - Só Pro e Equipa por agora. Os lugares extra do Equipa continuam nos segredos da função
--   (STRIPE_PRECO_LUGAR_*): mudar o preço de quem já tem lugares exige outro passo.
-- - Sem nenhuma linha ativa para um plano/período, a função usa os segredos STRIPE_PRECO_*
--   como até aqui. Com uma linha ativa, usa só a linha (sem código do Stripe: não se vende).
--
-- Métodos por país:
-- - Para cada país, os métodos aceites (cartão pelo Stripe; Multibanco e MB WAY pelo
--   fornecedor escolhido: ifthenpay ou Eupago). País sem linha: só cartão.
-- - Por agora só se guarda a escolha; o pagamento por Multibanco/MB WAY entra quando os
--   fornecedores estiverem ligados (passo próprio). Nesse passo: decidir se um país pode ficar
--   sem cartão (hoje a tabela aceita-o, porque ainda não tem efeito).

create table public.precos_planos (
  id bigint generated always as identity primary key,
  plano text not null check (plano in ('pro', 'equipa')),
  periodo text not null check (periodo in ('mensal', 'anual')),
  -- Cêntimos, IVA incluído.
  valor_cents integer not null check (valor_cents between 100 and 10000000),
  moeda char(3) not null default 'EUR' check (moeda = 'EUR'),
  ativo boolean not null default true,
  stripe_preco text unique check (stripe_preco ~ '^price_[A-Za-z0-9]{1,250}$'),
  -- Sem chave estrangeira: apagar a conta do admin não apaga nem trava o histórico.
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  desativado_em timestamptz,
  check (ativo = (desativado_em is null))
);
create unique index precos_planos_um_ativo on public.precos_planos (plano, periodo) where ativo;
alter table public.precos_planos enable row level security;
revoke all on public.precos_planos from public, anon, authenticated;
grant select on public.precos_planos to authenticated;
create policy "precos: super admin lê" on public.precos_planos for select to authenticated
  using ((select public.is_super_admin()));

-- Só se desativa uma linha ou se lhe junta o código do Stripe (uma vez); nunca se apaga.
create function public.precos_planos_protegidos() returns trigger
language plpgsql set search_path = '' as $$
begin
  if tg_op = 'DELETE' then
    raise exception 'os preços não se apagam' using errcode = 'insufficient_privilege';
  end if;
  if new.id <> old.id or new.plano <> old.plano or new.periodo <> old.periodo
     or new.valor_cents <> old.valor_cents or new.moeda <> old.moeda
     or new.criado_por <> old.criado_por or new.criado_em <> old.criado_em
     or (old.stripe_preco is not null and new.stripe_preco is distinct from old.stripe_preco)
     or (not old.ativo and new.ativo)
     or (old.desativado_em is not null and new.desativado_em is distinct from old.desativado_em) then
    raise exception 'um preço não se muda: cria-se outro' using errcode = 'insufficient_privilege';
  end if;
  return new;
end $$;
create trigger precos_planos_protegidos before update or delete on public.precos_planos
  for each row execute function public.precos_planos_protegidos();

-- truncate não dispara o trigger de linha: fechado à parte.
create function public.precos_planos_sem_truncate() returns trigger
language plpgsql set search_path = '' as $$
begin
  raise exception 'os preços não se apagam' using errcode = 'insufficient_privilege';
end $$;
create trigger precos_planos_sem_truncate before truncate on public.precos_planos
  for each statement execute function public.precos_planos_sem_truncate();
revoke execute on function public.precos_planos_protegidos(), public.precos_planos_sem_truncate() from public, anon, authenticated, service_role;

create table public.metodos_pagamento_pais (
  pais char(2) primary key references public.countries (code),
  metodos text[] not null check (cardinality(metodos) between 1 and 3
    and metodos <@ array['cartao', 'multibanco', 'mbway']::text[]),
  fornecedor_multibanco text check (fornecedor_multibanco in ('ifthenpay', 'eupago')),
  fornecedor_mbway text check (fornecedor_mbway in ('ifthenpay', 'eupago')),
  -- Sem chave estrangeira: a escolha do país continua a valer se a conta do admin for apagada.
  atualizado_por uuid not null,
  atualizado_em timestamptz not null default now(),
  check (('multibanco' = any (metodos)) = (fornecedor_multibanco is not null)),
  check (('mbway' = any (metodos)) = (fornecedor_mbway is not null))
);
alter table public.metodos_pagamento_pais enable row level security;
revoke all on public.metodos_pagamento_pais from public, anon, authenticated;
grant select on public.metodos_pagamento_pais to authenticated;
create policy "metodos: super admin lê" on public.metodos_pagamento_pais for select to authenticated
  using ((select public.is_super_admin()));

-- O truncate não passa pela auditoria.
revoke truncate on public.metodos_pagamento_pais from service_role;
create trigger auditoria_metodos_pagamento after insert or update or delete on public.metodos_pagamento_pais
  for each row execute function public.auditar_alteracao_admin('metodos_pagamento', 'pais', '', '', '');

-- Página pública: os preços ativos (sem códigos do Stripe nem quem os criou).
create function public.precos_publicos()
returns table (plano text, periodo text, valor_cents integer, moeda text)
language sql stable security definer set search_path = '' as $$
  select p.plano, p.periodo, p.valor_cents, p.moeda::text
  from public.precos_planos p where p.ativo
  order by p.plano, p.periodo
$$;
revoke execute on function public.precos_publicos() from public;
grant execute on function public.precos_publicos() to anon, authenticated;

-- Função `pagamentos` (service role): todos os preços com código do Stripe, ativos ou não,
-- para escolher o de cada compra e reconhecer subscrições com preços antigos.
create function public.precos_stripe()
returns table (plano text, periodo text, stripe_preco text, ativo boolean, valor_cents integer)
language sql stable security definer set search_path = '' as $$
  select p.plano, p.periodo, p.stripe_preco, p.ativo, p.valor_cents
  from public.precos_planos p where p.stripe_preco is not null or p.ativo
$$;
revoke execute on function public.precos_stripe() from public, anon, authenticated;
grant execute on function public.precos_stripe() to service_role;

-- Função `pagamentos` (service role), depois de confirmar com o JWT do admin que é Super Admin
-- com 2FA (is_super_admin) e de criar o preço no Stripe: desativa o ativo e cria o novo.
-- `p_anterior`: o preço que vinha dos segredos e que este substitui. Fica no histórico (já
-- desativado) para o webhook continuar a reconhecer quem o paga, mesmo sem o segredo.
-- Devolve false se esse preço já é o ativo (nada muda). Fica na auditoria.
create function public.registar_preco_plano(p_admin uuid, p_plano text, p_periodo text, p_valor integer, p_stripe text,
  p_anterior text default null, p_anterior_valor integer default null)
returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  v_ativo public.precos_planos;
begin
  if not exists (select 1 from public.super_admins a where a.user_id = p_admin) then
    raise exception 'só o Super Admin' using errcode = 'insufficient_privilege';
  end if;
  if p_stripe is null then
    raise exception 'falta o preço do Stripe' using errcode = 'check_violation';
  end if;
  -- Um pedido de cada vez por plano e período.
  perform pg_advisory_xact_lock(hashtextextended('precos_planos:' || p_plano || ':' || p_periodo, 0));
  select * into v_ativo from public.precos_planos p where p.plano = p_plano and p.periodo = p_periodo and p.ativo;
  if v_ativo.stripe_preco = p_stripe then
    return false;
  end if;
  if p_anterior is not null and p_anterior <> p_stripe
     and not exists (select 1 from public.precos_planos p where p.stripe_preco = p_anterior) then
    insert into public.precos_planos (plano, periodo, valor_cents, stripe_preco, criado_por, ativo, desativado_em)
      values (p_plano, p_periodo, p_anterior_valor, p_anterior, p_admin, false, now());
  end if;
  update public.precos_planos p set ativo = false, desativado_em = now() where p.id = v_ativo.id;
  insert into public.precos_planos (plano, periodo, valor_cents, stripe_preco, criado_por)
    values (p_plano, p_periodo, p_valor, p_stripe, p_admin);
  insert into public.admin_auditoria (feito_por, acao, area, alvo, antes, depois)
    values (p_admin, case when v_ativo.id is null and p_anterior is null then 'criar' else 'mudar' end, 'precos',
      p_plano || '_' || p_periodo,
      case when coalesce(v_ativo.valor_cents, p_anterior_valor) is not null
        then jsonb_build_object('valor_cents', coalesce(v_ativo.valor_cents, p_anterior_valor), 'stripe_preco', coalesce(v_ativo.stripe_preco, p_anterior)) end,
      jsonb_build_object('valor_cents', p_valor, 'stripe_preco', p_stripe));
  return true;
end $$;
revoke execute on function public.registar_preco_plano(uuid, text, text, integer, text, text, integer) from public, anon, authenticated;
grant execute on function public.registar_preco_plano(uuid, text, text, integer, text, text, integer) to service_role;

-- Super Admin: histórico dos preços (o mais recente primeiro).
create function public.admin_precos()
returns table (id bigint, plano text, periodo text, valor_cents integer, ativo boolean, stripe_preco text, criado_em timestamptz, desativado_em timestamptz)
language sql stable security definer set search_path = '' as $$
  select p.id, p.plano, p.periodo, p.valor_cents, p.ativo, p.stripe_preco, p.criado_em, p.desativado_em
  from public.precos_planos p
  where public.is_super_admin()
  order by p.criado_em desc, p.id desc
  limit 200
$$;
revoke execute on function public.admin_precos() from public, anon;
grant execute on function public.admin_precos() to authenticated;

-- Super Admin: países abertos e os métodos de cada um (sem linha = só cartão).
create function public.admin_metodos_pais()
returns table (pais text, nome text, metodos text[], fornecedor_multibanco text, fornecedor_mbway text, atualizado_em timestamptz)
language sql stable security definer set search_path = '' as $$
  select c.code::text, c.nome, coalesce(m.metodos, array['cartao']::text[]), m.fornecedor_multibanco, m.fornecedor_mbway, m.atualizado_em
  from public.countries c
  left join public.metodos_pagamento_pais m on m.pais = c.code
  where public.is_super_admin() and c.estado = 'aberto'
  order by c.nome
$$;
revoke execute on function public.admin_metodos_pais() from public, anon;
grant execute on function public.admin_metodos_pais() to authenticated;

-- Super Admin: muda os métodos de um país. Validação aqui (a tabela também a tem).
create function public.definir_metodos_pais(p_pais text, p_metodos text[], p_fornecedor_multibanco text, p_fornecedor_mbway text)
returns void
language plpgsql security definer set search_path = '' as $$
declare
  v_metodos text[];
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = 'insufficient_privilege';
  end if;
  -- Sem repetidos; a ordem não conta.
  select array_agg(distinct x order by x) into v_metodos from unnest(p_metodos) x;
  if v_metodos is null then
    raise exception 'pelo menos um método' using errcode = 'check_violation';
  end if;
  if not exists (select 1 from public.countries c where c.code = upper(p_pais) and c.estado = 'aberto') then
    raise exception 'só países abertos' using errcode = 'check_violation';
  end if;
  insert into public.metodos_pagamento_pais (pais, metodos, fornecedor_multibanco, fornecedor_mbway, atualizado_por)
  values (upper(p_pais), v_metodos,
          case when 'multibanco' = any (v_metodos) then p_fornecedor_multibanco end,
          case when 'mbway' = any (v_metodos) then p_fornecedor_mbway end,
          (select auth.uid()))
  on conflict (pais) do update set
    metodos = excluded.metodos,
    fornecedor_multibanco = excluded.fornecedor_multibanco,
    fornecedor_mbway = excluded.fornecedor_mbway,
    atualizado_por = excluded.atualizado_por,
    atualizado_em = now();
end $$;
revoke execute on function public.definir_metodos_pais(text, text[], text, text) from public, anon;
grant execute on function public.definir_metodos_pais(text, text[], text, text) to authenticated;
