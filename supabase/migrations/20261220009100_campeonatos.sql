-- Campeonatos por país e entre países (passo 4.8, PLANO §4.22).
--
-- Decisões (as mais conservadoras; registadas em docs/ESTADO.md):
-- - O Super Admin (com 2FA) cria cada campeonato: nome, jogo, carro, países (1 = nacional;
--   2 ou mais = entre países, ex.: PT + ES), nível de licença (opcional), segurança mínima
--   (opcional), tabela de pontos e quantos pilotos de cada país somam para a seleção. E o
--   calendário: rondas com pista, condição de início, janela de tempo e tempo mínimo.
--   Depois de a primeira ronda começar, nada muda (as regras não mudam a meio da época).
-- - Só entra quem tem a morada num dos países do campeonato (verificado aqui, pela morada,
--   nunca pelo browser) e, se houver, o nível de licença pedido. O país fica guardado ao
--   entrar: mudar de morada não muda a seleção nesta época (PLANO §4.21).
-- - Entrar é consentimento para aparecer nas classificações com o nome público e o país
--   (num campeonato por países o país faz parte do resultado). Nunca morada, idade, e-mail
--   ou o id da conta. As classificações só se veem com sessão (painel), não no site público.
-- - Pontos por ronda: melhor volta de cada piloto na ronda (as mesmas regras do desafio
--   semanal: válida, tempo oficial, enviada pela app com o ficheiro, sessão começada na
--   pista, carro e condição da ronda, dentro da janela); voltas abaixo do tempo mínimo
--   ficam de fora (suspeitas, para rever). Desempate: quem enviou o tempo primeiro.
-- - Seleções: em cada ronda, a pontuação de um país é a soma dos N melhores pilotos dele.
-- - Desqualificação por condução suja: quem tiver a segurança da licença abaixo da mínima
--   do campeonato fica fora das classificações (só o próprio vê que está fora e porquê).
--   Sem indicador de segurança ainda (null), não se desqualifica ninguém.
-- - Campeonatos por região/distrito: em preparação (a região da morada é texto livre).
-- - Prémios: em preparação (sem pagamentos; e as voltas são escritas pela app com o token
--   do piloto, por isso o anti-batota ainda não chega para prémios).

create table public.campeonatos (
  id bigint generated always as identity primary key,
  nome text not null check (length(nome) between 3 and 80),
  jogo text not null check (jogo in ('f1-25', 'iracing')),
  carro text not null check (length(carro) between 1 and 60),
  paises char(2)[] not null check (cardinality(paises) between 1 and 30 and array_position(paises, null) is null),
  nivel text check (nivel in ('kart', 'iniciacao', 'nacional', 'internacional-c', 'internacional-b', 'internacional-a', 'elite')),
  seguranca_minima smallint check (seguranca_minima between 0 and 100),
  pontos int[] not null default '{25,18,15,12,10,8,6,4,2,1}'
    check (cardinality(pontos) between 1 and 50 and array_position(pontos, null) is null and 0 <= all (pontos) and 1000 >= all (pontos)),
  pilotos_por_pais smallint not null default 3 check (pilotos_por_pais between 1 and 20),
  -- Sem chave estrangeira: apagar a conta do admin não apaga o campeonato.
  criado_por uuid not null,
  criado_em timestamptz not null default now()
);
alter table public.campeonatos enable row level security;

create table public.campeonato_rondas (
  campeonato_id bigint not null references public.campeonatos (id) on delete cascade,
  numero smallint not null check (numero between 1 and 50),
  pista text not null check (length(pista) between 1 and 60),
  condicao text not null check (condicao in ('seco', 'seco-quente', 'chuva-fraca', 'chuva-forte')),
  inicio timestamptz not null,
  fim timestamptz not null,
  tempo_minimo_ms int not null check (tempo_minimo_ms between 10000 and 3600000),
  primary key (campeonato_id, numero),
  check (fim > inicio and fim - inicio <= interval '31 days')
);
alter table public.campeonato_rondas enable row level security;

