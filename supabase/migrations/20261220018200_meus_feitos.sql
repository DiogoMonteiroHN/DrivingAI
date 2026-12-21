-- 4.3, cartões de feitos: os primeiros lugares do próprio em rondas fechadas de campeonatos.
-- Só os dados do próprio (auth.uid()); o cartão gera-se só quando ele o pede.
create function public.meus_primeiros_lugares()
returns table (campeonato_id bigint, numero smallint, campeonato text, jogo text, pista text, fechada_em date)
language sql stable security definer set search_path = '' as $$
  select r.campeonato_id, r.numero, c.nome, c.jogo, ro.pista, (ro.fechada_em at time zone 'UTC')::date
  from public.campeonato_resultados_fechados r
  join public.campeonato_rondas ro on ro.campeonato_id = r.campeonato_id and ro.numero = r.numero
  join public.campeonatos c on c.id = r.campeonato_id
  where r.user_id = auth.uid() and r.posicao = 1 and ro.fechada_em is not null
  order by ro.fechada_em desc
  limit 50
$$;
revoke execute on function public.meus_primeiros_lugares() from public, anon;
grant execute on function public.meus_primeiros_lugares() to authenticated;
