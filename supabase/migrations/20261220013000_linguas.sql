-- Registo de línguas (PLANO §4.32, passo 6.7): a lista das línguas passa a estar numa tabela,
-- em vez de escrita à mão nas regras de `profiles.lingua`, `voz_config.lingua` e
-- `language_requests`. O Super Admin (com 2FA) junta uma língua nova (começa "em-preparacao")
-- e muda o estado (em-preparacao → beta → ativa).
--
-- - Uma língua em preparação não aparece no site e não se aceita no registo nem ao mudar a
--   língua do perfil; já pode ter voz configurada (para a preparar).
-- - Os dados existentes não mudam: as 4 línguas de hoje entram como ativas, e os perfis, as
--   vozes e os pedidos que já existem continuam válidos (testes em supabase/tests/500_linguas.sql).
-- - Mudar o estado nunca mexe nos perfis: quem já tem uma língua que volta a "em-preparacao"
--   fica com ela; só não se pode escolher de novo.
-- - O site tem a lista técnica em web/src/i18n/linguas.ts (caminho, fuso, dicionário); o teste
--   web/src/lib/linguas.test.ts confirma que é igual às linhas que esta migração cria.

create table public.linguas (
  codigo text primary key check (codigo ~ '^[a-z]{2}-[A-Z]{2}$'),
  caminho text not null unique check (caminho ~ '^[a-z]{2}$'),
  nome text not null check (length(btrim(nome)) between 1 and 60 and nome !~ '[[:cntrl:]]'),
  estado text not null default 'em-preparacao' check (estado in ('em-preparacao', 'beta', 'ativa')),
  atualizado_por uuid references public.profiles (id) on delete set null,
  atualizado_em timestamptz not null default now()
);

insert into public.linguas (codigo, caminho, nome, estado) values
  ('pt-PT', 'pt', 'Português (Portugal)', 'ativa'),
  ('pt-BR', 'br', 'Português (Brasil)', 'ativa'),
  ('es-ES', 'es', 'Español', 'ativa'),
  ('en-GB', 'en', 'English', 'ativa');

alter table public.linguas enable row level security;
revoke all on public.linguas from anon, authenticated;
-- Só estas colunas (quem mudou e quando não se mostram a ninguém pela API).
grant select (codigo, caminho, nome, estado) on public.linguas to anon, authenticated;
-- Toda a gente vê as línguas em beta ou ativas (o site mostra-as sem sessão); as em preparação
-- só o Super Admin.
create policy "linguas: as disponíveis" on public.linguas for select to anon
  using (estado <> 'em-preparacao');
create policy "linguas: as disponíveis, ou todas ao Super Admin" on public.linguas for select to authenticated
  using (estado <> 'em-preparacao' or (select public.is_super_admin()));

-- Pode-se escolher esta língua (registo, perfil)? Só em beta ou ativa.
create function public.lingua_disponivel(p_codigo text) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.linguas l where l.codigo = p_codigo and l.estado in ('beta', 'ativa'))
$$;
revoke execute on function public.lingua_disponivel(text) from public, anon, authenticated;
grant execute on function public.lingua_disponivel(text) to service_role;

-- profiles.lingua: em vez da lista escrita à mão, uma língua do registo. A chave estrangeira
-- valida as linhas que já existem (todas pt-PT, pt-BR, es-ES ou en-GB) e impede apagar uma
-- língua em uso; o trigger impede escolher uma em preparação. Só se verifica quando a língua
-- muda: mudar o nome ou outro campo de um perfil nunca falha por causa da língua.
create function public.verificar_lingua_perfil() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  -- Sem língua: deixa o "not null" da coluna dar o erro de sempre.
  if new.lingua is not null and (tg_op = 'INSERT' or new.lingua is distinct from old.lingua)
     and not public.lingua_disponivel(new.lingua) then
    raise exception 'lingua_indisponivel' using errcode = 'check_violation';
  end if;
  return new;
end $$;
revoke execute on function public.verificar_lingua_perfil() from public, anon, authenticated;
create trigger profiles_lingua before insert or update of lingua on public.profiles
  for each row execute function public.verificar_lingua_perfil();
alter table public.profiles
  add constraint profiles_lingua_fkey foreign key (lingua) references public.linguas (codigo)
  on update restrict on delete restrict;
alter table public.profiles drop constraint profiles_lingua_check;

-- voz_config.lingua: uma língua do registo, em qualquer estado (a voz prepara-se antes).
alter table public.voz_config
  add constraint voz_config_lingua_fkey foreign key (lingua) references public.linguas (codigo)
  on update restrict on delete restrict;
alter table public.voz_config drop constraint voz_config_lingua_check;

-- Pedidos de línguas: não se pede uma que já está em beta ou ativa. Só nos pedidos novos (ou
-- quando a língua ou o país mudam), como a regra antiga (`not valid`): pedidos antigos de uma
-- língua que entretanto abriu ficam.
create function public.verificar_pedido_lingua() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if (tg_op = 'INSERT' or new.lingua is distinct from old.lingua or new.pais is distinct from old.pais)
     and public.lingua_disponivel(new.lingua || '-' || new.pais) then
    raise exception 'lingua_existe' using errcode = 'check_violation';
  end if;
  return new;
end $$;
revoke execute on function public.verificar_pedido_lingua() from public, anon, authenticated;
create trigger language_requests_nova before insert or update of lingua, pais on public.language_requests
  for each row execute function public.verificar_pedido_lingua();
alter table public.language_requests drop constraint language_requests_nova;

-- Super Admin (2FA): juntar uma língua (sempre em preparação) e mudar o estado.
create function public.criar_lingua(p_codigo text, p_caminho text, p_nome text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  insert into public.linguas (codigo, caminho, nome, estado, atualizado_por)
  values (p_codigo, p_caminho, btrim(p_nome), 'em-preparacao', (select auth.uid()));
end $$;

create function public.definir_estado_lingua(p_codigo text, p_estado text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  update public.linguas
     set estado = p_estado, atualizado_por = (select auth.uid()), atualizado_em = now()
   where codigo = p_codigo;
  if not found then
    raise exception 'língua desconhecida' using errcode = 'no_data_found';
  end if;
end $$;
revoke execute on function public.criar_lingua(text, text, text) from public, anon;
revoke execute on function public.definir_estado_lingua(text, text) from public, anon;
grant execute on function public.criar_lingua(text, text, text) to authenticated;
grant execute on function public.definir_estado_lingua(text, text) to authenticated;

-- Para a função `voz` do servidor: também as línguas em beta ou ativas (a voz só fala nessas).
create or replace function public.config_voz_servidor() returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object(
    'chave', (select s.decrypted_secret from vault.decrypted_secrets s where s.name = 'elevenlabs_api_key'),
    'modelo', (select m.modelo from public.voz_modelo m),
    'vozes', coalesce((select jsonb_object_agg(c.lingua, c.voz_id) from public.voz_config c), '{}'::jsonb),
    'linguas', coalesce((select jsonb_agg(l.codigo order by l.codigo) from public.linguas l
                          where l.estado in ('beta', 'ativa')), '[]'::jsonb)
  )
$$;
revoke execute on function public.config_voz_servidor() from public, anon, authenticated;
grant execute on function public.config_voz_servidor() to service_role;
