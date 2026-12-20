-- Preferências do piloto (PLANO §4.15, passo 3.7): como e quando o engenheiro fala, para
-- seguirem o piloto de PC para PC. O texto é o que a app escreve (linhas `chave=valor`,
-- DriverPrefs::to_text); a app volta a validar tudo ao ler. Só o próprio lê e escreve.
create table public.driver_prefs (
  user_id uuid primary key default auth.uid() references public.profiles (id) on delete cascade,
  texto text not null check (length(texto) <= 4096 and texto ~ '^[a-z0-9_=,\n-]*$'),
  atualizado_em timestamptz not null default now()
);

alter table public.driver_prefs enable row level security;
grant select, delete on public.driver_prefs to authenticated;
grant insert (texto) on public.driver_prefs to authenticated;
grant update (texto, atualizado_em) on public.driver_prefs to authenticated;

create policy "preferências: o próprio lê" on public.driver_prefs for select to authenticated
  using (user_id = (select auth.uid()));
create policy "preferências: o próprio cria" on public.driver_prefs for insert to authenticated
  with check (user_id = (select auth.uid()));
create policy "preferências: o próprio muda" on public.driver_prefs for update to authenticated
  using (user_id = (select auth.uid())) with check (user_id = (select auth.uid()));
create policy "preferências: o próprio apaga" on public.driver_prefs for delete to authenticated
  using (user_id = (select auth.uid()));

-- A data de atualização é sempre a do servidor (nunca a que vem do pedido).
create function public.driver_prefs_agora() returns trigger
language plpgsql set search_path = '' as $$
begin
  new.atualizado_em := now();
  return new;
end $$;
create trigger driver_prefs_agora before insert or update on public.driver_prefs
  for each row execute function public.driver_prefs_agora();

-- Ler as do próprio (a app só faz pedidos POST). Corre com as permissões de quem chama.
create function public.minhas_preferencias() returns text
language sql stable security invoker set search_path = '' as $$
  select p.texto from public.driver_prefs p where p.user_id = (select auth.uid())
$$;
revoke execute on function public.minhas_preferencias() from public, anon;
grant execute on function public.minhas_preferencias() to authenticated;
