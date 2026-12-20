-- Medir custos por piloto (passo 2.5, PLANO §7: "Medir custos reais por utilizador").
-- O Super Admin (com 2FA) vê, por piloto e por período: sessões, voltas, espaço ocupado
-- pelas voltas no Storage e caracteres de voz gerados pela ElevenLabs. Os preços (€/GB/mês
-- e €/1000 caracteres) escreve-os o Super Admin: sem preço, mostra-se só o uso (nada de
-- números inventados).

-- Caracteres de voz gerados por piloto e por dia (os contadores de limite apagam-se; isto
-- fica para medir). Só o servidor escreve (por gastar_voz); ninguém lê diretamente.
create table public.uso_voz (
  user_id uuid not null references auth.users (id) on delete cascade,
  dia date not null,
  caracteres int not null default 0 check (caracteres >= 0),
  primary key (user_id, dia)
);
alter table public.uso_voz enable row level security;

-- Igual à de 20261220002300_voz.sql, e passa a registar o uso.
create or replace function public.gastar_voz(p_user uuid, p_chars int) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if p_user is null or p_chars is null or p_chars < 1 or p_chars > 1000 then
    raise exception 'pedido inválido' using errcode = '22023';
  end if;
  perform public.subir_contador('voz:dia:' || p_user::text, date_trunc('day', now()), p_chars, 10000);
  perform public.subir_contador('voz:global', date_trunc('hour', now()), p_chars, 300000);
  insert into public.uso_voz (user_id, dia, caracteres)
  values (p_user, (now() at time zone 'utc')::date, p_chars)
  on conflict (user_id, dia) do update set caracteres = public.uso_voz.caracteres + excluded.caracteres;
end $$;
revoke execute on function public.gastar_voz(uuid, int) from public, anon, authenticated;
grant execute on function public.gastar_voz(uuid, int) to service_role;

-- Preços para estimar o custo (uma linha). null = por definir.
create table public.custos_precos (
  id boolean primary key default true check (id),
  eur_por_gb_mes numeric(10, 4) check (eur_por_gb_mes between 0 and 1000),
  eur_por_mil_caracteres numeric(10, 4) check (eur_por_mil_caracteres between 0 and 1000),
  atualizado_em timestamptz not null default now()
);
alter table public.custos_precos enable row level security;
insert into public.custos_precos (id) values (true);
grant select on public.custos_precos to authenticated;
create policy "custos: super admin lê" on public.custos_precos for select to authenticated
  using ((select public.is_super_admin()));

-- O Super Admin (com 2FA) muda os preços. null apaga um preço.
create function public.definir_precos_custos(p_gb_mes numeric, p_mil_caracteres numeric)
returns void language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin com 2FA' using errcode = '42501';
  end if;
  if (p_gb_mes is not null and (p_gb_mes < 0 or p_gb_mes > 1000))
     or (p_mil_caracteres is not null and (p_mil_caracteres < 0 or p_mil_caracteres > 1000)) then
    raise exception 'preço fora dos limites' using errcode = '22023';
  end if;
  update public.custos_precos
  set eur_por_gb_mes = p_gb_mes, eur_por_mil_caracteres = p_mil_caracteres, atualizado_em = now()
  where id;
end $$;
revoke execute on function public.definir_precos_custos(numeric, numeric) from public, anon;
grant execute on function public.definir_precos_custos(numeric, numeric) to authenticated;

-- Uso e custo estimado por piloto entre p_desde e p_ate (inclusive, dias UTC; no máximo
-- 366 dias). O espaço é o de agora (as voltas guardadas), com o custo de um mês. Os mais
-- caros primeiro; no máximo 500 pilotos.
create function public.custos_por_piloto(p_desde date, p_ate date)
returns table (
  user_id uuid,
  nome_publico text,
  sessoes int,
  voltas int,
  bytes bigint,
  caracteres_voz int,
  eur_armazenamento numeric,
  eur_voz numeric
)
language plpgsql stable security definer set search_path = '' as $$
declare
  pr public.custos_precos%rowtype;
  inicio timestamptz;
  fim timestamptz;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin com 2FA' using errcode = '42501';
  end if;
  if p_desde is null or p_ate is null or p_ate < p_desde or p_ate - p_desde >= 366 then
    raise exception 'período inválido' using errcode = '22023';
  end if;
  -- Dias UTC, seja qual for o fuso da sessão da base de dados.
  inicio := p_desde::timestamp at time zone 'utc';
  fim := (p_ate + 1)::timestamp at time zone 'utc';
  select * into pr from public.custos_precos where id;
  -- Cada fonte agregada uma só vez (não por piloto).
  return query
  with s as (
    select x.user_id, count(*)::int as n from public.sessions x
    where x.created_at >= inicio and x.created_at < fim group by x.user_id
  ), v as (
    -- As voltas não têm data própria: contam pela data da sessão.
    select l.user_id, count(*)::int as n from public.laps l
    join public.sessions x on x.id = l.session_id
    where x.created_at >= inicio and x.created_at < fim group by l.user_id
  ), b as (
    select split_part(o.name, '/', 1) as dono,
      sum(case when o.metadata ->> 'size' ~ '^[0-9]{1,15}$' then (o.metadata ->> 'size')::bigint else 0 end)::bigint as n
    from storage.objects o where o.bucket_id = 'laps' group by 1
  ), c as (
    select u.user_id, sum(u.caracteres)::int as n from public.uso_voz u
    where u.dia between p_desde and p_ate group by u.user_id
  ), uso as (
    select p.id, p.nome_publico,
      coalesce(s.n, 0) as sessoes, coalesce(v.n, 0) as voltas,
      coalesce(b.n, 0)::bigint as bytes, coalesce(c.n, 0) as caracteres_voz
    from public.profiles p
    left join s on s.user_id = p.id
    left join v on v.user_id = p.id
    left join b on b.dono = p.id::text
    left join c on c.user_id = p.id
    where s.n is not null or v.n is not null or b.n > 0 or c.n is not null
  )
  select u.id, u.nome_publico, u.sessoes, u.voltas, u.bytes, u.caracteres_voz,
    round(u.bytes / 1e9 * pr.eur_por_gb_mes, 4),
    round(u.caracteres_voz / 1000.0 * pr.eur_por_mil_caracteres, 4)
  from uso u
  order by coalesce(round(u.bytes / 1e9 * pr.eur_por_gb_mes, 4), 0)
         + coalesce(round(u.caracteres_voz / 1000.0 * pr.eur_por_mil_caracteres, 4), 0) desc,
    u.bytes + u.caracteres_voz desc, u.id
  limit 500;
end $$;
revoke execute on function public.custos_por_piloto(date, date) from public, anon;
grant execute on function public.custos_por_piloto(date, date) to authenticated;