create table public.campeonato_participantes (
  campeonato_id bigint not null references public.campeonatos (id) on delete cascade,
  user_id uuid not null references public.profiles (id) on delete cascade,
  -- O país da morada quando entrou (a seleção não muda a meio da época).
  pais char(2) not null,
  entrou_em timestamptz not null default now(),
  primary key (campeonato_id, user_id)
);
create index on public.campeonato_participantes (user_id);
alter table public.campeonato_participantes enable row level security;

-- Com sessão: os campeonatos e os calendários (não têm dados pessoais).
grant select (id, nome, jogo, carro, paises, nivel, seguranca_minima, pontos, pilotos_por_pais) on public.campeonatos to authenticated;
grant select on public.campeonato_rondas to authenticated;
create policy "campeonatos: com sessão" on public.campeonatos for select to authenticated using (true);
create policy "rondas: com sessão" on public.campeonato_rondas for select to authenticated using (true);

-- Participação: o próprio lê e sai; entrar é pela função.
grant select, delete on public.campeonato_participantes to authenticated;
create policy "campeonato: o próprio lê" on public.campeonato_participantes for select to authenticated
  using (user_id = (select auth.uid()));
create policy "campeonato: o próprio sai" on public.campeonato_participantes for delete to authenticated
  using (user_id = (select auth.uid()));

-- Começou? (a primeira ronda já começou)
create function public.campeonato_comecou(p_id bigint) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.campeonato_rondas r where r.campeonato_id = p_id and r.inicio <= now())
$$;
revoke execute on function public.campeonato_comecou(bigint) from public, anon;
grant execute on function public.campeonato_comecou(bigint) to authenticated;

-- Entrar: só enquanto houver rondas por acabar, com a morada num dos países e o nível
-- pedido (se houver). Devolve 'ok' ou o motivo ('fechado', 'pais', 'nivel', 'perfil').
create function public.entrar_campeonato(p_id bigint) returns text
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
  c public.campeonatos;
  meu_pais char(2);
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  select * into c from public.campeonatos where id = p_id;
  if not found or not exists (
    select 1 from public.campeonato_rondas r where r.campeonato_id = p_id and r.fim > now()
  ) then
    return 'fechado';
  end if;
  if not exists (select 1 from public.profiles p where p.id = u) then
    return 'perfil';
  end if;
  if exists (select 1 from public.campeonato_participantes x where x.campeonato_id = p_id and x.user_id = u) then
    return 'ok';
  end if;
  select a.pais into meu_pais from public.addresses a where a.user_id = u;
  if meu_pais is null or not (meu_pais = any (c.paises)) then
    return 'pais';
  end if;
  if c.nivel is not null and not exists (select 1 from public.licenses l where l.user_id = u and l.nivel = c.nivel) then
    return 'nivel';
  end if;
  insert into public.campeonato_participantes (campeonato_id, user_id, pais) values (p_id, u, meu_pais);
  return 'ok';
end $$;
revoke execute on function public.entrar_campeonato(bigint) from public, anon;
grant execute on function public.entrar_campeonato(bigint) to authenticated;

-- Voltas de cada ronda (interna: sem execute para ninguém; só as funções abaixo a usam).
create function public.campeonato_voltas(p_id bigint)
-- As mesmas regras do desafio semanal (20261220009000): conta a hora a que a volta chegou;
-- voltas ou sessões mudadas depois do fim da ronda saem (o resultado da ronda fecha).
returns table (numero smallint, user_id uuid, tempo_ms int, quando timestamptz, suspeita boolean)
language sql stable security definer set search_path = '' as $$
  select r.numero, l.user_id, l.tempo_ms, l.criado_em, l.tempo_ms < r.tempo_minimo_ms
  from public.campeonatos c
  join public.campeonato_rondas r on r.campeonato_id = c.id
  join public.sessions s
    on s.jogo = c.jogo and s.pista = r.pista and s.carro = c.carro
   and s.created_at >= r.inicio - interval '1 day' and s.created_at < r.fim
   and (s.mudada_em is null or s.mudada_em < r.fim)
   and left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), nullif(lower(s.condicoes ->> 'inicio'), ''), 'desconhecida'), 30) = r.condicao
  join public.laps l on l.session_id = s.id and l.user_id = s.user_id
  where c.id = p_id and r.inicio <= now()
    and l.criado_em >= r.inicio and l.criado_em < r.fim
    and (l.mudada_em is null or l.mudada_em < r.fim)
    and l.valida and l.tempo_ms is not null and l.ficheiro_storage is not null
