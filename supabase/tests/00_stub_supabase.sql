-- SÓ PARA TESTES LOCAIS: imita o que o Supabase já tem (esquema auth, auth.uid(), papéis
-- anon/authenticated/service_role e os privilégios por defeito), para testar as
-- migrações e a RLS num Postgres normal. Nunca se aplica no Supabase.

create role anon nologin;
create role authenticated nologin;
create role service_role nologin bypassrls;
grant anon, authenticated, service_role to current_user;

create schema auth;
create table auth.users (id uuid primary key, email text);
create function auth.uid() returns uuid language sql stable as $$
  select nullif(current_setting('request.jwt.claim.sub', true), '')::uuid
$$;
grant usage on schema auth to anon, authenticated, service_role;
grant execute on function auth.uid() to anon, authenticated, service_role;

grant usage on schema public to anon, authenticated, service_role;
-- O Supabase dá tudo por defeito nas tabelas novas de public (a RLS é que protege).
alter default privileges in schema public grant all on tables to anon, authenticated, service_role;
alter default privileges in schema public grant all on sequences to anon, authenticated, service_role;
alter default privileges in schema public grant execute on functions to anon, authenticated, service_role;
