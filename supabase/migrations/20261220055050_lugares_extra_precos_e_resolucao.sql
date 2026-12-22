-- Lugares extra do Equipa: preço no Super Admin e 14 dias de livre resolução por compra.
--
-- Preços: os do lugar extra (mensal e anual) passam a definir-se em Super Admin → Preços e métodos,
-- como os dos planos (tabela precos_planos, plano 'lugar'). Quem já tem lugares fica no preço que
-- comprou, também quando acrescenta mais (no Stripe é o mesmo item). Os segredos
-- STRIPE_PRECO_LUGAR_* só valem enquanto não houver linha aqui.
--
-- Livre resolução: os Termos dão 14 dias a cada compra. Cada aumento de lugares pago é uma compra
-- (lugares_compras), com o seu prazo. Resolver devolve o que se pagou por esses lugares, e o plano
-- continua. Como nas outras compras, o pedido fica registado e o Super Admin devolve e reduz os
-- lugares no Stripe; nada é devolvido nem reduzido sozinho. Reduzir por vontade própria continua sem
-- reembolso.
--
-- Reposição: aplicar_subscricao_stripe (12 argumentos) = 20261220036000; exportar_meus_dados =
-- 20261220051050; pedir_livre_resolucao_cartao = 20261220053050. O resto é novo.

alter table public.precos_planos drop constraint precos_planos_plano_check,
  add constraint precos_planos_plano_check check (plano in ('pro', 'equipa', 'lugar'));

-- Lugares da última leitura com o pagamento em dia (sem valor: os 3 do plano). É com estes que se
-- compara: um aumento visto primeiro com o pagamento em falta conta quando ficar pago.
alter table public.subscriptions add column lugares_pagos integer;
update public.subscriptions set lugares_pagos = lugares where lugares > 3;

create table public.lugares_compras (
  id bigint generated always as identity primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  stripe_subscription_id text not null,
  stripe_customer_id text,
  periodo text not null check (periodo in ('mensal', 'anual')),
  -- Lugares a mais nesta compra e o total com que a equipa ficou.
  lugares integer not null check (lugares between 1 and 17),
  total integer not null check (total between 4 and 20),
  comprado_em timestamptz not null default now(),
  resolucao_em timestamptz
);
create index lugares_compras_user on public.lugares_compras (user_id, comprado_em desc);
alter table public.lugares_compras enable row level security;
revoke all on public.lugares_compras from public, anon, authenticated, service_role;
grant select on public.lugares_compras to service_role;

-- Igual à de 20261220036000, mais o registo da compra quando os lugares aumentam.
create or replace function public.aplicar_subscricao_stripe(
  p_evento text, p_tipo text, p_user uuid, p_customer text, p_sub text, p_estado text,
  p_plano text, p_periodo text, p_renova_em timestamptz, p_cancelar_no_fim boolean, p_lido_em timestamptz,
  p_lugares integer
) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare v_res text; v_pagos integer;
begin
  -- Equipa: sempre com lugares (3 a 20). Pro, ou plano desconhecido a descer: sem lugares.
  if (p_plano = 'equipa' and (p_lugares is null or p_lugares not between 3 and 20))
     or (p_plano is distinct from 'equipa' and p_lugares is not null) then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  -- O trinco da conta (o mesmo da função de baixo) antes de ler os lugares que tinha: dois eventos
  -- ao mesmo tempo não registam a mesma compra duas vezes.
  if p_user is not null then
    perform pg_advisory_xact_lock(hashtextextended('subscricao:' || p_user::text, 0));
  end if;
  select s.lugares_pagos into v_pagos from public.subscriptions s where s.user_id = p_user and s.stripe_subscription_id = p_sub;
  v_pagos := coalesce(v_pagos, 3);
  v_res := public.aplicar_subscricao_stripe(p_evento, p_tipo, p_user, p_customer, p_sub, p_estado,
    p_plano, p_periodo, p_renova_em, p_cancelar_no_fim, p_lido_em);
  -- Plano desconhecido a descer: os lugares ficam como estavam.
  if v_res = 'aplicado' and p_plano is not null then
    update public.subscriptions set lugares = p_lugares,
        lugares_pagos = case when p_lugares is null then null when p_estado in ('ativa', 'teste') then p_lugares else least(v_pagos, p_lugares) end
      where user_id = p_user and stripe_subscription_id = p_sub;
    if p_lugares is not null then
      -- Trinco da equipa (o mesmo de entrar_equipa): quem entra ao mesmo tempo espera.
      -- O limite de entrada de uma redução a caminho só sai quando o que se aplica já a
      -- cumpre (ou já passou da hora): uma leitura de antes da redução não o tira.
      update public.teams set lugares = p_lugares,
          entrada_limite = case when entrada_limite_ate > now() and p_lugares > entrada_limite then entrada_limite end,
          entrada_limite_ate = case when entrada_limite_ate > now() and p_lugares > entrada_limite then entrada_limite_ate end
        where id = (select id from public.teams where owner_id = p_user order by created_at, id limit 1);
    end if;
    -- Mais lugares do que os já pagos nesta subscrição: uma compra (os 3 do plano não contam: têm o
    -- prazo do próprio plano). Se o piloto já pediu para resolver o plano todo, entra nesse pedido.
    if p_lugares > v_pagos and p_estado in ('ativa', 'teste') then
      insert into public.lugares_compras (user_id, stripe_subscription_id, stripe_customer_id, periodo, lugares, total, resolucao_em)
        select p_user, p_sub, p_customer, p_periodo, p_lugares - v_pagos, p_lugares, s.resolucao_em
        from public.subscriptions s where s.user_id = p_user and s.stripe_subscription_id = p_sub;
    end if;
  end if;
  return v_res;
