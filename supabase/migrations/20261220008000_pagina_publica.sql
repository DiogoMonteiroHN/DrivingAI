-- 4.5 Página pública (PLANO §4.12): página própria do piloto e classificações.
-- Tudo privado por defeito: só aparece o que o piloto ligou em public_profile_settings.
-- Leitura só por funções (security definer), que devolvem o nome público e nunca o id da
-- conta, a idade, a morada (só o país, se o piloto quiser) ou o e-mail.
-- Pistas: `todas_pistas` (novo, desligado) ou só as de `pistas_visiveis`; nunca "vazio = todas",
-- para que um formulário que perca as pistas não abra tudo.
-- Texto livre: pista e carro são escritos pela app com a conta do piloto. Em público só o
-- F1 25 com identificadores de pista conhecidos ("pista:N") e sem o carro (no F1 25 é sempre
-- "f1"); o iRacing fica de fora até haver uma lista de pistas conhecidas.

-- ---------------------------------------------------------------------------------------
-- 1. Licenças: deixar de dar o id da conta e a data da última atualização a quem não é o
--    próprio (revisão dos textos legais, 20/12). A licença pública lê-se por
--    cartao_licenca(nome) e pelas funções abaixo.
revoke select on public.licenses from anon, authenticated;
grant select (user_id, nivel, pontos, seguranca, ritmo, consistencia, corridas_limpas)
  on public.licenses to authenticated;
drop policy if exists "licenca: pública se o piloto quiser" on public.licenses;
revoke execute on function public.licenca_publica(uuid) from public, anon, authenticated;

-- ---------------------------------------------------------------------------------------
alter table public.public_profile_settings add column todas_pistas boolean not null default false;

-- Pista e jogo que podem aparecer em público.
create function public.pista_publica(p_jogo text, p_pista text) returns boolean
language sql immutable set search_path = '' as $$
  select p_jogo = 'f1-25' and p_pista ~ '^pista:[0-9]{1,3}$'
$$;

-- 2. Condição da sessão como na biblioteca (a app envia `condicoes.inicio`).
create function public.condicao_publica(c jsonb) returns text
language sql immutable set search_path = '' as $$
  select case lower(coalesce(nullif(c ->> 'condicao', ''), nullif(c ->> 'inicio', '')))
    when 'seco-quente' then 'seco'
    when 'seco' then 'seco'
    when 'chuva-fraca' then 'chuva-fraca'
    when 'chuva-forte' then 'chuva-forte'
    else null end
$$;

-- Definições de quem pode aparecer (uma linha por piloto com algo ligado).
create function public.piloto_por_nome(p_nome text)
returns table (uid uuid, nome_publico text, s public.public_profile_settings)
language sql stable security definer set search_path = '' as $$
  select p.id, p.nome_publico, s
  from public.profiles p
  join public.public_profile_settings s on s.user_id = p.id
  where p_nome is not null and length(p_nome) between 1 and 40
    and lower(p.nome_publico) = lower(p_nome)
$$;
revoke execute on function public.piloto_por_nome(text) from public, anon, authenticated;

-- ---------------------------------------------------------------------------------------
-- 3. Página do piloto: o que está ligado. Sem linha = página privada (não diz se o nome
--    existe).
create function public.piloto_publico(p_nome text)
returns table (nome_publico text, pais text, licenca boolean, melhor_volta boolean,
  ultima_volta boolean, datas boolean, setups int)
language sql stable security definer set search_path = '' as $$
  select x.nome_publico,
    case when (x.s).mostrar_pais then (select a.pais::text from public.addresses a where a.user_id = x.uid) end,
    (x.s).mostrar_licenca and exists (select 1 from public.licenses l where l.user_id = x.uid),
    (x.s).mostrar_melhor_volta,
    (x.s).mostrar_ultima_volta,
    (x.s).mostrar_datas,
    (select count(*)::int from public.public_setups ps where ps.user_id = x.uid)
  from public.piloto_por_nome(p_nome) x
  where (x.s).mostrar_pais or (x.s).mostrar_melhor_volta or (x.s).mostrar_ultima_volta
    or ((x.s).mostrar_licenca and exists (select 1 from public.licenses l where l.user_id = x.uid))
$$;

-- Voltas por pista e condição: a melhor e/ou a última (válidas e com tempo), conforme o
-- piloto escolheu; datas só se ele quiser. Uma só passagem (sem junções que percam a
-- condição desconhecida).
create function public.voltas_piloto(p_nome text)
returns table (jogo text, pista text, condicao text, melhor_ms int, melhor_em date,
  ultima_ms int, ultima_em date)
