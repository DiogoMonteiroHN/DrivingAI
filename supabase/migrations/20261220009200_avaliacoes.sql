-- Avaliação após 30 dias, só com testemunhos verdadeiros (passo 4.10, PLANO §4.26).
--
-- Decisões (as mais conservadoras; registadas em docs/ESTADO.md):
-- - Pede-se a TODOS os pilotos 30 dias depois da primeira sessão enviada (não "a quem gosta").
--   A resposta pode ser negativa e conta sempre na média. "Agora não" adia 3 dias; nunca
--   bloqueia nada (regras da UE para avaliações).
-- - Sem prémios, descontos nem vantagens por avaliar (nem por avaliar bem).
-- - Os números que acompanham a avaliação são calculados aqui, a partir das voltas do
--   piloto (jogo, pista, carro e condição onde mais andou: a melhor volta da primeira semana
--   e a melhor de sempre). O piloto não os escreve aqui, mas as voltas são enviadas pela app
--   com o token dele, por isso NÃO estão verificadas: só contam voltas com o caminho do
--   ficheiro da telemetria preenchido (não se confirma que o ficheiro existe) e nunca mudadas
--   depois de chegarem (laps.mudada_em, sessions.mudada_em, do
--   20261220009000), e uma melhoria acima de 10 % não se mostra (pouco plausível). Antes de
--   publicar no site, o Super Admin revê. Apagar voltas não deixa marca: quem apagar a melhor
--   volta da 1.ª semana aumenta a melhoria (até aos 10 %). Sem melhoria, nenhum número.
-- - Mostrar no site é uma escolha à parte, desligada por defeito, e só com o nome público
--   (sem nome verdadeiro nem foto: a foto ainda não existe no perfil). Publicar no site
--   ainda não está feito ("em preparação"); o consentimento fica guardado com a data.
-- - Só o próprio lê e muda a sua avaliação; o Super Admin (com 2FA) vê todas e a média.
-- - Quem já avaliou pode sempre mudar a avaliação e tirar a autorização (mesmo que tenha
--   apagado as sessões antigas). A data do consentimento renova-se quando o que foi
--   autorizado muda (estrelas, frase ou números).
-- - A política de privacidade ainda não fala de avaliações: acrescentar antes de publicar.
-- - O ecrã na app do Windows: em preparação (por agora, aviso no painel).

create table public.avaliacoes (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  estrelas smallint not null check (estrelas between 1 and 5),
  frase text check (length(frase) between 1 and 500),
  -- {pista, carro, condicao, antes_ms, agora_ms}: calculado pela base de dados.
  melhoria jsonb check (melhoria is null or pg_column_size(melhoria) < 1024),
  mostrar_no_site boolean not null default false,
  consentimento_em timestamptz,
  criado_em timestamptz not null default now(),
  atualizado_em timestamptz not null default now()
);
alter table public.avaliacoes enable row level security;
grant select on public.avaliacoes to authenticated;
create policy "avaliacao: o próprio lê" on public.avaliacoes for select to authenticated
  using (user_id = (select auth.uid()));
-- Escrever só pelas funções (os números não podem vir do browser).

create table public.avaliacao_adiada (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  ate timestamptz not null,
  vezes int not null default 1
);
alter table public.avaliacao_adiada enable row level security;
-- Sem políticas nem grants: só pelas funções.

-- A melhoria real do piloto (interna).
create function public.avaliacao_melhoria(u uuid) returns jsonb
language sql stable security definer set search_path = '' as $$
  with v as (
    select s.jogo, s.pista, s.carro,
           left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), nullif(lower(s.condicoes ->> 'inicio'), ''), 'desconhecida'), 30) as condicao,
           l.criado_em as created_at, l.tempo_ms
    from public.sessions s join public.laps l on l.session_id = s.id and l.user_id = s.user_id
    where s.user_id = u and l.valida and l.tempo_ms is not null and l.ficheiro_storage is not null
      and l.mudada_em is null and s.mudada_em is null
  ),
  primeira as (select min(created_at) as t from v),
  -- O jogo, pista, carro e condição com mais voltas.
  alvo as (
    select jogo, pista, carro, condicao from v group by 1, 2, 3, 4 order by count(*) desc, 1, 2, 3, 4 limit 1
  ),
  m as (
    select a.jogo, a.pista, a.carro, a.condicao,
           (select min(v.tempo_ms) from v, primeira p
             where (v.jogo, v.pista, v.carro, v.condicao) = (a.jogo, a.pista, a.carro, a.condicao) and v.created_at < p.t + interval '7 days') as antes,
           (select min(v.tempo_ms) from v
             where (v.jogo, v.pista, v.carro, v.condicao) = (a.jogo, a.pista, a.carro, a.condicao)) as agora
    from alvo a
  )
  select jsonb_build_object('jogo', m.jogo, 'pista', m.pista, 'carro', m.carro, 'condicao', m.condicao, 'antes_ms', m.antes, 'agora_ms', m.agora)
  from m where m.antes is not null and m.agora < m.antes
    -- Mais de 10 % mais rápido não é plausível: não se mostra.
    and m.agora >= m.antes * 0.9
$$;
revoke execute on function public.avaliacao_melhoria(uuid) from public, anon, authenticated;

