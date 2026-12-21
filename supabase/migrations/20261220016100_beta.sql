-- 4.7 Beta fechada (PLANO §12.5): inscrição com conta e consentimento, decisão pelo Super
-- Admin (auditada), acesso às funções pagas durante a beta sem tocar nas subscrições do
-- Stripe, e feedback dos pilotos da beta.
-- Dados mínimos: os jogos e uma frase opcional; tudo (também o registo) apaga-se com a conta. Não se guarda
-- nenhuma autorização para usar o feedback como testemunho público (isso pede outro
-- consentimento, mais tarde).

create table public.beta_inscricoes (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  jogos text[] not null check (cardinality(jogos) between 1 and 3
    and jogos <@ array['f1-25', 'iracing', 'acc']::text[]),
  motivo text not null default '' check (length(motivo) <= 500),
  consentimento_em timestamptz not null,
  estado text not null default 'pendente' check (estado in ('pendente', 'ativo', 'recusado', 'terminado')),
  acesso_ate timestamptz,
  criado_em timestamptz not null default now(),
  decidido_em timestamptz,
  check (estado <> 'ativo' or acesso_ate is not null)
);

-- Quem decidiu o quê e quando (o Super Admin). Fica mesmo que o piloto saia da beta;
-- apaga-se com a conta do piloto.
create table public.beta_registo (
  id bigint generated always as identity primary key,
  em timestamptz not null default now(),
  admin uuid references public.profiles (id) on delete set null,
  piloto_id uuid not null references public.profiles (id) on delete cascade,
  piloto text not null check (length(piloto) between 1 and 40),
  acao text not null check (acao in ('ativo', 'recusado', 'terminado', 'prolongado')),
  acesso_ate timestamptz
);

create table public.beta_feedback (
  id bigint generated always as identity primary key,
  user_id uuid not null references public.profiles (id) on delete cascade,
  em timestamptz not null default now(),
  area text not null check (area in ('app', 'engenheiro', 'site', 'voz', 'outro')),
  texto text not null check (length(texto) between 1 and 2000),
  visto_em timestamptz
);
create index beta_feedback_user_em on public.beta_feedback (user_id, em);

-- Aviso no sino do painel quando o Super Admin decide (módulo O meu plano).
alter table public.avisos drop constraint avisos_tipo_check,
  add constraint avisos_tipo_check check (tipo in ('licenca_nivel', 'pc_ligado', 'equipa_entrou', 'beta_decisao'));
alter table public.avisos drop constraint avisos_modulo_check,
  add constraint avisos_modulo_check check (modulo in ('sessoes', 'licenca', 'equipa', 'plano', 'pcs', 'admin'));

alter table public.beta_inscricoes enable row level security;
alter table public.beta_registo enable row level security;
alter table public.beta_feedback enable row level security;
revoke all on public.beta_inscricoes, public.beta_registo, public.beta_feedback from public, anon, authenticated;

-- Texto sem caracteres de controlo nem de direção (o mesmo que noutros textos do piloto).
create function public.texto_limpo(p text) returns boolean
language sql immutable set search_path = '' as $$
  select p !~ '[\x00-\x08\x0b\x0c\x0e-\x1f\x7f\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]'
$$;

-- Está na beta agora? (usado por tem_plano_pago)
create function public.na_beta(p_user uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.beta_inscricoes b
    where b.user_id = p_user and b.estado = 'ativo' and b.acesso_ate > now())
$$;
revoke execute on function public.na_beta(uuid) from public, anon, authenticated;

-- Funções pagas: subscrição, lugar pago numa equipa, ou estar na beta.
create or replace function public.tem_plano_pago(p_user uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1 from public.subscriptions s
    where s.user_id = p_user and s.estado in ('ativa', 'teste')
  ) or exists (
    -- Só os primeiros `lugares` membros atuais de cada equipa (por ordem de entrada)
    -- contam: os lugares pagos, nunca mais.
    select 1
    from public.teams t
    join public.subscriptions s on s.user_id = t.owner_id
    join lateral (
      select m.user_id from public.team_members m
      where m.team_id = t.id and m.left_at is null
      order by m.joined_at, m.user_id
      limit t.lugares
    ) pagos on pagos.user_id = p_user
    where s.plano = 'equipa' and s.estado in ('ativa', 'teste')
  ) or public.na_beta(p_user)
$$;

-- ---------------------------------------------------------------------------------------
-- Piloto
create function public.inscrever_beta(p_jogos text[], p_motivo text, p_consinto boolean) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare eu uuid := auth.uid(); m text := btrim(coalesce(p_motivo, ''));
begin
  if eu is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  if not exists (select 1 from public.profiles where id = eu) then raise exception 'perfil' using errcode = 'P0001'; end if;
  if p_consinto is not true then raise exception 'consentimento' using errcode = 'P0001'; end if;
  if p_jogos is null or cardinality(p_jogos) not between 1 and 3
     or not (p_jogos <@ array['f1-25', 'iracing', 'acc']::text[]) then
    raise exception 'jogos' using errcode = 'P0001';
  end if;
  if length(m) > 500 or not public.texto_limpo(m) then raise exception 'motivo' using errcode = 'P0001'; end if;
  insert into public.beta_inscricoes (user_id, jogos, motivo, consentimento_em)
  values (eu, (select array_agg(distinct j order by j) from unnest(p_jogos) j), m, now())
  on conflict (user_id) do update set jogos = excluded.jogos, motivo = excluded.motivo,
    consentimento_em = excluded.consentimento_em
  where public.beta_inscricoes.estado = 'pendente';
  return (select estado from public.beta_inscricoes where user_id = eu);
