-- Desafios (PLANO §4.16, passo 3.8): onde o piloto tem mais margem. Para cada pista, carro
-- e condição dos últimos 90 dias: a melhor volta, a volta ideal (soma dos melhores
-- microsetores medidos) e, na sessão mais recente com dados, a curva onde mais perde
-- (mediana das voltas face à melhor volta que tinha nessa altura da sessão). A numeração
-- das curvas só é fixa dentro de uma sessão: nunca se juntam curvas de sessões
-- diferentes. Só os dados do próprio (corre com as permissões de quem chama).
create function public.meus_desafios()
returns table (
  pista text, carro text, condicao text, voltas bigint, melhor_ms int, ideal_ms int,
  margem_ms int, curva int, curva_perda_ms int, curva_sessao uuid
)
language sql stable security invoker set search_path = '' set timezone = 'UTC' as $$
  with v as (
    select s.pista, s.carro,
           left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), nullif(lower(s.condicoes ->> 'inicio'), ''), 'desconhecida'), 30) as condicao,
           s.id as sessao, s.created_at, l.id, l.tempo_ms, l.microsetores_ms
    from public.sessions s
    join public.laps l on l.session_id = s.id
    where s.user_id = (select auth.uid())
      and s.created_at >= now() - interval '90 days'
      and l.valida and l.tempo_ms is not null
  ),
  g as (
    select pista, carro, condicao, count(*) as voltas, min(tempo_ms) as melhor
    from v group by 1, 2, 3
  ),
  -- Melhor de cada microsetor, por contagem de microsetores (só se comparam iguais).
  ms as (
    select v.pista, v.carro, v.condicao, cardinality(v.microsetores_ms) as n, u.i, min(u.x) as mx
    from v, unnest(v.microsetores_ms) with ordinality as u (x, i)
    where v.microsetores_ms is not null
    group by 1, 2, 3, 4, 5
  ),
  n_voltas as (
    select pista, carro, condicao, cardinality(microsetores_ms) as n, count(*) as k
    from v where microsetores_ms is not null group by 1, 2, 3, 4
  ),
  ideal as (
    -- A contagem com mais voltas.
    select distinct on (ms.pista, ms.carro, ms.condicao) ms.pista, ms.carro, ms.condicao, sum(ms.mx) as ideal
    from ms join n_voltas nv using (pista, carro, condicao, n)
    group by ms.pista, ms.carro, ms.condicao, ms.n, nv.k
    order by ms.pista, ms.carro, ms.condicao, nv.k desc, ms.n desc
  ),
  -- Por sessão e curva: a mediana da perda (pelo menos 3 voltas medidas nessa curva).
  por_curva as (
    select v.pista, v.carro, v.condicao, v.sessao, max(v.created_at) as quando, cm.curva,
           percentile_cont(0.5) within group (order by cm.delta_ms) as perda
    from v join public.corner_metrics cm on cm.lap_id = v.id
    where cm.delta_ms is not null
    group by v.pista, v.carro, v.condicao, v.sessao, cm.curva
    having count(*) >= 3
  ),
  -- A sessão mais recente com curvas medidas e, nela, a curva onde mais se perde.
  curvas as (
    select distinct on (pista, carro, condicao) pista, carro, condicao, sessao, curva,
           round(perda)::int as perda
    from por_curva
    where perda > 0
    order by pista, carro, condicao, quando desc, perda desc
  )
  select g.pista, g.carro, g.condicao, g.voltas, g.melhor,
         -- A ideal nunca acima da melhor (a melhor pode não ter microsetores medidos).
         case when i.ideal <= g.melhor then i.ideal::int end,
         case when i.ideal <= g.melhor then (g.melhor - i.ideal)::int end,
         c.curva, c.perda, c.sessao
  from g
  left join ideal i using (pista, carro, condicao)
  left join curvas c using (pista, carro, condicao)
  order by 7 desc nulls last, 1, 2, 3
  limit 50
$$;
revoke execute on function public.meus_desafios() from public, anon;
grant execute on function public.meus_desafios() to authenticated;
