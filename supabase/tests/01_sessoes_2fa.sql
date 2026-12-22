-- Só para os testes (corre depois das migrações, antes dos outros testes): os testes criam o Super
-- Admin à mão, sem passar pelo segundo passo do site. Aqui a sessão dele (nos testes, com o id do
-- próprio piloto: ver auth.jwt() no stub) fica marcada. O 550 testa a marcação a sério.
create function public.teste_marcar_super_admin() returns trigger language plpgsql security definer set search_path = '' as $$
begin
  insert into public.sessoes_2fa (session_id, user_id) values (new.user_id, new.user_id) on conflict do nothing;
  return null;
end $$;
create trigger teste_marcar_super_admin after insert on public.super_admins
  for each row execute function public.teste_marcar_super_admin();
