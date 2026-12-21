-- Plano real (correções depois da 4.7): separar "paga" (subscrição ou lugar pago numa equipa)
-- de "tem as funções pagas" (isso, ou estar na beta).
-- - plano_pago_real: só quem paga; usada nas contagens (línguas pedidas: "pagos").
-- - tem_plano_pago: igual a antes (plano_pago_real ou na_beta).
-- - meu_plano: o plano que o próprio tem agora, para o menu do perfil (o profiles.plano só
--   reflete a subscrição própria, vinda do webhook).

create function public.plano_pago_real(p_user uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1 from public.subscriptions s
    where s.user_id = p_user and s.estado in ('ativa', 'teste')
  ) or public.tem_lugar_pago_equipa(p_user)
$$;
revoke execute on function public.plano_pago_real(uuid) from public, anon, authenticated;

create or replace function public.tem_plano_pago(p_user uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select public.plano_pago_real(p_user) or public.na_beta(p_user)
$$;

-- Super Admin (2FA): pedidos por língua e país. "pagos" conta só quem paga (não a beta).
create or replace function public.linguas_pedidas()
returns table (lingua text, pais char(2), pedidos int, pagos int, ultimo timestamptz, comentarios text[])
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin com 2FA' using errcode = '42501';
  end if;
  return query
  select r.lingua, r.pais, count(*)::int,
    count(*) filter (where public.plano_pago_real(r.user_id))::int,
    max(r.created_at),
    (array_agg(r.comentario order by r.created_at desc) filter (where r.comentario is not null))[1:5]
  from public.language_requests r
  group by r.lingua, r.pais
  order by count(*) desc, max(r.created_at) desc
  limit 200;
end $$;

-- O plano do próprio: a subscrição própria (também com o pagamento em falta, que continua a
-- ser o plano dele), senão um lugar pago numa equipa, senão a beta, senão grátis.
create function public.meu_plano() returns text
language sql stable security definer set search_path = '' as $$
  select coalesce(
    (select s.plano from public.subscriptions s
      where s.user_id = auth.uid() and s.estado in ('ativa', 'teste', 'pagamento_falhou')),
    case when public.tem_lugar_pago_equipa(auth.uid()) then 'equipa' end,
    case when public.na_beta(auth.uid()) then 'beta' end,
    'gratis')
  where auth.uid() is not null
$$;
revoke execute on function public.meu_plano() from public, anon;
grant execute on function public.meu_plano() to authenticated;