end $$;

-- Resolver o plano todo inclui os lugares: marca-se cada compra, para não se pedirem outra vez (nem
-- depois de uma subscrição nova). lugares_ja_pedidos avisa o Super Admin do que já devolveu ou vai
-- devolver à parte. O resto é igual à de 20261220053050.
create or replace function public.pedir_livre_resolucao_cartao(p_id text, p_email text) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare s public.subscriptions; v_email text := lower(btrim(coalesce(p_email, ''))); v_ja integer;
begin
  select * into s from public.subscriptions x where x.user_id = auth.uid() and x.fornecedor = 'stripe'
    and x.stripe_subscription_id = p_id and x.contrato_em is not null for update;
  if not found then return 'nao_existe'; end if;
  if s.resolucao_em is not null then return 'repetido'; end if;
  if now() > public.fim_livre_resolucao(s.contrato_em) then return 'prazo'; end if;
  if length(v_email) > 254 or v_email !~ '^[^@\s]{1,64}@[^@\s.]+(\.[^@\s.]+)*\.[a-z0-9-]{2,63}$' then return 'email'; end if;
  update public.subscriptions x set resolucao_em = now() where x.user_id = s.user_id;
  -- Primeiro o trinco, depois a soma: um pedido só de lugares ao mesmo tempo também conta.
  perform 1 from public.lugares_compras c where c.user_id = s.user_id and c.stripe_subscription_id = p_id for update;
  select sum(c.lugares) into v_ja from public.lugares_compras c
    where c.user_id = s.user_id and c.stripe_subscription_id = p_id and c.resolucao_em is not null;
  update public.lugares_compras c set resolucao_em = now()
    where c.user_id = s.user_id and c.stripe_subscription_id = p_id and c.resolucao_em is null;
  insert into public.pagamentos_anomalias (user_id, motivo, detalhe) values (s.user_id, 'livre_resolucao',
    jsonb_build_object('pedido', s.stripe_subscription_id, 'fornecedor', 'stripe', 'cliente', s.stripe_customer_id, 'plano', s.plano,
      'periodo', s.periodo, 'lugares_ja_pedidos', v_ja, 'email', v_email, 'devolver_ate', ((now() at time zone 'Europe/Lisbon')::date + 14)::text));
  return 'ok';
end $$;

