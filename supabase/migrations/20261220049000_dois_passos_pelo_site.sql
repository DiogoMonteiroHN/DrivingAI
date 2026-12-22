-- Segundo passo (2FA) do Super Admin só pelo site (22/12).
--
-- O limite de 10 tentativas por hora por conta (tentar_2fa) é do site. A API do Auth aceita
-- tentativas diretas e só as limita por IP; o gancho que as limitava por conta não existe nos
-- planos Free e Pro. Em vez de limitar essas tentativas, deixam de servir:
--
-- 1. is_super_admin exige, além do aal2, que a sessão esteja em sessoes_2fa. Só o servidor do site
--    a lá põe (marcar_2fa, service role), depois de um código aceite dentro do limite do site.
-- 2. Um código aceite fora do site (desafio verificado que o site não registou) fecha o segundo
--    passo no site durante 1 hora: quem descobrisse um código válido assim não o consegue usar.
-- 3. A app de autenticação do Super Admin fica fixa (super_admins.fator): uma sessão que troque a
--    app não fica marcada.
--
-- ⚠️ Se o Super Admin perder a app de autenticação: depois de inscrever a nova, quem tem acesso ao
-- painel do Supabase corre  update public.super_admins set fator = null where user_id = '<id>';
-- e a seguinte entrada pelo site fixa a nova.
--
-- Funções mudadas (reposição: a definição anterior está no ficheiro indicado):
--   is_super_admin() → 20261220000700
--   tentar_2fa()     → 20261220001100

create table public.sessoes_2fa (
  session_id uuid primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  em timestamptz not null default now()
);
create index sessoes_2fa_user on public.sessoes_2fa (user_id);
create table public.desafios_2fa (
  desafio uuid primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  em timestamptz not null default now()
);
create index desafios_2fa_user on public.desafios_2fa (user_id);
alter table public.sessoes_2fa enable row level security;
alter table public.desafios_2fa enable row level security;
revoke all on public.sessoes_2fa, public.desafios_2fa from public, anon, authenticated;

alter table public.super_admins add column fator uuid;

-- O que já existe foi feito pelo site: a app atual fica fixa, as sessões abertas com ela continuam
-- a valer e os desafios recentes não contam como feitos por fora.
update public.super_admins s set fator = (
  select (array_agg(f.id))[1] from auth.mfa_factors f
  where f.user_id = s.user_id and f.status::text = 'verified' having count(*) = 1);
insert into public.sessoes_2fa (session_id, user_id)
  select x.id, x.user_id from auth.sessions x join public.super_admins s on s.user_id = x.user_id
  where x.aal::text = 'aal2' and x.factor_id = s.fator;
insert into public.desafios_2fa (desafio, user_id)
  select c.id, f.user_id from auth.mfa_challenges c
  join auth.mfa_factors f on f.id = c.factor_id
  join public.profiles p on p.id = f.user_id
  where c.verified_at > now() - interval '1 day';

create or replace function public.is_super_admin() returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.super_admins a where a.user_id = (select auth.uid()))
     and coalesce((select auth.jwt()) ->> 'aal', '') = 'aal2'
     and exists (select 1 from public.sessoes_2fa s
                 where s.session_id = (select public.sessao_do_jwt()) and s.user_id = (select auth.uid()))
$$;

create or replace function public.tentar_2fa() returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := auth.uid();
begin
  if u is null then
    raise exception 'sem_conta' using errcode = '42501';
  end if;
  if exists (
    select 1 from auth.mfa_challenges c join auth.mfa_factors f on f.id = c.factor_id
    where f.user_id = u and c.verified_at > now() - interval '1 hour'
      and not exists (select 1 from public.desafios_2fa d where d.desafio = c.id)
  ) then
    raise warning '2fa: código aceite fora do site; segundo passo fechado durante 1 hora';
    return false;
  end if;
  return public.subir_limite('2fa:' || u::text, interval '1 hour', 10);
end $$;

-- O site verificou o código (dentro do limite): regista o desafio e marca a sessão. false = não
-- marcada (desafio que não existe, não é dele, é antigo ou já foi usado; sessão sem aal2; ou outra
-- app de autenticação que não a do Super Admin).
create function public.marcar_2fa(p_user uuid, p_session uuid, p_desafio uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  f uuid;
  admin public.super_admins;
begin
  select c.factor_id into f
  from auth.mfa_challenges c join auth.mfa_factors x on x.id = c.factor_id
  where c.id = p_desafio and x.user_id = p_user and x.status::text = 'verified'
    and c.verified_at > now() - interval '2 minutes';
  if not found then return false; end if;
  insert into public.desafios_2fa (desafio, user_id) values (p_desafio, p_user) on conflict do nothing;
  if not found then return false; end if;
  if not exists (select 1 from auth.sessions s
                 where s.id = p_session and s.user_id = p_user and s.aal::text = 'aal2') then
    return false;
  end if;
  select * into admin from public.super_admins a where a.user_id = p_user for update;
  if found and admin.fator is null then
    update public.super_admins set fator = f where user_id = p_user;
  elsif found and admin.fator <> f then
    raise warning '2fa: o Super Admin usou outra app de autenticação; sessão não marcada';
    return false;
  end if;
  insert into public.sessoes_2fa (session_id, user_id) values (p_session, p_user) on conflict do nothing;
  -- Limpeza: sessões que já não existem e desafios antigos.
  delete from public.sessoes_2fa t where t.user_id = p_user
    and not exists (select 1 from auth.sessions s where s.id = t.session_id);
  delete from public.desafios_2fa d where d.user_id = p_user and d.em < now() - interval '1 day';
  return true;
end $$;
revoke execute on function public.marcar_2fa(uuid, uuid, uuid) from public, anon, authenticated;
grant execute on function public.marcar_2fa(uuid, uuid, uuid) to service_role;
