-- 4.3 Convites (PLANO §7D): cada piloto tem um código de convite próprio; quem cria conta
-- por esse link fica registado como convidado dele. Ainda sem recompensas (dependem dos
-- pagamentos): por agora só se guarda quem convidou quem e se mostra a contagem.
-- Ninguém lê estas tabelas diretamente: só pelas funções abaixo (o convidado nunca vê quem o
-- convidou nem o convidador vê quem foram os convidados, só quantos).

create table public.convites (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  codigo text not null unique check (codigo ~ '^[0-9a-f]{10}$'),
  criado_em timestamptz not null default now()
);

create table public.convidados (
  convidado uuid primary key references public.profiles (id) on delete cascade,
  convidou uuid not null references public.profiles (id) on delete cascade,
  em timestamptz not null default now(),
  check (convidado <> convidou)
);
create index convidados_convidou on public.convidados (convidou);

alter table public.convites enable row level security;
alter table public.convidados enable row level security;
revoke all on public.convites from public, anon, authenticated;
revoke all on public.convidados from public, anon, authenticated;

-- O código do próprio (cria-o na primeira vez). Precisa de perfil.
create or replace function public.meu_convite()
returns text
language plpgsql
volatile
security definer
set search_path = ''
as $$
declare
  v_uid uuid := auth.uid();
  v_codigo text;
begin
  if v_uid is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if not exists (select 1 from public.profiles where id = v_uid) then
    return null;
  end if;
  select codigo into v_codigo from public.convites where user_id = v_uid;
  if v_codigo is not null then
    return v_codigo;
  end if;
  for i in 1..5 loop
    v_codigo := substr(replace(gen_random_uuid()::text, '-', ''), 1, 10);
    begin
      insert into public.convites (user_id, codigo) values (v_uid, v_codigo);
      return v_codigo;
    exception when unique_violation then
      -- Outro pedido do mesmo piloto ganhou a corrida: devolve o dele.
      select codigo into v_codigo from public.convites where user_id = v_uid;
      if v_codigo is not null then
        return v_codigo;
      end if;
    end;
  end loop;
  raise exception 'não foi possível criar o código';
end;
$$;

-- Regista que o piloto da sessão foi convidado por este código. Só conta uma vez, só nas
-- primeiras 24 horas da conta (para ninguém se "fazer convidado" mais tarde) e nunca o próprio.
-- Devolve true se ficou registado; false em todos os outros casos (sem dizer porquê, para não
-- servir para adivinhar códigos).
create or replace function public.registar_convite(p_codigo text)
returns boolean
language plpgsql
volatile
security definer
set search_path = ''
as $$
declare
  v_uid uuid := auth.uid();
  v_convidou uuid;
begin
  if v_uid is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if p_codigo is null or p_codigo !~ '^[0-9a-f]{10}$' then
    return false;
  end if;
  if not exists (
    select 1 from public.profiles where id = v_uid and created_at > now() - interval '24 hours'
  ) then
    return false;
  end if;
  select user_id into v_convidou from public.convites where codigo = p_codigo;
  if v_convidou is null or v_convidou = v_uid then
    return false;
  end if;
  insert into public.convidados (convidado, convidou) values (v_uid, v_convidou)
  on conflict (convidado) do nothing;
  return found;
end;
$$;

-- Quantos pilotos criaram conta com o código do próprio.
create or replace function public.meus_convidados()
returns integer
language sql
stable
security definer
set search_path = ''
as $$
  select count(*)::integer from public.convidados where convidou = auth.uid();
$$;

revoke all on function public.meu_convite() from public, anon;
revoke all on function public.registar_convite(text) from public, anon;
revoke all on function public.meus_convidados() from public, anon;
grant execute on function public.meu_convite() to authenticated;
grant execute on function public.registar_convite(text) to authenticated;
grant execute on function public.meus_convidados() to authenticated;
