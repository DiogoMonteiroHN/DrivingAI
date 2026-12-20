-- Ligar a app do PC à conta (passo 2.2, parte 1; PLANO §4.35): como numa TV.
-- 1. A app pede uma ligação: o servidor guarda o hash de um código secreto da app
--    (device_code, nunca em claro) e um código curto para o piloto (user_code).
-- 2. O piloto, com sessão iniciada no site, escreve o código curto: fica confirmado.
-- 3. A app, que vai perguntando, recebe uma sessão dessa conta UMA vez.
-- A app nunca vê a palavra-passe; a ligação vale 10 minutos e serve uma só vez.

create table public.app_links (
  id bigint generated always as identity primary key,
  device_hash text not null unique check (device_hash ~ '^[0-9a-f]{64}$'),
  -- Sem letras que se confundem (I, O, 0, 1).
  user_code text not null unique check (user_code ~ '^[A-HJ-NP-Z2-9]{8}$'),
  user_id uuid references public.profiles (id) on delete cascade,
  confirmado_em timestamptz,
  entregue_em timestamptz,
  ultimo_pedido timestamptz,
  expira_em timestamptz not null default now() + interval '10 minutes',
  criado_em timestamptz not null default now()
);
create index on public.app_links (expira_em);
alter table public.app_links enable row level security;
revoke all on public.app_links from public, anon, authenticated;

-- Tentativas de confirmar por piloto (contra adivinhar códigos): 10 por hora.
create table public.app_link_tentativas (
  user_id uuid not null references public.profiles (id) on delete cascade,
  janela timestamptz not null,
  n int not null default 0,
  primary key (user_id, janela)
);
alter table public.app_link_tentativas enable row level security;
revoke all on public.app_link_tentativas from public, anon, authenticated;

-- 1. Nova ligação (só o servidor). Limpa as expiradas; recusa se houver ligações pendentes
-- demais (inundação). Devolve false se o código curto já existir (o servidor tenta outro).
create function public.criar_ligacao(p_device_hash text, p_user_code text) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  delete from public.app_links where expira_em < now() - interval '1 day';
  if (select count(*) from public.app_links where expira_em > now() and entregue_em is null) >= 5000 then
    raise exception 'ligacoes_demais' using errcode = 'LR429';
  end if;
  insert into public.app_links (device_hash, user_code) values (p_device_hash, p_user_code)
    on conflict do nothing;
  return found;
end $$;
revoke execute on function public.criar_ligacao(text, text) from public, anon, authenticated;
grant execute on function public.criar_ligacao(text, text) to service_role;

-- 2. O piloto confirma o código no site. Precisa de conta registada (perfil) e não pode
-- ser uma sessão anónima. Devolve 'ok', 'invalido' ou 'limite'.
create function public.confirmar_ligacao(p_codigo text) returns text
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := auth.uid();
  codigo text := upper(regexp_replace(coalesce(p_codigo, ''), '[\s-]', '', 'g'));
  n int;
begin
  if u is null or coalesce((auth.jwt() ->> 'is_anonymous')::boolean, false)
     or not exists (select 1 from public.profiles p where p.id = u) then
    raise exception 'sem_conta' using errcode = '42501';
  end if;
  insert into public.app_link_tentativas as t (user_id, janela, n)
    values (u, date_trunc('hour', now()), 1)
    on conflict (user_id, janela) do update set n = t.n + 1 returning t.n into n;
  if n > 10 then
    return 'limite';
  end if;
  if codigo !~ '^[A-HJ-NP-Z2-9]{8}$' then
    return 'invalido';
  end if;
  update public.app_links set user_id = u, confirmado_em = now()
    where user_code = codigo and user_id is null and expira_em > now();
  return case when found then 'ok' else 'invalido' end;
end $$;
revoke execute on function public.confirmar_ligacao(text) from public, anon;
grant execute on function public.confirmar_ligacao(text) to authenticated;

-- 3. A app pergunta (só o servidor). Estados: 'pendente', 'devagar' (pergunta antes de
-- 4 s), 'expirado' (ou desconhecido) e 'ligado' (devolve o piloto UMA vez).
create function public.levantar_ligacao(p_device_hash text, out estado text, out piloto uuid)
language plpgsql security definer set search_path = '' as $$
declare
  l public.app_links%rowtype;
begin
  select * into l from public.app_links where device_hash = p_device_hash for update;
  if not found or l.expira_em <= now() or l.entregue_em is not null then
    estado := 'expirado';
    return;
  end if;
  if l.ultimo_pedido is not null and l.ultimo_pedido > now() - interval '4 seconds' then
    estado := 'devagar';
    return;
  end if;
  if l.user_id is null then
    update public.app_links set ultimo_pedido = now() where id = l.id;
    estado := 'pendente';
    return;
  end if;
  update public.app_links set entregue_em = now(), ultimo_pedido = now() where id = l.id;
  estado := 'ligado';
  piloto := l.user_id;
end $$;
revoke execute on function public.levantar_ligacao(text) from public, anon, authenticated;
grant execute on function public.levantar_ligacao(text) to service_role;
