-- Primeiro Super Admin (pedido do Diogo, 20/12/2026): uma página do site cria-o, uma só vez.
-- Só funciona enquanto não há nenhum Super Admin, com a sessão do próprio com 2FA e com o
-- código de arranque que só existe nos segredos do servidor (função primeiro-admin). Depois
-- do primeiro, fecha para sempre (os seguintes acrescentam-se pelo servidor).

-- Tentativas por piloto por hora (o código não se adivinha às cegas). Conta sempre (não
-- levanta erro, para a contagem não se desfazer).
create function public.tentativa_primeiro_admin(p_user uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  n int;
begin
  if p_user is null then
    return false;
  end if;
  insert into public.crash_report_limits as l (chave, janela, n)
    values ('primeiro-admin:' || p_user::text, date_trunc('hour', now()), 1)
  on conflict (chave, janela) do update set n = l.n + 1 returning l.n into n;
  return n <= 5;
end $$;

-- Cria o primeiro Super Admin, se ainda não houver nenhum. Devolve 'ok' (criou),
-- 'existe' (já há um) ou 'perfil' (a conta ainda não acabou o registo).
create function public.criar_primeiro_super_admin(p_user uuid) returns text
language plpgsql security definer set search_path = '' as $$
begin
  if p_user is null then
    return 'existe';
  end if;
  -- Dois pedidos ao mesmo tempo: um de cada vez (só o primeiro cria).
  lock table public.super_admins in exclusive mode;
  if exists (select 1 from public.super_admins) then
    return 'existe';
  end if;
  if not exists (select 1 from public.profiles where id = p_user) then
    return 'perfil';
  end if;
  insert into public.super_admins (user_id) values (p_user);
  return 'ok';
end $$;

-- Ainda não há nenhum? (para a página dizer se está aberta). Não diz quem é.
create function public.ha_super_admin() returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.super_admins)
$$;

revoke execute on function public.tentativa_primeiro_admin(uuid) from public, anon, authenticated;
revoke execute on function public.criar_primeiro_super_admin(uuid) from public, anon, authenticated;
revoke execute on function public.ha_super_admin() from public, anon;
grant execute on function public.tentativa_primeiro_admin(uuid) to service_role;
grant execute on function public.criar_primeiro_super_admin(uuid) to service_role;
grant execute on function public.ha_super_admin() to authenticated, service_role;