language sql stable security definer set search_path = '' as $$
  with x as (
    select * from public.piloto_por_nome(p_nome)
    where (s).mostrar_melhor_volta or (s).mostrar_ultima_volta
  ), v as (
    select se.jogo, se.pista, public.condicao_publica(se.condicoes) as condicao,
      l.tempo_ms, se.created_at, l.numero
    from x
    join public.sessions se on se.user_id = x.uid
    join public.laps l on l.session_id = se.id and l.user_id = x.uid
    where l.valida and l.tempo_ms is not null
      and public.pista_publica(se.jogo, se.pista)
      and ((x.s).todas_pistas or se.pista = any((x.s).pistas_visiveis))
  ), r as (
    select jogo, pista, condicao,
      first_value(tempo_ms) over w_melhor as melhor_ms,
      first_value(created_at) over w_melhor as melhor_quando,
      first_value(tempo_ms) over w_ultima as ultima_ms,
      first_value(created_at) over w_ultima as ultima_quando,
      row_number() over w_melhor as n
    from v
    window w_melhor as (partition by jogo, pista, condicao order by tempo_ms, created_at),
           w_ultima as (partition by jogo, pista, condicao order by created_at desc, numero desc)
  )
  select r.jogo, r.pista, r.condicao,
    case when (x.s).mostrar_melhor_volta then r.melhor_ms end,
    case when (x.s).mostrar_melhor_volta and (x.s).mostrar_datas then (r.melhor_quando at time zone 'UTC')::date end,
    case when (x.s).mostrar_ultima_volta then r.ultima_ms end,
    case when (x.s).mostrar_ultima_volta and (x.s).mostrar_datas then (r.ultima_quando at time zone 'UTC')::date end
  from r cross join x
  where r.n = 1
  order by r.jogo, r.pista, r.condicao nulls last
  limit 200
$$;

-- Setups que o piloto partilhou (já são públicos na biblioteca).
create function public.setups_piloto(p_nome text)
returns table (id uuid, jogo text, carro text, pista text, condicao text,
  temperatura_pista smallint, tipo text, tempo_ms int, avaliacao_media numeric, avaliacoes int, copias int)
language sql stable security definer set search_path = '' as $$
  select s.id, s.jogo, s.carro, s.pista, s.condicao, s.temperatura_pista, s.tipo, s.tempo_ms,
    s.avaliacao_media, s.avaliacoes, s.copias
  from public.public_setups s
  join public.profiles p on p.id = s.user_id
  where p_nome is not null and length(p_nome) between 1 and 40
    and lower(p.nome_publico) = lower(p_nome)
  order by s.jogo, s.pista, s.tempo_ms nulls last
  limit 100
$$;

-- ---------------------------------------------------------------------------------------
-- 4. Classificações: a melhor volta válida de cada piloto que mostra a melhor volta, por
--    jogo e pista (e condição, se escolhida). Nível só de quem mostra a licença; data só de
--    quem mostra datas.
create function public.classificacao(p_jogo text, p_pista text, p_condicao text default null,
  p_limite int default 50)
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

-- Pistas com classificação (para escolher), por jogo, com o número de pilotos.
create function public.pistas_classificacao(p_jogo text)
returns table (pista text, pilotos bigint)
language sql stable security definer set search_path = '' as $$
  select se.pista, count(distinct se.user_id)
  from public.public_profile_settings s
  join public.sessions se on se.user_id = s.user_id
  where s.mostrar_melhor_volta and se.jogo = p_jogo and public.pista_publica(se.jogo, se.pista)
    and (s.todas_pistas or se.pista = any(s.pistas_visiveis))
    and exists (select 1 from public.laps l where l.session_id = se.id and l.valida and l.tempo_ms is not null)
  group by se.pista
  order by se.pista
  limit 200
$$;

revoke execute on function public.piloto_publico(text) from public;
revoke execute on function public.voltas_piloto(text) from public;
revoke execute on function public.setups_piloto(text) from public;
revoke execute on function public.classificacao(text, text, text, int) from public;
revoke execute on function public.pistas_classificacao(text) from public;
grant execute on function public.piloto_publico(text) to anon, authenticated;
grant execute on function public.voltas_piloto(text) to anon, authenticated;
grant execute on function public.setups_piloto(text) to anon, authenticated;
grant execute on function public.classificacao(text, text, text, int) to anon, authenticated;
grant execute on function public.pistas_classificacao(text) to anon, authenticated;

-- Pistas por onde o próprio andou (para escolher as visíveis nas definições).
create function public.minhas_pistas()
returns table (jogo text, pista text)
language sql stable security definer set search_path = '' as $$
  select distinct se.jogo, se.pista from public.sessions se
  where se.user_id = auth.uid()
  order by se.jogo, se.pista
  limit 300
$$;
revoke execute on function public.minhas_pistas() from public, anon;
grant execute on function public.minhas_pistas() to authenticated;

create index if not exists sessions_jogo_pista on public.sessions (jogo, pista);

-- As pistas visíveis escreve-as o próprio: limite para não encher a tabela.
alter table public.public_profile_settings
  add constraint pistas_visiveis_limite check (cardinality(pistas_visiveis) <= 300 and pg_column_size(pistas_visiveis) < 20000);
