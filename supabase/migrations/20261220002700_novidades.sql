-- Novidades do painel (pedido da sessão de design): o número vermelho de cada módulo no Hub
-- e os avisos do sino. Só o próprio vê os seus; os avisos nascem no servidor (gatilhos),
-- nunca do browser. Os textos não ficam aqui: o site traduz `tipo` + `dados` (4 línguas).

-- Quando o piloto abriu cada módulo pela última vez.
create table public.modulos_vistos (
  user_id uuid not null references public.profiles (id) on delete cascade,
  modulo text not null check (modulo in ('sessoes', 'licenca', 'equipa', 'pcs', 'admin')),
  visto_em timestamptz not null default now(),
  primary key (user_id, modulo)
);
alter table public.modulos_vistos enable row level security;
revoke all on public.modulos_vistos from public, anon, authenticated;

-- Avisos do sino.
create table public.avisos (
  id bigint generated always as identity primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  tipo text not null check (tipo in ('licenca_nivel', 'pc_ligado', 'equipa_entrou')),
  modulo text not null check (modulo in ('sessoes', 'licenca', 'equipa', 'pcs', 'admin')),
  dados jsonb not null default '{}' check (jsonb_typeof(dados) = 'object' and pg_column_size(dados) < 1024),
  criado_em timestamptz not null default now(),
  lido_em timestamptz
);
create index on public.avisos (user_id, criado_em desc);
alter table public.avisos enable row level security;
revoke all on public.avisos from public, anon, authenticated;
grant select on public.avisos to authenticated;
create policy "avisos: o próprio lê" on public.avisos for select to authenticated
  using (user_id = (select auth.uid()));

-- Cria um aviso (só os gatilhos abaixo). Guarda no máximo os 100 mais recentes por piloto.
create function public.criar_aviso(p_user uuid, p_tipo text, p_modulo text, p_dados jsonb)
returns void
language plpgsql security definer set search_path = '' as $$
begin
  insert into public.avisos (user_id, tipo, modulo, dados) values (p_user, p_tipo, p_modulo, p_dados);
  delete from public.avisos a
   where a.user_id = p_user
     and a.id not in (select b.id from public.avisos b where b.user_id = p_user order by b.criado_em desc, b.id desc limit 100);
end $$;
revoke execute on function public.criar_aviso(uuid, text, text, jsonb) from public, anon, authenticated;

-- A licença subiu de nível.
create function public.aviso_licenca() returns trigger
language plpgsql security definer set search_path = '' as $$
declare
  ordem text[] := array['kart', 'iniciacao', 'nacional', 'internacional-c', 'internacional-b', 'internacional-a', 'elite'];
begin
  if array_position(ordem, new.nivel) > coalesce(array_position(ordem, case when tg_op = 'INSERT' then 'kart' else old.nivel end), 1) then
    perform public.criar_aviso(new.user_id, 'licenca_nivel', 'licenca', jsonb_build_object('nivel', new.nivel));
  end if;
  return null;
end $$;
create trigger licenses_aviso after insert or update of nivel on public.licenses
  for each row execute function public.aviso_licenca();

-- Um PC novo ficou ligado à conta. Sem país nem versão: a lista de PCs só se vê com o 2FA
-- desta sessão (desligar_com_2fa), e o aviso não pode contornar isso.
create function public.aviso_pc() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  perform public.criar_aviso(new.user_id, 'pc_ligado', 'pcs', '{}');
  return null;
end $$;
create trigger app_dispositivos_aviso after insert on public.app_dispositivos
  for each row execute function public.aviso_pc();

-- Alguém entrou (ou voltou) na equipa: avisa os colegas atuais (não o próprio).
create function public.aviso_equipa() returns trigger
language plpgsql security definer set search_path = '' as $$
declare
  nome text := (select p.nome_publico from public.profiles p where p.id = new.user_id);
  m record;
begin
  if tg_op = 'UPDATE' and not (old.left_at is not null and new.left_at is null) then
    return null;
  end if;
  -- Ordem fixa (trancas sempre pela mesma ordem); sem repetir o mesmo aviso na mesma hora
  -- (sair e voltar várias vezes não enche o sino nem empurra os outros avisos para fora).
  for m in select tm.user_id from public.team_members tm
           where tm.team_id = new.team_id and tm.left_at is null and tm.user_id <> new.user_id
           order by tm.user_id
  loop
    if not exists (
      select 1 from public.avisos a
      where a.user_id = m.user_id and a.tipo = 'equipa_entrou' and a.dados ->> 'nome' = nome
        and a.criado_em > now() - interval '1 hour'
    ) then
      perform public.criar_aviso(m.user_id, 'equipa_entrou', 'equipa', jsonb_build_object('nome', nome));
    end if;
  end loop;
  return null;