$$;
revoke execute on function public.campeonato_voltas(bigint) from public, anon, authenticated;

-- Quem está fora por segurança (interna).
create function public.campeonato_elegiveis(p_id bigint)
returns table (user_id uuid, pais char(2), nome_publico text, desqualificado boolean)
language sql stable security definer set search_path = '' as $$
  select p.user_id, p.pais, pr.nome_publico,
         coalesce(c.seguranca_minima is not null and l.seguranca is not null and l.seguranca < c.seguranca_minima, false)
  from public.campeonato_participantes p
  join public.campeonatos c on c.id = p.campeonato_id
  join public.profiles pr on pr.id = p.user_id
  left join public.licenses l on l.user_id = p.user_id
  where p.campeonato_id = p_id
$$;
revoke execute on function public.campeonato_elegiveis(bigint) from public, anon, authenticated;

-- Resultado de cada ronda (interna): posição e pontos dos participantes não desqualificados.
create function public.campeonato_resultados(p_id bigint)
returns table (numero smallint, user_id uuid, posicao int, melhor_ms int, pontos int)
language sql stable security definer set search_path = '' as $$
  with e as (select * from public.campeonato_elegiveis(p_id) where not desqualificado),
  v as (
    select x.numero, x.user_id, x.tempo_ms, x.quando
    from public.campeonato_voltas(p_id) x join e on e.user_id = x.user_id
    where not x.suspeita
  ),
  melhor as (
    select v.numero, v.user_id, min(v.tempo_ms) as melhor from v group by 1, 2
  ),
  quando as (
    select m.numero, m.user_id, m.melhor, min(v.quando) as quando
    from melhor m join v on v.numero = m.numero and v.user_id = m.user_id and v.tempo_ms = m.melhor
    group by 1, 2, 3
  ),
  ord as (
    select q.numero, q.user_id, q.melhor,
           (row_number() over (partition by q.numero order by q.melhor, q.quando, q.user_id))::int as pos
    from quando q
  )
  select o.numero, o.user_id, o.pos, o.melhor, coalesce((select c.pontos[o.pos] from public.campeonatos c where c.id = p_id), 0)
  from ord o
$$;
revoke execute on function public.campeonato_resultados(bigint) from public, anon, authenticated;

-- Classificação geral (pilotos). Só com sessão. Os 200 primeiros e, se estiver fora deles
-- (ou desqualificado), a linha de quem pergunta.
create function public.classificacao_campeonato(p_id bigint)
returns table (
  posicao int, nome_publico text, pais text, pontos int, rondas int, vitorias int,
  eu boolean, desqualificado boolean, total int
)
language plpgsql stable security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  return query
  with e as (select * from public.campeonato_elegiveis(p_id)),
  r as (select * from public.campeonato_resultados(p_id)),
  soma as (
    select e.user_id, e.nome_publico, e.pais, e.desqualificado,
           coalesce(sum(r.pontos), 0)::int as pts, count(r.numero)::int as n,
           count(*) filter (where r.posicao = 1)::int as vit,
           -- Desempate: mais vitórias, depois quem entrou primeiro.
           (select p.entrou_em from public.campeonato_participantes p where p.campeonato_id = p_id and p.user_id = e.user_id) as entrou
    from e left join r on r.user_id = e.user_id
    group by e.user_id, e.nome_publico, e.pais, e.desqualificado
  ),
  ord as (
    select s.*, (row_number() over (order by s.pts desc, s.vit desc, s.entrou, s.user_id))::int as pos,
           (count(*) over ())::int as tot
    from soma s where not s.desqualificado
  )
  select o.pos, o.nome_publico, o.pais::text, o.pts, o.n, o.vit, o.user_id = u, false, o.tot
  from ord o where o.pos <= 200 or o.user_id = u
  union all
  -- O próprio, se estiver desqualificado (só ele vê).
  select null::int, s.nome_publico, s.pais::text, s.pts, s.n, s.vit, true, true,
         (select count(*) from soma x where not x.desqualificado)::int
  from soma s where s.user_id = u and s.desqualificado
  order by 1 nulls last;
