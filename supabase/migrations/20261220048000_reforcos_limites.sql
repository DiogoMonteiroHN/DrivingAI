-- Reforços de limites e de "entrada recente" (22/12).
--
-- 1. Entrada recente (exportar os dados, apagar a conta): só conta a sessão de quem entrou no
--    site. A sessão de um PC ligado (app_dispositivos) nasce sem o piloto voltar a provar que é
--    ele, por isso não serve; uma sessão já terminada também não. 'password' deixa de contar: o
--    produto não tem palavras-passe. Uma sessão dessas também não confirma a ligação de outro PC.
-- 2. Escritas diretas pela API com teto por piloto e por dia (sessões, voltas, rádio), e
--    telemetria no Storage com teto por piloto. Muito acima do uso normal (uma volta tem
--    dezenas de KB; 24 h seguidas de voltas de 90 s são 960).
-- 3. Link de entrada: o contador por e-mail sobe só depois de o Auth aceitar o pedido (CAPTCHA
--    incluído), exista a conta ou não. Antes só se lê. Os contadores por IP e por par continuam a subir antes.
-- 4. Relatórios de erro: teto de bytes por IP, e uma parte do total reservada a quem tem sessão.
--
-- Funções mudadas (reposição: a definição anterior está no ficheiro indicado):
--   entrada_recente(int)    → 20261220025000 (passa a security definer)
--   piloto_pode_ligar()     → 20261220001000
--   limite_link(text,text,text) → 20261220003000 (permissões da 20261220024300)
--   guardar_relatorio(...)  → 20261220000900

-- ---------------------------------------------------------------------------------------
-- 1. Sessões
create function public.sessao_de_entrada(p_user uuid, p_session uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from auth.sessions s where s.id = p_session and s.user_id = p_user)
     and not exists (select 1 from public.app_dispositivos d where d.session_id = p_session)
$$;
revoke execute on function public.sessao_de_entrada(uuid, uuid) from public, anon, authenticated;
grant execute on function public.sessao_de_entrada(uuid, uuid) to service_role;

-- O id da sessão do JWT (null se faltar ou não for um uuid).
create function public.sessao_do_jwt() returns uuid
language sql stable set search_path = '' as $$
  select case when auth.jwt() ->> 'session_id' ~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
              then (auth.jwt() ->> 'session_id')::uuid end
$$;
revoke execute on function public.sessao_do_jwt() from public, anon, authenticated;

create or replace function public.entrada_recente(p_segundos int) returns boolean
language sql stable security definer set search_path = '' as $$
  select coalesce((
    select max((x ->> 'timestamp')::numeric)
    from jsonb_array_elements(case when jsonb_typeof(auth.jwt() -> 'amr') = 'array' then auth.jwt() -> 'amr' else '[]'::jsonb end) x
    where x ->> 'method' in ('otp', 'magiclink', 'oauth', 'email/signup', 'sso/saml', 'invite', 'recovery')
      and jsonb_typeof(x -> 'timestamp') = 'number'
  ) between extract(epoch from now()) - p_segundos and extract(epoch from now()) + 60, false)
  and public.sessao_de_entrada(auth.uid(), public.sessao_do_jwt())
$$;

create or replace function public.piloto_pode_ligar() returns uuid
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := auth.uid();
begin
  if u is null or coalesce((auth.jwt() ->> 'is_anonymous')::boolean, false)
     or not exists (select 1 from public.profiles p where p.id = u)
     -- Só uma sessão viva do site: a de um PC (mesmo já desligado, cujo token ainda dura até
     -- 1 h) não liga outro PC.
     or not public.sessao_de_entrada(u, public.sessao_do_jwt()) then
    raise exception 'sem_conta' using errcode = '42501';
  end if;
  if coalesce(auth.jwt() ->> 'aal', 'aal1') <> 'aal2'
     and exists (select 1 from auth.mfa_factors f where f.user_id = u and f.status = 'verified') then
    raise exception 'precisa_2fa' using errcode = '42501';
  end if;
  if not public.subir_limite('confirmar:' || u::text, interval '1 hour', 10) then
    return null;
  end if;
  return u;
end $$;

-- ---------------------------------------------------------------------------------------
-- 2. Tetos de escrita. Só para pedidos com sessão (o servidor não tem auth.uid()). O código
-- PT429 chega à app como HTTP 429: guarda tudo na fila do PC e tenta mais tarde.
create function public.limite_diario() returns trigger
language plpgsql security definer set search_path = '' as $$
declare u uuid := auth.uid();
begin
  if u is not null and not public.subir_limite(tg_argv[0] || ':' || u::text, interval '1 day', tg_argv[1]::int) then
    raise exception 'limite diário' using errcode = 'PT429';
  end if;
  return new;
end $$;
revoke execute on function public.limite_diario() from public, anon, authenticated, service_role;
create trigger sessions_limite_diario before insert on public.sessions
  for each row execute function public.limite_diario('sessoes', '200');
create trigger laps_limite_diario before insert on public.laps
  for each row execute function public.limite_diario('voltas', '3000');
create trigger radio_limite_diario before insert on public.radio_messages
  for each row execute function public.limite_diario('radio', '20000');

-- Pode enviar mais telemetria? Até 3000 ficheiros e 500 MB em 24 h, e 10 GB ao todo. Passar o
-- teto levanta um erro em vez de false: um false é uma recusa definitiva para a app;
-- com 'limite_envio' (ou um erro 5xx) ela guarda a volta no PC e tenta mais tarde.
create function public.pode_enviar_volta() returns boolean
language plpgsql stable security definer set search_path = '' as $$
declare
  u text := auth.uid()::text;
  n bigint;
  dia numeric;
  total numeric;
