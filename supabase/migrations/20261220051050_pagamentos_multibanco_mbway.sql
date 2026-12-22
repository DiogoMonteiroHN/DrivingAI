-- Multibanco e MB WAY pelo ifthenpay ou pelo Eupago, configurados no Super Admin.
--
-- Como funciona:
-- - Não há cobrança automática: cada pagamento dá um período (1 mês ou 1 ano) do Pro ou do
--   Equipa. Quando acaba, o plano acaba (pg_cron de hora a hora). O piloto é avisado no sino 5
--   dias antes e pode renovar nos últimos 15 dias (o novo período soma-se ao que falta).
-- - O período fica em `subscriptions` (fornecedor 'ifthenpay' ou 'eupago', sem subscrição do
--   Stripe, `cancelar_no_fim`), por isso o resto do produto vê um plano pago como os outros.
-- - Um pagamento só conta depois de a função `pagamentos-referencia` PERGUNTAR ao fornecedor se
--   aquele pedido foi pago. O aviso (webhook) deles é só uma campainha: um aviso falso não dá nada.
-- - Dinheiro recebido que não se pode aplicar (já há subscrição do Stripe, outro plano, conta
--   apagada) não se resolve sozinho: fica 'pago_sem_efeito' e em pagamentos_anomalias.
--
-- Chaves: no Supabase Vault (nunca numa tabela; o painel só diz se existem). Só o Super Admin
-- com 2FA as muda; só a função (service role) as lê.
--
-- Modo 'teste' (por defeito): só os Super Admins veem os métodos. Eupago: sandbox deles.
-- ifthenpay: referências Multibanco da sandbox (o MB WAY deles não tem sandbox) e o pagamento
-- simula-se no Super Admin.
--
-- Muda: definir_metodos_pais (20261220050050): o cartão fica sempre aceite.

alter table public.subscriptions drop constraint subscriptions_fornecedor_check,
  add constraint subscriptions_fornecedor_check check (fornecedor in ('stripe', 'ifthenpay', 'eupago'));
-- Fim do período de que já se avisou o piloto.
alter table public.subscriptions add column fim_avisado timestamptz;

-- Uma linha com subscrição do Stripe é do Stripe (aplicar_subscricao_stripe só escreve o
-- fornecedor ao criar a linha; sem isto, quem passasse da referência para o cartão ficava com o
-- fornecedor antigo).
create function public.subscricao_fornecedor() returns trigger
language plpgsql set search_path = '' as $$
begin
  if new.stripe_subscription_id is not null then
    new.fornecedor := 'stripe';
    new.fim_avisado := null;
  end if;
  return new;
end $$;
revoke execute on function public.subscricao_fornecedor() from public, anon, authenticated, service_role;
create trigger subscriptions_fornecedor before insert or update on public.subscriptions
  for each row execute function public.subscricao_fornecedor();

alter table public.pagamentos_anomalias drop constraint pagamentos_anomalias_motivo_check,
  add constraint pagamentos_anomalias_motivo_check check (motivo in ('duas_subscricoes', 'cliente_de_outra_conta', 'sem_conta',
    'pais_nao_vendavel', 'preco_desconhecido', 'subscricao_sem_conta', 'cliente_diferente',
    'pais_cartao', 'reembolso', 'disputa', 'referencia_sem_efeito'));

alter table public.avisos drop constraint avisos_tipo_check,
  add constraint avisos_tipo_check check (tipo in ('licenca_nivel', 'pc_ligado', 'equipa_entrou', 'beta_decisao', 'recompensa',
    'plano_pago', 'plano_acaba'));

