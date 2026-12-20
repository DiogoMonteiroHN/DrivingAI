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
  created_at timestamptz not null default now()
);
-- O mesmo e-mail com maiúsculas diferentes conta uma vez.
create unique index country_waitlist_email_country on public.country_waitlist (lower(email), country);

-- ---------------------------------------------------------------------------------------
-- Perfil e morada (obrigatórios no registo, para todos)
-- ---------------------------------------------------------------------------------------
create table public.profiles (
  id uuid primary key references auth.users (id) on delete cascade,
  nome text not null check (length(nome) between 1 and 80),
  apelido text not null check (length(apelido) between 1 and 80),
  data_nascimento date not null check (data_nascimento > date '1900-01-01' and data_nascimento < current_date),
  -- Só ASCII: letras "parecidas" de outros alfabetos (ex.: о cirílico) permitiriam
  -- fazer-se passar por outro piloto.
  nome_publico text not null check (nome_publico ~ '^[A-Za-z0-9_.-]{3,24}$'),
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

-- Nome público único sem distinguir maiúsculas ("Bruno" não se faz passar por "bruno").
create unique index profiles_nome_publico_ci on public.profiles (lower(nome_publico));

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
-- Nota: quem se registou num país que depois fechou mantém a morada (não se apaga), mas
-- não pode mudá-la para outro país fechado.

-- Morada mudada por quem não é o servidor deixa de estar validada.
create function public.reset_address_validation() returns trigger
language plpgsql set search_path = '' as $$
begin
  if current_user <> 'service_role'
     and (new.rua, new.numero, new.complemento, new.codigo_postal, new.localidade, new.regiao, new.pais)
         is distinct from
         (old.rua, old.numero, old.complemento, old.codigo_postal, old.localidade, old.regiao, old.pais) then
    new.validada_em := null;
    new.fonte := 'manual';
  end if;
  return new;
end $$;

create trigger addresses_reset_validation
  before update on public.addresses
  for each row execute function public.reset_address_validation();

-- A morada é obrigatória: no fim da transação, cada perfil novo tem de ter morada.
-- (O registo faz-se com public.registar, que grava os dois juntos.)
create function public.check_profile_has_address() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if exists (select 1 from public.profiles p where p.id = new.id)
     and not exists (select 1 from public.addresses a where a.user_id = new.id) then
    raise exception 'morada_obrigatoria' using errcode = 'check_violation';
  end if;
  return null;
end $$;

create constraint trigger profiles_need_address
  after insert on public.profiles
  deferrable initially deferred
  for each row execute function public.check_profile_has_address();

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
  -- Ao apagar a conta do dono, o servidor passa a equipa a outro membro antes; se não
  -- houver, a equipa é apagada (nunca bloqueia o direito ao apagamento).
  owner_id uuid not null references public.profiles (id) on delete cascade,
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

-- Quem volta à equipa recomeça a contar daí (não mostra o que fez enquanto esteve fora).
create function public.team_rejoin() returns trigger
language plpgsql set search_path = '' as $$
begin
  if old.left_at is not null and new.left_at is null then
    new.joined_at := now();
  end if;
  return new;
end $$;

create trigger team_members_rejoin
  before update of left_at on public.team_members
  for each row execute function public.team_rejoin();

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

-- Colegas de equipa ATUAIS desde antes de `at` (os dois já eram membros nesse momento):
-- a equipa vê o que se fez enquanto equipa, não o histórico de antes de entrar.
create function public.is_teammate_at(other uuid, at timestamptz) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1
    from public.team_members m1
    join public.team_members m2 using (team_id)
    where m1.user_id = (select auth.uid())
      and m2.user_id = other
      and m1.left_at is null
      and m2.left_at is null
      and m1.joined_at <= at
      and m2.joined_at <= at
  )
$$;

-- Para a RLS ser rápida: calculados UMA vez por pedido (InitPlan), não por linha.
-- Ids dos colegas atuais, e desde quando cada um é colega (o mais tardio dos dois).
create function public.teammate_ids() returns uuid[]
language sql stable security definer set search_path = '' as $$
  select coalesce(array_agg(distinct m2.user_id), '{}')
  from public.team_members m1
  join public.team_members m2 using (team_id)
  where m1.user_id = (select auth.uid()) and m2.user_id <> m1.user_id
    and m1.left_at is null and m2.left_at is null
