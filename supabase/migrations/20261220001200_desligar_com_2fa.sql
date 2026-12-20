-- "Desligar" um PC exige o 2FA a quem o tem (como ligar): quem só tem a palavra-passe de
-- uma conta com 2FA não mexe nos PCs dela.

-- A sessão precisa do 2FA e ainda não o fez? (lê auth.mfa_factors, que o piloto não lê).
create function public.falta_2fa() returns boolean
language sql stable security definer set search_path = '' as $$
  select coalesce((select auth.jwt()) ->> 'aal', 'aal1') <> 'aal2'
     and exists (select 1 from auth.mfa_factors f
                 where f.user_id = (select auth.uid()) and f.status = 'verified')
$$;
revoke execute on function public.falta_2fa() from public, anon;
grant execute on function public.falta_2fa() to authenticated;
create or replace function public.desligar_dispositivo(p_id bigint) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  s uuid;
begin
  if public.falta_2fa() then
    raise exception 'precisa_2fa' using errcode = '42501';
  end if;
  delete from public.app_dispositivos where id = p_id and user_id = auth.uid()
    returning session_id into s;
  if not found then return false; end if;
  delete from auth.sessions where id = s and user_id = auth.uid();
  return true;
end $$;
revoke execute on function public.desligar_dispositivo(bigint) from public, anon;
grant execute on function public.desligar_dispositivo(bigint) to authenticated;

-- E a lista dos PCs também (país e versão de cada um).
drop policy "dispositivos: o próprio vê os seus" on public.app_dispositivos;
create policy "dispositivos: o próprio vê os seus" on public.app_dispositivos for select
  to authenticated using (
    user_id = (select auth.uid()) and not (select public.falta_2fa())
  );
