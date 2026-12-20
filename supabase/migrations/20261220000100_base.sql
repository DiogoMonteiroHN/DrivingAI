-- Passo 2.1 (parte 1): contas, países, morada, equipas, sessões e voltas (PLANO §4.21 e
-- skill supabase-dados).
--
-- Regras:
-- - RLS ligada em TODAS as tabelas. Sem política = ninguém (só o servidor, service_role).
-- - Cada linha de dados do piloto tem user_id; base: user_id = auth.uid().
-- - Colegas de equipa leem sessões, voltas e métricas uns dos outros, com a pertença
--   verificada no momento da leitura (team_members.left_at is null). NUNCA o rádio.
-- - Telemetria bruta nunca em tabelas: cada volta é um ficheiro no Storage.
-- - O que vem de pagamentos, validações fiscais e relatórios de erro só é escrito pelo
--   servidor (service_role), nunca pelo browser.

-- ---------------------------------------------------------------------------------------
-- Países e zonas (só o Super Admin, pelo servidor, muda o estado; nunca automático)
-- ---------------------------------------------------------------------------------------
create table public.zones (
  id text primary key check (id ~ '^[a-z0-9-]{2,40}$'),
  nome text not null check (length(nome) between 1 and 80)
);

create table public.countries (
  code char(2) primary key check (code ~ '^[A-Z]{2}$'),
  nome text not null check (length(nome) between 1 and 80),
  zone_id text not null references public.zones (id),
  estado text not null default 'fechado' check (estado in ('fechado', 'espera', 'aberto')),
  lingua text not null check (lingua ~ '^[a-z]{2}-[A-Z]{2}$'),
  moeda char(3) not null check (moeda ~ '^[A-Z]{3}$'),
  aberto_por uuid,
  aberto_em timestamptz
);

-- Quem quer ser avisado quando o país abrir (e-mail deixado no site, pelo servidor).
create table public.country_waitlist (
  id bigint generated always as identity primary key,
  email text not null check (length(email) between 3 and 254 and email like '%_@_%'),
  country char(2) not null references public.countries (code),
  created_at timestamptz not null default now(),
  unique (email, country)
);

-- ---------------------------------------------------------------------------------------
-- Perfil e morada (obrigatórios no registo, para todos)
-- ---------------------------------------------------------------------------------------
create table public.profiles (
  id uuid primary key references auth.users (id) on delete cascade,
  nome text not null check (length(nome) between 1 and 80),
  apelido text not null check (length(apelido) between 1 and 80),
  data_nascimento date not null check (data_nascimento > date '1900-01-01' and data_nascimento < current_date),
  nome_publico text not null unique check (nome_publico ~ '^[[:alnum:]_.-]{3,24}$'),
  lingua text not null default 'pt-PT' check (lingua in ('pt-PT', 'pt-BR', 'es-ES', 'en-GB')),
  -- O plano só muda pelo webhook de pagamentos (servidor).
  plano text not null default 'gratis' check (plano in ('gratis', 'pro', 'equipa')),
  created_at timestamptz not null default now()
);

create table public.addresses (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  rua text not null check (length(rua) between 1 and 160),
  numero text not null check (length(numero) between 1 and 20),
  complemento text check (length(complemento) <= 80),
  codigo_postal text not null check (length(codigo_postal) between 3 and 12),
  localidade text not null check (length(localidade) between 1 and 80),
  regiao text not null check (length(regiao) between 1 and 80),
  pais char(2) not null references public.countries (code),
  validada_em timestamptz,
  fonte text not null default 'manual' check (fonte in ('photon', 'viacep', 'brasilapi', 'manual'))
);

-- A morada tem de ser num país aberto (verificado no servidor, nunca só no browser).
create function public.check_address_country() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if not exists (select 1 from public.countries c where c.code = new.pais and c.estado = 'aberto') then
    raise exception 'pais_fechado: ainda não estamos disponíveis em %', new.pais
      using errcode = 'check_violation';
  end if;
  return new;
end $$;

create trigger addresses_country_open
  before insert or update of pais on public.addresses
  for each row execute function public.check_address_country();

