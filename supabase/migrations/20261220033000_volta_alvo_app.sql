-- Volta-alvo adaptável para a app (3.6 parte 2): a mesma do site ("O meu estilo",
-- web/src/lib/estilo.ts: `alvos` e `voltaAlvo`), para o engenheiro a dizer em pista.
--
-- Por pista, carro, jogo e condição, com as voltas válidas do próprio:
--   melhor = a volta mais rápida;
--   ideal  = soma dos melhores microssetores das voltas com a divisão mais comum (empate: a
--            com mais pedaços); só conta se for mais rápida do que a melhor;
--   alvo   = melhor − fração × (melhor − ideal), com a fração pelo nível da licença
--            (kart 0,4 … elite 1); sem ideal, o alvo é a melhor.
-- As voltas são as das 50 sessões mais recentes do piloto (o que o site lê:
-- MAX_SESSOES_ESTILO em web/src/lib/estilo-dados.ts). A condição é a da sessão como o site a
-- lê (`condicoes.condicao`, senão `inicio`, se tiver algo além de espaços; em minúsculas, até
-- 30 caracteres; sem tirar espaços, como o site). O teste supabase/tests/435_volta_alvo_app.sql confere com os mesmos casos do
-- teste do site (web/src/lib/estilo.test.ts).

create function public.minha_volta_alvo(p_jogo text, p_pista text, p_carro text, p_condicao text)
returns table (melhor_ms int, ideal_ms int, alvo_ms int)
language sql stable security definer set search_path = '' as $$
  with recentes as (
    select s.* from public.sessions s
     where s.user_id = (select auth.uid())
     order by s.created_at desc
     limit 50
  ),
  v as (
    select l.tempo_ms as t, l.microsetores_ms as m
      from public.laps l
      join recentes s on s.id = l.session_id
     where l.user_id = (select auth.uid())
       and s.jogo = p_jogo and s.pista = p_pista and s.carro = p_carro
       and left(lower(coalesce(
             case when jsonb_typeof(s.condicoes -> 'condicao') = 'string' and s.condicoes ->> 'condicao' ~ '\S' then s.condicoes ->> 'condicao' end,
             case when jsonb_typeof(s.condicoes -> 'inicio') = 'string' and s.condicoes ->> 'inicio' ~ '\S' then s.condicoes ->> 'inicio' end)), 30)
           = lower(p_condicao)
       and l.valida and l.tempo_ms > 0
  ),
  b as (select min(t) as melhor from v),
  -- A divisão mais comum (empate: a com mais pedaços).
  n as (
    select cardinality(m) as n from v where cardinality(m) > 0
     group by cardinality(m) order by count(*) desc, cardinality(m) desc limit 1
  ),
  i as (
    select sum(x.mn) as ideal from (
      select min(v.m[g]) as mn from v, n, generate_series(1, n.n) g
       where cardinality(v.m) = n.n group by g
    ) x
  ),
  f as (
    select coalesce((select case l.nivel
        when 'iniciacao' then 0.5 when 'nacional' then 0.6 when 'internacional-c' then 0.7
        when 'internacional-b' then 0.8 when 'internacional-a' then 0.9 when 'elite' then 1
        else 0.4 end
      from public.licenses l where l.user_id = (select auth.uid())), 0.4) as frac
  )
  select b.melhor,
    case when i.ideal < b.melhor then i.ideal::int end,
    case when i.ideal < b.melhor then round(b.melhor - f.frac * (b.melhor - i.ideal))::int else b.melhor end
    from b, i, f
   where b.melhor is not null and (select auth.uid()) is not null
$$;
revoke execute on function public.minha_volta_alvo(text, text, text, text) from public, anon;
grant execute on function public.minha_volta_alvo(text, text, text, text) to authenticated;
