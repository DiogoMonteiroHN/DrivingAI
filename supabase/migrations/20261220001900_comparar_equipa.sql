-- Comparações da equipa no painel: a melhor volta de cada colega em cada pista, carro e
-- condição num período, com o nome público. As mesmas regras de progresso_equipa: só para
-- membros atuais, e de cada colega só o que fez desde que os dois estão na equipa.
-- Decisão (PLANO §4.10): na equipa, os colegas veem o nome público e as melhores voltas.
create function public.comparar_equipa(team uuid, p_periodo text, p_inicio date)
returns table (pista text, carro text, condicao text, piloto text, sou_eu boolean, melhor_ms int, voltas bigint)
language sql stable security definer set search_path = '' set timezone = 'UTC' as $$
  with eu as (
    select m.joined_at from public.team_members m
    where m.team_id = team and m.user_id = (select auth.uid()) and m.left_at is null
  )
  select s.pista, s.carro,
         left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), nullif(lower(s.condicoes ->> 'inicio'), ''), 'desconhecida'), 30),
         p.nome_publico, m.user_id = (select auth.uid()), min(l.tempo_ms)::int, count(*)
  from eu
  join public.team_members m on m.team_id = team and m.left_at is null
  join public.profiles p on p.id = m.user_id
  join public.sessions s on s.user_id = m.user_id
  join public.laps l on l.session_id = s.id
  where l.valida and l.tempo_ms is not null
    and s.created_at >= greatest(m.joined_at, eu.joined_at)
    and s.created_at >= p_inicio::timestamp
    -- Período inventado: nenhum intervalo, nenhuma linha (nunca erro).
    and s.created_at < p_inicio::timestamp + case p_periodo
          when 'week' then interval '1 week'
          when 'month' then interval '1 month'
          when 'year' then interval '1 year'
        end
  group by 1, 2, 3, 4, 5, m.user_id
  order by 1, 2, 3, 6
  -- 2001: se vierem tantas, a página avisa que a lista está incompleta.
  limit 2001
$$;
revoke execute on function public.comparar_equipa(uuid, text, date) from public, anon;
grant execute on function public.comparar_equipa(uuid, text, date) to authenticated;