end $$;
create trigger team_members_aviso after insert or update of left_at on public.team_members
  for each row execute function public.aviso_equipa();

-- O módulo foi aberto agora (os números desse módulo voltam a zero).
create function public.marcar_modulo_visto(p_modulo text) returns void
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if p_modulo not in ('sessoes', 'licenca', 'equipa', 'pcs', 'admin') then
    raise exception 'módulo desconhecido' using errcode = '22023';
  end if;
  insert into public.modulos_vistos (user_id, modulo, visto_em) values (u, p_modulo, now())
  on conflict (user_id, modulo) do update set visto_em = now();
  update public.avisos set lido_em = now() where user_id = u and modulo = p_modulo and lido_em is null;
end $$;

-- Avisos lidos (ao abrir o sino).
create function public.marcar_avisos_lidos(p_ids bigint[]) returns void
language sql security definer set search_path = '' as $$
  update public.avisos set lido_em = now()
   where user_id = (select auth.uid()) and lido_em is null and id = any (p_ids[1:100])
$$;

-- Tudo o que o Hub e o sino precisam, numa chamada: números por módulo desde a última
-- visita (sem visita: últimos 7 dias) e os 20 avisos mais recentes.
create function public.minhas_novidades() returns jsonb
language plpgsql stable security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
  desde jsonb;
  v record;
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  select coalesce(jsonb_object_agg(mv.modulo, mv.visto_em), '{}') into desde
    from public.modulos_vistos mv where mv.user_id = u;
  select
    (select count(*) from public.sessions s where s.user_id = u
       and s.created_at > coalesce((desde ->> 'sessoes')::timestamptz, now() - interval '7 days')) as sessoes,
    (select count(*) from public.license_events e where e.user_id = u
       and e.criado_em > coalesce((desde ->> 'licenca')::timestamptz, now() - interval '7 days')) as licenca,
    (select count(*) from public.team_members o
       join public.team_members eu on eu.team_id = o.team_id and eu.user_id = u and eu.left_at is null
       where o.user_id <> u and o.left_at is null
         and o.joined_at > greatest(eu.joined_at, coalesce((desde ->> 'equipa')::timestamptz, now() - interval '7 days'))) as equipa,
    -- Os PCs só contam com o 2FA desta sessão (como a lista de PCs).
    (case when public.falta_2fa() then 0 else
       (select count(*) from public.app_dispositivos d where d.user_id = u
         and d.ligado_em > coalesce((desde ->> 'pcs')::timestamptz, now() - interval '7 days'))
     end) as pcs,
    (case when public.is_super_admin() then
       (select count(*) from public.crash_reports c
         where c.created_at > coalesce((desde ->> 'admin')::timestamptz, now() - interval '7 days'))
     else 0 end) as admin
  into v;
  return jsonb_build_object(
    'modulos', jsonb_build_object('sessoes', v.sessoes, 'licenca', v.licenca, 'equipa', v.equipa, 'pcs', v.pcs, 'admin', v.admin),
    'por_ler', (select count(*) from public.avisos a where a.user_id = u and a.lido_em is null),
    'avisos', coalesce((
      select jsonb_agg(jsonb_build_object('id', a.id, 'tipo', a.tipo, 'modulo', a.modulo, 'dados', a.dados,
                                          'criado_em', a.criado_em, 'lido', a.lido_em is not null)
                       order by a.criado_em desc, a.id desc)
      from (select * from public.avisos x where x.user_id = u order by x.criado_em desc, x.id desc limit 20) a
    ), '[]'::jsonb)
  );
end $$;

revoke execute on function public.aviso_licenca(), public.aviso_pc(), public.aviso_equipa() from public, anon, authenticated;
revoke execute on function public.marcar_modulo_visto(text) from public, anon;
revoke execute on function public.marcar_avisos_lidos(bigint[]) from public, anon;
revoke execute on function public.minhas_novidades() from public, anon;
grant execute on function public.marcar_modulo_visto(text) to authenticated;
grant execute on function public.marcar_avisos_lidos(bigint[]) to authenticated;
grant execute on function public.minhas_novidades() to authenticated;