-- Dados de faturação (número fiscal): só o servidor escreve, depois de validar
-- (dígito de controlo, VIES, BrasilAPI). O piloto lê os seus.
create table public.billing_details (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  tipo text not null check (tipo in ('NIF', 'NIF-ES', 'IVA-UE', 'CPF', 'CNPJ')),
  numero text not null check (numero ~ '^[A-Z0-9]{5,20}$'),
  validado_por text not null check (validado_por in ('digito', 'vies', 'brasilapi')),
  validado_em timestamptz not null default now(),
  morada_faturacao jsonb
);

-- O que o piloto mostra no perfil público (tudo desligado por defeito).
create table public.public_profile_settings (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  mostrar_melhor_volta boolean not null default false,
  mostrar_ultima_volta boolean not null default false,
  mostrar_licenca boolean not null default false,
  mostrar_datas boolean not null default false,
  mostrar_pais boolean not null default false,
  pistas_visiveis text[] not null default '{}'
);

-- Subscrições: escritas só pelo webhook de pagamentos (servidor).
create table public.subscriptions (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  fornecedor text not null check (fornecedor in ('stripe')),
  estado text not null check (estado in ('ativa', 'teste', 'pagamento_falhou', 'cancelada')),
  plano text not null check (plano in ('pro', 'equipa')),
  renova_em timestamptz
);

-- ---------------------------------------------------------------------------------------
-- Equipas
-- ---------------------------------------------------------------------------------------
create table public.teams (
  id uuid primary key default gen_random_uuid(),
  nome text not null check (length(nome) between 1 and 60),
  owner_id uuid not null references public.profiles (id),
  lugares int not null default 5 check (lugares between 1 and 100),
  created_at timestamptz not null default now()
);

create table public.team_members (
  team_id uuid not null references public.teams (id) on delete cascade,
  user_id uuid not null references public.profiles (id) on delete cascade,
  papel text not null default 'membro' check (papel in ('dono', 'membro')),
  joined_at timestamptz not null default now(),
  left_at timestamptz,
  primary key (team_id, user_id)
);

-- Colegas de equipa ATUAIS (os dois sem left_at). security definer: lê team_members sem
-- passar pela RLS dessa tabela (evita recursão) e só devolve sim/não.
create function public.is_teammate(other uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1
    from public.team_members m1
    join public.team_members m2 using (team_id)
    where m1.user_id = (select auth.uid())
      and m2.user_id = other
      and m1.left_at is null
      and m2.left_at is null
  )
$$;

create function public.is_team_member(team uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1 from public.team_members m
    where m.team_id = team and m.user_id = (select auth.uid()) and m.left_at is null
  )
$$;

-- ---------------------------------------------------------------------------------------
-- Sessões, voltas e métricas por curva (só resumos; a telemetria está no Storage)
-- ---------------------------------------------------------------------------------------
create table public.sessions (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  jogo text not null check (jogo in ('f1-25', 'iracing')),
  ano_regras int not null check (ano_regras between 2020 and 2100),
  pista text not null check (length(pista) between 1 and 60),
  carro text not null check (length(carro) between 1 and 60),
  tipo_sessao text not null check (tipo_sessao in ('treino', 'qualificacao', 'sprint', 'corrida', 'contra-relogio')),
  condicoes jsonb not null default '{}' check (pg_column_size(condicoes) < 4096),
  created_at timestamptz not null default now()
);

create table public.laps (
  id uuid primary key default gen_random_uuid(),
  session_id uuid not null references public.sessions (id) on delete cascade,
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  numero int not null check (numero between 0 and 500),
  tempo_ms int check (tempo_ms between 1 and 3600000),
  s1_ms int check (s1_ms between 1 and 3600000),
  s2_ms int check (s2_ms between 1 and 3600000),
  s3_ms int check (s3_ms between 1 and 3600000),
  valida boolean not null default true,
  ficheiro_storage text check (ficheiro_storage ~ '^laps/[0-9a-f-]{36}/[0-9a-f-]{36}/[0-9]{1,3}\.zst$'),
  unique (session_id, numero)
);

