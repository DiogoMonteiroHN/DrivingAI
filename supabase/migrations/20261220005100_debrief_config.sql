-- Configuração da IA do debrief no Super Admin (pedido do Diogo, 20/12/2026): a chave da
-- Anthropic e o modelo escolhem-se no painel, não em variáveis da Vercel (que ficam como
-- reserva), como a voz da ElevenLabs.
--
-- - A chave fica cifrada no Supabase Vault (nunca numa tabela; o painel só diz se está
--   configurada e quando). Só o Super Admin com 2FA (is_super_admin exige aal2) a muda.
-- - O debrief corre no servidor da Vercel, que só tem a chave pública do Supabase. Para ler a
--   chave usa um código do servidor: o Super Admin gera-o aqui (mostra-se uma vez) e põe-no
--   na Vercel como DEBRIEF_SERVIDOR_TOKEN. Esse código só serve para ler a chave e o modelo
--   do debrief (nada mais da base de dados). 64 caracteres aleatórios (244 bits): não se
--   adivinha. Só se guarda o SHA-256 do código (o código em claro não fica em lado nenhum).

create table public.debrief_config (
  id boolean primary key default true check (id),
  modelo text not null default 'claude-opus-5-5' check (modelo ~ '^claude-[a-z0-9-]{3,60}$'),
  chave_em timestamptz,
  token_em timestamptz,
  token_sha256 text check (token_sha256 ~ '^[0-9a-f]{64}$'),
  atualizado_por uuid references public.profiles (id) on delete set null,
  atualizado_em timestamptz not null default now()
);
alter table public.debrief_config enable row level security;
revoke all on public.debrief_config from public, anon, authenticated;
grant select (id, modelo, chave_em, token_em, atualizado_por, atualizado_em) on public.debrief_config to authenticated;
create policy "debrief_config: o Super Admin lê" on public.debrief_config for select to authenticated
  using ((select public.is_super_admin()));

-- Guarda um segredo no Vault (cria ou substitui).
create function public.guardar_segredo_debrief(p_nome text, p_valor text, p_descricao text) returns void
language plpgsql security definer set search_path = '' as $$
declare
  existente uuid;
begin
  select id into existente from vault.secrets where name = p_nome;
  if existente is null then
    perform vault.create_secret(p_valor, p_nome, p_descricao);
  else
    perform vault.update_secret(existente, p_valor);
  end if;
end $$;
revoke execute on function public.guardar_segredo_debrief(text, text, text) from public, anon, authenticated, service_role;

-- A chave da Anthropic vai para o Vault (substitui a anterior). Nunca se devolve.
create function public.definir_chave_anthropic(p_chave text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  if p_chave is null or p_chave !~ '^sk-ant-[A-Za-z0-9_-]{20,250}$' then
    raise exception 'chave inválida' using errcode = '22023';
  end if;
  perform public.guardar_segredo_debrief('anthropic_api_key', p_chave, 'Chave da Anthropic (debrief)');
  insert into public.debrief_config (chave_em, atualizado_por) values (now(), (select auth.uid()))
  on conflict (id) do update set chave_em = now(), atualizado_por = excluded.atualizado_por, atualizado_em = now();
end $$;

create function public.definir_modelo_debrief(p_modelo text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  insert into public.debrief_config (modelo, atualizado_por) values (p_modelo, (select auth.uid()))
  on conflict (id) do update set modelo = excluded.modelo, atualizado_por = excluded.atualizado_por, atualizado_em = now();
end $$;

-- Gera um código do servidor novo (o anterior deixa de valer) e devolve-o uma única vez. Só
-- fica guardado o SHA-256.
create function public.gerar_token_debrief() returns text
language plpgsql volatile security definer set search_path = '' as $$
declare
  t text := replace(gen_random_uuid()::text || gen_random_uuid()::text, '-', '');
  h text := encode(sha256(convert_to(t, 'UTF8')), 'hex');
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  insert into public.debrief_config (token_em, token_sha256, atualizado_por) values (now(), h, (select auth.uid()))
  on conflict (id) do update set token_em = now(), token_sha256 = h, atualizado_por = excluded.atualizado_por, atualizado_em = now();
  return t;
end $$;

-- Para o servidor da Vercel: a chave e o modelo, só com o código certo (senão null). Compara
-- o SHA-256 (o tempo da comparação não diz nada do código). volatile: o PostgREST só a aceita
-- por POST (o código nunca vai num endereço, nem nos registos).
create function public.config_debrief_servidor(p_token text) returns jsonb
language sql volatile security definer set search_path = '' as $$
  select jsonb_build_object(
    'chave', (select s.decrypted_secret from vault.decrypted_secrets s where s.name = 'anthropic_api_key'),
    'modelo', c.modelo
  )
  from public.debrief_config c
  where p_token is not null and p_token ~ '^[0-9a-f]{64}$' and c.token_sha256 is not null
    and c.token_sha256 = encode(sha256(convert_to(p_token, 'UTF8')), 'hex')
$$;

revoke execute on function public.definir_chave_anthropic(text) from public, anon;
revoke execute on function public.definir_modelo_debrief(text) from public, anon;
revoke execute on function public.gerar_token_debrief() from public, anon;
revoke execute on function public.config_debrief_servidor(text) from public;
grant execute on function public.definir_chave_anthropic(text) to authenticated;
grant execute on function public.definir_modelo_debrief(text) to authenticated;
grant execute on function public.gerar_token_debrief() to authenticated;
grant execute on function public.config_debrief_servidor(text) to anon, authenticated;
