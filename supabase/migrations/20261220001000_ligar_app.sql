-- Ligar a app do PC à conta (passo 2.2, parte 1; PLANO §4.35): como numa TV.
-- 1. A app pede uma ligação: o servidor guarda o hash de um código secreto da app
--    (device_code, nunca em claro), um código curto para o piloto (user_code) e o
--    contexto do pedido (país aproximado, versão da app) para o piloto conferir.
-- 2. O piloto, com sessão iniciada no site, vê o contexto (ver_ligacao) e confirma
--    (confirmar_ligacao). Quem tem 2FA tem de o ter usado nessa sessão.
-- 3. A app, que vai perguntando, recebe uma sessão dessa conta UMA vez (reserva → entrega,
--    para uma falha a criar a sessão não gastar a ligação). O PC fica na lista de PCs
--    ligados da conta, com "Desligar" (apaga a sessão dele).
-- Limites na base de dados (partilhados por todas as instâncias), por IP (só o hash).

create table public.app_links (
  id bigint generated always as identity primary key,
  device_hash text not null unique check (device_hash ~ '^[0-9a-f]{64}$'),
  -- Sem letras que se confundem (I, O, 0, 1).
  user_code text not null unique check (user_code ~ '^[A-HJ-NP-Z2-9]{8}$'),
  ip_hash text not null check (ip_hash ~ '^[0-9a-f]{64}$'),
  pais text check (pais ~ '^[A-Z]{2}$'),
  versao_app text check (versao_app ~ '^[0-9A-Za-z.+-]{1,40}$'),
  user_id uuid references public.profiles (id) on delete cascade,
  confirmado_em timestamptz,
  reservado_em timestamptz,
  entregue_em timestamptz,
  ultimo_pedido timestamptz,
  expira_em timestamptz not null default now() + interval '10 minutes',
  criado_em timestamptz not null default now()
);
create index on public.app_links (expira_em);
create index on public.app_links (ip_hash) where entregue_em is null;
alter table public.app_links enable row level security;
revoke all on public.app_links from public, anon, authenticated;

-- PCs ligados a cada conta (a sessão de cada um, para "Desligar").
create table public.app_dispositivos (
  id bigint generated always as identity primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  session_id uuid not null unique,
  pais text check (pais ~ '^[A-Z]{2}$'),
  versao_app text check (versao_app ~ '^[0-9A-Za-z.+-]{1,40}$'),
  ligado_em timestamptz not null default now()
);
create index on public.app_dispositivos (user_id);
alter table public.app_dispositivos enable row level security;
revoke all on public.app_dispositivos from public, anon, authenticated;
grant select on public.app_dispositivos to authenticated;
create policy "dispositivos: o próprio vê os seus" on public.app_dispositivos for select
  to authenticated using (user_id = (select auth.uid()));

-- Contadores de limites (pedidos por IP, tentativas por piloto). Janela fixa.
create table public.limites_pedidos (
  chave text not null check (length(chave) <= 120),
  janela timestamptz not null,
  n int not null default 0,
  primary key (chave, janela)
);
alter table public.limites_pedidos enable row level security;
revoke all on public.limites_pedidos from public, anon, authenticated;

-- Sobe um contador; true se ainda está dentro do máximo. Limpa janelas com mais de 1 dia.
create function public.subir_limite(p_chave text, p_janela interval, p_max int) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  inicio timestamptz := to_timestamp(floor(extract(epoch from now()) / extract(epoch from p_janela))
                                     * extract(epoch from p_janela));
  n int;
begin
  if random() < 0.01 then
    delete from public.limites_pedidos where janela < now() - interval '1 day';
  end if;
  insert into public.limites_pedidos as l (chave, janela, n) values (p_chave, inicio, 1)
    on conflict (chave, janela) do update set n = l.n + 1 returning l.n into n;
  return n <= p_max;
end $$;
revoke execute on function public.subir_limite(text, interval, int) from public, anon, authenticated, service_role;

