-- Categoria do carro (F1, F2…) nas classificações públicas, na página do piloto e na comparação
-- anónima com pilotos do mesmo nível.
--
-- Até aqui a app enviava sempre o carro "f1" no F1 25, por isso estas funções não olhavam para
-- ele. A app passa a enviar a categoria que o jogo diz (m_formula): "f1" (regras de 2026),
-- "f1-2025", "f2" ou "formula-<n>". Sem esta migração, uma volta de F1 (1:32 em Sakhir) e uma
-- de F2 (1:44) entravam na mesma tabela, e a "melhor volta" do piloto numa pista era sempre a
-- do carro mais rápido.
--
-- Já separavam por carro e não mudam: progresso, desafios do piloto, desafio semanal,
-- campeonatos, duelo, comparação da equipa, volta-alvo, limites observados do setup,
-- biblioteca e recomendação de setup. O programa do dia olha para uma sessão de cada vez.
--
-- Funções que esta migração muda (guardar antes; a reposição é o ficheiro indicado):
--   classificacao(text,text,text,int,text)     → 20261220040000 (novo parâmetro p_carro no fim,
--                                                por omissão 'f1': o site antigo continua a servir)
--   pistas_classificacao(text)                 → 20261220040000 (novo parâmetro p_carro, igual)
--   voltas_piloto(text), evolucao_piloto(text) → 20261220040000 (nova coluna carro no fim)
--   vista materializada melhores_voltas_pista  → 20261220040000 (nova coluna carro; o refresh do
--                                                pg_cron continua a chamar a mesma função)
--   comparar_pilotos_parecidos()               → 20261220024000 (nova coluna carro no fim)
-- Nova: carros_classificacao(text), a lista de carros com voltas na classificação.

-- Carros que podem aparecer em público: só os do F1 25, com as chaves da app. sessions.carro é
-- texto que o piloto pode escrever pela API: texto livre nunca vai para uma página pública.
create function public.carro_publico(p_jogo text, p_carro text) returns boolean
language sql immutable set search_path = '' as $$
  select coalesce(p_jogo = 'f1-25' and p_carro ~ '^(f1|f1-2025|f2|formula-(0|[1-9][0-9]{0,2}))$', false)
$$;
revoke execute on function public.carro_publico(text, text) from public, anon, authenticated;

-- ---------------------------------------------------------------------------------------
-- Classificações públicas: um carro de cada vez.
drop function public.classificacao(text, text, text, int, text);
create function public.classificacao(p_jogo text, p_pista text, p_condicao text default null,
  p_limite int default 50, p_nivel text default null, p_carro text default 'f1')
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
    left join public.pistas_comprimento pc on pc.jogo = se.jogo and pc.pista = se.pista
    left join storage.objects o on o.bucket_id = 'laps' and o.name = substr(l.ficheiro_storage, 6)
    where s.mostrar_melhor_volta
      and se.jogo = p_jogo and se.pista = p_pista and public.pista_publica(se.jogo, se.pista)
      and se.carro = p_carro and public.carro_publico(se.jogo, se.carro)
      and (s.todas_pistas or se.pista = any(s.pistas_visiveis))
      and (p_condicao is null or public.condicao_publica(se.condicoes) = p_condicao)
      and l.valida and l.tempo_ms is not null
      and cardinality(public.motivos_volta(l.tempo_ms, l.s1_ms, l.s2_ms, l.s3_ms, pc.comprimento_min_m, o.id is not null, o.metadata ->> 'size')) = 0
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
revoke execute on function public.classificacao(text, text, text, int, text, text) from public;
grant execute on function public.classificacao(text, text, text, int, text, text) to anon, authenticated;

-- Pares carro + pista com classificação e quantos pilotos têm pelo menos uma volta que entra
-- nela. Interna: as duas funções públicas abaixo só leem daqui.
create function public.carros_pistas_classificacao(p_jogo text)
returns table (carro text, pista text, user_id uuid)
language sql stable security definer set search_path = '' as $$
  select distinct se.carro, se.pista, se.user_id
  from public.public_profile_settings s
  join public.sessions se on se.user_id = s.user_id
  where s.mostrar_melhor_volta and se.jogo = p_jogo and public.pista_publica(se.jogo, se.pista)
    and public.carro_publico(se.jogo, se.carro)
    and (s.todas_pistas or se.pista = any(s.pistas_visiveis))
    and exists (select 1 from public.laps l
                left join public.pistas_comprimento pc on pc.jogo = se.jogo and pc.pista = se.pista
                left join storage.objects o on o.bucket_id = 'laps' and o.name = substr(l.ficheiro_storage, 6)
                where l.session_id = se.id and l.user_id = se.user_id
                  and l.valida and l.tempo_ms is not null
                  and cardinality(public.motivos_volta(l.tempo_ms, l.s1_ms, l.s2_ms, l.s3_ms, pc.comprimento_min_m, o.id is not null, o.metadata ->> 'size')) = 0)
$$;
revoke execute on function public.carros_pistas_classificacao(text) from public, anon, authenticated;

