-- Passo 1.14 (parte 3): clips dos melhores momentos na cloud do piloto (PLANO §4.27).
--
-- Desenho (decidido depois de três revisões de segurança; ver ESTADO):
-- - **Ninguém envia diretamente para o bucket `clips`.** Não há política de insert nem de
--   update para `authenticated` no bucket: um link de envio assinado, uma cópia ou um
--   movimento feitos pelo piloto são recusados. O envio passa pela função `clips` (Edge
--   Function, service role), que verifica a quota com as funções `*_servidor` abaixo
--   (só o service_role as executa) e só então cria um link de envio curto para um caminho
--   reservado. Na confirmação, a função verifica o tamanho (≤ 10 MB) e o tipo
--   (video/mp4) do ficheiro e apaga-o se não cumprir.
-- - O piloto vê e apaga os seus ficheiros (políticas do bucket já existentes) e lê, marca
--   como favorito e apaga as suas linhas.
-- - Espaço por plano:
--   * Grátis: 1 GB; clips até 10 MB (o mesmo máximo de todos os planos e do bucket).
--   * Pro (e a beta, como o resto das funções pagas: tem_plano_pago): 40 GB.
--   * Equipa: 100 GB por equipa + 10 GB por cada lugar além dos 3 incluídos (5 lugares =
--     120 GB), e cada piloto até 40 GB. Contam o dono com o plano Equipa ativo e os membros
--     com lugar pago (a regra de tem_lugar_pago_equipa). Quem tem lugar em mais de uma
--     equipa conta em todas e só envia se houver espaço em todas (decisão do Claude, a
--     mais conservadora; o Diogo pode mudar).
-- - **O espaço usado conta os ficheiros que existem** em `clips/<piloto>/` (o tamanho que o
--   Storage guardou; sem tamanho, 10 MB) mais 10 MB por cada linha sem ficheiro com menos de
--   3 h, seja qual for o estado. Os links de envio só se dão nos primeiros 50 min da
--   reserva e valem 2 h (⚠️ validade do Supabase, a confirmar no projeto): durante as 3 h
--   um link pode receber um ficheiro, por isso a linha **nunca desaparece antes** — apagar
--   ou esquecer uma linha recente marca-a `apagado` (escondida, mas a contar). Apagar um
--   ficheiro nunca liberta mais do que esse ficheiro.
-- - Quando enche, **recusa-se** o clip novo em todos os planos. Nunca se apaga nada
--   sozinho (no Grátis é a regra do PLANO; nos pagos o PLANO pede apagar o mais antigo
--   não favorito com aviso — fica para depois, decisão registada no ESTADO).
-- - Limites por piloto: 20 reservas sem ficheiro ao mesmo tempo e 300 reservas por dia.
-- - O fluxo de apagar a conta (RGPD) tem de apagar `clips/<uid>/` (ainda não existe; ESTADO).

-- O bucket passa a aceitar só até 10 MB por ficheiro (era 25 MB): é o máximo de um clip.
update storage.buckets set file_size_limit = 10 * 1024 * 1024 where id = 'clips';

create table public.clips (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references public.profiles (id) on delete cascade,
  momento text not null check (momento in ('volta-recorde', 'melhor-curva', 'desafio-semanal')),
  -- Para mostrar: o declarado pela app e, depois de confirmado, o do ficheiro. A quota não
  -- usa isto: usa os ficheiros (clips_usado).
  tamanho_bytes bigint not null check (tamanho_bytes between 1 and 10 * 1024 * 1024),
  duracao_ms int not null check (duracao_ms between 1 and 30000),
  -- Quando foi gravado (relógio do PC, só para mostrar).
  gravado_em timestamptz not null,
  -- 'apagado': o piloto apagou (ou o ficheiro era inválido) há menos de 3 h; fica escondida
  -- e a contar até o link de envio já não poder ser usado, depois sai.
  estado text not null default 'reservado' check (estado in ('reservado', 'enviado', 'apagado')),
  favorito boolean not null default false,
  created_at timestamptz not null default now(),
  enviado_em timestamptz
);
create index clips_user on public.clips (user_id, gravado_em desc);
alter table public.clips enable row level security;

-- O próprio lê os seus; escreve só por funções.
create policy "clips: o próprio lê" on public.clips for select to authenticated
  using (user_id = (select auth.uid()));
revoke all on public.clips from anon, authenticated;
grant select on public.clips to authenticated;

-- Caminho no Storage de um clip (só UUIDs; nunca texto do utilizador).
create function public.clip_caminho(c public.clips) returns text
language sql immutable set search_path = '' as $$
  select c.user_id::text || '/' || c.id::text || '.mp4'
$$;
grant execute on function public.clip_caminho(public.clips) to authenticated, service_role;