end $$;
revoke execute on function public.classificacao_campeonato(bigint) from public, anon;
grant execute on function public.classificacao_campeonato(bigint) to authenticated;

-- Classificação das seleções (países): em cada ronda, soma dos N melhores de cada país.
create function public.classificacao_campeonato_paises(p_id bigint)
returns table (posicao int, pais text, pontos int, pilotos int)
language plpgsql stable security definer set search_path = '' as $$
begin
  if (select auth.uid()) is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  return query
  with e as (select * from public.campeonato_elegiveis(p_id) where not desqualificado),
  r as (
    select r.numero, e.pais, r.pontos,
           row_number() over (partition by r.numero, e.pais order by r.pontos desc, r.posicao) as k
    from public.campeonato_resultados(p_id) r join e on e.user_id = r.user_id
  ),
  n as (select c.pilotos_por_pais from public.campeonatos c where c.id = p_id),
  soma as (
    select c.p as pais,
           coalesce((select sum(r.pontos) from r where r.pais = c.p and r.k <= (select pilotos_por_pais from n)), 0)::int as pts,
           (select count(*) from e where e.pais = c.p)::int as pil
    from public.campeonatos x, unnest(x.paises) as c (p)
    where x.id = p_id
  )
  select (row_number() over (order by s.pts desc, s.pais))::int, s.pais::text, s.pts, s.pil
  from soma s
  order by 1;
end $$;
revoke execute on function public.classificacao_campeonato_paises(bigint) from public, anon;
grant execute on function public.classificacao_campeonato_paises(bigint) to authenticated;

-- Resultado de uma ronda (só depois de começar): posição, nome público, país, tempo, pontos.
create function public.resultado_ronda_campeonato(p_id bigint, p_numero int)
returns table (posicao int, nome_publico text, pais text, melhor_ms int, pontos int, eu boolean)
language plpgsql stable security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  return query
  select r.posicao, e.nome_publico, e.pais::text, r.melhor_ms, r.pontos, r.user_id = u
  from public.campeonato_resultados(p_id) r
  join public.campeonato_elegiveis(p_id) e on e.user_id = r.user_id
  where r.numero = p_numero and (r.posicao <= 200 or r.user_id = u)
  order by r.posicao;
end $$;
revoke execute on function public.resultado_ronda_campeonato(bigint, int) from public, anon;
grant execute on function public.resultado_ronda_campeonato(bigint, int) to authenticated;

-- ---------------------------------------------------------------------------------------
-- Super Admin
-- ---------------------------------------------------------------------------------------

create function public.criar_campeonato(
  p_nome text, p_jogo text, p_carro text, p_paises text[], p_nivel text,
  p_seguranca_minima int, p_pontos int[], p_pilotos_por_pais int
) returns bigint
language plpgsql security definer set search_path = '' as $$
declare
  novo bigint;
  ps char(2)[];
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  select array_agg(distinct upper(x) order by upper(x)) into ps from unnest(p_paises) as x;
  if ps is null or exists (
    select 1 from unnest(ps) as x where not exists (select 1 from public.countries c where c.code = x)
  ) then
    raise exception 'pais_invalido' using errcode = 'check_violation';
  end if;
  insert into public.campeonatos (nome, jogo, carro, paises, nivel, seguranca_minima, pontos, pilotos_por_pais, criado_por)
  values (p_nome, p_jogo, p_carro, ps, p_nivel, p_seguranca_minima,
          coalesce(p_pontos, '{25,18,15,12,10,8,6,4,2,1}'), coalesce(p_pilotos_por_pais, 3), (select auth.uid()))
  returning id into novo;
  return novo;