begin
  if u is null then return false; end if;
  select count(*) filter (where x.created_at > now() - interval '1 day'),
         coalesce(sum(x.b) filter (where x.created_at > now() - interval '1 day'), 0),
         coalesce(sum(x.b), 0)
    into n, dia, total
  from (select o.created_at,
               case when o.metadata ->> 'size' ~ '^[0-9]{1,15}$' then (o.metadata ->> 'size')::numeric else 0 end as b
        from storage.objects o
        -- '0' é o carácter a seguir a '/': só a pasta do piloto, pelo índice (bucket_id, name).
        where o.bucket_id = 'laps' and o.name collate "C" >= u || '/' and o.name collate "C" < u || '0') x;
  if n >= 3000 or dia >= 500.0 * 1024 * 1024 or total >= 10.0 * 1024 * 1024 * 1024 then
    raise exception 'limite_envio' using errcode = 'PT429';
  end if;
  return true;
end $$;
revoke execute on function public.pode_enviar_volta() from public, anon;
grant execute on function public.pode_enviar_volta() to authenticated;

drop policy "laps: o próprio envia" on storage.objects;
create policy "laps: o próprio envia" on storage.objects for insert to authenticated
  with check (
    bucket_id = 'laps'
    and (storage.foldername(name))[1] = (select auth.uid())::text
    and name ~ '^[0-9a-f-]{36}/[0-9a-f-]{36}/(0|[1-9][0-9]{0,2})\.zst$'
    and exists (
      select 1 from public.sessions s
      where s.id::text = (storage.foldername(name))[2] and s.user_id = (select auth.uid())
    )
    -- Só o envio direto (o que a app usa): um link de envio assinado, o S3 ou uma cópia passavam
    -- ao lado do teto, porque este confere-se quando o ficheiro entra.
    and storage.operation() in ('storage.object.upload', 'object.upload')
    and public.pode_enviar_volta()
  );
-- 8 MB: o máximo que a app escreve e que o site e a volta-aberta leem (era 20 MB).
update storage.buckets set file_size_limit = 8 * 1024 * 1024 where id = 'laps';

-- ---------------------------------------------------------------------------------------
-- 3. Link de entrada
create or replace function public.limite_link(p_ip_hash text, p_par_hash text, p_email_hash text) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  if p_ip_hash is null or p_ip_hash !~ '^[0-9a-f]{64}$'
     or p_par_hash is null or p_par_hash !~ '^[0-9a-f]{64}$'
     or p_email_hash is null or p_email_hash !~ '^[0-9a-f]{64}$' then
    raise exception 'pedido inválido' using errcode = '22023';
  end if;
  -- Um "if" por contador: em SQL a ordem de avaliação de "or"/"and" não é garantida.
  if not public.subir_limite('link-ip-h:' || p_ip_hash, interval '1 hour', 10) then
    return false;
  end if;
  if not public.subir_limite('link-ip-d:' || p_ip_hash, interval '1 day', 30) then
    return false;
  end if;
  if not public.subir_limite('link-par-h:' || p_par_hash, interval '1 hour', 5) then
    return false;
  end if;
  if not public.subir_limite('link-par-d:' || p_par_hash, interval '1 day', 10) then
    return false;
  end if;
  -- O e-mail só se lê: quem o sobe é limite_link_enviado, depois de o Auth aceitar.
  return not exists (
    select 1 from public.limites_pedidos l
    where l.chave = 'link-email-h:' || p_email_hash and l.n >= 10
      and l.janela = to_timestamp(floor(extract(epoch from now()) / 3600) * 3600));
end $$;

-- O Auth aceitou o pedido e enviou o link: conta para o e-mail (máximo de 10 por hora).
create function public.limite_link_enviado(p_email_hash text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if p_email_hash is null or p_email_hash !~ '^[0-9a-f]{64}$' then
    raise exception 'pedido inválido' using errcode = '22023';
  end if;
  perform public.subir_limite('link-email-h:' || p_email_hash, interval '1 hour', 10);
end $$;
revoke execute on function public.limite_link_enviado(text) from public, anon, authenticated;
grant execute on function public.limite_link_enviado(text) to service_role;

-- ---------------------------------------------------------------------------------------
-- 4. Relatórios de erro: 3 MB por IP por dia; sem sessão, no máximo 35 dos 50 MB do dia.
create or replace function public.guardar_relatorio(
  p_device text, p_limite_pc text, p_ip text, p_user uuid, p_versao text, p_relatorio jsonb
) returns void
language plpgsql security definer set search_path = '' as $$
declare
  dia timestamptz := date_trunc('day', now());
  hora timestamptz := date_trunc('hour', now());
  tamanho int := pg_column_size(p_relatorio);
begin
  if p_limite_pc !~ '^[0-9a-f]{32}$' or p_ip !~ '^[0-9a-f]{64}$' then
    raise exception 'chave de limite inválida' using errcode = '22023';
  end if;
  perform public.subir_contador('pc:' || p_limite_pc, dia, 1, 10);
  perform public.subir_contador('ip:' || p_ip, dia, 1, 30);
  perform public.subir_contador('ip-bytes:' || p_ip, dia, tamanho, 3 * 1024 * 1024);
  perform public.subir_contador('global', hora, 1, 2000);
  if p_user is null then
    perform public.subir_contador('bytes-sem-sessao', dia, tamanho, 35 * 1024 * 1024);
  end if;
  perform public.subir_contador('bytes', dia, tamanho, 50 * 1024 * 1024);
  insert into public.crash_reports (device_id, user_id, versao, relatorio) values (
    p_device,
    -- Conta sem perfil (ainda) não falha o relatório: fica anónimo.
    (select p.id from public.profiles p where p.id = p_user),
    p_versao, p_relatorio
  );
end $$;
