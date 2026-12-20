-- Passo 2.6 (parte 1): histórico por piloto e por equipa (skill supabase-dados).
--
-- - progress_rollups: SEMPRE por piloto (pista, carro, condição, semana/mês/ano),
--   recalculados pelo servidor no fim de cada sessão a partir das voltas válidas.
-- - A equipa nunca tem linhas próprias: o resumo da equipa calcula-se na hora a partir
--   dos MEMBROS ATUAIS (quem sai deixa de contar, sem apagar nada).
-- - "Comparar com há 1 semana / 1 mês / 1 ano" = ler o período desse início.

create table public.progress_rollups (
  user_id uuid not null references public.profiles (id) on delete cascade,
  pista text not null check (length(pista) between 1 and 60),
  carro text not null check (length(carro) between 1 and 60),
  condicao text not null default 'seco' check (length(condicao) between 1 and 30),
  periodo text not null check (periodo in ('week', 'month', 'year')),
  inicio date not null,
  melhor_ms int not null check (melhor_ms > 0),
  voltas int not null check (voltas > 0),
  -- 0 a 100 (como na licença); null com menos de 3 voltas.
  consistencia smallint check (consistencia between 0 and 100),
  atualizado_em timestamptz not null default now(),
  primary key (user_id, pista, carro, condicao, periodo, inicio)
);

alter table public.progress_rollups enable row level security;
grant select on public.progress_rollups to authenticated;
-- O próprio lê os seus; os colegas leem os resumos (nunca o rádio) — como as voltas,
-- só os dos períodos que coincidem com o tempo em que os dois estão na equipa.
create policy "progresso: ler" on public.progress_rollups for select to authenticated
  using (
    user_id = (select auth.uid())
    or (
      user_id = any (coalesce((select public.teammate_ids()), '{}'::uuid[]))
      -- o período coincide com o tempo em que os dois estão na equipa
      and inicio + ('1 ' || periodo)::interval > ((select public.teammates_since()) ->> user_id::text)::timestamptz
    )
  );

-- Recalcula os resumos de um piloto a partir das voltas válidas e completas (só o
-- servidor, no fim de cada sessão). Consistência: coeficiente de variação das voltas até
-- 107 % da melhor (como em _shared/licenca.ts), 0 % = 100, 3 % ou mais = 0.
create function public.recalcular_progresso(uid uuid) returns int
language plpgsql security definer set search_path = '' as $$
declare
  n int;
begin
  delete from public.progress_rollups where user_id = uid;
  insert into public.progress_rollups (user_id, pista, carro, condicao, periodo, inicio, melhor_ms, voltas, consistencia)
  with v as (
    select s.pista, s.carro, coalesce(nullif(s.condicoes ->> 'condicao', ''), 'seco') as condicao,
           p.periodo, date_trunc(p.periodo, s.created_at)::date as inicio, l.tempo_ms
    from public.sessions s
    join public.laps l on l.session_id = s.id
    cross join (values ('week'), ('month'), ('year')) as p (periodo)
    where s.user_id = uid and l.valida and l.tempo_ms is not null
  ),
  g as (
    select pista, carro, condicao, periodo, inicio, min(tempo_ms) as melhor, count(*) as voltas
    from v group by 1, 2, 3, 4, 5
  ),
  c as (
    select v.pista, v.carro, v.condicao, v.periodo, v.inicio,
           count(*) as boas, avg(v.tempo_ms) as media, stddev_pop(v.tempo_ms) as dp
    from v join g using (pista, carro, condicao, periodo, inicio)
    where v.tempo_ms <= g.melhor * 1.07
    group by 1, 2, 3, 4, 5
  )
  select uid, g.pista, g.carro, g.condicao, g.periodo, g.inicio, g.melhor, g.voltas,
         case when g.voltas < 3 then null
              else greatest(0, least(100, round(100 - (c.dp / c.media * 100) * (100.0 / 3)
                                              - ((g.voltas - c.boas)::numeric / g.voltas) * 50)))::smallint
         end
  from g join c using (pista, carro, condicao, periodo, inicio);
  get diagnostics n = row_count;
  return n;
end $$;
revoke execute on function public.recalcular_progresso(uuid) from public, anon, authenticated;
grant execute on function public.recalcular_progresso(uuid) to service_role;

-- Resumo da equipa num período: por pista/carro/condição, a melhor volta entre os
-- membros ATUAIS e quantos andaram. Só para membros atuais da equipa (a outros devolve
-- vazio).
create function public.progresso_equipa(team uuid, periodo_ text, inicio_ date)
returns table (pista text, carro text, condicao text, melhor_ms int, pilotos int, voltas bigint)
language sql stable security definer set search_path = '' as $$
  select r.pista, r.carro, r.condicao, min(r.melhor_ms), count(distinct r.user_id)::int, sum(r.voltas)
  from public.progress_rollups r
  join public.team_members m on m.user_id = r.user_id and m.team_id = team and m.left_at is null
  where public.is_team_member(team)
    and r.periodo = periodo_ and r.inicio = inicio_
    -- Só períodos que coincidem com o tempo do piloto na equipa (o que fez antes de
    -- entrar não conta para a equipa).
    and r.inicio + ('1 ' || periodo_)::interval > m.joined_at
  group by 1, 2, 3
  order by 1, 2, 3
$$;
revoke execute on function public.progresso_equipa(uuid, text, date) from public, anon;
grant execute on function public.progresso_equipa(uuid, text, date) to authenticated;
