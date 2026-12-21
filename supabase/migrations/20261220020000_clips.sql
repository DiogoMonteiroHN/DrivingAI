-- Passo 1.14 (parte 3): clips dos melhores momentos na cloud do piloto (PLANO §4.27).
--
-- - Tabela `clips`: um clip por linha, do próprio. Só o próprio vê, marca como favorito e
--   apaga (partilhar fica para depois).
-- - Espaço por plano, verificado aqui no servidor:
--   * Grátis: 1 GB; clips até 10 MB (o mesmo máximo de todos os planos e do bucket).
--   * Pro (e a beta, como o resto das funções pagas: tem_plano_pago): 40 GB.
--   * Equipa: 100 GB no total para a equipa + 10 GB por cada lugar além dos 3 incluídos
--     (5 lugares = 120 GB), e cada piloto da equipa até 40 GB. Contam o dono com o plano
--     Equipa ativo e os membros com lugar pago (a mesma regra de tem_lugar_pago_equipa).
-- - **O espaço usado conta os ficheiros que existem de facto** em `clips/<piloto>/` (o
--   tamanho que o Storage guardou; sem tamanho, 10 MB) mais 10 MB por cada reserva ainda
--   sem ficheiro. Assim, apagar ou perder a linha nunca liberta espaço sem apagar o ficheiro.
-- - Quando enche, **recusa-se** o clip novo em todos os planos. Nunca se apaga nada
--   sozinho (no Grátis é a regra do PLANO; nos pagos o PLANO pede apagar o mais antigo
--   não favorito com aviso — fica para depois, decisão registada no ESTADO).
-- - Envio em dois passos:
--   1. `reservar_clip` verifica a quota e cria a linha `reservado` com o caminho
--      `<piloto>/<clip>.mp4` (a app guarda o id para repetir sem reservar outra vez).
--   2. A app envia o ficheiro para esse caminho (a política do Storage só aceita um caminho
--      reservado há menos de 1 h, sem ficheiro ainda) e chama `confirmar_clip`, que lê o
--      tamanho real e marca como enviado. Uma reserva com ficheiro que não chegou a ser
--      confirmada é confirmada na reserva seguinte (para aparecer no site).
--   Reservas sem ficheiro com mais de 24 h são esquecidas na reserva seguinte do piloto.
-- - Apagar: primeiro o ficheiro no Storage (política do próprio), depois a linha
--   (`apagar_clip` recusa enquanto o ficheiro existir).
--   O fluxo de apagar a conta (RGPD) tem de apagar `clips/<uid>/`; as linhas vão com o perfil.

-- O bucket passa a aceitar só até 10 MB por ficheiro (era 25 MB): é o máximo de um clip.
update storage.buckets set file_size_limit = 10 * 1024 * 1024 where id = 'clips';

create table public.clips (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references public.profiles (id) on delete cascade,
  momento text not null check (momento in ('volta-recorde', 'melhor-curva', 'desafio-semanal')),
  -- Para mostrar: o declarado pela app e, depois de confirmado, o do ficheiro (até 10 MB).
  -- A quota não usa isto: usa os ficheiros (ver clips_usado).
  tamanho_bytes bigint not null check (tamanho_bytes between 1 and 10 * 1024 * 1024),
  duracao_ms int not null check (duracao_ms between 1 and 30000),
  -- Quando foi gravado (relógio do PC, só para mostrar).
  gravado_em timestamptz not null,
  estado text not null default 'reservado' check (estado in ('reservado', 'enviado')),
  favorito boolean not null default false,
  created_at timestamptz not null default now(),
  enviado_em timestamptz
);
create index clips_user on public.clips (user_id, gravado_em desc);
alter table public.clips enable row level security;

-- O próprio lê os seus; escreve só por funções (reservar, confirmar, favorito, apagar).
create policy "clips: o próprio lê" on public.clips for select to authenticated
  using (user_id = (select auth.uid()));
