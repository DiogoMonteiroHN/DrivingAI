-- 4.4 Plano Equipa (PLANO §7): criar a equipa, convidar, entrar, sair e remover.
-- O dono precisa do plano Equipa ativo (subscrição escrita só pelo webhook do Stripe). Os
-- lugares pagos são os `lugares` da equipa (3 incluídos no plano); só os primeiros membros
-- atuais, por ordem de entrada, contam como pagos (tem_plano_pago, 20261220002300_voz.sql).
-- Escrita só por estas funções; as tabelas continuam só de leitura para quem tem sessão.

alter table public.teams alter column lugares set default 3;
-- Cada conta cria uma equipa no máximo (verificado em criar_equipa, com trinco por conta;
-- equipas antigas criadas à mão pelo servidor não são tocadas).

create table public.convites_equipa (
  codigo text primary key check (codigo ~ '^[0-9a-f]{12}$'),
  team_id uuid not null references public.teams (id) on delete cascade,
  criado_em timestamptz not null default now(),
  expira_em timestamptz not null default now() + interval '7 days',
  usado_por uuid references public.profiles (id) on delete set null,
  usado_em timestamptz
);
create index convites_equipa_team on public.convites_equipa (team_id);
alter table public.convites_equipa enable row level security;
revoke all on public.convites_equipa from public, anon, authenticated;

create function public.tem_plano_equipa(p_user uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.subscriptions s
    where s.user_id = p_user and s.plano = 'equipa' and s.estado in ('ativa', 'teste'))
$$;
revoke execute on function public.tem_plano_equipa(uuid) from public, anon, authenticated;

-- A equipa de que sou dono (para a página de gestão): membros atuais com nome público e se
-- ocupam um lugar pago; convites por usar.
create function public.minha_equipa()
returns jsonb language sql stable security definer set search_path = '' as $$
  select case when t.id is null then null else jsonb_build_object(
    'id', t.id, 'nome', t.nome, 'lugares', t.lugares,
    'plano_ativo', public.tem_plano_equipa(t.owner_id),
    'membros', coalesce((
      select jsonb_agg(jsonb_build_object('nome', p.nome_publico, 'papel', m.papel, 'desde', m.joined_at,
        'pago', m.rn <= t.lugares, 'eu', m.user_id = auth.uid()) order by m.joined_at, m.user_id)
      from (select mm.*, row_number() over (order by mm.joined_at, mm.user_id) rn
            from public.team_members mm where mm.team_id = t.id and mm.left_at is null) m
      join public.profiles p on p.id = m.user_id), '[]'::jsonb),
    'convites', coalesce((
      select jsonb_agg(jsonb_build_object('codigo', c.codigo, 'expira_em', c.expira_em) order by c.criado_em)
      from public.convites_equipa c
      where c.team_id = t.id and c.usado_por is null and c.expira_em > now()), '[]'::jsonb)
  ) end
  from (select 1) um
  left join lateral (select * from public.teams tt where tt.owner_id = auth.uid()
    order by tt.created_at, tt.id limit 1) t on true
$$;

create function public.criar_equipa(p_nome text) returns uuid
language plpgsql volatile security definer set search_path = '' as $$
declare eu uuid := auth.uid();
  -- Corta também os espaços que não são ASCII (sem nome "invisível").
  nome text := regexp_replace(coalesce(p_nome, ''), '^[\s\u00a0\u2007\u2028\u2029\u202f\u3000]+|[\s\u00a0\u2007\u2028\u2029\u202f\u3000]+$', '', 'g');
  nova uuid;
begin
  if eu is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  if length(nome) not between 1 and 60 or nome ~ '[\x00-\x1f\x7f\u200b-\u200f\u2028\u2029\u202a-\u202e\u2066-\u2069\u2800\u3164\ufeff]' then
    raise exception 'nome inválido' using errcode = '22023';
  end if;
  if not public.tem_plano_equipa(eu) then raise exception 'plano' using errcode = 'P0001'; end if;
  perform pg_advisory_xact_lock(hashtextextended('equipa:' || eu::text, 0));
  if exists (select 1 from public.teams where owner_id = eu) then raise exception 'ja_tem' using errcode = 'P0001'; end if;
  insert into public.teams (nome, owner_id) values (nome, eu) returning id into nova;
  insert into public.team_members (team_id, user_id, papel) values (nova, eu, 'dono');
  return nova;
end $$;

-- Convite de uso único, válido 7 dias. No máximo 10 por usar ao mesmo tempo.
create function public.criar_convite_equipa() returns text
language plpgsql volatile security definer set search_path = '' as $$
declare eu uuid := auth.uid(); equipa uuid; codigo text;
begin
  if eu is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  select id into equipa from public.teams where owner_id = eu order by created_at, id limit 1 for update;
  if equipa is null then raise exception 'sem_equipa' using errcode = 'P0001'; end if;
  if not public.tem_plano_equipa(eu) then raise exception 'plano' using errcode = 'P0001'; end if;
  if (select count(*) from public.convites_equipa where team_id = equipa and usado_por is null and expira_em > now()) >= 10 then
    raise exception 'muitos' using errcode = 'P0001';
  end if;
  codigo := substr(replace(gen_random_uuid()::text, '-', ''), 1, 12);
  insert into public.convites_equipa (codigo, team_id) values (codigo, equipa);
  return codigo;
