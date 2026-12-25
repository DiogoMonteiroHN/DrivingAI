-- Ensaio da conversa por voz (ensaio.ts): o que falta a um Postgres local para fazer de Supabase.
-- Corre numa base de dados só do ensaio, já com as migrações. Tudo SINTÉTICO; nunca se aplica no Supabase.

-- Chama uma função pela API, como o PostgREST: com o papel de quem pede (a service role, ou um
-- piloto com sessão) e com os nomes dos argumentos a bater certo com os da função.
create function public.ensaio_rpc(p_quem text, p_aal text, p_nome text, p_args jsonb) returns jsonb
language plpgsql as $$
declare
  v_colunas text;
  v_args text;
  v_void boolean;
  r jsonb;
begin
  select string_agg(quote_ident(a.nome) || ' ' || format_type(a.tipo, null), ', ' order by a.i),
         string_agg(quote_ident(a.nome) || ' => a.' || quote_ident(a.nome), ', ' order by a.i), p.prorettype = 'void'::regtype
    into v_colunas, v_args, v_void
    from pg_proc p left join lateral unnest(p.proargnames, p.proargtypes::oid[]) with ordinality a (nome, tipo, i) on p_args ? a.nome
   where p.pronamespace = 'public'::regnamespace and p.proname = p_nome
   group by p.oid
  having count(a.nome) = (select count(*) from jsonb_object_keys(p_args)) and count(a.nome) >= p.pronargs - p.pronargdefaults;
  if not found then
    return jsonb_build_object('erro', 'PGRST202');
  end if;
  begin
    if p_quem = 'service_role' then
      set local role service_role;
    else
      perform set_config('request.jwt.claim.sub', p_quem, true);
      perform set_config('request.jwt.claims', jsonb_build_object('sub', p_quem, 'aal', p_aal, 'session_id', p_quem)::text, true);
      set local role authenticated;
    end if;
    execute format('select to_jsonb(public.%I(%s))', p_nome, v_args) || case when v_args is null then '' else
      format(' from jsonb_to_record($1) a (%s)', v_colunas) end into r using p_args;
    return jsonb_build_object('dados', case when not v_void then r end);
  exception when others then
    return jsonb_build_object('erro', sqlstate);
  end;
end $$;

-- pg_net a fingir: guarda o endereço, e é o ensaio que lá vai.
create schema net;
create table net.pedidos (id bigint generated always as identity, url text);
create function net.http_post(url text, body jsonb, timeout_milliseconds integer) returns bigint language sql as $$
  insert into net.pedidos (url) values (url) returning id $$;

-- O Super Admin (a0) e um piloto pago por cenário (01 a 11), cada um com a sua sessão de pista.
insert into auth.users (id, email)
select ('00000000-0000-4000-8000-0000000000' || x)::uuid, 'ensaio' || x || '@exemplo.pt'
  from unnest(array['a0', '01', '02', '03', '04', '05', '06', '07', '08', '09', '10', '11']) x;
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
select id, 'Nome Sintético', 'Apelido Sintético', '1990-01-01', 'ensaio_' || right(id::text, 2) from auth.users;
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua Sintética', '1', '1000-001', 'Lisboa', 'Lisboa', 'PT' from public.profiles;
insert into public.super_admins (user_id) values ('00000000-0000-4000-8000-0000000000a0');
insert into public.subscriptions (user_id, fornecedor, estado, plano) select id, 'stripe', 'ativa', 'pro' from public.profiles;
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao)
select ('00000000-0000-4000-8000-0000000001' || right(id::text, 2))::uuid, id, 'f1-25', 2026, 'pista:5', 'f1', 'corrida' from public.profiles;
select vault.create_secret('chave-sintetica-da-ia', 'anthropic_api_key');
