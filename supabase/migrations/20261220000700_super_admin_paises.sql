-- Super Admin → Países (PLANO §4.21): abrir e fechar países e zonas, à mão.
--
-- - Só quem está em super_admins (escrito pelo servidor; nunca pelo browser).
-- - Os países nunca abrem sozinhos; abrir fica registado (quem, quando, o quê).
-- - A zona "União Europeia" abre e fecha INTEIRA (regulamento contra o bloqueio
--   geográfico): não se pode mudar um país da UE sozinho.
-- - Ao abrir, quem estava na lista de espera fica marcado para receber o e-mail (o envio
--   é do servidor; aqui só se marca).

create table public.super_admins (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  criado_em timestamptz not null default now()
);
alter table public.super_admins enable row level security;
-- Sem políticas nem privilégios: só o servidor.

create table public.country_changes (
  id bigint generated always as identity primary key,
  feito_por uuid references public.profiles (id) on delete set null,
  alvo text not null check (length(alvo) between 2 and 40), -- código do país ou id da zona
  estado text not null check (estado in ('fechado', 'espera', 'aberto')),
  paises char(2)[] not null,
  feito_em timestamptz not null default now()
);
alter table public.country_changes enable row level security;

alter table public.country_waitlist add column avisar_em timestamptz;

create function public.is_super_admin() returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.super_admins a where a.user_id = (select auth.uid()))
$$;
revoke execute on function public.is_super_admin() from public, anon;
grant execute on function public.is_super_admin() to authenticated;

-- O Super Admin lê o registo de alterações e a lista de espera (para ver quantos esperam).
grant select on public.country_changes, public.country_waitlist to authenticated;
create policy "alteracoes: super admin lê" on public.country_changes for select to authenticated
  using ((select public.is_super_admin()));
create policy "lista de espera: super admin lê" on public.country_waitlist for select to authenticated
  using ((select public.is_super_admin()));

-- Muda o estado de um país (fora da UE) ou de uma zona inteira. Devolve os países mudados.
create function public.mudar_estado_pais(alvo text, novo text) returns char(2)[]
language plpgsql security definer set search_path = '' as $$
declare
  quem uuid := (select auth.uid());
  lista char(2)[];
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = 'insufficient_privilege';
  end if;
  if novo not in ('fechado', 'espera', 'aberto') then
    raise exception 'estado inválido' using errcode = 'check_violation';
  end if;
  if exists (select 1 from public.zones z where z.id = alvo) then
    select array_agg(c.code order by c.code) into lista from public.countries c where c.zone_id = alvo;
  elsif exists (select 1 from public.countries c where c.code = upper(alvo)) then
    if (select c.zone_id from public.countries c where c.code = upper(alvo)) = 'ue' then
      raise exception 'a União Europeia abre e fecha inteira (zona ue)' using errcode = 'check_violation';
    end if;
    lista := array[upper(alvo)::char(2)];
  else
    raise exception 'país ou zona desconhecido' using errcode = 'no_data_found';
  end if;
  if lista is null then
    return '{}';
  end if;

  update public.countries c
     set estado = novo,
         aberto_por = case when novo = 'aberto' then quem else c.aberto_por end,
         aberto_em = case when novo = 'aberto' then now() else c.aberto_em end
   where c.code = any (lista);
  insert into public.country_changes (feito_por, alvo, estado, paises) values (quem, alvo, novo, lista);
  if novo = 'aberto' then
    update public.country_waitlist w set avisar_em = now()
     where w.country = any (lista) and w.avisar_em is null;
  end if;
  return lista;
end $$;
revoke execute on function public.mudar_estado_pais(text, text) from public, anon;
grant execute on function public.mudar_estado_pais(text, text) to authenticated;
