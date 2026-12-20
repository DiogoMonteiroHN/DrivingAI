-- Engenheiro de setup (3.2, parte 1): limites provisórios de cada valor do setup a partir dos
-- setups reais que a app envia com as voltas (lap_setups). Decisão do Diogo (20/12): até se
-- medirem os limites no jogo, o servidor só aceita sugestões dentro do que já se viu.
--
-- Porque é seguro: os valores que o jogo aceita são múltiplos do passo verdadeiro a partir do
-- mínimo, e a diferença entre dois valores vistos também é; tomar como passo a menor diferença
-- vista dá uma grelha mais apertada que a do jogo, só com valores que existem (entre o mínimo
-- e o máximo vistos).
--
-- Privacidade: só devolve agregados (mínimo, máximo, passo, quantos), e só de valores vistos
-- em pelo menos 5 setups de pelo menos 3 contas. Nunca o setup de ninguém.
create function public.limites_setup_observados(p_jogo text)
returns table (valor text, minimo numeric, maximo numeric, passo numeric, setups int, contas int)
language sql stable security definer set search_path = '' as $$
  with folhas as (
    -- Valores numéricos do setup, com os sub-valores (ex.: pneus_psi.fe) como "chave.sub".
    select ls.user_id, ls.lap_id, e.key as valor, (e.value #>> '{}')::numeric as v
      from public.lap_setups ls
      join public.laps l on l.id = ls.lap_id
      join public.sessions s on s.id = l.session_id
      cross join lateral jsonb_each(ls.setup) e
     where s.jogo = p_jogo and jsonb_typeof(e.value) = 'number'
    union all
    select ls.user_id, ls.lap_id, e.key || '.' || f.key, (f.value #>> '{}')::numeric
      from public.lap_setups ls
      join public.laps l on l.id = ls.lap_id
      join public.sessions s on s.id = l.session_id
      cross join lateral jsonb_each(ls.setup) e
      cross join lateral jsonb_each(e.value) f
     where s.jogo = p_jogo and jsonb_typeof(e.value) = 'object' and jsonb_typeof(f.value) = 'number'
  ),
  distintos as (
    select distinct valor, v from folhas
  ),
  diferencas as (
    select valor, v - lag(v) over (partition by valor order by v) as d from distintos
  ),
  passos as (
    select valor, min(d) as passo from diferencas where d > 0.000001 group by valor
  )
  select f.valor, min(f.v), max(f.v), p.passo, count(distinct f.lap_id)::int, count(distinct f.user_id)::int
    from folhas f
    join passos p on p.valor = f.valor
   group by f.valor, p.passo
  having count(distinct f.lap_id) >= 5 and count(distinct f.user_id) >= 3
   order by f.valor
$$;
revoke execute on function public.limites_setup_observados(text) from public, anon;
grant execute on function public.limites_setup_observados(text) to authenticated;