-- 1. Nova ligação (só o servidor). Por IP: 10 pedidos por hora e no máximo 3 por usar.
-- Devolve 'ok', 'repetido' (código curto já existe: o servidor tenta outro) ou 'limite'.
create function public.criar_ligacao(
  p_device_hash text, p_user_code text, p_ip_hash text, p_pais text, p_versao text
) returns text
language plpgsql security definer set search_path = '' as $$
begin
  if p_ip_hash !~ '^[0-9a-f]{64}$' then
    raise exception 'ip inválido' using errcode = '22023';
  end if;
  -- Disjuntor global (muito alto: só para uma inundação de muitas redes).
  if (select count(*) from public.app_links where entregue_em is null and expira_em > now()) >= 50000 then
    raise warning 'ligar-app: disjuntor global ativo';
    return 'limite';
  end if;
  if not public.subir_limite('pedir:' || p_ip_hash, interval '1 hour', 10)
     or (select count(*) from public.app_links
         where ip_hash = p_ip_hash and entregue_em is null and expira_em > now()) >= 3 then
    return 'limite';
  end if;
  if random() < 0.05 then
    delete from public.app_links where expira_em < now() - interval '1 day';
  end if;
  insert into public.app_links (device_hash, user_code, ip_hash, pais, versao_app)
    values (p_device_hash, p_user_code, p_ip_hash,
            case when p_pais ~ '^[A-Z]{2}$' then p_pais end,
            case when p_versao ~ '^[0-9A-Za-z.+-]{1,40}$' then p_versao end)
    on conflict do nothing;
  return case when found then 'ok' else 'repetido' end;
end $$;
revoke execute on function public.criar_ligacao(text, text, text, text, text) from public, anon, authenticated;
grant execute on function public.criar_ligacao(text, text, text, text, text) to service_role;

-- Verificações comuns a ver/confirmar: piloto com conta, sessão não anónima, 2FA usado se
-- o tiver, e no máximo 10 tentativas por hora.
create function public.piloto_pode_ligar() returns uuid
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := auth.uid();
begin
  if u is null or coalesce((auth.jwt() ->> 'is_anonymous')::boolean, false)
     or not exists (select 1 from public.profiles p where p.id = u) then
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
revoke execute on function public.piloto_pode_ligar() from public, anon, authenticated, service_role;

-- Código como o piloto o escreveu → forma guardada (maiúsculas, sem traços nem espaços).
create function public.codigo_ligacao(p text) returns text
language sql immutable set search_path = '' as $$
  select upper(regexp_replace(coalesce(p, ''), '[\s-]', '', 'g'))
$$;
revoke execute on function public.codigo_ligacao(text) from public, anon, authenticated;

-- 2a. O piloto vê o pedido antes de confirmar: quando foi feito, de que país e que versão.
-- Devolve estado 'ok', 'invalido' ou 'limite'.
create function public.ver_ligacao(
  p_codigo text, out estado text, out pedido_ha_s int, out pais text, out versao_app text
)
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := public.piloto_pode_ligar();
  l public.app_links%rowtype;
begin
  if u is null then estado := 'limite'; return; end if;
  select * into l from public.app_links
    where user_code = public.codigo_ligacao(p_codigo) and user_id is null and expira_em > now();
  if not found then estado := 'invalido'; return; end if;
  estado := 'ok';
  pedido_ha_s := extract(epoch from now() - l.criado_em)::int;
  pais := l.pais;
  versao_app := l.versao_app;
end $$;
revoke execute on function public.ver_ligacao(text) from public, anon;
grant execute on function public.ver_ligacao(text) to authenticated;

-- 2b. O piloto confirma. Dá mais um minuto à app para vir buscar a ligação.
create function public.confirmar_ligacao(p_codigo text) returns text
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := public.piloto_pode_ligar();
begin
  if u is null then return 'limite'; end if;
  update public.app_links
    set user_id = u, confirmado_em = now(), expira_em = greatest(expira_em, now() + interval '1 minute')
    where user_code = public.codigo_ligacao(p_codigo) and user_id is null and expira_em > now();
  return case when found then 'ok' else 'invalido' end;