$$;

create function public.teammates_since() returns jsonb
language sql stable security definer set search_path = '' as $$
  select coalesce(jsonb_object_agg(user_id, since), '{}')
  from (
    select m2.user_id, min(greatest(m1.joined_at, m2.joined_at)) as since
    from public.team_members m1
    join public.team_members m2 using (team_id)
    where m1.user_id = (select auth.uid()) and m2.user_id <> m1.user_id
      and m1.left_at is null and m2.left_at is null
    group by m2.user_id
  ) t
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
  -- Só o ficheiro desta volta: laps/<este piloto>/<esta sessão>/<n>.zst.
  ficheiro_storage text check (
    ficheiro_storage ~ '^laps/[0-9a-f-]{36}/[0-9a-f-]{36}/[0-9]{1,3}\.zst$'
    and ficheiro_storage = 'laps/' || user_id::text || '/' || session_id::text || '/' || numero::text || '.zst'
  ),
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

create index on public.laps (user_id);
create index on public.sessions (user_id, created_at desc);
create index on public.corner_metrics (user_id);
create index on public.radio_messages (session_id);
create index on public.radio_messages (user_id);
create index on public.teams (owner_id);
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
-- E o mesmo para o que as migrações seguintes criarem (nada nasce aberto).
alter default privileges in schema public revoke all on tables from anon, authenticated;
alter default privileges in schema public revoke all on sequences from anon, authenticated;
alter default privileges in schema public revoke execute on functions from public, anon, authenticated;
-- O "executável por todos" das funções é uma regra global (não por esquema).
alter default privileges revoke execute on functions from public;
grant execute on function public.is_teammate(uuid), public.is_teammate_at(uuid, timestamptz),
  public.is_team_member(uuid), public.teammate_ids(), public.teammates_since() to authenticated;

-- Países e zonas: leitura pública (o site mostra onde estamos disponíveis).
grant select on public.zones, public.countries to anon, authenticated;
create policy "zonas: todos leem" on public.zones for select using (true);
create policy "paises: todos leem" on public.countries for select using (true);

-- Perfil: o próprio lê, cria e muda os seus dados (não o plano nem o id).
grant select on public.profiles to authenticated;
grant insert (id, nome, apelido, data_nascimento, nome_publico, lingua) on public.profiles to authenticated;
-- A data de nascimento não se muda depois do registo (idade mínima).
grant update (nome, apelido, nome_publico, lingua) on public.profiles to authenticated;
create policy "perfil: o próprio lê" on public.profiles for select using (id = (select auth.uid()));
create policy "perfil: o próprio cria" on public.profiles for insert
  with check (id = (select auth.uid()) and plano = 'gratis');
create policy "perfil: o próprio muda" on public.profiles for update
  using (id = (select auth.uid())) with check (id = (select auth.uid()));

-- Morada: só o próprio (e o servidor). Nunca pública.
grant select on public.addresses to authenticated;
-- validada_em e fonte só o servidor escreve (depois de validar com Photon/ViaCEP).
grant insert (user_id, rua, numero, complemento, codigo_postal, localidade, regiao, pais) on public.addresses to authenticated;
grant update (rua, numero, complemento, codigo_postal, localidade, regiao, pais) on public.addresses to authenticated;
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
grant select, delete on public.sessions, public.laps, public.corner_metrics to authenticated;
grant insert (jogo, ano_regras, pista, carro, tipo_sessao, condicoes) on public.sessions to authenticated;
grant update (pista, carro, tipo_sessao, condicoes) on public.sessions to authenticated;
grant insert (session_id, numero, tempo_ms, s1_ms, s2_ms, s3_ms, valida, ficheiro_storage) on public.laps to authenticated;
grant update (tempo_ms, s1_ms, s2_ms, s3_ms, valida, ficheiro_storage) on public.laps to authenticated;
grant insert (lap_id, curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms) on public.corner_metrics to authenticated;
create policy "sessoes: ler" on public.sessions for select
  using (
    user_id = (select auth.uid())
    or (
      user_id = any (coalesce((select public.teammate_ids()), '{}'::uuid[]))
      and created_at >= ((select public.teammates_since()) ->> user_id::text)::timestamptz
    )
  );