-- ---------------------------------------------------------------------------------------
-- Fornecedores (uma linha por fornecedor)
create table public.fornecedores_pagamento (
  fornecedor text primary key check (fornecedor in ('ifthenpay', 'eupago')),
  modo text not null default 'teste' check (modo in ('teste', 'real')),
  ligado boolean not null default false,
  -- Que períodos se podem pagar por referência.
  periodos text[] not null default array['mensal', 'anual']
    check (cardinality(periodos) between 1 and 2 and periodos <@ array['mensal', 'anual']::text[]),
  -- ifthenpay: quando o aviso de pagamento ficou ativado para as chaves atuais.
  aviso_em timestamptz,
  atualizado_em timestamptz not null default now()
);
insert into public.fornecedores_pagamento (fornecedor) values ('ifthenpay'), ('eupago');
alter table public.fornecedores_pagamento enable row level security;
revoke all on public.fornecedores_pagamento from public, anon, authenticated;
revoke truncate on public.fornecedores_pagamento from service_role;
create trigger auditoria_fornecedores_pagamento after insert or update or delete on public.fornecedores_pagamento
  for each row execute function public.auditar_alteracao_admin('fornecedores_pagamento', 'fornecedor', '', '', '');

-- Nome do segredo no Vault. As chaves do Eupago são diferentes na sandbox e em produção.
create function public.segredo_pagamento(p_fornecedor text, p_campo text, p_modo text) returns text
language sql immutable set search_path = '' as $$
  select case
    when p_fornecedor = 'ifthenpay' and p_campo in ('backoffice', 'multibanco', 'mbway', 'aviso') then 'pag_ifthenpay_' || p_campo
    when p_fornecedor = 'eupago' and p_campo = 'api' and p_modo in ('teste', 'real') then 'pag_eupago_api_' || p_modo
  end
$$;
revoke execute on function public.segredo_pagamento(text, text, text) from public, anon, authenticated, service_role;

create function public.tem_segredo_pagamento(p_fornecedor text, p_campo text, p_modo text) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from vault.secrets s where s.name = public.segredo_pagamento(p_fornecedor, p_campo, p_modo))
$$;
revoke execute on function public.tem_segredo_pagamento(text, text, text) from public, anon, authenticated, service_role;

-- Super Admin: guarda uma chave (substitui a anterior). Nunca se devolve. Mudar uma chave do
-- ifthenpay desliga-o e obriga a ativar outra vez o aviso (é ativado chave a chave).
create function public.definir_chave_pagamento(p_fornecedor text, p_campo text, p_modo text, p_chave text) returns void
language plpgsql volatile security definer set search_path = '' as $$
declare nome text := public.segredo_pagamento(p_fornecedor, p_campo, p_modo);
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  if nome is null or p_campo = 'aviso' or p_chave is null or p_chave !~ '^[A-Za-z0-9-]{6,60}$' then
    raise exception 'chave inválida' using errcode = '22023';
  end if;
  perform public.guardar_segredo_debrief(nome, p_chave, 'Pagamentos: ' || p_fornecedor || ' ' || p_campo);
  update public.fornecedores_pagamento f set
      aviso_em = case when f.fornecedor = 'ifthenpay' then null else f.aviso_em end,
      ligado = case when f.fornecedor = 'ifthenpay' or f.modo = p_modo then false else f.ligado end,
      atualizado_em = now()
    where f.fornecedor = p_fornecedor;
end $$;
revoke execute on function public.definir_chave_pagamento(text, text, text, text) from public, anon;
grant execute on function public.definir_chave_pagamento(text, text, text, text) to authenticated;