-- As compras de lugares do piloto.
create function public.minhas_compras_lugares()
returns table (id text, periodo text, lugares integer, comprado_em timestamptz, resolucao_ate timestamptz, resolucao_em timestamptz)
language sql stable security definer set search_path = '' as $$
  select 'lug_' || c.id, c.periodo, c.lugares, c.comprado_em,
    case when c.resolucao_em is null and now() <= public.fim_livre_resolucao(c.comprado_em) then public.fim_livre_resolucao(c.comprado_em) end,
    c.resolucao_em
  from public.lugares_compras c
  where c.user_id = auth.uid()
  order by c.comprado_em desc, c.id desc
  limit 20
$$;
revoke execute on function public.minhas_compras_lugares() from public, anon;
grant execute on function public.minhas_compras_lugares() to authenticated;

-- Devolve 'ok', 'repetido', 'prazo', 'email' ou 'nao_existe' (como pedir_livre_resolucao_cartao).
create function public.pedir_livre_resolucao_lugares(p_id text, p_email text) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare c public.lugares_compras; v_atuais integer; v_outras jsonb; v_email text := lower(btrim(coalesce(p_email, '')));
begin
  if p_id is null or p_id !~ '^lug_[0-9]{1,15}$' then return 'nao_existe'; end if;
  select * into c from public.lugares_compras x where x.id = substr(p_id, 5)::bigint and x.user_id = auth.uid() for update;
  if not found then return 'nao_existe'; end if;
  if c.resolucao_em is not null then return 'repetido'; end if;
  if now() > public.fim_livre_resolucao(c.comprado_em) then return 'prazo'; end if;
  if length(v_email) > 254 or v_email !~ '^[^@\s]{1,64}@[^@\s.]+(\.[^@\s.]+)*\.[a-z0-9-]{2,63}$' then return 'email'; end if;
  update public.lugares_compras x set resolucao_em = now() where x.id = c.id;
  -- Para o Super Admin: os lugares que a subscrição tem agora (sem valor: já acabou) e as outras
  -- compras. Quantos ficam decide-o quem trata do caso.
  select s.lugares into v_atuais from public.subscriptions s where s.user_id = c.user_id
    and s.stripe_subscription_id = c.stripe_subscription_id and s.estado in ('ativa', 'teste', 'pagamento_falhou');
  select jsonb_agg(jsonb_build_object('lugares', o.lugares, 'total', o.total, 'em', o.comprado_em, 'resolvida', o.resolucao_em is not null) order by o.comprado_em, o.id)
    into v_outras from (select * from public.lugares_compras y where y.user_id = c.user_id
      and y.stripe_subscription_id = c.stripe_subscription_id and y.id <> c.id order by y.comprado_em desc, y.id desc limit 10) o;
  insert into public.pagamentos_anomalias (user_id, motivo, detalhe) values (c.user_id, 'livre_resolucao',
    jsonb_build_object('pedido', p_id, 'fornecedor', 'stripe', 'subscricao', c.stripe_subscription_id, 'cliente', c.stripe_customer_id,
      'lugares', c.lugares, 'total', c.total, 'atuais', v_atuais, 'outras', v_outras, 'periodo', c.periodo, 'comprado_em', c.comprado_em, 'email', v_email,
      'devolver_ate', ((now() at time zone 'Europe/Lisbon')::date + 14)::text));
  return 'ok';
end $$;
revoke execute on function public.pedir_livre_resolucao_lugares(text, text) from public, anon;
grant execute on function public.pedir_livre_resolucao_lugares(text, text) to authenticated;

-- Exportar os meus dados: igual à de 20261220051050, mais lugares_compras. Por troca de texto, com
-- verificação: se a função não for a esperada, a migração pára e nada muda.
do $do$
declare
  v_def text := pg_get_functiondef('public.exportar_meus_dados(text, int)'::regprocedure);
  v_marca constant text := '      ''pagamentos_referencia'', coalesce((';
  v_novo constant text := '      ''lugares_compras'', coalesce((select jsonb_agg(to_jsonb(x) - ''user_id'' order by x.comprado_em, x.id) from public.lugares_compras x where x.user_id = eu), ''[]''),' || chr(10);
begin
  if (length(v_def) - length(replace(v_def, v_marca, ''))) <> length(v_marca) or position('lugares_compras' in v_def) > 0 then
    raise exception 'exportar_meus_dados não é a esperada';
  end if;
  execute replace(v_def, v_marca, v_novo || v_marca);
end $do$;
