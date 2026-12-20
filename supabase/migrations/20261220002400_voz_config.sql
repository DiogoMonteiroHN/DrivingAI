-- Configuração da voz da ElevenLabs no Super Admin (decisão do Diogo, 20/12/2026): a chave
-- e uma voz por língua escolhem-se no painel, não em variáveis de ambiente (que ficam como
-- reserva). A voz de cada língua deve soar como a voz gravada dessa língua (criada na
-- ElevenLabs a partir de amostras da biblioteca; o painel compara as duas).
--
-- - A chave fica cifrada no Supabase Vault (nunca numa tabela, nunca volta a aparecer no
--   ecrã: o painel só diz se está configurada e quando).
-- - Só o Super Admin com 2FA (is_super_admin exige aal2) muda; só o servidor lê a chave.

create table public.voz_config (
  lingua text primary key check (lingua in ('pt-PT', 'pt-BR', 'es-ES', 'en-GB')),
  voz_id text not null check (voz_id ~ '^[A-Za-z0-9]{8,64}$'),
  nome text not null default '' check (length(nome) <= 100),
  atualizado_por uuid references public.profiles (id) on delete set null,
  atualizado_em timestamptz not null default now()
);
create table public.voz_modelo (
  id boolean primary key default true check (id),
  modelo text not null check (modelo ~ '^[a-z0-9_]{3,64}$'),
  chave_em timestamptz,
  atualizado_por uuid references public.profiles (id) on delete set null,
  atualizado_em timestamptz not null default now()
);
alter table public.voz_config enable row level security;
alter table public.voz_modelo enable row level security;
revoke all on public.voz_config, public.voz_modelo from anon, authenticated;
grant select on public.voz_config, public.voz_modelo to authenticated;
create policy "voz: o Super Admin lê" on public.voz_config for select to authenticated
  using ((select public.is_super_admin()));
create policy "modelo: o Super Admin lê" on public.voz_modelo for select to authenticated
  using ((select public.is_super_admin()));

-- Escrever: só por estas funções, e só o Super Admin com 2FA.
create function public.definir_voz_lingua(p_lingua text, p_voz text, p_nome text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  insert into public.voz_config (lingua, voz_id, nome, atualizado_por)
    values (p_lingua, p_voz, left(coalesce(p_nome, ''), 100), (select auth.uid()))
  on conflict (lingua) do update set voz_id = excluded.voz_id, nome = excluded.nome,
    atualizado_por = excluded.atualizado_por, atualizado_em = now();
end $$;

create function public.definir_modelo_voz(p_modelo text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  insert into public.voz_modelo (modelo, atualizado_por) values (p_modelo, (select auth.uid()))
  on conflict (id) do update set modelo = excluded.modelo,
    atualizado_por = excluded.atualizado_por, atualizado_em = now();
end $$;

-- A chave vai para o Vault (substitui a anterior). Nunca se devolve.
create function public.definir_chave_elevenlabs(p_chave text) returns void
language plpgsql security definer set search_path = '' as $$
declare
  existente uuid;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  if p_chave is null or p_chave !~ '^[A-Za-z0-9_-]{20,200}$' then
    raise exception 'chave inválida' using errcode = '22023';
  end if;
  select id into existente from vault.secrets where name = 'elevenlabs_api_key';
  if existente is null then
    perform vault.create_secret(p_chave, 'elevenlabs_api_key', 'Chave da ElevenLabs (voz do engenheiro)');
  else
    perform vault.update_secret(existente, p_chave);
  end if;
  insert into public.voz_modelo (modelo, chave_em, atualizado_por)
    values ('eleven_multilingual_v2', now(), (select auth.uid()))
  on conflict (id) do update set chave_em = now(), atualizado_por = excluded.atualizado_por;
end $$;

-- Para a função `voz` do servidor: a chave, o modelo e as vozes. Só o service_role.
create function public.config_voz_servidor() returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object(
    'chave', (select s.decrypted_secret from vault.decrypted_secrets s where s.name = 'elevenlabs_api_key'),
    'modelo', (select m.modelo from public.voz_modelo m),
    'vozes', coalesce((select jsonb_object_agg(c.lingua, c.voz_id) from public.voz_config c), '{}'::jsonb)
  )
$$;

revoke execute on function public.definir_voz_lingua(text, text, text) from public, anon;
revoke execute on function public.definir_modelo_voz(text) from public, anon;
revoke execute on function public.definir_chave_elevenlabs(text) from public, anon;
revoke execute on function public.config_voz_servidor() from public, anon, authenticated;
grant execute on function public.definir_voz_lingua(text, text, text) to authenticated;
grant execute on function public.definir_modelo_voz(text) to authenticated;
grant execute on function public.definir_chave_elevenlabs(text) to authenticated;
grant execute on function public.config_voz_servidor() to service_role;
