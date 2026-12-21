-- 4.4 Lugares extra no Plano Equipa (PLANO §7: "3 incluídos; lugares extra pagos à parte").
-- No Stripe, a subscrição do Equipa tem o item do plano (3 lugares, quantidade 1) e, se o dono
-- comprar mais, um segundo item "lugar extra" do mesmo período (quantidade = lugares a mais).
-- Lugares no total: 3 a 20 (máximo decidido pelo Claude, 21/12/2026; o Diogo pode mudar).
-- Os lugares, como o plano, só mudam pelo webhook assinado do Stripe (função stripe-webhook,
-- service_role), que lê a subscrição ao Stripe e a aplica aqui. O site nunca os escreve.
--
-- Reduzir (regra):
--   1. O dono não pode pedir menos lugares do que os membros atuais da equipa (ele incluído):
--      tem de remover membros primeiro (pedir_lugares_equipa responde 'membros').
--   2. Enquanto a redução vai ao Stripe (até 1 hora), ninguém entra acima do número pedido
--      (teams.entrada_limite, verificado em entrar_equipa), para não entrar alguém entretanto.
--   3. Se mesmo assim a equipa ficar com mais membros do que lugares (ex.: mudança feita à mão
--      no painel do Stripe), vale a regra de sempre: só os primeiros `lugares` membros atuais,
--      por ordem de entrada, têm as funções pagas; os outros ficam na equipa sem lugar pago
--      (a página mostra "sem lugar pago") e ninguém novo entra até haver lugar.
-- Reduzir não dá crédito nem reembolso (como cancelar); aumentar cobra já a parte proporcional
-- e só conta depois de pago (no Stripe: pending_if_incomplete).

alter table public.subscriptions
  add column lugares integer check (lugares between 3 and 20);

alter table public.teams
  add column entrada_limite integer check (entrada_limite between 1 and 100),
  add column entrada_limite_ate timestamptz,
  add constraint teams_entrada_limite_par check ((entrada_limite is null) = (entrada_limite_ate is null));

-- Versão com os lugares (a de 11 argumentos fica para a função publicada antes desta; a nova
-- função stripe-webhook chama esta). Valida, aplica o plano pela de sempre e, se ficou
-- aplicado, grava os lugares na subscrição e na equipa do dono (a que ele gere: a mais antiga).
create function public.aplicar_subscricao_stripe(
  p_evento text, p_tipo text, p_user uuid, p_customer text, p_sub text, p_estado text,
  p_plano text, p_periodo text, p_renova_em timestamptz, p_cancelar_no_fim boolean, p_lido_em timestamptz,
  p_lugares integer
) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare v_res text;
begin
  -- Equipa: sempre com lugares (3 a 20). Pro, ou plano desconhecido a descer: sem lugares.
  if (p_plano = 'equipa' and (p_lugares is null or p_lugares not between 3 and 20))
     or (p_plano is distinct from 'equipa' and p_lugares is not null) then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  v_res := public.aplicar_subscricao_stripe(p_evento, p_tipo, p_user, p_customer, p_sub, p_estado,
    p_plano, p_periodo, p_renova_em, p_cancelar_no_fim, p_lido_em);
  -- Plano desconhecido a descer: os lugares ficam como estavam.
  if v_res = 'aplicado' and p_plano is not null then
    update public.subscriptions set lugares = p_lugares
      where user_id = p_user and stripe_subscription_id = p_sub;
    if p_lugares is not null then
      -- Trinco da equipa (o mesmo de entrar_equipa): quem entra ao mesmo tempo espera.
      update public.teams set lugares = p_lugares, entrada_limite = null, entrada_limite_ate = null
        where id = (select id from public.teams where owner_id = p_user order by created_at, id limit 1);
    end if;
  end if;
  return v_res;
end $$;

-- Antes de pedir ao Stripe outro número de lugares (função pagamentos, service_role).
-- Devolve o estado ('ok', 'sem_plano', 'pagamento', 'membros'), a subscrição e o período a
-- mudar, e os membros atuais. Numa redução que passa, ninguém entra acima do pedido durante
-- 1 hora (ou até o webhook aplicar o que o Stripe disser). Não muda os lugares.
create function public.pedir_lugares_equipa(p_user uuid, p_lugares integer)
returns table (estado text, subscricao text, periodo text, membros integer)
language plpgsql volatile security definer set search_path = '' as $$
declare s public.subscriptions; t public.teams; n integer := 0;
begin
  if p_user is null or p_lugares is null or p_lugares not between 3 and 20 then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  perform pg_advisory_xact_lock(hashtextextended('subscricao:' || p_user::text, 0));
  select * into s from public.subscriptions where user_id = p_user;
  if not found or s.plano is distinct from 'equipa' or s.stripe_subscription_id is null
     or s.estado not in ('ativa', 'teste', 'pagamento_falhou') then
    return query select 'sem_plano'::text, null::text, null::text, 0;
    return;
  end if;
  if s.estado = 'pagamento_falhou' then
    return query select 'pagamento'::text, null::text, null::text, 0;
    return;
  end if;
  select * into t from public.teams where owner_id = p_user order by created_at, id limit 1 for update;
  if t.id is not null then
    select count(*) into n from public.team_members where team_id = t.id and left_at is null;
    if p_lugares < n then
      return query select 'membros'::text, null::text, null::text, n;
      return;
    end if;
    update public.teams set
      entrada_limite = case when p_lugares < t.lugares then p_lugares end,
      entrada_limite_ate = case when p_lugares < t.lugares then now() + interval '1 hour' end
      where id = t.id;
  end if;
  return query select 'ok'::text, s.stripe_subscription_id, s.periodo, n;
