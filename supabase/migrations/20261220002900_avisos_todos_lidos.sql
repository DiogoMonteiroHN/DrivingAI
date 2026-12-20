-- Sino: "marcar todos como lidos" (pedido da sessão de design). `por_ler` conta todos os
-- avisos por ler, mas a lista só traz os 20 mais recentes: sem isto o número podia ficar preso.
create function public.marcar_todos_avisos_lidos() returns void
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  update public.avisos set lido_em = now() where user_id = u and lido_em is null;
end $$;
revoke execute on function public.marcar_todos_avisos_lidos() from public, anon;
grant execute on function public.marcar_todos_avisos_lidos() to authenticated;
