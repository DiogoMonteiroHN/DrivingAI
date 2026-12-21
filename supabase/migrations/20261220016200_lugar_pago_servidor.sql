-- Pagamentos: quem já tem um lugar pago numa equipa não pode assinar o Pro (seria pagar
-- duas vezes as mesmas funções). A função `pagamentos` pergunta isto antes de abrir o
-- Checkout do Pro. Mesma regra de tem_plano_pago e de meu_lugar_pago_equipa: dono com o
-- plano Equipa ativo ou em teste, primeiros `lugares` membros atuais por ordem de entrada,
-- sem contar o próprio dono. Só para o service_role.
create function public.tem_lugar_pago_equipa(p_user uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1
    from public.teams t
    join public.subscriptions s on s.user_id = t.owner_id
      and s.plano = 'equipa' and s.estado in ('ativa', 'teste')
    join lateral (
      select m.user_id from public.team_members m
      where m.team_id = t.id and m.left_at is null
      order by m.joined_at, m.user_id
      limit t.lugares
    ) pagos on pagos.user_id = p_user
    where t.owner_id <> p_user
  )
$$;
revoke execute on function public.tem_lugar_pago_equipa(uuid) from public, anon, authenticated;
grant execute on function public.tem_lugar_pago_equipa(uuid) to service_role;