-- Reservas sem ficheiro contam durante este tempo (links só na 1.ª hora, válidos 2 h).
create function public.clips_janela_reserva() returns interval
language sql immutable set search_path = '' as $$ select interval '3 hours' $$;
revoke execute on function public.clips_janela_reserva() from public, anon, authenticated;

-- Tamanho de um ficheiro para a quota: o que o Storage guardou se for um número inteiro;
-- senão 10 MB (o máximo do bucket). Nunca falha.
create function public.clip_tamanho(m jsonb) returns bigint
language sql immutable set search_path = '' as $$
  select case when (m ->> 'size') ~ '^[0-9]{1,12}$' then (m ->> 'size')::bigint
              else 10 * 1024 * 1024 end
$$;
revoke execute on function public.clip_tamanho(jsonb) from public, anon, authenticated;

-- Espaço usado por um piloto: os ficheiros que tem no bucket + 10 MB por linha recente sem
-- ficheiro (qualquer estado: um link de envio ainda a pode usar). A procura dos ficheiros
-- é por `like '<uid>/%'` com o texto fixo (SQL dinâmico): usa o índice de prefixos do
-- Storage e não depende da regra de ordenação da base de dados (um intervalo de nomes
-- dependia: em en_US a '/' é ignorada).
create function public.clips_usado(p_user uuid) returns bigint
language plpgsql stable security definer set search_path = '' as $$
declare
  v_ficheiros bigint;
  v_reservas bigint;
begin
  execute format(
    'select coalesce(sum(public.clip_tamanho(o.metadata)), 0) from storage.objects o '
    'where o.bucket_id = %L and o.name like %L', 'clips', p_user::text || '/%')
    into v_ficheiros;
  select 10 * 1024 * 1024 * count(*) into v_reservas from public.clips c
  where c.user_id = p_user
    and c.created_at > now() - public.clips_janela_reserva()
    and not exists (select 1 from storage.objects o
                    where o.bucket_id = 'clips' and o.name = public.clip_caminho(c));
  return v_ficheiros + v_reservas;
end $$;
revoke execute on function public.clips_usado(uuid) from public, anon, authenticated;

-- As equipas cujo espaço o piloto usa (dono com o plano Equipa ativo, ou lugar pago).
create function public.clips_equipas(p_user uuid) returns setof uuid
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
$$;
revoke execute on function public.clips_equipas(uuid) from public, anon, authenticated;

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

-- Limite e usado de uma equipa.
create function public.clips_equipa_espaco(p_team uuid, out limite bigint, out usado bigint)
language sql stable security definer set search_path = '' as $$
  select
    (100 + 10 * greatest(t.lugares - 3, 0))::bigint * 1024 * 1024 * 1024,
    (select coalesce(sum(public.clips_usado(p)), 0) from public.clips_pilotos_equipa(p_team) p)::bigint
  from public.teams t where t.id = p_team
$$;
revoke execute on function public.clips_equipa_espaco(uuid) from public, anon, authenticated;

-- O espaço do piloto: plano, limite do próprio, usado pelo próprio e, na Equipa, o espaço
-- da equipa mais apertada (só totais: nunca os clips dos colegas).
create function public.clips_espaco_de(p_user uuid)
returns table (plano text, limite_bytes bigint, usado_bytes bigint,
               equipa_limite_bytes bigint, equipa_usado_bytes bigint)
language plpgsql stable security definer set search_path = '' as $$
declare
  gb constant bigint := 1024 * 1024 * 1024;
  t uuid;
  e record;
begin
  usado_bytes := public.clips_usado(p_user);
  for t in select public.clips_equipas(p_user) loop
    select * into e from public.clips_equipa_espaco(t);
    if equipa_limite_bytes is null
       or e.limite - e.usado < equipa_limite_bytes - equipa_usado_bytes then
      equipa_limite_bytes := e.limite;
      equipa_usado_bytes := e.usado;
    end if;
  end loop;
  if equipa_limite_bytes is not null then
    plano := 'equipa';
    limite_bytes := 40 * gb;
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

-- O ficheiro cumpre as regras de um clip: tamanho conhecido até 10 MB e tipo exatamente
-- video/mp4 (sem parâmetros).
create function public.clip_ficheiro_ok(m jsonb) returns boolean
language sql immutable set search_path = '' as $$
  select coalesce(
    (m ->> 'size') ~ '^[0-9]{1,9}$'
      and (m ->> 'size')::bigint between 1 and 10 * 1024 * 1024
      and m ->> 'mimetype' = 'video/mp4',
    false)
$$;
revoke execute on function public.clip_ficheiro_ok(jsonb) from public, anon, authenticated;

