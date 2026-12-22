-- Segundo passo (2FA) do Super Admin só pelo site (22/12).
--
-- O limite de 10 tentativas por hora por conta (tentar_2fa) é do site. A API do Auth aceita
-- tentativas diretas e só as limita por IP; o gancho que as limitava por conta não existe nos
-- planos Free e Pro. Em vez de limitar essas tentativas, deixam de servir:
--
-- 1. is_super_admin exige, além do aal2, que a sessão esteja em sessoes_2fa. Só o servidor do site
--    a lá põe (marcar_2fa, service role), depois de um código aceite dentro do limite do site.
-- 2. Cada desafio criado no Auth fica registado em desafios_2fa (gatilho). O site diz quais são os
--    dele (registar_2fa) antes de verificar o código. Se houver um desafio feito por fora nos últimos
--    15 minutos, o segundo passo do Super Admin fica fechado no site: um código descoberto por fora
--    (que dura no máximo cerca de 90 s, e o desafio 5 min) não se consegue usar. Conta o desafio, e
--    não só o código aceite, porque há respostas do Auth que revelam um código certo sem o aceitar.
-- 3. A app de autenticação do Super Admin fica fixa (super_admins.fator): uma sessão que troque a
--    app não fica marcada. Sem app fixa, não há sessão marcada (falha fechado).
--
-- Só muda alguma coisa para o Super Admin; as outras contas continuam com o limite do site.
--
-- ⚠️ Se o Super Admin (há só um) perder a app de autenticação, no SQL do painel do Supabase:
--   delete from auth.mfa_factors where user_id = '<id>';
--   delete from public.sessoes_2fa where user_id = '<id>';
--   delete from public.super_admins where user_id = '<id>';
-- Depois repor o segredo PRIMEIRO_ADMIN_CODIGO (um novo) na função primeiro-admin, sair e entrar no
-- site e repetir /admin/primeiro; no fim, apagar o segredo.
--
-- Funções mudadas (reposição: a definição anterior está no ficheiro indicado; e
-- drop trigger registar_desafio_2fa on auth.mfa_challenges):
--   is_super_admin()                   → 20261220000700
--   tentar_2fa()                       → 20261220001100
--   criar_primeiro_super_admin(uuid)   → 20261220002500 (passa a receber também a sessão)

create table public.sessoes_2fa (
  session_id uuid primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  em timestamptz not null default now()
);
create index sessoes_2fa_user on public.sessoes_2fa (user_id);
create table public.desafios_2fa (
  desafio uuid primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  em timestamptz not null default now(),
  pelo_site boolean not null default false,
  usado boolean not null default false
);
create index desafios_2fa_user on public.desafios_2fa (user_id, em);
alter table public.sessoes_2fa enable row level security;
alter table public.desafios_2fa enable row level security;
revoke all on public.sessoes_2fa, public.desafios_2fa from public, anon, authenticated;

alter table public.super_admins add column fator uuid;

-- O que já existe foi feito pelo site: a app atual fica fixa, as sessões abertas com ela continuam
-- a valer. (Os desafios anteriores não ficam registados: não contam como feitos por fora.)
update public.super_admins s set fator = (
  select (array_agg(f.id))[1] from auth.mfa_factors f
  where f.user_id = s.user_id and f.status::text = 'verified' having count(*) = 1);
insert into public.sessoes_2fa (session_id, user_id)
  select x.id, x.user_id from auth.sessions x join public.super_admins s on s.user_id = x.user_id
  where x.aal::text = 'aal2' and x.factor_id = s.fator;

-- Todos os desafios, venham de onde vierem. Uma falha aqui nunca impede o Auth de trabalhar (e um
-- desafio por registar não chega a marcar a sessão).
create function public.registar_desafio_2fa() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  insert into public.desafios_2fa (desafio, user_id)
    select new.id, p.id from auth.mfa_factors f join public.profiles p on p.id = f.user_id
    where f.id = new.factor_id
    on conflict do nothing;
  return null;