drop function public.pistas_classificacao(text);
create function public.pistas_classificacao(p_jogo text, p_carro text default 'f1')
returns table (pista text, pilotos bigint)
language sql stable security definer set search_path = '' as $$
  select c.pista, count(distinct c.user_id)
  from public.carros_pistas_classificacao(p_jogo) c
  where c.carro = p_carro
  group by c.pista
  order by c.pista
  limit 200
$$;
revoke execute on function public.pistas_classificacao(text, text) from public;
grant execute on function public.pistas_classificacao(text, text) to anon, authenticated;

-- Os carros com classificação neste jogo (para o site mostrar a escolha).
create function public.carros_classificacao(p_jogo text)
returns table (carro text, pilotos bigint)
language sql stable security definer set search_path = '' as $$
  select c.carro, count(distinct c.user_id)
  from public.carros_pistas_classificacao(p_jogo) c
  group by c.carro
  order by c.carro
  limit 50
$$;
revoke execute on function public.carros_classificacao(text) from public;
grant execute on function public.carros_classificacao(text) to anon, authenticated;

-- ---------------------------------------------------------------------------------------
-- Página pública do piloto: melhor e última volta e evolução do mês, por carro.
drop function public.voltas_piloto(text);
create function public.voltas_piloto(p_nome text)
returns table (jogo text, pista text, condicao text, melhor_ms int, melhor_em date,
  ultima_ms int, ultima_em date, carro text)
language sql stable security definer set search_path = '' as $$
  with x as (
    select * from public.piloto_por_nome(p_nome)
    where (s).mostrar_melhor_volta or (s).mostrar_ultima_volta
  ), v as (
    select se.jogo, se.pista, se.carro, public.condicao_publica(se.condicoes) as condicao,
      l.tempo_ms, se.created_at, l.numero
    from x
    join public.sessions se on se.user_id = x.uid
    join public.laps l on l.session_id = se.id and l.user_id = x.uid
    left join public.pistas_comprimento pc on pc.jogo = se.jogo and pc.pista = se.pista
    left join storage.objects o on o.bucket_id = 'laps' and o.name = substr(l.ficheiro_storage, 6)
    where l.valida and l.tempo_ms is not null
      and public.pista_publica(se.jogo, se.pista) and public.carro_publico(se.jogo, se.carro)
      and ((x.s).todas_pistas or se.pista = any((x.s).pistas_visiveis))
      and cardinality(public.motivos_volta(l.tempo_ms, l.s1_ms, l.s2_ms, l.s3_ms, pc.comprimento_min_m, o.id is not null, o.metadata ->> 'size')) = 0
  ), r as (
    select jogo, pista, carro, condicao,
      first_value(tempo_ms) over w_melhor as melhor_ms,
      first_value(created_at) over w_melhor as melhor_quando,
      first_value(tempo_ms) over w_ultima as ultima_ms,
      first_value(created_at) over w_ultima as ultima_quando,
      row_number() over w_melhor as n
    from v
    window w_melhor as (partition by jogo, pista, carro, condicao order by tempo_ms, created_at),
           w_ultima as (partition by jogo, pista, carro, condicao order by created_at desc, numero desc)
  )
  select r.jogo, r.pista, r.condicao,
    case when (x.s).mostrar_melhor_volta then r.melhor_ms end,
    case when (x.s).mostrar_melhor_volta and (x.s).mostrar_datas then (r.melhor_quando at time zone 'UTC')::date end,
    case when (x.s).mostrar_ultima_volta then r.ultima_ms end,
    case when (x.s).mostrar_ultima_volta and (x.s).mostrar_datas then (r.ultima_quando at time zone 'UTC')::date end,
    r.carro
  from r cross join x
  where r.n = 1
  order by r.jogo, r.pista, r.carro, r.condicao nulls last
  limit 200
$$;
revoke execute on function public.voltas_piloto(text) from public;
grant execute on function public.voltas_piloto(text) to anon, authenticated;

drop function public.evolucao_piloto(text);
create function public.evolucao_piloto(p_nome text)
returns table (jogo text, pista text, condicao text, antes_ms int, mes_ms int, carro text)
language sql stable security definer set search_path = '' as $$
  with x as (
    select * from public.piloto_por_nome(p_nome)
    where (s).mostrar_melhor_volta and (s).mostrar_datas
  ), v as (
    select se.jogo, se.pista, se.carro, public.condicao_publica(se.condicoes) as condicao,
      l.tempo_ms, se.created_at >= now() - interval '30 days' as no_mes
    from x
    join public.sessions se on se.user_id = x.uid
    join public.laps l on l.session_id = se.id and l.user_id = x.uid
    left join public.pistas_comprimento pc on pc.jogo = se.jogo and pc.pista = se.pista
    left join storage.objects o on o.bucket_id = 'laps' and o.name = substr(l.ficheiro_storage, 6)
    where l.valida and l.tempo_ms is not null
      and public.pista_publica(se.jogo, se.pista) and public.carro_publico(se.jogo, se.carro)
      and ((x.s).todas_pistas or se.pista = any((x.s).pistas_visiveis))
      and cardinality(public.motivos_volta(l.tempo_ms, l.s1_ms, l.s2_ms, l.s3_ms, pc.comprimento_min_m, o.id is not null, o.metadata ->> 'size')) = 0
  )
  select v.jogo, v.pista, v.condicao,
    min(v.tempo_ms) filter (where not v.no_mes),
    min(v.tempo_ms) filter (where v.no_mes),
    v.carro
  from v
  group by v.jogo, v.pista, v.carro, v.condicao
  having count(*) filter (where not v.no_mes) > 0 and count(*) filter (where v.no_mes) > 0
  order by v.jogo, v.pista, v.carro, v.condicao nulls last
  limit 100
