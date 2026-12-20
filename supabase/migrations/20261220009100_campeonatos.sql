-- Campeonatos por país e entre países (passo 4.8, PLANO §4.22).
--
-- Decisões (as mais conservadoras; registadas em docs/ESTADO.md):
-- - O Super Admin (com 2FA) cria cada campeonato: nome, jogo, carro, países (1 = nacional;
--   2 ou mais = entre países, ex.: PT + ES), nível de licença (opcional), segurança mínima
--   (opcional), tabela de pontos e quantos pilotos de cada país somam para a seleção. E o
--   calendário: rondas sem sobreposição, com pista, condição de início, janela de tempo e
--   tempo mínimo. Depois de a primeira ronda começar, o calendário e as regras não mudam.
-- - Só entra quem tem a morada num dos países do campeonato (verificado aqui, pela morada,
--   nunca pelo browser) e, se houver, o nível de licença pedido. O país fica guardado ao
--   entrar e não muda nessa época: sair não apaga a linha (fica saiu_em) e voltar a entrar
--   mantém o país. Quem tiver, numa ronda, a morada noutro país que não o guardado não pontua
--   nessa ronda (fecha o truque de mudar a morada só para entrar e depois repô-la).
-- - Entrar é consentimento para aparecer nas classificações com o nome público e o país
--   (num campeonato por países o país faz parte do resultado). Quem sai deixa de aparecer em
--   todas, as fechadas incluídas. Nunca morada, idade, e-mail ou o id da conta. As
--   classificações só se veem com sessão (painel), não no site público.
-- - Pontos por ronda: melhor volta de cada piloto na ronda (as mesmas regras do desafio
--   semanal, 20261220009000: válida, tempo oficial, enviada pela app com o ficheiro, chegada
--   dentro da ronda, de uma sessão começada desde a véspera na pista, carro e condição da
--   ronda); voltas abaixo do tempo mínimo ficam de fora (suspeitas, para rever). Desempate na
--   ronda: quem enviou o tempo primeiro. Na geral: mais vitórias, depois quem entrou primeiro.
-- - Desqualificação por condução suja: quem tiver a segurança da licença abaixo da mínima
--   não pontua nas rondas que ainda estão abertas (só o próprio vê o aviso). Sem indicador
--   de segurança ainda (null), não se desqualifica ninguém.
-- - Fecho: quando uma ronda acaba, fechar_rondas_campeonato() (pg_cron, a cada 15 minutos)
--   guarda o resultado dela; a partir daí não muda (nem com a segurança, a morada ou voltas
--   apagadas). Apagar a conta apaga também as linhas dela nos resultados fechados.
-- - Seleções: em cada ronda, a pontuação de um país é a soma dos N melhores pilotos dele;
--   países empatados partilham o lugar. No fecho guarda-se o total de cada país (não muda
--   se alguém sair depois). Nos resultados fechados de pilotos, quem sai deixa um lugar vazio.
-- - Se o pg_cron faltar, o Super Admin vê as rondas por fechar e fecha-as à mão.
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
  -- Quando o resultado ficou guardado (fechar_rondas_campeonato).
  fechada_em timestamptz,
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
  -- Saiu (deixa de aparecer); voltar a entrar mantém o país.
  saiu_em timestamptz,
  primary key (campeonato_id, user_id)
);
create index on public.campeonato_participantes (user_id);
alter table public.campeonato_participantes enable row level security;

-- Resultados das rondas fechadas (só pelas funções; sem grants).
create table public.campeonato_resultados_fechados (
  campeonato_id bigint not null,
  numero smallint not null,
  user_id uuid not null references public.profiles (id) on delete cascade,
  posicao int not null,
  melhor_ms int not null,
  pontos int not null,
  primary key (campeonato_id, numero, user_id),
  foreign key (campeonato_id, numero) references public.campeonato_rondas (campeonato_id, numero) on delete cascade
);
alter table public.campeonato_resultados_fechados enable row level security;

-- Pontos de cada seleção nas rondas fechadas (agregado por país; só pelas funções). Ficam
-- mesmo que um piloto saia ou apague a conta depois do fecho.
create table public.campeonato_selecoes_fechadas (
  campeonato_id bigint not null,
  numero smallint not null,
  pais char(2) not null,
  pontos int not null,
  primary key (campeonato_id, numero, pais),
  foreign key (campeonato_id, numero) references public.campeonato_rondas (campeonato_id, numero) on delete cascade
);
alter table public.campeonato_selecoes_fechadas enable row level security;