-- O que o painel precisa: se deve pedir a avaliação, a melhoria real e a avaliação atual.
create function public.minha_avaliacao() returns jsonb
language plpgsql stable security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
  primeira timestamptz;
  a public.avaliacoes;
  adiada timestamptz;
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  select min(s.created_at) into primeira from public.sessions s where s.user_id = u;
  select * into a from public.avaliacoes x where x.user_id = u;
  select d.ate into adiada from public.avaliacao_adiada d where d.user_id = u;
  return jsonb_build_object(
    'pode', (primeira is not null and primeira <= now() - interval '30 days') or a.user_id is not null,
    'pedir', primeira is not null and primeira <= now() - interval '30 days' and a.user_id is null
             and (adiada is null or adiada <= now()),
    'melhoria', public.avaliacao_melhoria(u),
    'avaliacao', case when a.user_id is null then null else jsonb_build_object(
      'estrelas', a.estrelas, 'frase', a.frase, 'mostrar_no_site', a.mostrar_no_site, 'atualizado_em', a.atualizado_em) end
  );
end $$;
revoke execute on function public.minha_avaliacao() from public, anon;
grant execute on function public.minha_avaliacao() to authenticated;

-- Guarda (ou muda) a avaliação. Só depois dos 30 dias. Os números são calculados aqui.
create function public.guardar_avaliacao(p_estrelas int, p_frase text, p_mostrar boolean) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
  f text := nullif(btrim(p_frase), '');
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  -- Quem já avaliou pode sempre mudar (e tirar a autorização).
  if not exists (select 1 from public.avaliacoes x where x.user_id = u) and not exists (
    select 1 from public.sessions s where s.user_id = u and s.created_at <= now() - interval '30 days'
  ) then
    return false;
  end if;
  if p_estrelas is null or p_estrelas not between 1 and 5 or length(f) > 500 then
    raise exception 'avaliacao_invalida' using errcode = 'check_violation';
  end if;
  insert into public.avaliacoes as a (user_id, estrelas, frase, melhoria, mostrar_no_site, consentimento_em)
  values (u, p_estrelas, f, public.avaliacao_melhoria(u), coalesce(p_mostrar, false),
          case when p_mostrar then now() end)
  on conflict (user_id) do update set
    estrelas = excluded.estrelas, frase = excluded.frase, melhoria = excluded.melhoria,
    mostrar_no_site = excluded.mostrar_no_site,
    -- A data do consentimento muda quando o piloto o dá (ou volta a dar); tirar apaga-a.
    -- e renova-se quando o que foi autorizado muda.
    consentimento_em = case when excluded.mostrar_no_site then
                         case when a.mostrar_no_site
                                   and (a.estrelas, a.frase, a.melhoria) is not distinct from (excluded.estrelas, excluded.frase, excluded.melhoria)
                              then a.consentimento_em else now() end
                       end,
    atualizado_em = now();
  delete from public.avaliacao_adiada d where d.user_id = u;
  return true;
end $$;
revoke execute on function public.guardar_avaliacao(int, text, boolean) from public, anon;
grant execute on function public.guardar_avaliacao(int, text, boolean) to authenticated;

-- "Agora não": volta a pedir daqui a 3 dias. Não muda mais nada.
create function public.adiar_avaliacao() returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if not exists (select 1 from public.profiles p where p.id = u) then
    return false;
  end if;
  insert into public.avaliacao_adiada as d (user_id, ate) values (u, now() + interval '3 days')
  on conflict (user_id) do update set ate = excluded.ate, vezes = d.vezes + 1;
  return true;
end $$;
revoke execute on function public.adiar_avaliacao() from public, anon;
grant execute on function public.adiar_avaliacao() to authenticated;

-- Super Admin: todas as avaliações (as negativas também) e a média de todas.
create function public.avaliacoes_admin()
returns table (nome_publico text, estrelas smallint, frase text, melhoria jsonb, mostrar_no_site boolean, atualizado_em timestamptz)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  select p.nome_publico, a.estrelas, a.frase, a.melhoria, a.mostrar_no_site, a.atualizado_em
  from public.avaliacoes a join public.profiles p on p.id = a.user_id
  order by a.atualizado_em desc
  limit 500;
end $$;
revoke execute on function public.avaliacoes_admin() from public, anon;
grant execute on function public.avaliacoes_admin() to authenticated;

create function public.avaliacoes_media()
returns table (total bigint, media numeric, por_estrelas bigint[])
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  select count(*), round(avg(a.estrelas), 2),
         array[count(*) filter (where a.estrelas = 1), count(*) filter (where a.estrelas = 2),
               count(*) filter (where a.estrelas = 3), count(*) filter (where a.estrelas = 4),
               count(*) filter (where a.estrelas = 5)]
  from public.avaliacoes a;
end $$;
revoke execute on function public.avaliacoes_media() from public, anon;
grant execute on function public.avaliacoes_media() to authenticated;

-- Para o Hub: só "pedir ou não" (sem calcular a melhoria em cada visita).
create function public.avaliacao_por_pedir() returns boolean
language sql stable security definer set search_path = '' as $$
  select (select auth.uid()) is not null
     and exists (select 1 from public.sessions s where s.user_id = (select auth.uid()) and s.created_at <= now() - interval '30 days')
     and not exists (select 1 from public.avaliacoes a where a.user_id = (select auth.uid()))
     and not exists (select 1 from public.avaliacao_adiada d where d.user_id = (select auth.uid()) and d.ate > now())
$$;
revoke execute on function public.avaliacao_por_pedir() from public, anon;
grant execute on function public.avaliacao_por_pedir() to authenticated;