create table public.corner_metrics (
  lap_id uuid not null references public.laps (id) on delete cascade,
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  curva int not null check (curva between 1 and 60),
  travagem_m real check (travagem_m between 0 and 30000),
  vmin_kmh real check (vmin_kmh between 0 and 500),
  aceleracao_m real check (aceleracao_m between 0 and 30000),
  delta_ms int check (delta_ms between -60000 and 60000),
  primary key (lap_id, curva)
);

-- Transcrição do rádio: privada (nem a equipa lê). Sem áudio.
create table public.radio_messages (
  id bigint generated always as identity primary key,
  session_id uuid not null references public.sessions (id) on delete cascade,
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  origem text not null check (origem in ('engenheiro', 'piloto', 'debrief')),
  especialista text check (length(especialista) <= 40),
  texto text not null check (length(texto) between 1 and 1000),
  volta int check (volta between 0 and 500),
  curva int check (curva between 1 and 60),
  distancia_m real check (distancia_m between 0 and 30000),
  enviado_em timestamptz not null default now()
);

-- Pedir uma língua nova (um voto por língua e país).
create table public.language_requests (
  id bigint generated always as identity primary key,
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  lingua text not null check (lingua ~ '^[a-z]{2}$'),
  pais char(2) not null check (pais ~ '^[A-Z]{2}$'),
  comentario text check (length(comentario) <= 500),
  created_at timestamptz not null default now(),
  unique (user_id, lingua, pais)
);

-- Relatórios de erro da app: escritos e lidos só pelo servidor/Super Admin.
create table public.crash_reports (
  id bigint generated always as identity primary key,
  device_id text not null check (device_id ~ '^[0-9a-f]{32}$'),
  user_id uuid references public.profiles (id) on delete set null,
  versao text not null check (length(versao) <= 40),
  relatorio jsonb not null check (pg_column_size(relatorio) < 262144),
  created_at timestamptz not null default now()
);

create index on public.laps (session_id);
create index on public.laps (user_id);
create index on public.sessions (user_id, created_at desc);
create index on public.corner_metrics (user_id);
create index on public.radio_messages (session_id);
create index on public.team_members (user_id) where left_at is null;
create index on public.crash_reports (created_at);

-- ---------------------------------------------------------------------------------------
-- RLS: ligada em todas as tabelas
-- ---------------------------------------------------------------------------------------
alter table public.zones enable row level security;
alter table public.countries enable row level security;
alter table public.country_waitlist enable row level security;
alter table public.profiles enable row level security;
alter table public.addresses enable row level security;
alter table public.billing_details enable row level security;
alter table public.public_profile_settings enable row level security;
alter table public.subscriptions enable row level security;
alter table public.teams enable row level security;
alter table public.team_members enable row level security;
alter table public.sessions enable row level security;
alter table public.laps enable row level security;
alter table public.corner_metrics enable row level security;
alter table public.radio_messages enable row level security;
alter table public.language_requests enable row level security;
alter table public.crash_reports enable row level security;

-- Privilégios: o Supabase dá tudo a anon/authenticated por defeito; aqui fica só o
-- necessário (a RLS decide as linhas).
revoke all on all tables in schema public from anon, authenticated;
revoke all on all sequences in schema public from anon, authenticated;
revoke execute on all functions in schema public from public, anon, authenticated;
grant execute on function public.is_teammate(uuid), public.is_team_member(uuid) to authenticated;

-- Países e zonas: leitura pública (o site mostra onde estamos disponíveis).
grant select on public.zones, public.countries to anon, authenticated;
create policy "zonas: todos leem" on public.zones for select using (true);
create policy "paises: todos leem" on public.countries for select using (true);

-- Perfil: o próprio lê, cria e muda os seus dados (não o plano nem o id).
grant select, insert on public.profiles to authenticated;
grant update (nome, apelido, data_nascimento, nome_publico, lingua) on public.profiles to authenticated;
create policy "perfil: o próprio lê" on public.profiles for select using (id = (select auth.uid()));
create policy "perfil: o próprio cria" on public.profiles for insert
  with check (id = (select auth.uid()) and plano = 'gratis');