end $$;

create function public.cancelar_convite_equipa(p_codigo text) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  delete from public.convites_equipa c using public.teams t
  where c.codigo = p_codigo and c.team_id = t.id and t.owner_id = auth.uid() and c.usado_por is null;
  return found;
end $$;

-- O que o convite mostra antes de aceitar (o nome da equipa e do dono, e se o plano Equipa
-- do dono está ativo). Nada se o código não serve (não diz porquê).
create function public.ver_convite_equipa(p_codigo text)
returns table (equipa text, dono text, plano_ativo boolean)
language sql stable security definer set search_path = '' as $$
  select t.nome, p.nome_publico, public.tem_plano_equipa(t.owner_id)
  from public.convites_equipa c
  join public.teams t on t.id = c.team_id
  join public.profiles p on p.id = t.owner_id
  where p_codigo ~ '^[0-9a-f]{12}$' and c.codigo = p_codigo and c.usado_por is null and c.expira_em > now()
$$;

-- Entrar com um convite. Erros: 'convite' (não serve), 'ja_membro', 'cheia' (sem lugares).
create function public.entrar_equipa(p_codigo text) returns uuid
language plpgsql volatile security definer set search_path = '' as $$
declare eu uuid := auth.uid(); c public.convites_equipa; t public.teams;
begin
  if eu is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  if p_codigo is null or p_codigo !~ '^[0-9a-f]{12}$' then raise exception 'convite' using errcode = 'P0001'; end if;
  if not exists (select 1 from public.profiles where id = eu) then raise exception 'convite' using errcode = 'P0001'; end if;
  -- Tranca primeiro a equipa e depois o convite (a mesma ordem de apagar a equipa).
  select t2.* into t from public.teams t2 join public.convites_equipa c2 on c2.team_id = t2.id
  where c2.codigo = p_codigo for update of t2;
  if t.id is null then raise exception 'convite' using errcode = 'P0001'; end if;
  select * into c from public.convites_equipa where codigo = p_codigo for update;
  if c.codigo is null or c.usado_por is not null or c.expira_em <= now() then
    raise exception 'convite' using errcode = 'P0001';
  end if;
  -- Entrar numa equipa cujo dono não tem o plano ativo não dá nada: não se deixa.
  if not public.tem_plano_equipa(t.owner_id) then raise exception 'plano' using errcode = 'P0001'; end if;
  if exists (select 1 from public.team_members where team_id = t.id and user_id = eu and left_at is null) then
    raise exception 'ja_membro' using errcode = 'P0001';
  end if;
  if (select count(*) from public.team_members where team_id = t.id and left_at is null) >= t.lugares then
    raise exception 'cheia' using errcode = 'P0001';
  end if;
  insert into public.team_members (team_id, user_id, papel, joined_at, left_at)
  values (t.id, eu, 'membro', now(), null)
  on conflict (team_id, user_id) do update set left_at = null, joined_at = now(), papel = 'membro';
  update public.convites_equipa set usado_por = eu, usado_em = now() where codigo = c.codigo;
  return t.id;
end $$;

-- Sair (o dono não sai: apaga a equipa).
create function public.sair_equipa(p_team uuid) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  update public.team_members set left_at = now()
  where team_id = p_team and user_id = auth.uid() and left_at is null and papel = 'membro';
  return found;
end $$;

-- O dono remove um membro pelo nome público.
create function public.remover_membro_equipa(p_nome text) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  update public.team_members m set left_at = now()
  from public.teams t, public.profiles p
  where t.owner_id = auth.uid() and m.team_id = t.id and p.id = m.user_id
    and lower(p.nome_publico) = lower(p_nome) and m.papel = 'membro' and m.left_at is null;
  return found;
end $$;

create function public.apagar_minha_equipa() returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  delete from public.teams where id = (select id from public.teams where owner_id = auth.uid()
    order by created_at, id limit 1);
  return found;
end $$;

do $$
declare f text;
begin
  foreach f in array array['minha_equipa()', 'criar_equipa(text)', 'criar_convite_equipa()',
    'cancelar_convite_equipa(text)', 'ver_convite_equipa(text)', 'entrar_equipa(text)',
    'sair_equipa(uuid)', 'remover_membro_equipa(text)', 'apagar_minha_equipa()'] loop
    execute format('revoke execute on function public.%s from public, anon', f);
    execute format('grant execute on function public.%s to authenticated', f);
  end loop;
end $$;