-- Super Admin: modo, ligado e períodos. Só liga com as chaves postas; o ifthenpay em modo real
-- só liga com o aviso de pagamento ativado.
create function public.definir_fornecedor_pagamento(p_fornecedor text, p_modo text, p_ligado boolean, p_periodos text[]) returns void
language plpgsql volatile security definer set search_path = '' as $$
declare f public.fornecedores_pagamento; v_periodos text[];
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  select * into f from public.fornecedores_pagamento x where x.fornecedor = p_fornecedor for update;
  select array_agg(distinct x order by x desc) into v_periodos from unnest(p_periodos) x;
  if f.fornecedor is null or p_modo is null or p_ligado is null or v_periodos is null then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  if p_ligado and (case p_fornecedor
      when 'ifthenpay' then not (public.tem_segredo_pagamento('ifthenpay', 'multibanco', p_modo)
                                 or (p_modo = 'real' and public.tem_segredo_pagamento('ifthenpay', 'mbway', p_modo)))
      else not public.tem_segredo_pagamento('eupago', 'api', p_modo) end) then
    raise exception 'faltam chaves' using errcode = 'P0001';
  end if;
  if p_ligado and p_fornecedor = 'ifthenpay' and p_modo = 'real' and f.aviso_em is null then
    raise exception 'falta aviso' using errcode = 'P0001';
  end if;
  update public.fornecedores_pagamento x set modo = p_modo, ligado = p_ligado, periodos = v_periodos, atualizado_em = now()
    where x.fornecedor = p_fornecedor;
end $$;
revoke execute on function public.definir_fornecedor_pagamento(text, text, boolean, text[]) from public, anon;
grant execute on function public.definir_fornecedor_pagamento(text, text, boolean, text[]) to authenticated;

-- Super Admin: estado dos fornecedores. Das chaves só se diz se existem.
create function public.admin_fornecedores_pagamento()
returns table (fornecedor text, modo text, ligado boolean, periodos text[], aviso_em timestamptz, chaves text[])
language sql stable security definer set search_path = '' as $$
  select f.fornecedor, f.modo, f.ligado, f.periodos, f.aviso_em,
    array(select c.campo || case when f.fornecedor = 'eupago' then '_' || c.modo else '' end
      from (values ('ifthenpay', 'backoffice', 'real'), ('ifthenpay', 'multibanco', 'real'), ('ifthenpay', 'mbway', 'real'),
                   ('eupago', 'api', 'teste'), ('eupago', 'api', 'real')) c (forn, campo, modo)
      where c.forn = f.fornecedor and public.tem_segredo_pagamento(c.forn, c.campo, c.modo))
  from public.fornecedores_pagamento f
  where public.is_super_admin()
  order by f.fornecedor desc
$$;
revoke execute on function public.admin_fornecedores_pagamento() from public, anon;
grant execute on function public.admin_fornecedores_pagamento() to authenticated;

-- Função (service role): as chaves de um fornecedor num modo.
create function public.chaves_pagamento(p_fornecedor text, p_modo text) returns jsonb
language sql stable security definer set search_path = '' as $$
  select coalesce(jsonb_object_agg(c.campo, s.decrypted_secret), '{}')
  from (values ('backoffice'), ('multibanco'), ('mbway'), ('aviso'), ('api')) c (campo)
  join vault.decrypted_secrets s on s.name = public.segredo_pagamento(p_fornecedor, c.campo, p_modo)
$$;
revoke execute on function public.chaves_pagamento(text, text) from public, anon, authenticated;
grant execute on function public.chaves_pagamento(text, text) to service_role;

-- Função (service role): a chave do aviso do ifthenpay (cria-se uma vez) e o resultado da ativação.
create function public.chave_aviso_ifthenpay() returns text
language plpgsql volatile security definer set search_path = '' as $$
declare v text;
begin
  perform pg_advisory_xact_lock(hashtextextended('chave_aviso_ifthenpay', 0));
  select s.decrypted_secret into v from vault.decrypted_secrets s where s.name = 'pag_ifthenpay_aviso';
  if v is null then
    v := left(replace(gen_random_uuid()::text || gen_random_uuid()::text, '-', ''), 48);
    perform public.guardar_segredo_debrief('pag_ifthenpay_aviso', v, 'Pagamentos: ifthenpay aviso');
  end if;
  return v;
end $$;
create function public.marcar_aviso_ifthenpay(p_ativo boolean) returns void
language sql volatile security definer set search_path = '' as $$
  update public.fornecedores_pagamento set aviso_em = case when p_ativo then now() end, atualizado_em = now()
  where fornecedor = 'ifthenpay'