-- Reserva o lugar de um clip (pela função `clips`). Erros (SQLSTATE P0001, mensagem):
-- 'cheio', 'grande' (> 10 MB), 'dados', 'muitos' (reservas sem ficheiro a mais),
-- 'limite' (reservas a mais hoje). Devolve o id e o caminho no bucket.
create function public.reservar_clip_servidor(p_user uuid, p_momento text, p_tamanho bigint,
                                              p_duracao_ms int, p_gravado_em timestamptz)
returns table (id uuid, caminho text)
language plpgsql security definer set search_path = '' as $$
declare
  e record;
  novo public.clips;
  t uuid;
begin
  if p_user is null or not exists (select 1 from public.profiles where profiles.id = p_user) then
    raise exception 'dados';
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
  -- Um de cada vez por equipa (por ordem, sem impasses) e por piloto.
  for t in select x from public.clips_equipas(p_user) x order by x loop
    perform pg_advisory_xact_lock(hashtextextended('clips:equipa:' || t::text, 0));
  end loop;
  perform pg_advisory_xact_lock(hashtextextended('clips:' || p_user::text, 0));
  -- Linhas com ficheiro por confirmar (a confirmação perdeu-se, ou um link chegou depois
  -- de apagar): ficam enviadas — visíveis e apagáveis no site — se o ficheiro cumprir as
  -- regras da confirmação. Os outros continuam a contar e aparecem no site como
  -- ficheiros por resolver (meus_ficheiros_por_resolver).
  update public.clips c set estado = 'enviado', enviado_em = now(),
    tamanho_bytes = (o.metadata ->> 'size')::bigint
  from storage.objects o
  where c.user_id = p_user and c.estado in ('reservado', 'apagado')
    and o.bucket_id = 'clips' and o.name = public.clip_caminho(c)
    and public.clip_ficheiro_ok(o.metadata)
    and o.created_at <= c.created_at + interval '2 hours 50 minutes';
  -- Linhas velhas sem ficheiro (reservas e apagados): saem (já nenhum link as pode usar).
  delete from public.clips c
  where c.user_id = p_user and c.estado in ('reservado', 'apagado')
    and c.created_at <= now() - public.clips_janela_reserva()
    and not exists (select 1 from storage.objects o
                    where o.bucket_id = 'clips' and o.name = public.clip_caminho(c));
  if (select count(*) from public.clips c where c.user_id = p_user and c.estado = 'reservado') >= 20 then
    raise exception 'muitos';
  end if;
  if (select count(*) from public.clips c
      where c.user_id = p_user and c.created_at > now() - interval '1 day') >= 300 then
    raise exception 'limite';
  end if;
  -- O clip novo conta 10 MB (o máximo) até ter ficheiro: no próprio e em cada equipa.
  select * into e from public.clips_espaco_de(p_user);
  if e.usado_bytes + 10 * 1024 * 1024 > e.limite_bytes then
    raise exception 'cheio';
  end if;
  for t in select public.clips_equipas(p_user) loop
    if exists (select 1 from public.clips_equipa_espaco(t) q
               where q.usado + 10 * 1024 * 1024 > q.limite) then
      raise exception 'cheio';
    end if;
  end loop;
  insert into public.clips (user_id, momento, tamanho_bytes, duracao_ms, gravado_em)
  values (p_user, p_momento, p_tamanho, p_duracao_ms, p_gravado_em)
  returning * into novo;
  id := novo.id;
  caminho := public.clip_caminho(novo);
  return next;
end $$;
revoke execute on function public.reservar_clip_servidor(uuid, text, bigint, int, timestamptz)
  from public, anon, authenticated;
grant execute on function public.reservar_clip_servidor(uuid, text, bigint, int, timestamptz)
  to service_role;

-- Uma reserva do piloto que ainda pode receber um link de envio (sem ficheiro, com menos de
-- 50 min: com a validade do link, nunca passa das 3 h em que a linha conta). Devolve o
-- caminho, ou null.
create function public.clip_reservado_servidor(p_user uuid, p_id uuid) returns text
language sql stable security definer set search_path = '' as $$
  select public.clip_caminho(c) from public.clips c
  where c.id = p_id and c.user_id = p_user and c.estado = 'reservado'
    and c.created_at > now() - interval '50 minutes'
    and not exists (select 1 from storage.objects o
                    where o.bucket_id = 'clips' and o.name = public.clip_caminho(c))
$$;
revoke execute on function public.clip_reservado_servidor(uuid, uuid) from public, anon, authenticated;
grant execute on function public.clip_reservado_servidor(uuid, uuid) to service_role;

-- Confirma um clip enviado. Devolve 'ok' (também se já estava), 'clip' (não é do piloto
-- ou não existe), 'sem_ficheiro', ou 'invalido' (mais de 10 MB, sem tamanho ou não é
-- video/mp4: a função `clips` apaga o ficheiro e a linha).
create function public.confirmar_clip_servidor(p_user uuid, p_id uuid) returns text
language plpgsql security definer set search_path = '' as $$
declare
  c public.clips;
  m jsonb;
  v_tamanho bigint;