-- Com sessão: os campeonatos e os calendários (não têm dados pessoais).
grant select (id, nome, jogo, carro, paises, nivel, seguranca_minima, pontos, pilotos_por_pais) on public.campeonatos to authenticated;
grant select (campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms) on public.campeonato_rondas to authenticated;
create policy "campeonatos: com sessão" on public.campeonatos for select to authenticated using (true);
create policy "rondas: com sessão" on public.campeonato_rondas for select to authenticated using (true);

-- Participação: o próprio lê; entrar e sair são pelas funções.
grant select on public.campeonato_participantes to authenticated;
create policy "campeonato: o próprio lê" on public.campeonato_participantes for select to authenticated
  using (user_id = (select auth.uid()));

-- Começou? (a primeira ronda já começou)
create function public.campeonato_comecou(p_id bigint) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.campeonato_rondas r where r.campeonato_id = p_id and r.inicio <= now())
$$;
revoke execute on function public.campeonato_comecou(bigint) from public, anon;
grant execute on function public.campeonato_comecou(bigint) to authenticated;

-- Entrar: só enquanto houver rondas por acabar, com a morada num dos países e o nível
-- pedido (se houver). Quem já entrou e saiu volta com o mesmo país (se a morada ainda for
-- desse país). Devolve 'ok' ou o motivo ('fechado', 'pais', 'nivel', 'perfil').
create function public.entrar_campeonato(p_id bigint) returns text
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
  c public.campeonatos;
  meu_pais char(2);
  antes char(2);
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
  select a.pais into meu_pais from public.addresses a where a.user_id = u;
  select x.pais into antes from public.campeonato_participantes x where x.campeonato_id = p_id and x.user_id = u;
  if antes is not null then
    if meu_pais is distinct from antes then
      return 'pais';
    end if;
    update public.campeonato_participantes x set saiu_em = null where x.campeonato_id = p_id and x.user_id = u;
    return 'ok';
  end if;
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

-- Sair: deixa de aparecer em todas as classificações; o país fica guardado.
create function public.sair_campeonato(p_id bigint) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  if (select auth.uid()) is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  update public.campeonato_participantes x set saiu_em = now()
   where x.campeonato_id = p_id and x.user_id = (select auth.uid()) and x.saiu_em is null;
  return found;
end $$;
revoke execute on function public.sair_campeonato(bigint) from public, anon;
grant execute on function public.sair_campeonato(bigint) to authenticated;

-- Voltas de cada ronda (interna: sem execute para ninguém; só as funções abaixo a usam).
-- As mesmas regras do desafio semanal (20261220009000): conta a hora a que a volta chegou;
-- voltas ou sessões mudadas depois do fim da ronda saem.
create function public.campeonato_voltas(p_id bigint)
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

-- Participantes e o seu estado agora (interna). fora: 'seguranca' (abaixo da mínima) ou
-- 'morada' (a morada já não é do país guardado); null = pontua nas rondas abertas.
create function public.campeonato_elegiveis(p_id bigint)
returns table (user_id uuid, pais char(2), nome_publico text, entrou_em timestamptz, fora text)
language sql stable security definer set search_path = '' as $$
  select p.user_id, p.pais, pr.nome_publico, p.entrou_em,
         case
           when c.seguranca_minima is not null and l.seguranca is not null and l.seguranca < c.seguranca_minima then 'seguranca'
           when a.pais is distinct from p.pais then 'morada'
         end
  from public.campeonato_participantes p
  join public.campeonatos c on c.id = p.campeonato_id
  join public.profiles pr on pr.id = p.user_id
  left join public.licenses l on l.user_id = p.user_id
  left join public.addresses a on a.user_id = p.user_id
  where p.campeonato_id = p_id and p.saiu_em is null
$$;
revoke execute on function public.campeonato_elegiveis(bigint) from public, anon, authenticated;