end $$;

-- O pedido ao Stripe falhou ou não mudou nada: as entradas voltam a seguir os lugares.
create function public.cancelar_pedido_lugares(p_user uuid) returns void
language sql volatile security definer set search_path = '' as $$
  update public.teams set entrada_limite = null, entrada_limite_ate = null
  where owner_id = p_user and entrada_limite is not null
$$;

revoke execute on function public.aplicar_subscricao_stripe(text, text, uuid, text, text, text, text, text, timestamptz, boolean, timestamptz, integer) from public, anon, authenticated;
revoke execute on function public.pedir_lugares_equipa(uuid, integer) from public, anon, authenticated;
revoke execute on function public.cancelar_pedido_lugares(uuid) from public, anon, authenticated;
grant execute on function public.aplicar_subscricao_stripe(text, text, uuid, text, text, text, text, text, timestamptz, boolean, timestamptz, integer) to service_role;
grant execute on function public.pedir_lugares_equipa(uuid, integer) to service_role;
grant execute on function public.cancelar_pedido_lugares(uuid) to service_role;

-- Substitui a de 20261220011500 (mesma assinatura): a equipa nasce com os lugares pagos do
-- dono (3, ou mais se já os comprou).
create or replace function public.criar_equipa(p_nome text) returns uuid
language plpgsql volatile security definer set search_path = '' as $$
declare eu uuid := auth.uid();
  -- Corta também os espaços que não são ASCII (sem nome "invisível").
  nome text := regexp_replace(coalesce(p_nome, ''), '^[\s\u00a0\u2007\u2028\u2029\u202f\u3000]+|[\s\u00a0\u2007\u2028\u2029\u202f\u3000]+$', '', 'g');
  nova uuid;
begin
  if eu is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  if length(nome) not between 1 and 60 or nome ~ '[\x00-\x1f\x7f\u200b-\u200f\u2028\u2029\u202a-\u202e\u2066-\u2069\u2800\u3164\ufeff]' then
    raise exception 'nome inválido' using errcode = '22023';
  end if;
  if not public.tem_plano_equipa(eu) then raise exception 'plano' using errcode = 'P0001'; end if;
  perform pg_advisory_xact_lock(hashtextextended('equipa:' || eu::text, 0));
  if exists (select 1 from public.teams where owner_id = eu) then raise exception 'ja_tem' using errcode = 'P0001'; end if;
  insert into public.teams (nome, owner_id, lugares)
  values (nome, eu, coalesce((select s.lugares from public.subscriptions s where s.user_id = eu and s.plano = 'equipa'), 3))
  returning id into nova;
  insert into public.team_members (team_id, user_id, papel) values (nova, eu, 'dono');
  return nova;
end $$;

-- Substitui a de 20261220011500 (mesma assinatura). Novo: durante uma redução de lugares a
-- caminho do Stripe, a equipa está "cheia" a partir do número pedido.
create or replace function public.entrar_equipa(p_codigo text) returns uuid
language plpgsql volatile security definer set search_path = '' as $$
declare eu uuid := auth.uid(); c public.convites_equipa; t public.teams;
begin
  if eu is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  if p_codigo is null or p_codigo !~ '^[0-9a-f]{12}$' then raise exception 'convite' using errcode = 'P0001'; end if;
  if not exists (select 1 from public.profiles where id = eu) then raise exception 'convite' using errcode = 'P0001'; end if;
  -- Tranca primeiro a equipa e depois o convite (a mesma ordem de apagar a equipa).
  select t2.* into t from public.teams t2 join public.convites_equipa c2 on c2.team_id = t2.id
  where c2.codigo = p_codigo for update of t2;
  if t.id is null then raise exception 'convite' using errcode = 'P0001'; end if;
  select * into c from public.convites_equipa where codigo = p_codigo for update;
  if c.codigo is null or c.usado_por is not null or c.expira_em <= now() then
    raise exception 'convite' using errcode = 'P0001';
  end if;
  -- Entrar numa equipa cujo dono não tem o plano ativo não dá nada: não se deixa.
  if not public.tem_plano_equipa(t.owner_id) then raise exception 'plano' using errcode = 'P0001'; end if;
  if exists (select 1 from public.team_members where team_id = t.id and user_id = eu and left_at is null) then
    raise exception 'ja_membro' using errcode = 'P0001';
  end if;
  if (select count(*) from public.team_members where team_id = t.id and left_at is null)
     >= least(t.lugares, case when t.entrada_limite_ate > now() then t.entrada_limite else t.lugares end) then
    raise exception 'cheia' using errcode = 'P0001';
  end if;
  insert into public.team_members (team_id, user_id, papel, joined_at, left_at)
  values (t.id, eu, 'membro', now(), null)
  on conflict (team_id, user_id) do update set left_at = null, joined_at = now(), papel = 'membro';
  update public.convites_equipa set usado_por = eu, usado_em = now() where codigo = c.codigo;
  return t.id;
end $$;