$$;
revoke execute on function public.chave_aviso_ifthenpay() from public, anon, authenticated;
revoke execute on function public.marcar_aviso_ifthenpay(boolean) from public, anon, authenticated;
grant execute on function public.chave_aviso_ifthenpay() to service_role;
grant execute on function public.marcar_aviso_ifthenpay(boolean) to service_role;

-- ---------------------------------------------------------------------------------------
-- Pagamentos por referência
create table public.pagamentos_referencia (
  -- Vai para o fornecedor como número da encomenda (o MB WAY do ifthenpay aceita até 15).
  id text primary key check (id ~ '^LM[0-9A-F]{12}$'),
  -- Fica sem dono se a conta for apagada: é o registo de dinheiro recebido (sem dados pessoais;
  -- o telemóvel do MB WAY nunca se guarda).
  user_id uuid references public.profiles (id) on delete set null,
  plano text not null check (plano in ('pro', 'equipa')),
  periodo text not null check (periodo in ('mensal', 'anual')),
  valor_cents integer not null check (valor_cents between 100 and 10000000),
  metodo text not null check (metodo in ('multibanco', 'mbway')),
  fornecedor text not null check (fornecedor in ('ifthenpay', 'eupago')),
  modo text not null check (modo in ('teste', 'real')),
  -- criar: pedido ao fornecedor a caminho; substituido: o piloto pediu outro (a referência
  -- antiga ainda pode ser paga, e conta).
  estado text not null default 'criar' check (estado in ('criar', 'pendente', 'pago', 'pago_sem_efeito',
    'expirado', 'recusado', 'erro', 'substituido')),
  entidade text check (entidade ~ '^[0-9]{5}$'),
  referencia text check (referencia ~ '^[0-9]{1,15}$'),
  pedido_id text check (pedido_id ~ '^[A-Za-z0-9_-]{1,100}$'),
  expira_em timestamptz,
  criado_em timestamptz not null default now(),
  verificado_em timestamptz,
  pago_em timestamptz,
  inicio timestamptz,
  fim timestamptz
);
create index pagamentos_referencia_user on public.pagamentos_referencia (user_id, criado_em desc);
create index pagamentos_referencia_criado on public.pagamentos_referencia (criado_em desc);
alter table public.pagamentos_referencia enable row level security;
revoke all on public.pagamentos_referencia from public, anon, authenticated;
revoke truncate on public.pagamentos_referencia from service_role;

-- Métodos por referência que um piloto pode usar: país da morada aberto, método escolhido para
-- o país, fornecedor ligado e com a chave desse método. Em modo de teste, só Super Admins.
create function public.opcoes_referencia(p_user uuid)
returns table (metodo text, fornecedor text, modo text, periodos text[])
language sql stable security definer set search_path = '' as $$
  select x.metodo, f.fornecedor, f.modo, f.periodos
  from public.addresses a
  join public.countries c on c.code = a.pais and c.estado = 'aberto'
  join public.metodos_pagamento_pais m on m.pais = c.code
  cross join lateral (values ('multibanco', m.fornecedor_multibanco), ('mbway', m.fornecedor_mbway)) x (metodo, forn)
  join public.fornecedores_pagamento f on f.fornecedor = x.forn and f.ligado
  where a.user_id = p_user and x.metodo = any (m.metodos)
    and (f.modo = 'real' or exists (select 1 from public.super_admins s where s.user_id = p_user))
    and not (f.fornecedor = 'ifthenpay' and f.modo = 'teste' and x.metodo = 'mbway')
    and public.tem_segredo_pagamento(f.fornecedor, case when f.fornecedor = 'eupago' then 'api' else x.metodo end, f.modo)
$$;
revoke execute on function public.opcoes_referencia(uuid) from public, anon, authenticated;
grant execute on function public.opcoes_referencia(uuid) to service_role;

-- Para a página do piloto (só as dele).
create function public.minhas_opcoes_referencia()
returns table (metodo text, modo text, periodos text[])
language sql stable security definer set search_path = '' as $$
  select o.metodo, o.modo, o.periodos from public.opcoes_referencia(auth.uid()) o where auth.uid() is not null
