-- O meu plano (correção ao 4.4): um membro com lugar pago numa equipa tem as funções do Pro
-- pelo plano do dono, mas a sua própria subscrição está vazia e a página dizia "Grátis".
-- Esta função diz ao próprio se tem um lugar pago e em que equipa (a mesma regra de
-- tem_plano_pago: dono com o plano Equipa ativo ou em teste, primeiros `lugares` membros
-- atuais por ordem de entrada). Só o nome da equipa e o nome público do dono.
create function public.meu_lugar_pago_equipa()
returns table (equipa text, dono text)
language sql stable security definer set search_path = '' as $$
  select t.nome, p.nome_publico
  from public.teams t
  join public.subscriptions s on s.user_id = t.owner_id
    and s.plano = 'equipa' and s.estado in ('ativa', 'teste')
  join public.profiles p on p.id = t.owner_id
  join lateral (
    select m.user_id from public.team_members m
    where m.team_id = t.id and m.left_at is null
    order by m.joined_at, m.user_id
    limit t.lugares
  ) pagos on pagos.user_id = auth.uid()
  where t.owner_id <> auth.uid()
  order by t.created_at, t.id
  limit 1
$$;
revoke execute on function public.meu_lugar_pago_equipa() from public, anon;
grant execute on function public.meu_lugar_pago_equipa() to authenticated;
