-- Super Admin → Países (PLANO §4.21): abrir e fechar países e zonas, à mão.
--
-- - Só quem está em super_admins (escrito pelo servidor) E com 2FA na sessão (aal2;
--   docs/COMO-TRABALHAMOS.md, Segurança): uma palavra-passe roubada não chega.
-- - Os países nunca abrem sozinhos; cada alteração fica num registo que não se apaga nem
--   se muda (quem, quando, o quê).
-- - A UE abre e fecha INTEIRA (regulamento contra o bloqueio geográfico), seja qual for a
--   zona em que os países estejam arrumados.
-- - Ao abrir, a lista de espera desses países fica marcada para o aviso por e-mail; se o
--   país fechar antes do envio, a marca sai. O servidor marca avisado_em depois de enviar.
-- - O Super Admin vê quantos esperam por país, não os e-mails (minimização de dados).
-- ⚠️ Falta a "lista de verificação antes de abrir" (língua, faturação, Stripe, textos
--    legais) do PLANO: vem com o painel do Super Admin.

create table public.super_admins (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  criado_em timestamptz not null default now()
);
alter table public.super_admins enable row level security;
-- Sem políticas nem privilégios: só o servidor.

-- Que países são da UE (não depende da zona onde estão arrumados).
alter table public.countries add column ue boolean not null default false;
update public.countries set ue = true
 where code in ('AT', 'BE', 'BG', 'CY', 'CZ', 'DE', 'DK', 'EE', 'ES', 'FI', 'FR', 'GR', 'HR', 'HU',
                'IE', 'IT', 'LT', 'LU', 'LV', 'MT', 'NL', 'PL', 'PT', 'RO', 'SE', 'SI', 'SK');

create table public.country_changes (
  id bigint generated always as identity primary key,
  -- Sem chave estrangeira: apagar a conta de um admin não apaga quem fez a alteração.
  feito_por uuid not null,
  alvo text not null check (length(alvo) between 2 and 40), -- código do país ou id da zona
  estado text not null check (estado in ('fechado', 'espera', 'aberto')),
  paises char(2)[] not null,
  feito_em timestamptz not null default now()
);
alter table public.country_changes enable row level security;

-- O registo não se muda nem se apaga (nem pelo servidor).
create function public.registo_imutavel() returns trigger
language plpgsql set search_path = '' as $$
begin
  raise exception 'o registo de alterações não se muda nem se apaga' using errcode = 'insufficient_privilege';
end $$;
create trigger country_changes_imutavel before update or delete on public.country_changes
  for each row execute function public.registo_imutavel();

alter table public.country_waitlist add column avisar_em timestamptz;
alter table public.country_waitlist add column avisado_em timestamptz;

-- Super Admin = está na tabela E a sessão tem 2FA (aal2).
create function public.is_super_admin() returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.super_admins a where a.user_id = (select auth.uid()))
     and coalesce((select auth.jwt()) ->> 'aal', '') = 'aal2'
$$;
revoke execute on function public.is_super_admin() from public, anon;
grant execute on function public.is_super_admin() to authenticated;

grant select on public.country_changes to authenticated;
create policy "alteracoes: super admin lê" on public.country_changes for select to authenticated
  using ((select public.is_super_admin()));

-- Quantos esperam por país (sem e-mails).
create function public.lista_espera_contagem()
returns table (country char(2), a_espera bigint, por_avisar bigint)
language sql stable security definer set search_path = '' as $$
  select w.country, count(*), count(*) filter (where w.avisar_em is not null and w.avisado_em is null)
  from public.country_waitlist w
  where public.is_super_admin()
  group by 1
  order by 1
$$;
revoke execute on function public.lista_espera_contagem() from public, anon;
grant execute on function public.lista_espera_contagem() to authenticated;

-- Muda o estado de uma zona inteira ou de um país fora da UE. Devolve os países mudados.
create function public.mudar_estado_pais(alvo text, novo text) returns char(2)[]
language plpgsql security definer set search_path = '' as $$
declare
  quem uuid := (select auth.uid());
  alvo_ text;
  lista char(2)[];
  ue_total int;
  ue_na_lista int;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin (com 2FA)' using errcode = 'insufficient_privilege';
  end if;
  if novo is null or novo not in ('fechado', 'espera', 'aberto') then
    raise exception 'estado inválido' using errcode = 'check_violation';
  end if;
  if exists (select 1 from public.zones z where z.id = alvo) then
    alvo_ := alvo;
    select array_agg(c.code order by c.code) into lista from public.countries c where c.zone_id = alvo;
  elsif exists (select 1 from public.countries c where c.code = upper(alvo)) then
    alvo_ := upper(alvo);
    lista := array[upper(alvo)::char(2)];
  else
    raise exception 'país ou zona desconhecido' using errcode = 'no_data_found';
  end if;
  if lista is null then
    return '{}';
  end if;
  -- A UE só muda inteira: uma lista com alguns países da UE mas não todos é recusada.
  select count(*) filter (where c.ue), (select count(*) from public.countries x where x.ue)
    into ue_na_lista, ue_total
    from public.countries c where c.code = any (lista);
  if ue_na_lista > 0 and ue_na_lista < ue_total then
    raise exception 'a União Europeia abre e fecha inteira' using errcode = 'check_violation';
  end if;

  update public.countries c
     set estado = novo,
         aberto_por = case when novo = 'aberto' then quem else c.aberto_por end,
         aberto_em = case when novo = 'aberto' then now() else c.aberto_em end
   where c.code = any (lista);
  insert into public.country_changes (feito_por, alvo, estado, paises) values (quem, alvo_, novo, lista);
  if novo = 'aberto' then
    update public.country_waitlist w set avisar_em = now()
     where w.country = any (lista) and w.avisar_em is null and w.avisado_em is null;
  else
    -- Fechou antes do envio: ninguém recebe "já abrimos".
    update public.country_waitlist w set avisar_em = null
     where w.country = any (lista) and w.avisado_em is null;
  end if;
  return lista;
end $$;
revoke execute on function public.mudar_estado_pais(text, text) from public, anon;
grant execute on function public.mudar_estado_pais(text, text) to authenticated;

-- Morada: só se verifica o país aberto quando o país MUDA (quem se registou num país que
-- depois fechou pode corrigir a rua; o formulário manda o país sem o mudar).
drop trigger addresses_country_open on public.addresses;
create trigger addresses_country_open_insert
  before insert on public.addresses
  for each row execute function public.check_address_country();
create trigger addresses_country_open_update
  before update of pais on public.addresses
  for each row when (old.pais is distinct from new.pais)
  execute function public.check_address_country();