$$;
revoke execute on function public.minhas_opcoes_referencia() from public, anon;
grant execute on function public.minhas_opcoes_referencia() to authenticated;

create function public.meus_pagamentos_referencia()
returns table (id text, plano text, periodo text, valor_cents integer, metodo text, modo text, estado text,
  entidade text, referencia text, expira_em timestamptz, criado_em timestamptz, pago_em timestamptz, fim timestamptz)
language sql stable security definer set search_path = '' as $$
  select p.id, p.plano, p.periodo, p.valor_cents, p.metodo, p.modo, p.estado, p.entidade, p.referencia,
    p.expira_em, p.criado_em, p.pago_em, p.fim
  from public.pagamentos_referencia p
  where p.user_id = auth.uid()
  order by p.criado_em desc, p.id
  limit 10
$$;
revoke execute on function public.meus_pagamentos_referencia() from public, anon;
grant execute on function public.meus_pagamentos_referencia() to authenticated;

-- Abre um pagamento. Devolve 'ok' e o pedido, ou o motivo: 'sem_perfil', 'pais', 'metodo',
-- 'preco', 'ja_tem', 'lugar_equipa'. O valor é o do Super Admin (precos_planos), nunca o do site.
create function public.criar_pagamento_referencia(p_user uuid, p_plano text, p_periodo text, p_metodo text)
returns table (estado text, id text, valor_cents integer, fornecedor text, modo text)
language plpgsql volatile security definer set search_path = '' as $$
declare
  o record;
  s public.subscriptions;
  v_valor integer;
  v_id text;
begin
  if p_user is null or p_plano not in ('pro', 'equipa') or p_periodo not in ('mensal', 'anual')
     or p_metodo not in ('multibanco', 'mbway') or p_plano is null or p_periodo is null or p_metodo is null then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  if not exists (select 1 from public.profiles p where p.id = p_user) then
    return query select 'sem_perfil'::text, null::text, null::integer, null::text, null::text; return;
  end if;
  if not exists (select 1 from public.addresses a where a.user_id = p_user and public.pais_vendavel(a.pais::text)) then
    return query select 'pais'::text, null::text, null::integer, null::text, null::text; return;
  end if;
  select * into o from public.opcoes_referencia(p_user) x where x.metodo = p_metodo and p_periodo = any (x.periodos);
  if not found then
    return query select 'metodo'::text, null::text, null::integer, null::text, null::text; return;
  end if;
  select pr.valor_cents into v_valor from public.precos_planos pr where pr.plano = p_plano and pr.periodo = p_periodo and pr.ativo;
  if v_valor is null then
    return query select 'preco'::text, null::text, null::integer, null::text, null::text; return;
  end if;
  perform pg_advisory_xact_lock(hashtextextended('subscricao:' || p_user::text, 0));
  select * into s from public.subscriptions x where x.user_id = p_user;
  if found and s.estado in ('ativa', 'teste', 'pagamento_falhou')
     -- Renovar: o mesmo plano pago por referência, nos últimos 15 dias.
     and not (s.stripe_subscription_id is null and s.fornecedor <> 'stripe' and s.plano = p_plano
              and s.renova_em <= now() + interval '15 days') then
    return query select 'ja_tem'::text, null::text, null::integer, null::text, null::text; return;
  end if;
  if p_plano = 'pro' and public.tem_lugar_pago_equipa(p_user) then
    return query select 'lugar_equipa'::text, null::text, null::integer, null::text, null::text; return;
  end if;
  -- Limites por piloto. O MB WAY toca num telemóvel (que pode ser de outra pessoa): menos.
  perform public.subir_contador('referencia:dia:' || p_user::text, date_trunc('day', now()), 1, 10);
  if p_metodo = 'mbway' then
    perform public.subir_contador('mbway:hora:' || p_user::text, date_trunc('hour', now()), 1, 4);
    perform public.subir_contador('mbway:dia:' || p_user::text, date_trunc('day', now()), 1, 6);
  end if;
  update public.pagamentos_referencia p set estado = 'substituido'
    where p.user_id = p_user and p.estado in ('criar', 'pendente');
  v_id := 'LM' || upper(left(replace(gen_random_uuid()::text, '-', ''), 12));
  insert into public.pagamentos_referencia (id, user_id, plano, periodo, valor_cents, metodo, fornecedor, modo)
    values (v_id, p_user, p_plano, p_periodo, v_valor, p_metodo, o.fornecedor, o.modo);
  return query select 'ok'::text, v_id, v_valor, o.fornecedor::text, o.modo::text;