create policy "perfil: o próprio muda" on public.profiles for update
  using (id = (select auth.uid())) with check (id = (select auth.uid()));

-- Morada: só o próprio (e o servidor). Nunca pública.
grant select, insert, update on public.addresses to authenticated;
create policy "morada: o próprio" on public.addresses for all
  using (user_id = (select auth.uid())) with check (user_id = (select auth.uid()));

-- Faturação e subscrições: o próprio só lê (escreve o servidor).
grant select on public.billing_details, public.subscriptions to authenticated;
create policy "faturacao: o próprio lê" on public.billing_details for select using (user_id = (select auth.uid()));
create policy "subscricao: o próprio lê" on public.subscriptions for select using (user_id = (select auth.uid()));

-- Perfil público: o próprio escolhe.
grant select, insert, update on public.public_profile_settings to authenticated;
create policy "perfil publico: o próprio" on public.public_profile_settings for all
  using (user_id = (select auth.uid())) with check (user_id = (select auth.uid()));

-- Equipas: membros atuais leem a equipa e os colegas; a gestão é pelo servidor.
grant select on public.teams, public.team_members to authenticated;
create policy "equipa: membros leem" on public.teams for select
  using (public.is_team_member(id));
create policy "membros: membros leem" on public.team_members for select
  using (user_id = (select auth.uid()) or public.is_team_member(team_id));

-- Sessões, voltas e métricas: o próprio tudo; colegas atuais só leem.
grant select, insert, update, delete on public.sessions, public.laps, public.corner_metrics to authenticated;
create policy "sessoes: ler" on public.sessions for select
  using (user_id = (select auth.uid()) or public.is_teammate(user_id));
create policy "sessoes: o próprio escreve" on public.sessions for insert
  with check (user_id = (select auth.uid()));
create policy "sessoes: o próprio muda" on public.sessions for update
  using (user_id = (select auth.uid())) with check (user_id = (select auth.uid()));
create policy "sessoes: o próprio apaga" on public.sessions for delete
  using (user_id = (select auth.uid()));

create policy "voltas: ler" on public.laps for select
  using (user_id = (select auth.uid()) or public.is_teammate(user_id));
create policy "voltas: o próprio escreve" on public.laps for insert
  with check (
    user_id = (select auth.uid())
    and exists (select 1 from public.sessions s where s.id = session_id and s.user_id = (select auth.uid()))
  );
create policy "voltas: o próprio muda" on public.laps for update
  using (user_id = (select auth.uid()))
  with check (
    user_id = (select auth.uid())
    and exists (select 1 from public.sessions s where s.id = session_id and s.user_id = (select auth.uid()))
  );
create policy "voltas: o próprio apaga" on public.laps for delete
  using (user_id = (select auth.uid()));

create policy "curvas: ler" on public.corner_metrics for select
  using (user_id = (select auth.uid()) or public.is_teammate(user_id));
create policy "curvas: o próprio escreve" on public.corner_metrics for insert
  with check (
    user_id = (select auth.uid())
    and exists (select 1 from public.laps l where l.id = lap_id and l.user_id = (select auth.uid()))
  );
create policy "curvas: o próprio apaga" on public.corner_metrics for delete
  using (user_id = (select auth.uid()));

-- Rádio: só o próprio (nem a equipa).
grant select, insert, delete on public.radio_messages to authenticated;
create policy "radio: o próprio lê" on public.radio_messages for select using (user_id = (select auth.uid()));
create policy "radio: o próprio escreve" on public.radio_messages for insert
  with check (
    user_id = (select auth.uid())
    and exists (select 1 from public.sessions s where s.id = session_id and s.user_id = (select auth.uid()))
  );
create policy "radio: o próprio apaga" on public.radio_messages for delete using (user_id = (select auth.uid()));

-- Pedidos de línguas: o próprio vê, pede e retira o seu.
grant select, insert, delete on public.language_requests to authenticated;
create policy "linguas: o próprio" on public.language_requests for all
  using (user_id = (select auth.uid())) with check (user_id = (select auth.uid()));

-- country_waitlist e crash_reports: sem políticas e sem privilégios = só o servidor.
