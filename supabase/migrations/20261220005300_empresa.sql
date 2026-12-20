-- Dados da empresa (passo 4.6, parte 2; PLANO §8 "Dados da empresa e legal"): o Super Admin
-- preenche o nome legal, o NIF, a morada da sede, os e-mails de contacto e de privacidade e a
-- entidade de resolução alternativa de litígios. Estes campos entram sozinhos nos Termos, na
-- Política de Privacidade e na de Cookies, nas 4 línguas; enquanto faltarem, as páginas
-- mostram marcadores visíveis ([NOME DA EMPRESA], …).
--
-- São dados que as páginas legais publicam: qualquer pessoa os lê. Só o Super Admin com 2FA
-- (is_super_admin exige aal2) os muda, por definir_empresa (valida cada campo).

create table public.empresa (
  id boolean primary key default true check (id),
  nome text not null default '' check (length(nome) <= 160),
  nif text not null default '' check (length(nif) <= 40),
  morada text not null default '' check (length(morada) <= 300),
  email text not null default '' check (email = '' or email ~ '^[^@\s]{1,64}@[^@\s.]+(\.[^@\s.]+)*\.[a-z0-9-]{2,63}$' and length(email) <= 254),
  email_privacidade text not null default '' check (email_privacidade = '' or email_privacidade ~ '^[^@\s]{1,64}@[^@\s.]+(\.[^@\s.]+)*\.[a-z0-9-]{2,63}$' and length(email_privacidade) <= 254),
  ral text not null default '' check (length(ral) <= 300),
  atualizado_por uuid references public.profiles (id) on delete set null,
  atualizado_em timestamptz not null default now()
);
alter table public.empresa enable row level security;
revoke all on public.empresa from public, anon, authenticated;
grant select (nome, nif, morada, email, email_privacidade, ral, atualizado_em) on public.empresa to anon, authenticated;
create policy "empresa: todos leem" on public.empresa for select to anon, authenticated using (true);

create function public.definir_empresa(
  p_nome text, p_nif text, p_morada text, p_email text, p_email_privacidade text, p_ral text
) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  -- Sem caracteres de controlo nem invisíveis (o texto vai para páginas públicas).
  if coalesce(p_nome, '') || coalesce(p_nif, '') || coalesce(p_morada, '') || coalesce(p_email, '')
     || coalesce(p_email_privacidade, '') || coalesce(p_ral, '') ~ '[\x00-\x1f\x7f\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]' then
    raise exception 'caracteres inválidos' using errcode = '22023';
  end if;
  insert into public.empresa (nome, nif, morada, email, email_privacidade, ral, atualizado_por)
  values (btrim(coalesce(p_nome, '')), btrim(coalesce(p_nif, '')), btrim(coalesce(p_morada, '')),
          lower(btrim(coalesce(p_email, ''))), lower(btrim(coalesce(p_email_privacidade, ''))),
          btrim(coalesce(p_ral, '')), (select auth.uid()))
  on conflict (id) do update set
    nome = excluded.nome, nif = excluded.nif, morada = excluded.morada, email = excluded.email,
    email_privacidade = excluded.email_privacidade, ral = excluded.ral,
    atualizado_por = excluded.atualizado_por, atualizado_em = now();
end $$;

revoke execute on function public.definir_empresa(text, text, text, text, text, text) from public, anon;
grant execute on function public.definir_empresa(text, text, text, text, text, text) to authenticated;