end $$;
revoke execute on function public.criar_pagamento_referencia(uuid, text, text, text) from public, anon, authenticated;
grant execute on function public.criar_pagamento_referencia(uuid, text, text, text) to service_role;

-- O fornecedor respondeu ao pedido: fica pendente (com os dados para pagar), ou em erro.
create function public.referencia_emitida(p_id text, p_entidade text, p_referencia text, p_pedido text, p_expira timestamptz) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  update public.pagamentos_referencia p set
      estado = case when p.estado = 'criar' then 'pendente' else p.estado end,
      entidade = p_entidade, referencia = p_referencia, pedido_id = p_pedido, expira_em = p_expira
    where p.id = p_id and p.estado in ('criar', 'substituido') and p.pedido_id is null and p.referencia is null;
  return found;
end $$;
-- Estado sem pagamento, dito pelo fornecedor. Nunca muda um pagamento já pago.
create function public.referencia_sem_pagamento(p_id text, p_estado text) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  if p_estado is null or p_estado not in ('expirado', 'recusado', 'erro') then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  update public.pagamentos_referencia p set estado = p_estado
    where p.id = p_id and p.estado in ('criar', 'pendente');
  return found;
end $$;
revoke execute on function public.referencia_emitida(text, text, text, text, timestamptz) from public, anon, authenticated;
revoke execute on function public.referencia_sem_pagamento(text, text) from public, anon, authenticated;
grant execute on function public.referencia_emitida(text, text, text, text, timestamptz) to service_role;
grant execute on function public.referencia_sem_pagamento(text, text) to service_role;

-- O pedido a verificar no fornecedor. No máximo uma vez a cada 10 s por pedido (qualquer pessoa
-- pode tocar à campainha). p_user: só se for dele. `espera`: existe mas foi verificado agora.
create function public.referencia_a_verificar(p_id text, p_user uuid default null) returns jsonb
language plpgsql volatile security definer set search_path = '' as $$
declare p public.pagamentos_referencia;
begin
  select * into p from public.pagamentos_referencia x where x.id = p_id and (p_user is null or x.user_id = p_user) for update;
  if not found then return null; end if;
  if p.estado in ('pago', 'pago_sem_efeito') or (p.pedido_id is null and p.referencia is null) then
    return jsonb_build_object('id', p.id, 'estado', p.estado, 'verificar', false);
  end if;
  if p.verificado_em > now() - interval '10 seconds' then
    return jsonb_build_object('id', p.id, 'estado', p.estado, 'verificar', false, 'espera', true);
  end if;
  update public.pagamentos_referencia x set verificado_em = now() where x.id = p_id;
  return jsonb_build_object('id', p.id, 'estado', p.estado, 'verificar', true, 'fornecedor', p.fornecedor, 'modo', p.modo,
    'metodo', p.metodo, 'valor_cents', p.valor_cents, 'entidade', p.entidade, 'referencia', p.referencia,
    'pedido_id', p.pedido_id, 'criado_em', p.criado_em);
end $$;
revoke execute on function public.referencia_a_verificar(text, uuid) from public, anon, authenticated;
grant execute on function public.referencia_a_verificar(text, uuid) to service_role;

