-- Mapa da pista: o contorno desenhado com as posições que o jogo publica (x, z em metros,
-- um ponto a cada 10 m) e as curvas com a numeração das medidas por curva. Só a volta que
-- o desenhou o leva (a referência da sessão, com posições de ponta a ponta).
-- Formato: {"pts": [[x, z], ...], "curvas": [[n, x, z], ...]}.

-- Função pura (sem tabelas): só verifica o documento. Devolve sempre verdadeiro ou falso
-- (nunca um erro), também com formas inesperadas, para se poder usar em qualquer lado.
create function public.mapa_ok(m jsonb) returns boolean
language plpgsql immutable set search_path = '' as $$
begin
  if m is null or jsonb_typeof(m) <> 'object' or length(m::text) > 65536 then
    return false;
  end if;
  if exists (select 1 from jsonb_object_keys(m) k where k not in ('pts', 'curvas')) then
    return false;
  end if;
  if coalesce(jsonb_typeof(m -> 'pts'), '') <> 'array' or coalesce(jsonb_typeof(m -> 'curvas'), '') <> 'array' then
    return false;
  end if;
  if jsonb_array_length(m -> 'pts') not between 10 and 2000 or jsonb_array_length(m -> 'curvas') > 60 then
    return false;
  end if;
  -- Cada ponto: [x, z], dois números até 100 km.
  if exists (
    select 1 from jsonb_array_elements(m -> 'pts') p
    where jsonb_typeof(p) <> 'array' or jsonb_array_length(p) <> 2
       or jsonb_typeof(p -> 0) <> 'number' or jsonb_typeof(p -> 1) <> 'number'
  ) then
    return false;
  end if;
  if exists (
    select 1 from jsonb_array_elements(m -> 'pts') p
    where abs((p ->> 0)::numeric) > 100000 or abs((p ->> 1)::numeric) > 100000
  ) then
    return false;
  end if;
  -- Cada curva: [n, x, z], n inteiro de 1 a 60 sem repetir.
  if exists (
    select 1 from jsonb_array_elements(m -> 'curvas') c
    where jsonb_typeof(c) <> 'array' or jsonb_array_length(c) <> 3
       or jsonb_typeof(c -> 0) <> 'number' or jsonb_typeof(c -> 1) <> 'number'
       or jsonb_typeof(c -> 2) <> 'number'
  ) then
    return false;
  end if;
  if exists (
    select 1 from jsonb_array_elements(m -> 'curvas') c
    where (c ->> 0)::numeric not between 1 and 60
       or (c ->> 0)::numeric <> trunc((c ->> 0)::numeric)
       or abs((c ->> 1)::numeric) > 100000 or abs((c ->> 2)::numeric) > 100000
  ) then
    return false;
  end if;
  return (select count(distinct (c ->> 0)::numeric) = count(*) from jsonb_array_elements(m -> 'curvas') c);
end
$$;
-- A verificação corre com as permissões de quem escreve na tabela.
grant execute on function public.mapa_ok(jsonb) to authenticated, service_role;

alter table public.laps add column mapa jsonb
  constraint laps_mapa_ok check (mapa is null or public.mapa_ok(mapa));

comment on column public.laps.mapa is
  'Mapa da pista desenhado nesta volta (posições publicadas pelo jogo): {"pts": [[x, z]], "curvas": [[n, x, z]]}. Nulo nas outras voltas.';

grant insert (mapa) on public.laps to authenticated;