-- Resultado ao vivo das rondas ainda não fechadas (interna).
create function public.campeonato_resultados_vivos(p_id bigint)
returns table (numero smallint, user_id uuid, posicao int, melhor_ms int, pontos int)
language sql stable security definer set search_path = '' as $$
  with e as (
    -- Para a posição contam todos os que entraram (mesmo quem saiu depois de a ronda
    -- fechar não muda nada, porque a ronda fechada já não se calcula aqui).
    select p.user_id from public.campeonato_participantes p
    join public.campeonato_elegiveis(p_id) x on x.user_id = p.user_id
    where p.campeonato_id = p_id and x.fora is null
  ),
  v as (
    select x.numero, x.user_id, x.tempo_ms, x.quando
    from public.campeonato_voltas(p_id) x
    join e on e.user_id = x.user_id
    join public.campeonato_rondas r on r.campeonato_id = p_id and r.numero = x.numero and r.fechada_em is null
    where not x.suspeita
  ),
  melhor as (select v.numero, v.user_id, min(v.tempo_ms) as melhor from v group by 1, 2),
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
revoke execute on function public.campeonato_resultados_vivos(bigint) from public, anon, authenticated;

-- Resultados de todas as rondas (fechadas + ao vivo), só de quem não saiu (interna).
create function public.campeonato_resultados(p_id bigint)
returns table (numero smallint, user_id uuid, posicao int, melhor_ms int, pontos int)
language sql stable security definer set search_path = '' as $$
  with todos as (
    select f.numero, f.user_id, f.posicao, f.melhor_ms, f.pontos
    from public.campeonato_resultados_fechados f
    join public.campeonato_rondas r on r.campeonato_id = f.campeonato_id and r.numero = f.numero and r.fechada_em is not null
    where f.campeonato_id = p_id
    union all
    select * from public.campeonato_resultados_vivos(p_id)
  )
  select t.* from todos t
  join public.campeonato_participantes p on p.campeonato_id = p_id and p.user_id = t.user_id and p.saiu_em is null
$$;
revoke execute on function public.campeonato_resultados(bigint) from public, anon, authenticated;

-- Fecha as rondas acabadas: guarda o resultado e marca fechada_em. Corre no pg_cron.
create function public.fechar_rondas_campeonato() returns int
language plpgsql security definer set search_path = '' as $$
declare
  r record;
  n int := 0;
begin
  for r in
    select x.campeonato_id, x.numero from public.campeonato_rondas x
    where x.fim <= now() and x.fechada_em is null
    order by x.fim
    for update
  loop
    insert into public.campeonato_resultados_fechados (campeonato_id, numero, user_id, posicao, melhor_ms, pontos)
    select r.campeonato_id, v.numero, v.user_id, v.posicao, v.melhor_ms, v.pontos
    from public.campeonato_resultados_vivos(r.campeonato_id) v
    where v.numero = r.numero
    on conflict do nothing;
    -- Seleções: soma dos N melhores de cada país nesta ronda.
    insert into public.campeonato_selecoes_fechadas (campeonato_id, numero, pais, pontos)
    select r.campeonato_id, r.numero, c.p,
           coalesce((
             select sum(k.pontos) from (
               select v.pontos from public.campeonato_resultados_vivos(r.campeonato_id) v
               join public.campeonato_participantes pp on pp.campeonato_id = r.campeonato_id and pp.user_id = v.user_id
               where v.numero = r.numero and pp.pais = c.p
               order by v.pontos desc, v.posicao
               limit (select x.pilotos_por_pais from public.campeonatos x where x.id = r.campeonato_id)
             ) k
           ), 0)
    from public.campeonatos cc, unnest(cc.paises) as c (p)
    where cc.id = r.campeonato_id
    on conflict do nothing;
    update public.campeonato_rondas x set fechada_em = now()
     where x.campeonato_id = r.campeonato_id and x.numero = r.numero;
    n := n + 1;
  end loop;
  return n;
end $$;
revoke execute on function public.fechar_rondas_campeonato() from public, anon, authenticated;
grant execute on function public.fechar_rondas_campeonato() to service_role;

do $$
begin
  if exists (select 1 from pg_available_extensions where name = 'pg_cron') then
    create extension if not exists pg_cron;
    execute $c$select cron.schedule('fechar-rondas-campeonato', '*/15 * * * *',
      'select public.fechar_rondas_campeonato()')$c$;
  end if;
exception when others then
  raise warning 'pg_cron indisponível: agendar fechar_rondas_campeonato() à mão';