end $$;

create function public.minha_beta()
returns table (estado text, jogos text[], motivo text, acesso_ate timestamptz, criado_em timestamptz)
language sql stable security definer set search_path = '' as $$
  select b.estado, b.jogos, b.motivo, b.acesso_ate, b.criado_em
  from public.beta_inscricoes b where b.user_id = auth.uid()
$$;

-- Sair: a inscrição e o feedback apagam-se (a base é o consentimento, que se retira ao sair).
-- O registo das decisões fica até a conta ser apagada.
create function public.sair_beta() returns boolean
language plpgsql volatile security definer set search_path = '' as $$
declare apagou boolean;
begin
  delete from public.beta_inscricoes where user_id = auth.uid();
  apagou := found;
  delete from public.beta_feedback where user_id = auth.uid();
  return apagou;
end $$;

-- Feedback: só quem está na beta, até 10 por dia.
create function public.enviar_feedback_beta(p_area text, p_texto text) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
declare eu uuid := auth.uid(); t text := btrim(coalesce(p_texto, ''));
begin
  if eu is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  if not public.na_beta(eu) then raise exception 'fora' using errcode = 'P0001'; end if;
  if p_area not in ('app', 'engenheiro', 'site', 'voz', 'outro') then raise exception 'area' using errcode = 'P0001'; end if;
  if length(t) not between 1 and 2000 or not public.texto_limpo(t) then raise exception 'texto' using errcode = 'P0001'; end if;
  perform pg_advisory_xact_lock(hashtextextended('feedback:' || eu::text, 0));
  if (select count(*) from public.beta_feedback where user_id = eu and em > now() - interval '1 day') >= 10 then
    raise exception 'muitos' using errcode = 'P0001';
  end if;
  insert into public.beta_feedback (user_id, area, texto) values (eu, p_area, t);
  return true;
end $$;

-- ---------------------------------------------------------------------------------------
-- Super Admin (com 2FA: is_super_admin)
create function public.beta_lista(p_estado text default null)
returns table (nome_publico text, pais text, jogos text[], motivo text, estado text,
  acesso_ate timestamptz, criado_em timestamptz, feedbacks bigint)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  return query
    select p.nome_publico, a.pais::text, b.jogos, b.motivo, b.estado, b.acesso_ate, b.criado_em,
      (select count(*) from public.beta_feedback f where f.user_id = b.user_id)
    from public.beta_inscricoes b
    join public.profiles p on p.id = b.user_id
    left join public.addresses a on a.user_id = b.user_id
    where p_estado is null or b.estado = p_estado
    order by b.criado_em
    limit 500;
end $$;

-- Aceitar (até uma data), recusar, terminar ou prolongar. Fica no registo.
create function public.beta_decidir(p_nome text, p_estado text, p_ate date) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
declare alvo uuid; atual text; ate timestamptz; hoje date := (now() at time zone 'UTC')::date;
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  if p_estado not in ('ativo', 'recusado', 'terminado') then raise exception 'estado' using errcode = 'P0001'; end if;
  select b.user_id, b.estado into alvo, atual
  from public.beta_inscricoes b join public.profiles p on p.id = b.user_id
  where lower(p.nome_publico) = lower(p_nome) for update of b;
  if alvo is null then return false; end if;
  if p_estado = 'ativo' then
    if p_ate is null or p_ate <= hoje or p_ate > hoje + 366 then
      raise exception 'data' using errcode = 'P0001';
    end if;
    -- O acesso acaba às 00:00 UTC do dia a seguir ao escolhido (não depende do fuso da sessão).
    ate := (p_ate + 1)::timestamp at time zone 'UTC';
  end if;
  update public.beta_inscricoes set estado = p_estado, acesso_ate = ate, decidido_em = now()
  where user_id = alvo;
  insert into public.beta_registo (admin, piloto_id, piloto, acao, acesso_ate)
  values (auth.uid(), alvo, (select nome_publico from public.profiles where id = alvo),
    case when p_estado = 'ativo' and atual = 'ativo' then 'prolongado' else p_estado end, ate);
  perform public.criar_aviso(alvo, 'beta_decisao', 'plano', jsonb_build_object('estado', p_estado));
  return true;
end $$;

create function public.beta_feedbacks(p_todos boolean default false)
returns table (id bigint, em timestamptz, nome_publico text, area text, texto text, visto_em timestamptz)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  return query
    select f.id, f.em, p.nome_publico, f.area, f.texto, f.visto_em
    from public.beta_feedback f join public.profiles p on p.id = f.user_id
    where p_todos or f.visto_em is null
    order by f.em desc
    limit 300;
end $$;

create function public.beta_feedback_visto(p_id bigint) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  update public.beta_feedback set visto_em = now() where id = p_id and visto_em is null;
  return found;
end $$;

do $$
declare f text;
begin
  foreach f in array array['inscrever_beta(text[], text, boolean)', 'minha_beta()', 'sair_beta()',
    'enviar_feedback_beta(text, text)', 'beta_lista(text)', 'beta_decidir(text, text, date)',
    'beta_feedbacks(boolean)', 'beta_feedback_visto(bigint)'] loop
    execute format('revoke execute on function public.%s from public, anon', f);
    execute format('grant execute on function public.%s to authenticated', f);
  end loop;
end $$;
revoke execute on function public.texto_limpo(text) from public, anon, authenticated;