exception when others then
  raise warning '2fa: desafio por registar (%)', sqlstate;
  return null;
end $$;
revoke execute on function public.registar_desafio_2fa() from public, anon, authenticated, service_role;
create trigger registar_desafio_2fa after insert on auth.mfa_challenges
  for each row execute function public.registar_desafio_2fa();

-- Um desafio deste Super Admin feito fora do site nos últimos 15 minutos? (false para os outros.)
create function public.desafio_2fa_por_fora(p_user uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.super_admins a where a.user_id = p_user)
     and exists (select 1 from public.desafios_2fa d
                 where d.user_id = p_user and not d.pelo_site and d.em > now() - interval '15 minutes')
$$;
revoke execute on function public.desafio_2fa_por_fora(uuid) from public, anon, authenticated, service_role;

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
  if public.desafio_2fa_por_fora(u) then
    raise warning '2fa: desafio do Super Admin feito fora do site; segundo passo fechado';
    return false;
  end if;
  return public.subir_limite('2fa:' || u::text, interval '1 hour', 10);
end $$;

-- O site acabou de criar este desafio (antes de verificar o código). false = não está registado, não é
-- dele ou não é de agora: o site não continua.
create function public.registar_2fa(p_user uuid, p_desafio uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  update public.desafios_2fa set pelo_site = true
    where desafio = p_desafio and user_id = p_user and not pelo_site and em > now() - interval '1 minute';
  return found;
end $$;
revoke execute on function public.registar_2fa(uuid, uuid) from public, anon, authenticated;
grant execute on function public.registar_2fa(uuid, uuid) to service_role;

-- O site verificou o código (dentro do limite): marca a sessão. false = não marcada: o desafio não é
-- do site, não é dele, não foi aceite agora ou já foi usado; a sessão não tem aal2; ou, no Super
-- Admin, houve um desafio por fora ou a app de autenticação não é a dele.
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
  update public.desafios_2fa set usado = true
    where desafio = p_desafio and user_id = p_user and pelo_site and not usado;
  if not found then return false; end if;
  if not exists (select 1 from auth.sessions s
                 where s.id = p_session and s.user_id = p_user and s.aal::text = 'aal2') then
    return false;
  end if;
  select * into admin from public.super_admins a where a.user_id = p_user;
  if found and (admin.fator is distinct from f or public.desafio_2fa_por_fora(p_user)) then
    raise warning '2fa: sessão do Super Admin não marcada (outra app ou desafio por fora)';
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

-- Como a de 20261220002500, e fixa a app de autenticação (a única verificada da conta; com nenhuma
-- ou várias fica por fixar, e o Super Admin não entra até se decidir no painel).
-- Só a sessão que cria fica marcada: uma marca de antes, quando a conta era normal e um desafio por
-- fora não a fechava, não passa a valer como Super Admin.
drop function public.criar_primeiro_super_admin(uuid);
create function public.criar_primeiro_super_admin(p_user uuid, p_session uuid) returns text
language plpgsql security definer set search_path = '' as $$
begin
  if p_user is null then
    return 'existe';
  end if;
  -- Dois pedidos ao mesmo tempo: um de cada vez (só o primeiro cria).
  lock table public.super_admins in exclusive mode;
  if exists (select 1 from public.super_admins) then
    return 'existe';
  end if;
  if not exists (select 1 from public.profiles where id = p_user) then
    return 'perfil';
  end if;
  delete from public.sessoes_2fa where user_id = p_user and session_id is distinct from p_session;
  insert into public.super_admins (user_id, fator) values (p_user, (
    select (array_agg(f.id))[1] from auth.mfa_factors f
    where f.user_id = p_user and f.status::text = 'verified' having count(*) = 1));
  return 'ok';
end $$;
revoke execute on function public.criar_primeiro_super_admin(uuid, uuid) from public, anon, authenticated;
grant execute on function public.criar_primeiro_super_admin(uuid, uuid) to service_role;
