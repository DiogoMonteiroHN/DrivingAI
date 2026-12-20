-- Passo 2.4 (parte 1): licença do piloto (PLANO §4.11). Calculada pelo servidor no fim de
-- cada sessão (supabase/functions/_shared/licenca.ts); o piloto nunca a escreve.

create table public.licenses (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  nivel text not null default 'kart' check (
    nivel in ('kart', 'iniciacao', 'nacional', 'internacional-c', 'internacional-b', 'internacional-a', 'elite')
  ),
  pontos int not null default 0 check (pontos >= 0),
  -- Indicadores de 0 a 100; null = ainda sem dados suficientes (não se rotula ninguém).
  seguranca smallint check (seguranca between 0 and 100),
  ritmo smallint check (ritmo between 0 and 100),
  consistencia smallint check (consistencia between 0 and 100),
  corridas_limpas int not null default 0 check (corridas_limpas >= 0),
  estilo jsonb not null default '{}' check (pg_column_size(estilo) < 2048),
  atualizado_em timestamptz not null default now()
);

create table public.license_events (
  id bigint generated always as identity primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  session_id uuid references public.sessions (id) on delete set null,
  tipo text not null check (
    tipo in ('corrida_limpa', 'treino_cumprido', 'incidente_causado', 'contacto', 'volta_apagada', 'penalizacao')
  ),
  pontos smallint not null check (pontos between -100 and 100),
  criado_em timestamptz not null default now()
);
create index on public.license_events (user_id, criado_em desc);

alter table public.licenses enable row level security;
alter table public.license_events enable row level security;

-- Licença: o próprio lê sempre; os outros só se o piloto a pôs pública no perfil
-- (public_profile_settings.mostrar_licenca, desligado por defeito). Escreve o servidor.
grant select on public.licenses to anon, authenticated;
create policy "licenca: o próprio lê" on public.licenses for select to authenticated
  using (user_id = (select auth.uid()));
-- "Esta licença é pública?" lê public_profile_settings sem a abrir a quem pergunta (o
-- anónimo não tem acesso a essa tabela); só devolve sim/não.
create function public.licenca_publica(uid uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select coalesce((select s.mostrar_licenca from public.public_profile_settings s where s.user_id = uid), false)
$$;
grant execute on function public.licenca_publica(uuid) to anon, authenticated;
create policy "licenca: pública se o piloto quiser" on public.licenses for select to anon, authenticated
  using (public.licenca_publica(user_id));

-- Eventos: só o próprio (o histórico de pontos não é público).
grant select on public.license_events to authenticated;
create policy "eventos da licenca: o próprio lê" on public.license_events for select to authenticated
  using (user_id = (select auth.uid()));
