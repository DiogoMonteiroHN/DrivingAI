-- Livre resolução (14 dias, sem motivo) também nas subscrições com cartão (Stripe), para abrir o
-- modo real. Só a primeira contratação conta: uma renovação ou um pagamento em atraso não abre
-- outro prazo. O Super Admin devolve o dinheiro e cancela a subscrição no Stripe; o webhook tira o
-- plano. Usa fim_livre_resolucao e o motivo 'livre_resolucao' de 20261220052050.

alter table public.subscriptions add column contrato_em timestamptz, add column resolucao_em timestamptz;

-- contrato_em: quando esta subscrição do Stripe ficou ativa pela primeira vez. Outra subscrição:
-- outro contrato. Não olha para o fornecedor: quem vem do Multibanco/MB WAY ainda traz o antigo
-- aqui (o trigger que o acerta corre depois deste).
create function public.marcar_contrato_stripe() returns trigger
language plpgsql set search_path = '' as $$
begin
  if tg_op = 'INSERT' or new.stripe_subscription_id is distinct from old.stripe_subscription_id then
    new.contrato_em := null;
    new.resolucao_em := null;
  end if;
  if new.contrato_em is null and new.stripe_subscription_id is not null and new.estado in ('ativa', 'teste') then
    new.contrato_em := now();
  end if;
  return new;
end $$;
revoke execute on function public.marcar_contrato_stripe() from public, anon, authenticated, service_role;
create trigger subscriptions_contrato before insert or update of estado, stripe_subscription_id on public.subscriptions
  for each row execute function public.marcar_contrato_stripe();

-- A subscrição com cartão do piloto: até quando a pode resolver e quando o pediu (sem linha: nada).
create function public.minha_resolucao_cartao()
returns table (id text, plano text, periodo text, contrato_em timestamptz, resolucao_ate timestamptz, resolucao_em timestamptz)
language sql stable security definer set search_path = '' as $$
  select s.stripe_subscription_id, s.plano, s.periodo, s.contrato_em,
    case when s.resolucao_em is null and now() <= public.fim_livre_resolucao(s.contrato_em) then public.fim_livre_resolucao(s.contrato_em) end,
    s.resolucao_em
  from public.subscriptions s where s.user_id = auth.uid() and s.fornecedor = 'stripe' and s.contrato_em is not null
$$;
revoke execute on function public.minha_resolucao_cartao() from public, anon;
grant execute on function public.minha_resolucao_cartao() to authenticated;

-- Devolve 'ok', 'repetido', 'prazo', 'email' ou 'nao_existe'.
create function public.pedir_livre_resolucao_cartao(p_id text, p_email text) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare s public.subscriptions; v_email text := lower(btrim(coalesce(p_email, '')));
begin
  select * into s from public.subscriptions x where x.user_id = auth.uid() and x.fornecedor = 'stripe'
    and x.stripe_subscription_id = p_id and x.contrato_em is not null for update;
  if not found then return 'nao_existe'; end if;
  if s.resolucao_em is not null then return 'repetido'; end if;
  if now() > public.fim_livre_resolucao(s.contrato_em) then return 'prazo'; end if;
  if length(v_email) > 254 or v_email !~ '^[^@\s]{1,64}@[^@\s.]+(\.[^@\s.]+)*\.[a-z0-9-]{2,63}$' then return 'email'; end if;
  update public.subscriptions x set resolucao_em = now() where x.user_id = s.user_id;
  insert into public.pagamentos_anomalias (user_id, motivo, detalhe) values (s.user_id, 'livre_resolucao',
    jsonb_build_object('pedido', s.stripe_subscription_id, 'fornecedor', 'stripe', 'cliente', s.stripe_customer_id, 'plano', s.plano,
      'periodo', s.periodo, 'email', v_email, 'devolver_ate', ((now() at time zone 'Europe/Lisbon')::date + 14)::text));
  return 'ok';
end $$;
revoke execute on function public.pedir_livre_resolucao_cartao(text, text) from public, anon;
grant execute on function public.pedir_livre_resolucao_cartao(text, text) to authenticated;
