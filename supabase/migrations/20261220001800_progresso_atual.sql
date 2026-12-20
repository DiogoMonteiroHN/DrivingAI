-- Histórico: duas correções.
-- 1. A app envia a condição da pista em `condicoes.inicio` (seco-quente, seco, chuva-fraca,
--    chuva-forte); os resumos só liam `condicoes.condicao` e punham tudo como "seco".
--    Passam a ler as duas (a `condicao` primeiro, como antes).
-- 2. Os resumos só se recalculavam quando se apagavam ou mudavam voltas, nunca quando
--    chegavam voltas novas. `atualizar_meu_progresso()` recalcula os do próprio piloto
--    quando há voltas válidas que ainda não contam (o site chama-a ao abrir o progresso).

create or replace function public.recalcular_progresso(uid uuid) returns int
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
           left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), nullif(lower(s.condicoes ->> 'inicio'), ''), 'seco'), 30) as condicao,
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

create or replace function public.progresso_equipa(team uuid, periodo_ text, inicio_ date)
returns table (pista text, carro text, condicao text, melhor_ms int, pilotos int, voltas bigint)
language sql stable security definer set search_path = '' set timezone = 'UTC' as $$
  with eu as (
    select m.joined_at from public.team_members m
    where m.team_id = team and m.user_id = (select auth.uid()) and m.left_at is null
  )
  select s.pista, s.carro,
         left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), nullif(lower(s.condicoes ->> 'inicio'), ''), 'seco'), 30),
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

-- Os resumos do próprio piloto, atualizados se houver voltas válidas novas. Só recalcula
-- quando falta alguma: chamá-la muitas vezes não custa nada a mais.
create function public.atualizar_meu_progresso() returns boolean
language plpgsql security definer set search_path = '' set timezone = 'UTC' as $$
declare
  uid uuid := (select auth.uid());
  nas_voltas bigint;
  nos_resumos bigint;
begin
  if uid is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  select count(*) into nas_voltas
  from public.laps l join public.sessions s on s.id = l.session_id
  where s.user_id = uid and l.valida and l.tempo_ms is not null;
  select coalesce(sum(voltas), 0) into nos_resumos
  from public.progress_rollups where user_id = uid and periodo = 'year';
  if nas_voltas = nos_resumos then
    return false;
  end if;
  perform public.recalcular_progresso(uid);
  return true;
end $$;
revoke execute on function public.atualizar_meu_progresso() from public, anon;
grant execute on function public.atualizar_meu_progresso() to authenticated;

-- As sessões já na cloud com a condição em `inicio`: recalcular quem as tem.
select public.recalcular_progresso(p.id) from public.profiles p
where exists (select 1 from public.sessions s where s.user_id = p.id and s.condicoes ? 'inicio');
