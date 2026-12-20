-- Aceitação dos Termos de Utilização e da Política de Privacidade (passo 4.6, PLANO §7 e
-- docs/legal/privacidade.md): ao criar conta o piloto marca "Li e aceito…" e guardamos a
-- versão e a data. Quem já tinha conta aceita na primeira vez que entra no painel.
--
-- Só por aceitar_termos (a do próprio piloto, com a versão validada); nunca se apaga a data
-- de uma aceitação (uma versão nova substitui-a).

alter table public.profiles
  add column termos_versao text check (termos_versao ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$'),
  add column termos_aceites_em timestamptz;

create function public.aceitar_termos(p_versao text) returns void
language plpgsql security definer set search_path = '' as $$
declare
  eu uuid := (select auth.uid());
begin
  if eu is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if p_versao is null or p_versao !~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' then
    raise exception 'versão inválida' using errcode = '22023';
  end if;
  update public.profiles set termos_versao = p_versao, termos_aceites_em = now() where id = eu;
  if not found then
    raise exception 'sem perfil' using errcode = 'P0002';
  end if;
end $$;

revoke execute on function public.aceitar_termos(text) from public, anon;
grant execute on function public.aceitar_termos(text) to authenticated;