end $$;

-- Classificação geral (pilotos). Só com sessão. Os 200 primeiros e, se estiver fora deles,
-- a linha de quem pergunta. fora (só na linha do próprio): 'seguranca' ou 'morada'.
create function public.classificacao_campeonato(p_id bigint)
returns table (
  posicao int, nome_publico text, pais text, pontos int, rondas int, vitorias int,
  eu boolean, fora text, total int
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
    select e.user_id, e.nome_publico, e.pais, e.fora, e.entrou_em,
           coalesce(sum(r.pontos), 0)::int as pts, count(r.numero)::int as n,
           count(*) filter (where r.posicao = 1)::int as vit
    from e left join r on r.user_id = e.user_id
    group by e.user_id, e.nome_publico, e.pais, e.fora, e.entrou_em
  ),
  ord as (
    select s.*, (row_number() over (order by s.pts desc, s.vit desc, s.entrou_em, s.user_id))::int as pos,
           (count(*) over ())::int as tot
    from soma s
  )
  select o.pos, o.nome_publico, o.pais::text, o.pts, o.n, o.vit, o.user_id = u,
         case when o.user_id = u then o.fora end, o.tot
  from ord o where o.pos <= 200 or o.user_id = u
  order by o.pos;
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
  with e as (select * from public.campeonato_elegiveis(p_id)),
  -- Rondas abertas: ao vivo. Rondas fechadas: os pontos guardados no fecho.
  r as (
    select v.numero, e.pais, v.pontos,
           row_number() over (partition by v.numero, e.pais order by v.pontos desc, v.posicao) as k
    from public.campeonato_resultados_vivos(p_id) v join e on e.user_id = v.user_id
  ),
  n as (select c.pilotos_por_pais from public.campeonatos c where c.id = p_id),
  soma as (
    select c.p as pais,
           (coalesce((select sum(r.pontos) from r where r.pais = c.p and r.k <= (select pilotos_por_pais from n)), 0)
            + coalesce((select sum(f.pontos) from public.campeonato_selecoes_fechadas f where f.campeonato_id = p_id and f.pais = c.p), 0))::int as pts,
           (select count(*) from e where e.pais = c.p)::int as pil
    from public.campeonatos x, unnest(x.paises) as c (p)
    where x.id = p_id
  )
  select (rank() over (order by s.pts desc))::int, s.pais::text, s.pts, s.pil
  from soma s
  order by 1, 2;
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
  -- As rondas não se sobrepõem (a mesma volta não pode contar em duas).
  if exists (
    select 1 from public.campeonato_rondas r
    where r.campeonato_id = p_id and r.numero <> p_numero and r.inicio < p_fim and p_inicio < r.fim
  ) then
    raise exception 'rondas_sobrepostas' using errcode = 'check_violation';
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
  select (select count(*) from public.campeonato_participantes p where p.campeonato_id = p_id and p.saiu_em is null),
         (select count(*) from public.campeonato_elegiveis(p_id) e where e.fora is not null),
         (select count(*) from public.campeonato_voltas(p_id) x where x.suspeita);
end $$;
revoke execute on function public.campeonato_contagens(bigint) from public, anon;
grant execute on function public.campeonato_contagens(bigint) to authenticated;

-- Super Admin: rondas acabadas há mais de uma hora e ainda por fechar (pg_cron parado?).
create function public.campeonato_rondas_por_fechar()
returns table (campeonato_id bigint, nome text, numero smallint, fim timestamptz)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  select r.campeonato_id, c.nome, r.numero, r.fim
  from public.campeonato_rondas r join public.campeonatos c on c.id = r.campeonato_id
  where r.fechada_em is null and r.fim < now() - interval '1 hour'
  order by r.fim;
end $$;
revoke execute on function public.campeonato_rondas_por_fechar() from public, anon;
grant execute on function public.campeonato_rondas_por_fechar() to authenticated;

-- Super Admin: fechar já as rondas acabadas (o mesmo que o pg_cron faz).
create function public.fechar_rondas_campeonato_admin() returns int
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return public.fechar_rondas_campeonato();
end $$;
revoke execute on function public.fechar_rondas_campeonato_admin() from public, anon;
grant execute on function public.fechar_rondas_campeonato_admin() to authenticated;
