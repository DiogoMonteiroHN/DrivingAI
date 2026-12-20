-- Microsetores de cada volta: a pista partida em pedaços iguais (24 no F1 25) e o tempo de
-- cada um, em ms. A app só os manda medidos a sério (com o tempo oficial do jogo, sem
-- boxes e sem buracos na telemetria); a soma é exatamente o tempo da volta. Servem para a
-- grelha de microsetores e para a volta ideal (a soma dos melhores) no painel.

-- Função pura (sem tabelas): só verifica a lista.
create function public.microsetores_ok(m int[], tempo int) returns boolean
language sql immutable set search_path = '' as $$
  select m is not null and tempo is not null
    and array_ndims(m) = 1
    and cardinality(m) between 1 and 100
    and not exists (select 1 from unnest(m) v where v is null or v < 0 or v > 3600000)
    and (select sum(v) from unnest(m) v) = tempo
$$;
-- A verificação corre com as permissões de quem escreve na tabela.
grant execute on function public.microsetores_ok(int[], int) to authenticated, service_role;

alter table public.laps add column microsetores_ms int[]
  constraint laps_microsetores_ok check (
    microsetores_ms is null or public.microsetores_ok(microsetores_ms, tempo_ms)
  );

comment on column public.laps.microsetores_ms is
  'Tempo (ms) de cada microsetor, pedaços iguais da pista desde a linha de meta. Só medidos com o tempo oficial; a soma é tempo_ms. Nulo se a volta não foi medida de ponta a ponta.';

grant insert (microsetores_ms) on public.laps to authenticated;
grant update (microsetores_ms) on public.laps to authenticated;