$$;
revoke execute on function public.evolucao_piloto(text) from public;
grant execute on function public.evolucao_piloto(text) to anon, authenticated;

-- ---------------------------------------------------------------------------------------
-- Comparação anónima com pilotos do mesmo nível: o grupo é o do mesmo carro.
drop function public.comparar_pilotos_parecidos();
drop materialized view public.melhores_voltas_pista;
create materialized view public.melhores_voltas_pista as
  select se.user_id, se.jogo, se.pista, se.carro, public.condicao_publica(se.condicoes) as condicao,
         min(l.tempo_ms)::int as melhor_ms
  from public.sessions se
  join public.laps l on l.session_id = se.id and l.user_id = se.user_id
  left join public.pistas_comprimento pc on pc.jogo = se.jogo and pc.pista = se.pista
  left join storage.objects o on o.bucket_id = 'laps' and o.name = substr(l.ficheiro_storage, 6)
  where l.valida and l.tempo_ms is not null
    and public.pista_publica(se.jogo, se.pista) and public.carro_publico(se.jogo, se.carro)
    and public.condicao_publica(se.condicoes) is not null
    and cardinality(public.motivos_volta(l.tempo_ms, l.s1_ms, l.s2_ms, l.s3_ms, pc.comprimento_min_m, o.id is not null, o.metadata ->> 'size')) = 0
  group by 1, 2, 3, 4, 5;
create unique index melhores_voltas_pista_chave on public.melhores_voltas_pista (user_id, jogo, pista, carro, condicao);
create index melhores_voltas_pista_grupo on public.melhores_voltas_pista (jogo, pista, carro, condicao);
revoke all on public.melhores_voltas_pista from public, anon, authenticated;

create function public.comparar_pilotos_parecidos()
returns table (jogo text, pista text, condicao text, nivel text, minha_melhor_ms int,
  pilotos int, mediana_ms int, p25_ms int, p75_ms int, carro text)
language sql stable security definer set search_path = '' as $$
  with eu as (
    select li.user_id as id, li.nivel
    from public.licenses li
    where li.user_id = (select auth.uid())
  ),
  meus as (
    select se.jogo, se.pista, se.carro, public.condicao_publica(se.condicoes) as condicao, min(l.tempo_ms) as melhor
    from eu
    join public.sessions se on se.user_id = eu.id
    join public.laps l on l.session_id = se.id and l.user_id = eu.id
    where l.valida and l.tempo_ms is not null
      and public.pista_publica(se.jogo, se.pista) and public.carro_publico(se.jogo, se.carro)
      and public.condicao_publica(se.condicoes) is not null
    group by 1, 2, 3, 4
  ),
  grupo as (
    select m.jogo, m.pista, m.carro, m.condicao, count(*)::int as n,
           percentile_cont(0.5) within group (order by v.melhor_ms) as med,
           percentile_cont(0.25) within group (order by v.melhor_ms) as q1,
           percentile_cont(0.75) within group (order by v.melhor_ms) as q3
    from meus m
    cross join eu
    join public.melhores_voltas_pista v
      on v.jogo = m.jogo and v.pista = m.pista and v.carro = m.carro and v.condicao = m.condicao and v.user_id <> eu.id
    join public.licenses lo on lo.user_id = v.user_id and lo.nivel = eu.nivel
    join public.public_profile_settings s on s.user_id = v.user_id
    where s.mostrar_melhor_volta and s.mostrar_licenca
      and (s.todas_pistas or v.pista = any(s.pistas_visiveis))
    group by 1, 2, 3, 4
  )
  select m.jogo, m.pista, m.condicao, eu.nivel, m.melhor::int,
         case when g.n >= 20 then g.n end,
         case when g.n >= 20 then round(g.med::numeric)::int end,
         case when g.n >= 20 then round(g.q1::numeric)::int end,
         case when g.n >= 20 then round(g.q3::numeric)::int end,
         m.carro
  from meus m
  cross join eu
  left join grupo g using (jogo, pista, carro, condicao)
  -- Pela ordem do número da pista (pista:2 antes de pista:10), do carro e da condição.
  order by m.jogo, nullif(regexp_replace(m.pista, '\D', '', 'g'), '')::int, m.carro, m.condicao
$$;
revoke execute on function public.comparar_pilotos_parecidos() from public, anon;
grant execute on function public.comparar_pilotos_parecidos() to authenticated;
