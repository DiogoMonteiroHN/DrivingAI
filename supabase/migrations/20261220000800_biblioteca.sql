-- Passo 2.8 (parte 1): biblioteca da comunidade (PLANO §4.12).
--
-- - public_setups: setups partilhados pelo autor (públicos para ler; só o autor escreve),
--   com jogo, carro, pista, condição, temperatura da pista, tipo e o tempo feito.
-- - setup_ratings: uma avaliação (1–5) por piloto e setup; nunca ao próprio setup;
--   as avaliações individuais são privadas, a média é pública.
-- - setup_copies: "copiar" conta uma vez por piloto; só avalia quem copiou.
-- - O tempo de um setup vem sempre da volta ligada (nunca escrito pelo autor).
-- ⚠️ Por fazer: limite de setups novos por piloto; downloads de voltas partilhadas por
--    links curtos do servidor (não createSignedUrl na app).
-- - Voltas abertas para estudar: laps.partilhada (o piloto escolhe), lidas por quem tem
--   sessão; o ficheiro no Storage segue a mesma regra (a política do Storage já lê
--   pela RLS de laps).
-- - O autor aparece só pelo nome público; nunca idade, morada, e-mail ou NIF.

-- Valores de um setup: só números e sim/não, com nomes curtos (nada de texto livre numa
-- página pública), até 2 níveis.
create function public.setup_valores_ok(v jsonb) returns boolean
language sql immutable set search_path = '' as $$
  select jsonb_typeof(v) = 'object'
     and not exists (
       select 1 from jsonb_each(v) e
       where e.key !~ '^[a-z0-9_]{1,40}$'
          or not (
            jsonb_typeof(e.value) in ('number', 'boolean')
            or (jsonb_typeof(e.value) = 'object' and not exists (
                  select 1 from jsonb_each(e.value) f
                  where f.key !~ '^[a-z0-9_]{1,40}$' or jsonb_typeof(f.value) not in ('number', 'boolean')))
          )
     )
$$;

-- Usada na restrição da tabela: quem escreve precisa de a poder executar (nada nasce aberto).
grant execute on function public.setup_valores_ok(jsonb) to authenticated;

create table public.public_setups (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  jogo text not null check (jogo in ('f1-25', 'iracing')),
  carro text not null check (carro ~ '^[[:alnum:] .''()-]{1,60}$'),
  pista text not null check (pista ~ '^[[:alnum:] .''()-]{1,60}$'),
  condicao text not null check (condicao in ('seco', 'chuva-fraca', 'chuva-forte')),
  temperatura_pista smallint check (temperatura_pista between -10 and 70),
  tipo text not null check (tipo in ('qualificacao', 'corrida')),
  valores jsonb not null check (public.setup_valores_ok(valores) and pg_column_size(valores) < 8192),
  -- Vem SEMPRE da volta ligada (nunca escrito pelo autor: nada de tempos inventados).
  tempo_ms int check (tempo_ms between 1 and 3600000),
  -- Volta feita com este setup (do próprio autor); opcional.
  lap_id uuid references public.laps (id) on delete set null,
  avaliacao_media numeric(3, 2) not null default 0,
  avaliacoes int not null default 0,
  copias int not null default 0,
  criado_em timestamptz not null default now()
);
create index on public.public_setups (jogo, carro, pista, condicao);
create index on public.public_setups (user_id);

create table public.setup_ratings (
  setup_id uuid not null references public.public_setups (id) on delete cascade,
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  nota smallint not null check (nota between 1 and 5),
  criado_em timestamptz not null default now(),
  primary key (setup_id, user_id)
);

create table public.setup_copies (
  setup_id uuid not null references public.public_setups (id) on delete cascade,
  user_id uuid not null references public.profiles (id) on delete cascade,
  criado_em timestamptz not null default now(),
  primary key (setup_id, user_id)
);

alter table public.public_setups enable row level security;
alter table public.setup_ratings enable row level security;
alter table public.setup_copies enable row level security;

-- Setups: todos leem (página pública); o autor cria, muda e apaga os seus. Os
-- contadores e a média só o servidor (triggers) mexe.
grant select on public.public_setups to authenticated;
-- Sem sessão: sem a data (diria quando o autor andou).
grant select (id, user_id, jogo, carro, pista, condicao, temperatura_pista, tipo, valores, tempo_ms,
              lap_id, avaliacao_media, avaliacoes, copias) on public.public_setups to anon;
grant insert (jogo, carro, pista, condicao, temperatura_pista, tipo, valores, lap_id)
  on public.public_setups to authenticated;
grant update (condicao, temperatura_pista, tipo, valores, lap_id) on public.public_setups to authenticated;

-- O tempo vem da volta ligada, e a volta tem de ser do mesmo jogo, pista e carro.
create function public.setup_tempo_da_volta() returns trigger
language plpgsql security definer set search_path = '' as $$
declare
  t int;
begin
  new.tempo_ms := null;
  if new.lap_id is not null then
    select l.tempo_ms into t
      from public.laps l join public.sessions s on s.id = l.session_id
     where l.id = new.lap_id and l.valida
       and s.jogo = new.jogo and s.pista = new.pista and s.carro = new.carro;
    if not found then
      raise exception 'a volta não é deste jogo, pista e carro (ou não é válida)' using errcode = 'check_violation';
    end if;
    new.tempo_ms := t;
  end if;
  return new;