-- O fornecedor confirmou o pagamento (ou o Super Admin simulou-o, só em modo de teste).
-- Devolve 'pago', 'pago_sem_efeito', 'repetido' ou 'nao_existe'.
create function public.confirmar_pagamento_referencia(p_id text) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare
  p public.pagamentos_referencia;
  s public.subscriptions;
  dono uuid;
  v_inicio timestamptz;
  v_fim timestamptz;
  v_motivo text;
begin
  -- O trinco da conta vem primeiro (a mesma ordem do webhook do Stripe e de criar).
  select x.user_id into dono from public.pagamentos_referencia x where x.id = p_id;
  if not found then return 'nao_existe'; end if;
  if dono is not null then
    perform pg_advisory_xact_lock(hashtextextended('subscricao:' || dono::text, 0));
  end if;
  select * into p from public.pagamentos_referencia x where x.id = p_id for update;
  if p.estado in ('pago', 'pago_sem_efeito') then return 'repetido'; end if;

  if p.user_id is null then
    v_motivo := 'conta_apagada';
  else
    select * into s from public.subscriptions x where x.user_id = p.user_id for update;
    if s.estado in ('ativa', 'teste', 'pagamento_falhou') then
      if s.stripe_subscription_id is not null or s.fornecedor = 'stripe' then
        v_motivo := 'subscricao_stripe';
      elsif s.plano <> p.plano then
        v_motivo := 'outro_plano';
      end if;
    end if;
  end if;
  if v_motivo is not null then
    update public.pagamentos_referencia x set estado = 'pago_sem_efeito', pago_em = now() where x.id = p_id;
    insert into public.pagamentos_anomalias (user_id, motivo, detalhe)
      values (p.user_id, 'referencia_sem_efeito', jsonb_build_object('pedido', p.id, 'porque', v_motivo,
        'fornecedor', p.fornecedor, 'modo', p.modo, 'valor_cents', p.valor_cents, 'plano', p.plano, 'periodo', p.periodo));
    return 'pago_sem_efeito';
  end if;

  v_inicio := case when s.estado = 'ativa' then greatest(now(), coalesce(s.renova_em, now())) else now() end;
  v_fim := v_inicio + case p.periodo when 'anual' then interval '1 year' else interval '1 month' end;
  insert into public.subscriptions as t (user_id, fornecedor, estado, plano, periodo, renova_em, cancelar_no_fim, lugares)
    values (p.user_id, p.fornecedor, 'ativa', p.plano, p.periodo, v_fim, true, case when p.plano = 'equipa' then 3 end)
  on conflict (user_id) do update set fornecedor = excluded.fornecedor, estado = 'ativa', plano = excluded.plano,
    periodo = excluded.periodo, renova_em = excluded.renova_em, cancelar_no_fim = true, lugares = excluded.lugares,
    stripe_subscription_id = null, lido_stripe_em = null, fim_avisado = null;
  if p.plano = 'equipa' then
    update public.teams t set lugares = 3, entrada_limite = null, entrada_limite_ate = null
      where t.id = (select x.id from public.teams x where x.owner_id = p.user_id order by x.created_at, x.id limit 1);
  end if;
  update public.profiles x set plano = p.plano where x.id = p.user_id;
  update public.pagamentos_referencia x set estado = 'pago', pago_em = now(), inicio = v_inicio, fim = v_fim where x.id = p_id;
  perform public.criar_aviso(p.user_id, 'plano_pago', 'plano', jsonb_build_object('plano', p.plano, 'ate', v_fim));
  return 'pago';
end $$;
revoke execute on function public.confirmar_pagamento_referencia(text) from public, anon, authenticated;
grant execute on function public.confirmar_pagamento_referencia(text) to service_role;