begin
  select * into c from public.clips
  where clips.id = p_id and user_id = p_user and estado <> 'apagado' for update;
  if not found then
    return 'clip';
  end if;
  select o.metadata into m
  from storage.objects o where o.bucket_id = 'clips' and o.name = public.clip_caminho(c);
  if not found then
    return case when c.estado = 'enviado' then 'ok' else 'sem_ficheiro' end;
  end if;
  -- Ficheiro que chegou tarde (depois do prazo dos links): inválido (a quota já não
  -- contava esta reserva).
  if not public.clip_ficheiro_ok(m)
     or (select o.created_at from storage.objects o
         where o.bucket_id = 'clips' and o.name = public.clip_caminho(c))
        > c.created_at + interval '2 hours 50 minutes' then
    return 'invalido';
  end if;
  v_tamanho := (m ->> 'size')::bigint;
  update public.clips set
    estado = 'enviado',
    enviado_em = coalesce(enviado_em, now()),
    tamanho_bytes = v_tamanho
  where clips.id = c.id;
  return 'ok';
end $$;
revoke execute on function public.confirmar_clip_servidor(uuid, uuid) from public, anon, authenticated;
grant execute on function public.confirmar_clip_servidor(uuid, uuid) to service_role;

-- A linha de um clip inválido, depois de a função apagar o ficheiro. Recente: fica
-- `apagado` (a contar enquanto um link a puder usar); velha: sai.
create function public.esquecer_clip_servidor(p_user uuid, p_id uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  c public.clips;
begin
  select * into c from public.clips where clips.id = p_id and user_id = p_user for update;
  if not found or exists (select 1 from storage.objects o
                          where o.bucket_id = 'clips' and o.name = public.clip_caminho(c)) then
    return null;
  end if;
  if c.created_at > now() - public.clips_janela_reserva() then
    update public.clips set estado = 'apagado' where clips.id = c.id;
  else
    delete from public.clips where clips.id = c.id;
  end if;
  return true;
end $$;
revoke execute on function public.esquecer_clip_servidor(uuid, uuid) from public, anon, authenticated;
grant execute on function public.esquecer_clip_servidor(uuid, uuid) to service_role;

create function public.marcar_clip_favorito(p_id uuid, p_favorito boolean) returns boolean
language sql security definer set search_path = '' as $$
  update public.clips set favorito = coalesce(p_favorito, false)
  where id = p_id and user_id = auth.uid() and estado = 'enviado'
  returning true
$$;
revoke execute on function public.marcar_clip_favorito(uuid, boolean) from public, anon;
grant execute on function public.marcar_clip_favorito(uuid, boolean) to authenticated;

-- O site apaga um clip: primeiro o ficheiro no Storage (política do próprio), depois a linha.
-- Erro 'ficheiro' enquanto o ficheiro existir. Serve para os clips enviados e para os
-- ficheiros por resolver (linhas por confirmar com ficheiro).
create function public.apagar_clip(p_id uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  c public.clips;
begin
  select * into c from public.clips
  where clips.id = p_id and user_id = auth.uid() and estado <> 'apagado' for update;
  if not found then
    return null;
  end if;
  if exists (select 1 from storage.objects o
             where o.bucket_id = 'clips' and o.name = public.clip_caminho(c)) then
    raise exception 'ficheiro';
  end if;
  -- Recente: fica escondida e a contar (um link de envio ainda a podia usar); velha: sai.
  if c.created_at > now() - public.clips_janela_reserva() then
    update public.clips set estado = 'apagado', favorito = false where clips.id = c.id;
  else
    delete from public.clips where clips.id = c.id;
  end if;
  return true;
end $$;
revoke execute on function public.apagar_clip(uuid) from public, anon;
grant execute on function public.apagar_clip(uuid) to authenticated;

-- Ficheiros que contam no espaço mas não são clips enviados (ficheiro de uma reserva por
-- confirmar que não cumpre as regras, ou chegado tarde): o site mostra-os para o piloto os
-- poder apagar. Só do próprio.
create function public.meus_ficheiros_por_resolver()
returns table (id uuid, user_id uuid, momento text, created_at timestamptz, tamanho_bytes bigint)
language sql stable security definer set search_path = '' as $$
  select c.id, c.user_id, c.momento, c.created_at, public.clip_tamanho(o.metadata)
  from public.clips c
  join storage.objects o on o.bucket_id = 'clips' and o.name = public.clip_caminho(c)
  where c.user_id = auth.uid() and c.estado <> 'enviado'
  order by c.created_at desc
  limit 200
$$;
revoke execute on function public.meus_ficheiros_por_resolver() from public, anon;
grant execute on function public.meus_ficheiros_por_resolver() to authenticated;
