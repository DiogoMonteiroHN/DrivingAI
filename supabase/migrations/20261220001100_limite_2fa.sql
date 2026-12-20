-- Limite de tentativas de verificação em dois passos no site: 10 por hora por piloto.
-- (Os limites do Auth do Supabase contam por IP, e todos os pedidos saem do servidor do
-- site: sem isto, um piloto podia gastar a quota de todos e ninguém tinha limite próprio.)
create function public.tentar_2fa() returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := auth.uid();
begin
  if u is null then
    raise exception 'sem_conta' using errcode = '42501';
  end if;
  return public.subir_limite('2fa:' || u::text, interval '1 hour', 10);
end $$;
revoke execute on function public.tentar_2fa() from public, anon;
grant execute on function public.tentar_2fa() to authenticated;
