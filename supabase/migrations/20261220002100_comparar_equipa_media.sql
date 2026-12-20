-- Comparações da equipa: junta a média de cada piloto (PLANO §4.10: "média e melhor de
-- cada piloto"). A média conta só as voltas até 107 % da melhor desse piloto. O tipo do
-- resultado muda: a função antiga sai e entra esta (as mesmas regras de acesso).
drop function public.comparar_equipa(uuid, text, date);

create function public.comparar_equipa(team uuid, p_periodo text, p_inicio date)
returns table (pista text, carro text, condicao text, piloto text, sou_eu boolean, melhor_ms int, voltas bigint, media_ms int)
language sql stable security definer set search_path = '' set timezone = 'UTC' as $$
  with eu as (
    select m.joined_at from public.team_members m
    where m.team_id = team and m.user_id = (select auth.uid()) and m.left_at is null
  )
  , v as (
  select s.pista, s.carro,
         left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), nullif(lower(s.condicoes ->> 'inicio'), ''), 'desconhecida'), 30) as condicao,
         p.nome_publico as piloto, m.user_id = (select auth.uid()) as sou_eu, m.user_id, l.tempo_ms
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
  ),
  g as (
    select v.pista, v.carro, v.condicao, v.piloto, v.sou_eu, v.user_id,
           min(v.tempo_ms) as melhor, count(*) as voltas
    from v group by 1, 2, 3, 4, 5, 6
  )
  -- Média das voltas até 107 % da melhor do próprio piloto (uma volta com um pião ou um
  -- incidente não estraga a média; a mesma regra da consistência).
  select g.pista, g.carro, g.condicao, g.piloto, g.sou_eu, g.melhor::int, g.voltas,
         (select round(avg(v.tempo_ms))::int from v
          where v.user_id = g.user_id and v.pista = g.pista and v.carro = g.carro
            and v.condicao = g.condicao and v.tempo_ms <= g.melhor * 1.07)
  from g
  order by 1, 2, 3, 6
  -- 2001: se vierem tantas, a página avisa que a lista está incompleta.
  limit 2001
$$;
revoke execute on function public.comparar_equipa(uuid, text, date) from public, anon;
grant execute on function public.comparar_equipa(uuid, text, date) to authenticated;