revoke all on public.clips from anon, authenticated;
grant select on public.clips to authenticated;

-- Caminho no Storage de um clip (só UUIDs; nunca texto do utilizador).
create function public.clip_caminho(c public.clips) returns text
language sql immutable set search_path = '' as $$
  select c.user_id::text || '/' || c.id::text || '.mp4'
$$;
grant execute on function public.clip_caminho(public.clips) to authenticated;

-- Espaço usado por um piloto: os ficheiros que tem no bucket (o tamanho real; sem tamanho
-- conta 10 MB) + 10 MB por reserva ainda sem ficheiro.
create function public.clips_usado(p_user uuid) returns bigint
language sql stable security definer set search_path = '' as $$
  select
    coalesce((
      select sum(coalesce((o.metadata ->> 'size')::bigint, 10 * 1024 * 1024))
      from storage.objects o
      where o.bucket_id = 'clips' and o.name like p_user::text || '/%'
    ), 0)
    + 10 * 1024 * 1024 * (
      select count(*) from public.clips c
      where c.user_id = p_user and c.estado = 'reservado'
        and not exists (select 1 from storage.objects o
                        where o.bucket_id = 'clips' and o.name = public.clip_caminho(c))
    )
$$;
revoke execute on function public.clips_usado(uuid) from public, anon, authenticated;

-- A equipa cujo espaço o piloto usa (dono com o plano Equipa ativo, ou lugar pago).
create function public.clips_equipa(p_user uuid) returns uuid
language sql stable security definer set search_path = '' as $$
  select t.id
  from public.teams t
  join public.subscriptions s on s.user_id = t.owner_id
    and s.plano = 'equipa' and s.estado in ('ativa', 'teste')
  where t.owner_id = p_user
     or exists (
       select 1 from (
         select m.user_id from public.team_members m
         where m.team_id = t.id and m.left_at is null
         order by m.joined_at, m.user_id
         limit t.lugares
       ) pagos where pagos.user_id = p_user)
  order by (t.owner_id = p_user) desc, t.created_at
  limit 1
$$;
revoke execute on function public.clips_equipa(uuid) from public, anon, authenticated;

-- Pilotos que partilham o espaço de uma equipa (dono + lugares pagos).
create function public.clips_pilotos_equipa(p_team uuid) returns setof uuid
language sql stable security definer set search_path = '' as $$
  select t.owner_id from public.teams t where t.id = p_team
  union
  select pagos.user_id from public.teams t
  cross join lateral (
    select m.user_id from public.team_members m
    where m.team_id = t.id and m.left_at is null
    order by m.joined_at, m.user_id
    limit t.lugares
  ) pagos
  where t.id = p_team
$$;
revoke execute on function public.clips_pilotos_equipa(uuid) from public, anon, authenticated;

-- O espaço do piloto: plano, limite do próprio, usado pelo próprio e, na Equipa, o limite e
-- o usado da equipa (só o total: nunca os clips dos colegas).
create function public.clips_espaco_de(p_user uuid)
returns table (plano text, limite_bytes bigint, usado_bytes bigint,
               equipa_limite_bytes bigint, equipa_usado_bytes bigint)
language plpgsql stable security definer set search_path = '' as $$
declare
  gb constant bigint := 1024 * 1024 * 1024;
  v_team uuid := public.clips_equipa(p_user);
  v_lugares int;
begin
  usado_bytes := public.clips_usado(p_user);
  if v_team is not null then
    select t.lugares into v_lugares from public.teams t where t.id = v_team;
    plano := 'equipa';
    limite_bytes := 40 * gb;
    equipa_limite_bytes := 100 * gb + 10 * gb * greatest(v_lugares - 3, 0);
    select coalesce(sum(public.clips_usado(p)), 0) into equipa_usado_bytes
      from public.clips_pilotos_equipa(v_team) p;
  elsif public.tem_plano_pago(p_user) then
    plano := 'pro';
    limite_bytes := 40 * gb;
  else
    plano := 'gratis';
    limite_bytes := 1 * gb;
  end if;
  return next;
