-- Engenheiro de setup (3.2, parte 1): valores do setup que a IA pode sugerir enquanto os
-- limites do F1 25 não forem medidos no jogo (decisão do Diogo, 20/12): só os valores que pelo
-- menos 5 contas diferentes usaram nos setups reais que a app envia (lap_setups).
--
-- Porquê valores e não um intervalo: a coluna é escrita pela app de cada piloto, por isso um
-- valor visto em poucas contas (um erro, ou de propósito) não pode alargar o que se sugere a
-- todos; um valor usado por 5 contas existe no jogo e não identifica ninguém. Também evita
-- adivinhar o passo (a app arredonda a 2 casas).
--
-- Só o servidor a chama (service_role, na função do engenheiro de setup): o piloto nunca
-- recebe a lista (quem tivesse várias contas podia sondar os valores de outro) e não a pode
-- correr à vontade (lê os setups de todos).
--
-- Só do mesmo jogo, carro e época, das sessões dos últimos 180 dias (o trabalho não cresce
-- sem fim). Nunca o setup de ninguém: só valores partilhados por várias contas.
create function public.valores_setup_observados(p_jogo text, p_carro text, p_ano int)
returns table (valor text, valores numeric[])
language sql stable security definer set search_path = '' as $$
  with base as (
    select ls.user_id, ls.setup
      from public.lap_setups ls
      join public.laps l on l.id = ls.lap_id
      join public.sessions s on s.id = l.session_id
     where s.jogo = p_jogo and s.carro = p_carro and s.ano_regras = p_ano
       and s.created_at > now() - interval '180 days'
  ),
  folhas as (
    -- Valores numéricos de topo, e os das pressões (pneus_psi.fe…) como "chave.sub".
    select b.user_id, e.key as valor, (e.value #>> '{}')::numeric as v
      from base b
      cross join lateral jsonb_each(b.setup) e
     where jsonb_typeof(e.value) = 'number'
    union all
    select b.user_id, 'pneus_psi.' || f.key, (f.value #>> '{}')::numeric
      from base b
      cross join lateral jsonb_each(
        case when jsonb_typeof(b.setup -> 'pneus_psi') = 'object' then b.setup -> 'pneus_psi' else '{}'::jsonb end
      ) f
     where jsonb_typeof(f.value) = 'number'
  ),
  partilhados as (
    -- Cada valor conta só se pelo menos 5 contas o usaram (várias voltas da mesma conta, uma).
    select valor, v
      from folhas
     group by valor, v
    having count(distinct user_id) >= 5
  )
  select valor, array_agg(v order by v)
    from partilhados
   group by valor
  -- Com um só valor não há escolha a fazer.
  having count(*) >= 2
   order by valor
$$;
revoke execute on function public.valores_setup_observados(text, text, int) from public, anon, authenticated;
grant execute on function public.valores_setup_observados(text, text, int) to service_role;