end $$;
create trigger public_setups_tempo before insert or update of lap_id, jogo, pista, carro on public.public_setups
  for each row execute function public.setup_tempo_da_volta();
grant delete on public.public_setups to authenticated;
create policy "setups: todos leem" on public.public_setups for select using (true);
create policy "setups: o autor cria" on public.public_setups for insert to authenticated
  with check (
    user_id = (select auth.uid())
    and (lap_id is null or exists (
      select 1 from public.laps l where l.id = lap_id and l.user_id = (select auth.uid())
    ))
  );
create policy "setups: o autor muda" on public.public_setups for update to authenticated
  using (user_id = (select auth.uid()))
  with check (
    user_id = (select auth.uid())
    and (lap_id is null or exists (
      select 1 from public.laps l where l.id = lap_id and l.user_id = (select auth.uid())
    ))
  );
create policy "setups: o autor apaga" on public.public_setups for delete to authenticated
  using (user_id = (select auth.uid()));

-- Cópias: cada um vê as suas (a regra das avaliações usa-as); escreve só copiar_setup.
grant select on public.setup_copies to authenticated;
create policy "copias: as próprias" on public.setup_copies for select to authenticated
  using (user_id = (select auth.uid()));

-- Avaliações: cada um vê, dá, muda e retira a sua; nunca ao próprio setup.
grant select, delete on public.setup_ratings to authenticated;
grant insert (setup_id, nota) on public.setup_ratings to authenticated;
grant update (nota) on public.setup_ratings to authenticated;
-- Só avalia quem o usou (copiou), e nunca o próprio.
create policy "avaliacoes: a própria" on public.setup_ratings for all to authenticated
  using (user_id = (select auth.uid()))
  with check (
    user_id = (select auth.uid())
    and not exists (
      select 1 from public.public_setups s where s.id = setup_id and s.user_id = (select auth.uid())
    )
    and exists (
      select 1 from public.setup_copies c where c.setup_id = setup_ratings.setup_id and c.user_id = (select auth.uid())
    )
  );

-- Média e contagem recalculadas a cada avaliação (o piloto não as escreve).
create function public.setup_rating_changed() returns trigger
language plpgsql security definer set search_path = '' as $$
declare
  sid uuid := coalesce(new.setup_id, old.setup_id);
begin
  -- Avaliações ao mesmo tempo: uma de cada vez por setup (senão a média perdia votos).
  perform 1 from public.public_setups where id = sid for no key update;
  update public.public_setups s
     set avaliacoes = (select count(*) from public.setup_ratings r where r.setup_id = sid),
         avaliacao_media = coalesce((select round(avg(r.nota), 2) from public.setup_ratings r where r.setup_id = sid), 0)
   where s.id = sid;
  return null;
end $$;
create trigger setup_ratings_media after insert or update or delete on public.setup_ratings
  for each row execute function public.setup_rating_changed();

-- Copiar: conta uma vez por piloto (o próprio não conta).
create function public.copiar_setup(sid uuid) returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  uid uuid := (select auth.uid());
  v jsonb;
  autor uuid;
begin
  if uid is null then
    raise exception 'sessão em falta' using errcode = 'insufficient_privilege';
  end if;
  select s.valores, s.user_id into v, autor from public.public_setups s where s.id = sid;
  if v is null then
    raise exception 'setup desconhecido' using errcode = 'no_data_found';
  end if;
  if autor <> uid then
    insert into public.setup_copies (setup_id, user_id) values (sid, uid) on conflict do nothing;
  end if;
  return v;
end $$;
revoke execute on function public.copiar_setup(uuid) from public, anon;
grant execute on function public.copiar_setup(uuid) to authenticated;

-- Cópias recontadas (também quando uma conta que copiou é apagada).
create function public.setup_copies_changed() returns trigger
language plpgsql security definer set search_path = '' as $$
declare
  sid uuid := coalesce(new.setup_id, old.setup_id);
begin
  perform 1 from public.public_setups where id = sid for no key update;
  update public.public_setups s
     set copias = (select count(*) from public.setup_copies c where c.setup_id = sid)
   where s.id = sid;
  return null;
end $$;
create trigger setup_copies_conta after insert or delete on public.setup_copies
  for each row execute function public.setup_copies_changed();

-- Nome público (nickname) só de quem publicou algo: um setup ou a licença pública.
create function public.nome_publico(uid uuid) returns text
language sql stable security definer set search_path = '' as $$
  select p.nome_publico from public.profiles p
  where p.id = uid
    and (exists (select 1 from public.public_setups s where s.user_id = uid) or public.licenca_publica(uid))
$$;
grant execute on function public.nome_publico(uuid) to anon, authenticated;

-- Voltas abertas para estudar: o piloto escolhe; quem tem sessão lê.
alter table public.laps add column partilhada boolean not null default false;
grant update (partilhada) on public.laps to authenticated;
create policy "voltas: partilhadas, quem tem sessão lê" on public.laps for select to authenticated
  using (partilhada);
-- As curvas de uma volta partilhada também (para comparar curva a curva).
create policy "curvas: de voltas partilhadas" on public.corner_metrics for select to authenticated
  using (exists (select 1 from public.laps l where l.id = lap_id and l.partilhada));