create policy "sessoes: o próprio escreve" on public.sessions for insert
  with check (user_id = (select auth.uid()));
create policy "sessoes: o próprio muda" on public.sessions for update
  using (user_id = (select auth.uid())) with check (user_id = (select auth.uid()));
create policy "sessoes: o próprio apaga" on public.sessions for delete
  using (user_id = (select auth.uid()));

create policy "voltas: ler" on public.laps for select
  using (
    user_id = (select auth.uid())
    or (
      user_id = any (coalesce((select public.teammate_ids()), '{}'::uuid[]))
      and exists (select 1 from public.sessions s where s.id = session_id)  -- RLS das sessões
    )
  );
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
  using (
    user_id = (select auth.uid())
    or (
      user_id = any (coalesce((select public.teammate_ids()), '{}'::uuid[]))
      and exists (select 1 from public.laps l where l.id = lap_id)  -- RLS das voltas
    )
  );
create policy "curvas: o próprio escreve" on public.corner_metrics for insert
  with check (
    user_id = (select auth.uid())
    and exists (select 1 from public.laps l where l.id = lap_id and l.user_id = (select auth.uid()))
  );
create policy "curvas: o próprio apaga" on public.corner_metrics for delete
  using (user_id = (select auth.uid()));

-- Rádio: só o próprio (nem a equipa).
grant select, delete on public.radio_messages to authenticated;
grant insert (session_id, origem, especialista, texto, volta, curva, distancia_m) on public.radio_messages to authenticated;
create policy "radio: o próprio lê" on public.radio_messages for select using (user_id = (select auth.uid()));
create policy "radio: o próprio escreve" on public.radio_messages for insert
  with check (
    user_id = (select auth.uid())
    and exists (select 1 from public.sessions s where s.id = session_id and s.user_id = (select auth.uid()))
  );
create policy "radio: o próprio apaga" on public.radio_messages for delete using (user_id = (select auth.uid()));

-- Pedidos de línguas: o próprio vê, pede e retira o seu.
grant select, delete on public.language_requests to authenticated;
grant insert (lingua, pais, comentario) on public.language_requests to authenticated;
create policy "linguas: o próprio" on public.language_requests for all
  using (user_id = (select auth.uid())) with check (user_id = (select auth.uid()));

-- country_waitlist e crash_reports: sem políticas e sem privilégios = só o servidor.

-- ---------------------------------------------------------------------------------------
-- Registo: perfil + morada na mesma transação (a morada é obrigatória). Corre com os
-- privilégios de quem chama (RLS e colunas permitidas aplicam-se).
-- ⚠️ Idade mínima por decidir (RGPD art. 8.º: 13 anos em Portugal, até 16 noutros países).
-- ---------------------------------------------------------------------------------------
create function public.registar(perfil jsonb, morada jsonb) returns void
language plpgsql security invoker set search_path = '' as $$
begin
  insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico, lingua)
  values (
    (select auth.uid()),
    perfil ->> 'nome',
    perfil ->> 'apelido',
    (perfil ->> 'data_nascimento')::date,
    perfil ->> 'nome_publico',
    coalesce(perfil ->> 'lingua', 'pt-PT')
  );
  insert into public.addresses (user_id, rua, numero, complemento, codigo_postal, localidade, regiao, pais)
  values (
    (select auth.uid()),
    morada ->> 'rua',
    morada ->> 'numero',
    morada ->> 'complemento',
    morada ->> 'codigo_postal',
    morada ->> 'localidade',
    morada ->> 'regiao',
    upper(morada ->> 'pais')
  );
end $$;
revoke execute on function public.registar(jsonb, jsonb) from public, anon;
grant execute on function public.registar(jsonb, jsonb) to authenticated;
