-- 3.6 Perfil de estilo: comparação com pilotos parecidos (PLANO §6C.3), SEMPRE anónima.
--
-- Para cada pista pública do F1 25 e condição onde o piloto tem voltas válidas, compara a
-- melhor volta dele com as dos pilotos do mesmo nível de licença. Devolve só agregados
-- (número de pilotos, mediana, quartis e a percentagem de pilotos do grupo mais lentos do
-- que ele); nunca nomes, ids ou tempos de outro piloto. Com menos de 20 pilotos no grupo
-- devolve só a linha do próprio, com os agregados a null ("ainda não há pilotos
-- suficientes"; nem o número se devolve).
--
-- Quem entra no grupo (decisão do Claude, a mais conservadora; o Diogo pode alargar): só
-- pilotos que já mostram essa melhor volta e o nível em público, com as mesmas regras das
-- classificações (20261220018100): mostrar_melhor_volta, a pista nas pistas visíveis (ou
-- todas as pistas), mostrar_licenca e o mesmo nível, pistas públicas (pista_publica) e a
-- condição pública (condicao_publica). Não há opção para recusar a comparação anónima: assim
-- só entram tempos que o próprio piloto já tornou públicos com o nome.
--
-- O próprio piloto entra sempre na sua linha (os seus dados), mas não conta para o grupo.
-- Sem licença, não há nível para comparar: nenhuma linha.

create function public.comparar_pilotos_parecidos()
returns table (jogo text, pista text, condicao text, nivel text, minha_melhor_ms int,
  pilotos int, mediana_ms int, p25_ms int, p75_ms int, mais_lentos_pct smallint)
language sql stable security definer set search_path = '' as $$
  with eu as (
    select li.user_id as id, li.nivel
    from public.licenses li
    where li.user_id = (select auth.uid())
  ),
  meus as (
    select se.jogo, se.pista, public.condicao_publica(se.condicoes) as condicao, min(l.tempo_ms) as melhor
    from eu
    join public.sessions se on se.user_id = eu.id
    join public.laps l on l.session_id = se.id
    where l.valida and l.tempo_ms is not null
      and public.pista_publica(se.jogo, se.pista)
      and public.condicao_publica(se.condicoes) is not null
    group by 1, 2, 3
  ),
  outros as (
    select se.user_id, se.jogo, se.pista, public.condicao_publica(se.condicoes) as condicao,
           min(l.tempo_ms) as melhor
    from eu
    join public.licenses lo on lo.nivel = eu.nivel and lo.user_id <> eu.id
    join public.public_profile_settings s on s.user_id = lo.user_id
    join public.sessions se on se.user_id = lo.user_id
    join public.laps l on l.session_id = se.id and l.user_id = lo.user_id
    where s.mostrar_melhor_volta and s.mostrar_licenca
      and (s.todas_pistas or se.pista = any(s.pistas_visiveis))
      and l.valida and l.tempo_ms is not null
      and exists (select 1 from meus m
                   where m.jogo = se.jogo and m.pista = se.pista
                     and m.condicao = public.condicao_publica(se.condicoes))
    group by 1, 2, 3, 4
  ),
  grupo as (
    select o.jogo, o.pista, o.condicao, count(*)::int as n,
           percentile_cont(0.5) within group (order by o.melhor) as med,
           percentile_cont(0.25) within group (order by o.melhor) as q1,
           percentile_cont(0.75) within group (order by o.melhor) as q3,
           count(*) filter (where o.melhor > m.melhor)::numeric as lentos
    from outros o
    join meus m using (jogo, pista, condicao)
    group by 1, 2, 3
  )
  select m.jogo, m.pista, m.condicao, eu.nivel, m.melhor::int,
         case when g.n >= 20 then g.n end,
         case when g.n >= 20 then round(g.med::numeric)::int end,
         case when g.n >= 20 then round(g.q1::numeric)::int end,
         case when g.n >= 20 then round(g.q3::numeric)::int end,
         case when g.n >= 20 then round(100 * g.lentos / g.n)::smallint end
  from meus m
  cross join eu
  left join grupo g using (jogo, pista, condicao)
  order by m.jogo, m.pista, m.condicao
$$;
revoke execute on function public.comparar_pilotos_parecidos() from public, anon;
grant execute on function public.comparar_pilotos_parecidos() to authenticated;
