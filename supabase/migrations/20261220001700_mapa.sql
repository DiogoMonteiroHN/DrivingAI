-- Mapa da pista: o contorno desenhado com as posições que o jogo publica (x, z em metros,
-- um ponto a cada 10 m) e as curvas com a numeração das medidas por curva. Só a volta que
-- o desenhou o leva (a referência da sessão, com posições de ponta a ponta).
-- Formato: {"pts": [[x, z], ...], "curvas": [[n, x, z], ...]}.

-- Função pura (sem tabelas): só verifica o documento.
create function public.mapa_ok(m jsonb) returns boolean
language sql immutable set search_path = '' as $$
  select m is not null
    and jsonb_typeof(m) = 'object'
    and length(m::text) <= 65536
    and (select count(*) from jsonb_object_keys(m) k where k not in ('pts', 'curvas')) = 0
    and jsonb_typeof(m -> 'pts') = 'array'
    and jsonb_array_length(m -> 'pts') between 10 and 2000
    and not exists (
      select 1 from jsonb_array_elements(m -> 'pts') p
      where jsonb_typeof(p) <> 'array' or jsonb_array_length(p) <> 2
        or jsonb_typeof(p -> 0) <> 'number' or jsonb_typeof(p -> 1) <> 'number'
        or abs((p ->> 0)::numeric) > 100000 or abs((p ->> 1)::numeric) > 100000)
    and jsonb_typeof(m -> 'curvas') = 'array'
    and jsonb_array_length(m -> 'curvas') <= 60
    and not exists (
      select 1 from jsonb_array_elements(m -> 'curvas') c
      where jsonb_typeof(c) <> 'array' or jsonb_array_length(c) <> 3
        or jsonb_typeof(c -> 0) <> 'number' or jsonb_typeof(c -> 1) <> 'number'
        or jsonb_typeof(c -> 2) <> 'number'
        or (c ->> 0)::numeric not between 1 and 60 or (c ->> 0)::numeric <> trunc((c ->> 0)::numeric)
        or abs((c ->> 1)::numeric) > 100000 or abs((c ->> 2)::numeric) > 100000)
    and (select count(distinct c -> 0) = count(*) from jsonb_array_elements(m -> 'curvas') c)
$$;
-- A verificação corre com as permissões de quem escreve na tabela.
grant execute on function public.mapa_ok(jsonb) to authenticated, service_role;

alter table public.laps add column mapa jsonb
  constraint laps_mapa_ok check (mapa is null or public.mapa_ok(mapa));

comment on column public.laps.mapa is
  'Mapa da pista desenhado nesta volta (posições publicadas pelo jogo): {"pts": [[x, z]], "curvas": [[n, x, z]]}. Nulo nas outras voltas.';

grant insert (mapa) on public.laps to authenticated;