end $$;
revoke execute on function public.clips_espaco_de(uuid) from public, anon, authenticated;

create function public.meu_espaco_clips()
returns table (plano text, limite_bytes bigint, usado_bytes bigint,
               equipa_limite_bytes bigint, equipa_usado_bytes bigint)
language sql stable security definer set search_path = '' as $$
  select * from public.clips_espaco_de(auth.uid()) where auth.uid() is not null
$$;
revoke execute on function public.meu_espaco_clips() from public, anon;
grant execute on function public.meu_espaco_clips() to authenticated;

-- Marca como enviado um clip cujo ficheiro já está no Storage (tamanho para mostrar).
create function public.clip_marcar_enviado(p_id uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  c public.clips;
  v_tamanho bigint;
begin
  select * into c from public.clips where clips.id = p_id;
  if not found then
    return false;
  end if;
  select coalesce((o.metadata ->> 'size')::bigint, 10 * 1024 * 1024) into v_tamanho
  from storage.objects o where o.bucket_id = 'clips' and o.name = public.clip_caminho(c);
  if not found then
    return false;
  end if;
  update public.clips set
    estado = 'enviado',
    enviado_em = coalesce(enviado_em, now()),
    tamanho_bytes = least(greatest(v_tamanho, 1), 10 * 1024 * 1024)
  where clips.id = c.id;
  return true;
end $$;
revoke execute on function public.clip_marcar_enviado(uuid) from public, anon, authenticated;

-- Reserva o lugar de um clip. Erros (SQLSTATE P0001, mensagem): 'cheio' (sem espaço),
-- 'grande' (mais de 10 MB), 'dados' (valores fora do esperado), 'muitos' (reservas a mais).
-- Devolve o id e o caminho no bucket `clips`.
create function public.reservar_clip(p_momento text, p_tamanho bigint, p_duracao_ms int,
                                     p_gravado_em timestamptz)
returns table (id uuid, caminho text)
language plpgsql security definer set search_path = '' as $$
declare
  eu uuid := auth.uid();
  e record;
  novo public.clips;
  v_team uuid;
  r record;
begin
  if eu is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if p_tamanho is null or p_tamanho < 1 then
    raise exception 'dados';
  end if;
  if p_tamanho > 10 * 1024 * 1024 then
    raise exception 'grande';
  end if;
  if p_momento is null or p_momento not in ('volta-recorde', 'melhor-curva', 'desafio-semanal')
     or p_duracao_ms is null or p_duracao_ms not between 1 and 30000
     or p_gravado_em is null or p_gravado_em > now() + interval '1 day'
     or p_gravado_em < now() - interval '1 year' then
    raise exception 'dados';
  end if;
  -- Um de cada vez por piloto e por equipa (duas reservas ao mesmo tempo não passam as
  -- duas a quota).
  v_team := public.clips_equipa(eu);
  if v_team is not null then
    perform pg_advisory_xact_lock(hashtextextended('clips:equipa:' || v_team::text, 0));
  end if;
  perform pg_advisory_xact_lock(hashtextextended('clips:' || eu::text, 0));
  -- Reservas com ficheiro mas por confirmar (a confirmação perdeu-se): ficam enviadas.
  for r in
    select c.id from public.clips c
    where c.user_id = eu and c.estado = 'reservado'
      and exists (select 1 from storage.objects o
                  where o.bucket_id = 'clips' and o.name = public.clip_caminho(c))
  loop
    perform public.clip_marcar_enviado(r.id);
  end loop;
  -- Reservas velhas sem ficheiro: esquecidas (24 h: nenhum envio dura tanto).
  delete from public.clips c
  where c.user_id = eu and c.estado = 'reservado' and c.created_at < now() - interval '24 hours'
    and not exists (select 1 from storage.objects o
                    where o.bucket_id = 'clips' and o.name = public.clip_caminho(c));
  if (select count(*) from public.clips c where c.user_id = eu and c.estado = 'reservado') >= 20 then
    raise exception 'muitos';
  end if;
  select * into e from public.clips_espaco_de(eu);
  -- O clip novo conta como 10 MB (o máximo) até ter ficheiro.
  if e.usado_bytes + 10 * 1024 * 1024 > e.limite_bytes
     or (e.equipa_limite_bytes is not null
         and e.equipa_usado_bytes + 10 * 1024 * 1024 > e.equipa_limite_bytes) then
    raise exception 'cheio';
  end if;
  insert into public.clips (user_id, momento, tamanho_bytes, duracao_ms, gravado_em)
  values (eu, p_momento, p_tamanho, p_duracao_ms, p_gravado_em)
  returning * into novo;
  id := novo.id;
  caminho := public.clip_caminho(novo);
  return next;
end $$;
revoke execute on function public.reservar_clip(text, bigint, int, timestamptz) from public, anon;
grant execute on function public.reservar_clip(text, bigint, int, timestamptz) to authenticated;

-- Depois de enviado o ficheiro: marca como enviado. Erros: 'clip' (não é do próprio ou não
-- existe), 'sem_ficheiro' (o ficheiro ainda não está no Storage). Repetir não faz mal.
create function public.confirmar_clip(p_id uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  c public.clips;
begin
  select * into c from public.clips where clips.id = p_id and user_id = auth.uid() for update;
  if not found then
    raise exception 'clip';
  end if;
  if c.estado = 'enviado' then
    return true;
  end if;
  if not public.clip_marcar_enviado(c.id) then
    raise exception 'sem_ficheiro';
  end if;
  return true;
end $$;
revoke execute on function public.confirmar_clip(uuid) from public, anon;
grant execute on function public.confirmar_clip(uuid) to authenticated;

create function public.marcar_clip_favorito(p_id uuid, p_favorito boolean) returns boolean
language sql security definer set search_path = '' as $$
  update public.clips set favorito = coalesce(p_favorito, false)
  where id = p_id and user_id = auth.uid()
  returning true
$$;
revoke execute on function public.marcar_clip_favorito(uuid, boolean) from public, anon;
grant execute on function public.marcar_clip_favorito(uuid, boolean) to authenticated;

-- Apagar a linha, só do próprio e só depois de o ficheiro ter saído do Storage (erro
-- 'ficheiro': apaga primeiro o ficheiro).
create function public.apagar_clip(p_id uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  c public.clips;
begin
  select * into c from public.clips where clips.id = p_id and user_id = auth.uid() for update;
  if not found then
    return null;
  end if;
  if exists (select 1 from storage.objects o
             where o.bucket_id = 'clips' and o.name = public.clip_caminho(c)) then
    raise exception 'ficheiro';
  end if;
  delete from public.clips where clips.id = c.id;
  return true;
end $$;
revoke execute on function public.apagar_clip(uuid) from public, anon;
grant execute on function public.apagar_clip(uuid) to authenticated;

-- Storage: o próprio envia só para um caminho reservado por ele há menos de 1 h e ainda sem
-- ficheiro (a quota já passou em reservar_clip; nada se reescreve por cima).
create policy "clips: o próprio envia o reservado" on storage.objects for insert to authenticated
  with check (
    bucket_id = 'clips'
    and (storage.foldername(name))[1] = (select auth.uid())::text
    and name ~ '^[0-9a-f-]{36}/[0-9a-f-]{36}\.mp4$'
    and exists (
      select 1 from public.clips c
      where c.user_id = (select auth.uid())
        and c.estado = 'reservado'
        and c.created_at > now() - interval '1 hour'
        and public.clip_caminho(c) = name
    )
  );
