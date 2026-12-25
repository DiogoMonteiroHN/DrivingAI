-- SÓ PARA TESTES LOCAIS: imita o que o Supabase já tem (esquema auth, auth.uid(), papéis
-- anon/authenticated/service_role e os privilégios por defeito), para testar as
-- migrações e a RLS num Postgres normal. Nunca se aplica no Supabase.

create role anon nologin;
create role authenticated nologin;
create role service_role nologin bypassrls;
grant anon, authenticated, service_role to current_user;

create schema auth;
create table auth.users (id uuid primary key, email text, email_confirmed_at timestamptz, created_at timestamptz default now(), last_sign_in_at timestamptz);
-- refresh_token_hmac_key: as sessões novas do Auth guardam aqui a chave do token de renovação; as outras
-- têm uma linha por token em refresh_tokens.
create table auth.sessions (id uuid primary key, user_id uuid references auth.users (id) on delete cascade, aal text, factor_id uuid, not_after timestamptz, refreshed_at timestamp, refresh_token_hmac_key text);
create table auth.refresh_tokens (id bigint generated always as identity primary key, session_id uuid references auth.sessions (id) on delete cascade, revoked boolean);
create table auth.mfa_factors (id uuid primary key default gen_random_uuid(), user_id uuid, status text);
create table auth.mfa_challenges (id uuid primary key default gen_random_uuid(), factor_id uuid references auth.mfa_factors (id) on delete cascade, verified_at timestamptz);
create function auth.uid() returns uuid language sql stable as $$
  select nullif(current_setting('request.jwt.claim.sub', true), '')::uuid
$$;
create function auth.jwt() returns jsonb language sql stable as $$
  -- Um JWT a sério tem sempre session_id: nos testes que não o dizem, é o id do próprio piloto.
  select jsonb_build_object('session_id', nullif(current_setting('request.jwt.claim.sub', true), ''))
    || coalesce(nullif(current_setting('request.jwt.claims', true), ''), '{}')::jsonb
$$;
grant usage on schema auth to anon, authenticated, service_role;
grant execute on function auth.jwt() to anon, authenticated, service_role;
grant execute on function auth.uid() to anon, authenticated, service_role;

grant usage on schema public to anon, authenticated, service_role;
-- O Supabase dá tudo por defeito nas tabelas novas de public (a RLS é que protege).
alter default privileges in schema public grant all on tables to anon, authenticated, service_role;
alter default privileges in schema public grant all on sequences to anon, authenticated, service_role;
alter default privileges in schema public grant execute on functions to anon, authenticated, service_role;

-- Storage (o essencial do que o Supabase tem).
create schema storage;
create table storage.buckets (
  id text primary key, name text not null, public boolean default false,
  file_size_limit bigint, allowed_mime_types text[]
);
create table storage.objects (
  id uuid primary key default gen_random_uuid(),
  bucket_id text references storage.buckets (id),
  name text not null,
  owner uuid default auth.uid(),
  metadata jsonb,
  created_at timestamptz default now(),
  unique (bucket_id, name)
);
alter table storage.objects enable row level security;
create function storage.foldername(name text) returns text[] language plpgsql immutable as $$
declare _parts text[];
begin
  select string_to_array(name, '/') into _parts;
  return _parts[1:array_length(_parts, 1) - 1];
end $$;
grant usage on schema storage to anon, authenticated, service_role;
grant select, insert, update, delete on storage.objects to anon, authenticated;
grant select on storage.buckets to anon, authenticated;
-- A operação do pedido (o Storage escreve-a; sem ela, nos testes, é um envio normal).
create function storage.operation() returns text language sql stable as $$
  select coalesce(nullif(current_setting('storage.operation', true), ''), 'storage.object.upload')
$$;
grant execute on function storage.foldername(text), storage.operation() to anon, authenticated;

-- Vault (o essencial: no Supabase a sério os segredos ficam cifrados). Só o dono e o
-- servidor mexem.
create schema vault;
create table vault.secrets (
  id uuid primary key default gen_random_uuid(),
  name text unique,
  secret text not null,
  updated_at timestamptz default now()
);
create function vault.create_secret(new_secret text, new_name text default null, new_description text default '')
returns uuid language sql as $$
  insert into vault.secrets (secret, name) values (new_secret, new_name) returning id
$$;
create function vault.update_secret(secret_id uuid, new_secret text default null, new_name text default null, new_description text default null)
returns void language sql as $$
  update vault.secrets set secret = coalesce(new_secret, secret), updated_at = now() where id = secret_id
$$;
create view vault.decrypted_secrets as select id, name, secret as decrypted_secret, updated_at from vault.secrets;
revoke all on schema vault from public;