end $$;
revoke execute on function public.confirmar_ligacao(text) from public, anon;
grant execute on function public.confirmar_ligacao(text) to authenticated;

-- 3a. A app pergunta (só o servidor). Estados: 'pendente', 'devagar' (antes de 4 s, ou
-- outra entrega em curso), 'expirado' (ou desconhecido, ou já entregue) e 'ligado' (o
-- piloto; fica reservada 30 s para o servidor criar a sessão e chamar entregar_ligacao).
create function public.levantar_ligacao(
  p_device_hash text, p_ip_hash text, out estado text, out piloto uuid
)
language plpgsql security definer set search_path = '' as $$
declare
  l public.app_links%rowtype;
begin
  -- Por IP: no máximo 1200 perguntas por hora (uma a cada 3 s), contra inundações.
  if p_ip_hash !~ '^[0-9a-f]{64}$' or not public.subir_limite('verificar:' || p_ip_hash, interval '1 hour', 1200) then
    estado := 'devagar';
    return;
  end if;
  select * into l from public.app_links where device_hash = p_device_hash for update;
  if not found or l.expira_em <= now() or l.entregue_em is not null then
    estado := 'expirado';
    return;
  end if;
  if (l.ultimo_pedido is not null and l.ultimo_pedido > now() - interval '4 seconds')
     or (l.reservado_em is not null and l.reservado_em > now() - interval '30 seconds') then
    estado := 'devagar';
    return;
  end if;
  if l.user_id is null then
    update public.app_links set ultimo_pedido = now() where id = l.id;
    estado := 'pendente';
    return;
  end if;
  update public.app_links set reservado_em = now(), ultimo_pedido = now() where id = l.id;
  estado := 'ligado';
  piloto := l.user_id;
end $$;
revoke execute on function public.levantar_ligacao(text, text) from public, anon, authenticated;
grant execute on function public.levantar_ligacao(text, text) to service_role;

-- 3b. Sessão criada: a ligação fica gasta e o PC entra na lista da conta. Só com a reserva
-- ainda válida e a ligação por expirar; se não der, a sessão criada é apagada (nunca fica
-- uma sessão solta fora da lista de PCs).
create function public.entregar_ligacao(p_device_hash text, p_session uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  l public.app_links%rowtype;
begin
  update public.app_links set entregue_em = now()
    where device_hash = p_device_hash and user_id is not null and entregue_em is null
      and reservado_em > now() - interval '30 seconds' and expira_em > now()
    returning * into l;
  if not found then
    delete from auth.sessions where id = p_session;
    return false;
  end if;
  insert into public.app_dispositivos (user_id, session_id, pais, versao_app)
    values (l.user_id, p_session, l.pais, l.versao_app);
  return true;
end $$;
revoke execute on function public.entregar_ligacao(text, uuid) from public, anon, authenticated;
grant execute on function public.entregar_ligacao(text, uuid) to service_role;

-- Uma falha depois de criar a sessão (o servidor caiu a meio): apaga-a.
create function public.anular_sessao_ligacao(p_session uuid) returns void
language sql security definer set search_path = '' as $$
  delete from auth.sessions s
  where s.id = p_session and not exists (select 1 from public.app_dispositivos d where d.session_id = p_session)
$$;
revoke execute on function public.anular_sessao_ligacao(uuid) from public, anon, authenticated;
grant execute on function public.anular_sessao_ligacao(uuid) to service_role;

-- "Desligar" um PC: apaga a sessão dele (a app deixa de conseguir renovar; o acesso que já
-- tem dura até 1 h, o prazo do access_token) e tira-o da lista.
create function public.desligar_dispositivo(p_id bigint) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  s uuid;
begin
  delete from public.app_dispositivos where id = p_id and user_id = auth.uid()
    returning session_id into s;
  if not found then return false; end if;
  delete from auth.sessions where id = s and user_id = auth.uid();
  return true;
end $$;
revoke execute on function public.desligar_dispositivo(bigint) from public, anon;
grant execute on function public.desligar_dispositivo(bigint) to authenticated;
