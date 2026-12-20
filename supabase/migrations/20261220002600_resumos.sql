-- Resumos das sessões para a licença (passo 2.4, parte 2; PLANO §4.11).
--
-- A app manda, no fim de cada sessão, só contagens (km, contactos, penalizações…). A função
-- resumo-sessao valida-as contra a sessão que a base de dados já tem e guarda-as aqui uma
-- só vez. O resumo e os eventos ficam mesmo que o piloto apague a sessão (a sessão some,
-- o que lá aconteceu não). Só o servidor escreve; o piloto lê os seus.

create table public.session_summaries (
  id bigint generated always as identity primary key,
  -- Uma vez por sessão; apagar a sessão não apaga o resumo.
  session_id uuid unique references public.sessions (id) on delete set null,
  user_id uuid not null references public.profiles (id) on delete cascade,
  tipo text not null check (tipo in ('treino', 'qualificacao', 'sprint', 'corrida', 'contra-relogio')),
  km numeric(6, 1) not null check (km between 0 and 2000),
  incidentes int not null check (incidentes between 0 and 500),
  contactos int not null check (contactos between 0 and 500),
  saidas_pista int not null check (saidas_pista between 0 and 500),
  acidentes_causados int not null check (acidentes_causados between 0 and 500),
  penalizacoes int not null check (penalizacoes between 0 and 500),
  voltas_apagadas int not null check (voltas_apagadas between 0 and 500),
  adversarios int not null check (adversarios between 0 and 40),
  terminou boolean not null,
  eventos text[] not null check (cardinality(eventos) <= 60),
  criado_em timestamptz not null default now()
);
create index on public.session_summaries (user_id, criado_em);
alter table public.session_summaries enable row level security;
revoke all on public.session_summaries from public, anon, authenticated;
grant select on public.session_summaries to authenticated;
create policy "resumos: o próprio lê" on public.session_summaries for select to authenticated
  using (user_id = (select auth.uid()));

-- O que a base de dados sabe da sessão (o tipo e as voltas não vêm da app).
create function public.sessao_para_resumo(p_user uuid, p_session uuid)
returns table (estado text, tipo text, voltas_validas int)
language sql stable security definer set search_path = '' as $$
  select
    case
      when s.id is null or s.user_id <> p_user then 'sessao'
      when s.created_at < now() - interval '2 days' then 'antiga'
      when exists (select 1 from public.session_summaries r where r.session_id = p_session) then 'repetido'
      else 'ok'
    end,
    s.tipo_sessao,
    (select count(*)::int from public.laps l where l.session_id = s.id and l.valida and l.tempo_ms is not null)
  from (select 1) um
  left join public.sessions s on s.id = p_session
$$;

-- Guarda o resumo e os eventos (uma vez por sessão; no máximo 40 resumos por dia).
-- Conta antes de verificar (a contagem não se desfaz) e devolve em vez de levantar erro.
create function public.guardar_resumo(p_user uuid, p_session uuid, p_resumo jsonb, p_eventos text[])
returns text
language plpgsql security definer set search_path = '' as $$
declare
  s public.sessions%rowtype;
  novo bigint;
begin
  if not public.subir_limite('resumo:' || p_user::text, interval '1 day', 40) then
    return 'limite';
  end if;
  select * into s from public.sessions where id = p_session and user_id = p_user;
  if not found then
    return 'sessao';
  end if;
  if s.created_at < now() - interval '2 days' then
    return 'antiga';
  end if;
  insert into public.session_summaries (
    session_id, user_id, tipo, km, incidentes, contactos, saidas_pista, acidentes_causados,
    penalizacoes, voltas_apagadas, adversarios, terminou, eventos
  ) values (
    p_session, p_user, s.tipo_sessao,
    (p_resumo ->> 'km')::numeric, (p_resumo ->> 'incidentes')::int, (p_resumo ->> 'contactos')::int,
    (p_resumo ->> 'saidas_pista')::int, (p_resumo ->> 'acidentes_causados')::int,
    (p_resumo ->> 'penalizacoes')::int, (p_resumo ->> 'voltas_apagadas')::int,
    (p_resumo ->> 'adversarios')::int, (p_resumo ->> 'terminou')::boolean, p_eventos
  )
  on conflict (session_id) do nothing
  returning id into novo;
  if novo is null then
    return 'repetido';
  end if;
  -- O histórico que o piloto vê (a licença conta pelo resumo, não por estas linhas).
  insert into public.license_events (user_id, session_id, tipo, pontos)
  select p_user, p_session, e, case e
      when 'corrida_limpa' then 10 when 'treino_cumprido' then 3 when 'incidente_causado' then -15
      when 'contacto' then -4 when 'volta_apagada' then -1 when 'penalizacao' then -6 end
  from unnest(p_eventos) e
  where e in ('corrida_limpa', 'treino_cumprido', 'incidente_causado', 'contacto', 'volta_apagada', 'penalizacao');
  return 'ok';
end $$;

-- Todos os resumos do piloto, por ordem, para recalcular a licença.
create function public.resumos_para_licenca(p_user uuid) returns jsonb
language sql stable security definer set search_path = '' as $$
  select coalesce(jsonb_agg(jsonb_build_object(
    'dia', to_char(r.criado_em at time zone 'UTC', 'YYYY-MM-DD'),
    'tipo', r.tipo, 'km', r.km, 'incidentes', r.incidentes, 'contactos', r.contactos,
    'saidas_pista', r.saidas_pista, 'acidentes_causados', r.acidentes_causados,
    'penalizacoes', r.penalizacoes, 'eventos', to_jsonb(r.eventos)
  ) order by r.criado_em, r.id), '[]'::jsonb)
  from public.session_summaries r where r.user_id = p_user
$$;

-- Grava a licença calculada (só o servidor).
create function public.gravar_licenca(p_user uuid, p_nivel text, p_pontos int, p_seguranca int, p_corridas int)
returns void
language sql security definer set search_path = '' as $$
  insert into public.licenses (user_id, nivel, pontos, seguranca, corridas_limpas, atualizado_em)
  values (p_user, p_nivel, greatest(p_pontos, 0), p_seguranca, greatest(p_corridas, 0), now())
  on conflict (user_id) do update set nivel = excluded.nivel, pontos = excluded.pontos,
    seguranca = excluded.seguranca, corridas_limpas = excluded.corridas_limpas, atualizado_em = now()
$$;

revoke execute on function public.sessao_para_resumo(uuid, uuid) from public, anon, authenticated;
revoke execute on function public.guardar_resumo(uuid, uuid, jsonb, text[]) from public, anon, authenticated;
revoke execute on function public.resumos_para_licenca(uuid) from public, anon, authenticated;
revoke execute on function public.gravar_licenca(uuid, text, int, int, int) from public, anon, authenticated;
grant execute on function public.sessao_para_resumo(uuid, uuid) to service_role;
grant execute on function public.guardar_resumo(uuid, uuid, jsonb, text[]) to service_role;
grant execute on function public.resumos_para_licenca(uuid) to service_role;
grant execute on function public.gravar_licenca(uuid, text, int, int, int) to service_role;