-- De hora a hora: acaba os planos pagos por referência cujo período terminou, avisa quem está a
-- 5 dias do fim (uma vez por período) e fecha as referências fora de prazo.
create function public.fechar_planos_referencia() returns integer
language plpgsql volatile security definer set search_path = '' as $$
declare r record; n integer := 0;
begin
  if not pg_try_advisory_xact_lock(hashtextextended('fechar_planos_referencia', 0)) then return 0; end if;
  for r in select s.user_id from public.subscriptions s
    where s.stripe_subscription_id is null and s.fornecedor in ('ifthenpay', 'eupago')
      and s.estado = 'ativa' and s.renova_em <= now()
  loop
    -- Um pagamento a ser confirmado agora mesmo: espera, e volta a ver.
    perform pg_advisory_xact_lock(hashtextextended('subscricao:' || r.user_id::text, 0));
    update public.subscriptions s set estado = 'cancelada'
      where s.user_id = r.user_id and s.stripe_subscription_id is null and s.fornecedor in ('ifthenpay', 'eupago')
        and s.estado = 'ativa' and s.renova_em <= now();
    if found then
      update public.profiles p set plano = 'gratis' where p.id = r.user_id;
      n := n + 1;
    end if;
  end loop;
  for r in update public.subscriptions s set fim_avisado = s.renova_em
    where s.stripe_subscription_id is null and s.fornecedor in ('ifthenpay', 'eupago') and s.estado = 'ativa'
      and s.renova_em > now() and s.renova_em <= now() + interval '5 days' and s.fim_avisado is distinct from s.renova_em
    returning s.user_id, s.plano, s.renova_em
  loop
    perform public.criar_aviso(r.user_id, 'plano_acaba', 'plano', jsonb_build_object('plano', r.plano, 'ate', r.renova_em));
  end loop;
  -- Uma folga de 1 dia no Multibanco: o pagamento do último minuto pode chegar depois.
  update public.pagamentos_referencia p set estado = 'expirado'
    where p.estado = 'pendente' and p.expira_em < now() - case p.metodo when 'mbway' then interval '10 minutes' else interval '1 day' end;
  update public.pagamentos_referencia p set estado = 'erro' where p.estado = 'criar' and p.criado_em < now() - interval '1 hour';
  return n;
end $$;
revoke execute on function public.fechar_planos_referencia() from public, anon, authenticated;
grant execute on function public.fechar_planos_referencia() to service_role;

do $$
begin
  if exists (select 1 from pg_available_extensions where name = 'pg_cron') then
    create extension if not exists pg_cron;
    execute $c$select cron.schedule('fechar-planos-referencia', '7 * * * *',
      'select public.fechar_planos_referencia()')$c$;
  end if;
exception when others then
  raise warning 'pg_cron indisponível: agendar fechar_planos_referencia() à mão';
end $$;

-- Super Admin: os pagamentos por referência mais recentes.
create function public.admin_pagamentos_referencia()
returns table (id text, nome_publico text, plano text, periodo text, valor_cents integer, metodo text, fornecedor text, modo text,
  estado text, criado_em timestamptz, pago_em timestamptz, fim timestamptz)
language sql stable security definer set search_path = '' as $$
  select p.id, pr.nome_publico, p.plano, p.periodo, p.valor_cents, p.metodo, p.fornecedor, p.modo, p.estado, p.criado_em, p.pago_em, p.fim
  from public.pagamentos_referencia p left join public.profiles pr on pr.id = p.user_id
  where public.is_super_admin()
  order by p.criado_em desc, p.id
  limit 50
$$;
revoke execute on function public.admin_pagamentos_referencia() from public, anon;
grant execute on function public.admin_pagamentos_referencia() to authenticated;

-- ---------------------------------------------------------------------------------------
-- O cartão fica sempre aceite: nenhum país fica sem forma de pagar se um fornecedor for desligado.
create or replace function public.definir_metodos_pais(p_pais text, p_metodos text[], p_fornecedor_multibanco text, p_fornecedor_mbway text)
returns void
language plpgsql security definer set search_path = '' as $$
declare
  v_metodos text[];
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = 'insufficient_privilege';
  end if;
  -- Sem repetidos e sempre com o cartão; a ordem não conta.
  select array_agg(distinct x order by x) into v_metodos from unnest(coalesce(p_metodos, '{}') || array['cartao']) x;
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
