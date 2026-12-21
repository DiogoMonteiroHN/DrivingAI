-- 4.5, o que faltava: filtro por nível de licença nas classificações e evolução do mês na
-- página do piloto. Só com o que o piloto escolheu mostrar.
-- O carro não entra: nas classificações públicas só há o F1 25, onde a app envia sempre o
-- mesmo carro ("f1"); um filtro por carro não teria nada para escolher.

-- Classificação com filtro de nível: só aparecem, nesse caso, os pilotos que mostram a
-- licença e estão nesse nível (as posições contam-se dentro do filtro).
drop function public.classificacao(text, text, text, int);
create function public.classificacao(p_jogo text, p_pista text, p_condicao text default null,
  p_limite int default 50, p_nivel text default null)
returns table (posicao bigint, nome_publico text, condicao text, tempo_ms int,
  nivel text, em date)
language sql stable security definer set search_path = '' as $$
  with melhores as (
    select distinct on (p.id) p.id, p.nome_publico, public.condicao_publica(se.condicoes) as condicao,
      l.tempo_ms, se.created_at, s.mostrar_licenca, s.mostrar_datas
    from public.public_profile_settings s
    join public.profiles p on p.id = s.user_id
    join public.sessions se on se.user_id = p.id
    join public.laps l on l.session_id = se.id and l.user_id = p.id
    where s.mostrar_melhor_volta
      and se.jogo = p_jogo and se.pista = p_pista and public.pista_publica(se.jogo, se.pista)
      and (s.todas_pistas or se.pista = any(s.pistas_visiveis))
      and (p_condicao is null or public.condicao_publica(se.condicoes) = p_condicao)
      and l.valida and l.tempo_ms is not null
      and (p_nivel is null or (s.mostrar_licenca
        and exists (select 1 from public.licenses li where li.user_id = p.id and li.nivel = p_nivel)))
    order by p.id, l.tempo_ms, se.created_at
  )
  select row_number() over (order by m.tempo_ms, m.created_at, m.nome_publico),
    m.nome_publico, m.condicao, m.tempo_ms,
    case when m.mostrar_licenca then (select l.nivel from public.licenses l where l.user_id = m.id) end,
    case when m.mostrar_datas then (m.created_at at time zone 'UTC')::date end
  from melhores m
  order by m.tempo_ms, m.created_at, m.nome_publico
  limit least(greatest(coalesce(p_limite, 50), 1), 100)
$$;
revoke execute on function public.classificacao(text, text, text, int, text) from public;
grant execute on function public.classificacao(text, text, text, int, text) to anon, authenticated;

-- Evolução do mês: por pista e condição visíveis, a melhor volta dos últimos 30 dias contra
-- a melhor de antes. Mostrar isto diz quando o piloto correu, por isso só aparece a quem
-- mostra a melhor volta E as datas.
create function public.evolucao_piloto(p_nome text)
returns table (jogo text, pista text, condicao text, antes_ms int, mes_ms int)
language sql stable security definer set search_path = '' as $$
  with x as (
    select * from public.piloto_por_nome(p_nome)
    where (s).mostrar_melhor_volta and (s).mostrar_datas
  ), v as (
    select se.jogo, se.pista, public.condicao_publica(se.condicoes) as condicao,
      l.tempo_ms, se.created_at >= now() - interval '30 days' as no_mes
    from x
    join public.sessions se on se.user_id = x.uid
    join public.laps l on l.session_id = se.id and l.user_id = x.uid
    where l.valida and l.tempo_ms is not null
      and public.pista_publica(se.jogo, se.pista)
      and ((x.s).todas_pistas or se.pista = any((x.s).pistas_visiveis))
  )
  select v.jogo, v.pista, v.condicao,
    min(v.tempo_ms) filter (where not v.no_mes),
    min(v.tempo_ms) filter (where v.no_mes)
  from v
  group by v.jogo, v.pista, v.condicao
  having count(*) filter (where not v.no_mes) > 0 and count(*) filter (where v.no_mes) > 0
  order by v.jogo, v.pista, v.condicao nulls last
  limit 100
$$;
revoke execute on function public.evolucao_piloto(text) from public;
grant execute on function public.evolucao_piloto(text) to anon, authenticated;