end $$;
revoke execute on function public.criar_campeonato(text, text, text, text[], text, int, int[], int) from public, anon;
grant execute on function public.criar_campeonato(text, text, text, text[], text, int, int[], int) to authenticated;

-- Junta ou muda uma ronda, só antes de o campeonato começar e com a ronda no futuro.
create function public.definir_ronda_campeonato(
  p_id bigint, p_numero int, p_pista text, p_condicao text, p_inicio timestamptz, p_fim timestamptz, p_tempo_minimo_ms int
) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  if not exists (select 1 from public.campeonatos c where c.id = p_id) then
    raise exception 'campeonato_inexistente' using errcode = 'check_violation';
  end if;
  if public.campeonato_comecou(p_id) or p_inicio is null or p_inicio <= now() then
    raise exception 'ja_comecou' using errcode = 'check_violation';
  end if;
  insert into public.campeonato_rondas (campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms)
  values (p_id, p_numero, p_pista, p_condicao, p_inicio, p_fim, p_tempo_minimo_ms)
  on conflict (campeonato_id, numero) do update
    set pista = excluded.pista, condicao = excluded.condicao, inicio = excluded.inicio,
        fim = excluded.fim, tempo_minimo_ms = excluded.tempo_minimo_ms;
  return true;
end $$;
revoke execute on function public.definir_ronda_campeonato(bigint, int, text, text, timestamptz, timestamptz, int) from public, anon;
grant execute on function public.definir_ronda_campeonato(bigint, int, text, text, timestamptz, timestamptz, int) to authenticated;

create function public.apagar_ronda_campeonato(p_id bigint, p_numero int) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  if public.campeonato_comecou(p_id) then
    raise exception 'ja_comecou' using errcode = 'check_violation';
  end if;
  delete from public.campeonato_rondas r where r.campeonato_id = p_id and r.numero = p_numero;
  return found;
end $$;
revoke execute on function public.apagar_ronda_campeonato(bigint, int) from public, anon;
grant execute on function public.apagar_ronda_campeonato(bigint, int) to authenticated;

create function public.apagar_campeonato(p_id bigint) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  if public.campeonato_comecou(p_id) then
    raise exception 'ja_comecou' using errcode = 'check_violation';
  end if;
  delete from public.campeonatos c where c.id = p_id;
  return found;
end $$;
revoke execute on function public.apagar_campeonato(bigint) from public, anon;
grant execute on function public.apagar_campeonato(bigint) to authenticated;

-- Para rever: voltas suspeitas (abaixo do tempo mínimo da ronda) e contagens.
create function public.campeonato_revisao(p_id bigint)
returns table (numero smallint, nome_publico text, tempo_ms int, quando timestamptz, participante boolean)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  select x.numero, pr.nome_publico, x.tempo_ms, x.quando,
         exists (select 1 from public.campeonato_participantes p where p.campeonato_id = p_id and p.user_id = x.user_id)
  from public.campeonato_voltas(p_id) x
  join public.profiles pr on pr.id = x.user_id
  where x.suspeita
  order by x.numero, x.tempo_ms
  limit 200;
end $$;
revoke execute on function public.campeonato_revisao(bigint) from public, anon;
grant execute on function public.campeonato_revisao(bigint) to authenticated;

create function public.campeonato_contagens(p_id bigint)
returns table (participantes bigint, desqualificados bigint, suspeitas bigint)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  select (select count(*) from public.campeonato_participantes p where p.campeonato_id = p_id),
         (select count(*) from public.campeonato_elegiveis(p_id) e where e.desqualificado),
         (select count(*) from public.campeonato_voltas(p_id) x where x.suspeita);
end $$;
revoke execute on function public.campeonato_contagens(bigint) from public, anon;
grant execute on function public.campeonato_contagens(bigint) to authenticated;
