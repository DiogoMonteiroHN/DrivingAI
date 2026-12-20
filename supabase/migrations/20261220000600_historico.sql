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
-- Colegas: só os períodos que COMEÇARAM depois de os dois estarem na equipa (um período
-- que começa antes incluiria voltas de antes de entrar). Datas em UTC.
create policy "progresso: ler" on public.progress_rollups for select to authenticated
  using (
    user_id = (select auth.uid())
    or (
      user_id = any (coalesce((select public.teammate_ids()), '{}'::uuid[]))
      and (inicio::timestamp at time zone 'UTC')
          >= ((select public.teammates_since()) ->> user_id::text)::timestamptz
    )
  );

-- Recalcula os resumos de um piloto a partir das voltas válidas (só o servidor, no fim de
-- cada sessão; e sozinho quando o piloto apaga ou muda voltas). Consistência como em
-- _shared/licenca.ts: cada volta conta no máximo como 107 % da melhor; coeficiente de
-- variação 0 % = 100, 3 % ou mais = 0; menos de 3 voltas = sem dados. Semanas em UTC.
create function public.recalcular_progresso(uid uuid) returns int
language plpgsql security definer set search_path = '' set timezone = 'UTC' as $$
declare
  n int;
begin
  -- Um recálculo de cada vez por piloto (dois ao mesmo tempo chocavam na chave).
  perform pg_advisory_xact_lock(hashtextextended('progresso:' || uid::text, 0));
  delete from public.progress_rollups where user_id = uid;
  insert into public.progress_rollups (user_id, pista, carro, condicao, periodo, inicio, melhor_ms, voltas, consistencia)
  with v as (
    select s.pista, s.carro,
           -- Texto livre do piloto: cortado, para nunca partir o recálculo.
           left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), 'seco'), 30) as condicao,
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
           avg(least(v.tempo_ms, g.melhor * 1.07)) as media,
           stddev_pop(least(v.tempo_ms, g.melhor * 1.07)) as dp
    from v join g using (pista, carro, condicao, periodo, inicio)
    group by 1, 2, 3, 4, 5
  )
  select uid, g.pista, g.carro, g.condicao, g.periodo, g.inicio, g.melhor, g.voltas,
         case when g.voltas < 3 then null
              else greatest(0, least(100, round(100 - (c.dp / c.media * 100) * (100.0 / 3))))::smallint
         end
  from g join c using (pista, carro, condicao, periodo, inicio);
  get diagnostics n = row_count;
  return n;
end $$;
revoke execute on function public.recalcular_progresso(uuid) from public, anon, authenticated;
grant execute on function public.recalcular_progresso(uuid) to service_role;

-- Apagar ou mudar voltas/sessões recalcula logo (os resumos não guardam o que foi apagado;
-- RGPD e integridade).
create function public.progresso_mudou() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  perform public.recalcular_progresso(coalesce(old.user_id, new.user_id));
  return null;
end $$;
create trigger laps_progresso after delete or update of tempo_ms, valida on public.laps
  for each row execute function public.progresso_mudou();
create trigger sessions_progresso after delete or update of pista, carro, condicoes on public.sessions
  for each row execute function public.progresso_mudou();

-- Resumo da equipa num período: calculado a partir das VOLTAS, contando de cada membro
-- atual só as feitas depois de ele E quem pergunta estarem os dois na equipa (nunca o que
-- alguém fez antes de entrar). Só para membros atuais; períodos em UTC.
create function public.progresso_equipa(team uuid, periodo_ text, inicio_ date)
returns table (pista text, carro text, condicao text, melhor_ms int, pilotos int, voltas bigint)
language sql stable security definer set search_path = '' set timezone = 'UTC' as $$
  with eu as (
    select m.joined_at from public.team_members m
    where m.team_id = team and m.user_id = (select auth.uid()) and m.left_at is null
  )
  select s.pista, s.carro,
         left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), 'seco'), 30),
         min(l.tempo_ms), count(distinct s.user_id)::int, count(*)
  from eu
  join public.team_members m on m.team_id = team and m.left_at is null
  join public.sessions s on s.user_id = m.user_id
  join public.laps l on l.session_id = s.id
  where periodo_ in ('week', 'month', 'year')
    and l.valida and l.tempo_ms is not null
    and s.created_at >= greatest(m.joined_at, eu.joined_at)
    and s.created_at >= inicio_::timestamp
    and s.created_at < inicio_::timestamp + ('1 ' || periodo_)::interval
  group by 1, 2, 3
  order by 1, 2, 3
$$;
revoke execute on function public.progresso_equipa(uuid, text, date) from public, anon;
grant execute on function public.progresso_equipa(uuid, text, date) to authenticated;
