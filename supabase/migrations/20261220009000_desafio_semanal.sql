-- Desafio semanal da comunidade (passo 4.9, PLANO §4.23): todas as semanas a mesma pista,
-- o mesmo carro e as mesmas condições para todos, com classificação por licença e por país.
--
-- Decisões (as mais conservadoras; registadas em docs/ESTADO.md):
-- - Quem escolhe o desafio é o Super Admin (com 2FA), à mão, semana a semana. Um desafio
--   que já começou não se muda nem se apaga (as regras não mudam a meio).
-- - Semana de segunda 00:00 a segunda 00:00, em hora UTC (como o resto do painel).
-- - Só aparece na classificação quem ENTRA no desafio (consentimento explícito), com o
--   nome público. O país só aparece se o piloto o escolher ao entrar; o nível da licença só
--   se a licença dele for pública. Nunca idade, morada, e-mail ou o id da conta.
-- - A classificação só se vê com sessão (painel), não no site público.
-- - Contam só voltas válidas para o jogo, com tempo oficial e enviadas pela app com o
--   ficheiro da telemetria (ficheiro_storage), de sessões com a mesma pista, carro e
--   condição de início, chegadas dentro da semana. Voltas abaixo do tempo mínimo do desafio
--   ficam de fora como suspeitas (o Super Admin vê-as para rever).
--   ⚠️ A volta é escrita pela app com o token do piloto: alguém que use a API à mão consegue
--   escrever uma volta falsa com um caminho de ficheiro. O tempo mínimo apanha os tempos
--   impossíveis, não os plausíveis. Por isso: sem prémios (PLANO §4.1 ainda não existe).
-- - Sem prémios nem pagamentos: "em preparação".
-- - O resultado de uma semana fecha no fim dela: cada volta passa a ter a hora em que chegou
--   (laps.criado_em, escrita só pela base de dados) e a hora da última mudança do tempo,
--   da validade ou do ficheiro (laps.mudada_em); cada sessão, a hora da última mudança da
--   pista, do carro ou das condições (sessions.mudada_em). Só contam voltas que chegaram
--   dentro da semana e que não mudaram (nem a sessão) depois do fim. Uma volta enviada mais
--   tarde (ex.: a app sem internet) conta para a semana em que chegou, não em que se correu.
--   As voltas que já existiam ficam com a hora desta migração (os desafios são todos novos).
--   Apagar continua livre (direito ao apagamento): quem apaga uma volta, uma sessão ou a
--   conta depois do fim sai do resultado, e os outros sobem.

alter table public.laps add column criado_em timestamptz not null default now();
alter table public.laps add column mudada_em timestamptz;
alter table public.sessions add column mudada_em timestamptz;
-- Ninguém escreve estas colunas (não há grant); os triggers abaixo põem a hora.

create function public.marcar_volta_mudada() returns trigger
language plpgsql set search_path = '' as $$
begin
  new.criado_em := old.criado_em;
  if (new.tempo_ms, new.valida, new.ficheiro_storage, new.session_id, new.numero)
     is distinct from (old.tempo_ms, old.valida, old.ficheiro_storage, old.session_id, old.numero) then
    new.mudada_em := now();
  else
    new.mudada_em := old.mudada_em;
  end if;
  return new;
end $$;
create trigger laps_mudada before update on public.laps
  for each row execute function public.marcar_volta_mudada();

create function public.marcar_sessao_mudada() returns trigger
language plpgsql set search_path = '' as $$
begin
  if (new.jogo, new.pista, new.carro, new.condicoes, new.created_at, new.user_id)
     is distinct from (old.jogo, old.pista, old.carro, old.condicoes, old.created_at, old.user_id) then
    new.mudada_em := now();
  else
    new.mudada_em := old.mudada_em;
  end if;
  return new;
end $$;
create trigger sessions_mudada before update on public.sessions
  for each row execute function public.marcar_sessao_mudada();

-- Para encontrar depressa as voltas de uma pista e carro numa semana.
create index on public.sessions (jogo, pista, carro, created_at);

create table public.desafios_semanais (
  id bigint generated always as identity primary key,
  -- Segunda-feira em que começa (UTC).
  semana date not null unique check (extract(isodow from semana) = 1),
  jogo text not null check (jogo in ('f1-25', 'iracing')),
  pista text not null check (length(pista) between 1 and 60),
  carro text not null check (length(carro) between 1 and 60),
  condicao text not null check (condicao in ('seco', 'seco-quente', 'chuva-fraca', 'chuva-forte')),
  -- Abaixo disto a volta é suspeita (não conta; vai para revisão).
  tempo_minimo_ms int not null check (tempo_minimo_ms between 10000 and 3600000),
  -- Sem chave estrangeira: apagar a conta do admin não apaga o desafio.
  criado_por uuid not null,
  criado_em timestamptz not null default now()
);
alter table public.desafios_semanais enable row level security;

-- Quem entrou (e, com isso, aceitou aparecer na classificação pelo nome público).
create table public.desafio_participantes (
  desafio_id bigint not null references public.desafios_semanais (id) on delete cascade,
  user_id uuid not null references public.profiles (id) on delete cascade,
  mostrar_pais boolean not null default false,
  entrou_em timestamptz not null default now(),
  primary key (desafio_id, user_id)
);
create index on public.desafio_participantes (user_id);
alter table public.desafio_participantes enable row level security;

-- Início e fim da semana do desafio (UTC).
create function public.desafio_inicio(semana date) returns timestamptz
language sql immutable set search_path = '' as $$
  select (semana::timestamp at time zone 'UTC')
$$;
create function public.desafio_fim(semana date) returns timestamptz
language sql immutable set search_path = '' as $$
  select ((semana + 7)::timestamp at time zone 'UTC')
$$;
grant execute on function public.desafio_inicio(date), public.desafio_fim(date) to authenticated;

-- Os desafios: com sessão vê-se os que já começaram; o Super Admin vê também os futuros.
grant select (id, semana, jogo, pista, carro, condicao, tempo_minimo_ms) on public.desafios_semanais to authenticated;
create policy "desafios semanais: começados ou super admin" on public.desafios_semanais for select to authenticated
  using (semana <= (now() at time zone 'UTC')::date or (select public.is_super_admin()));

-- Participação: o próprio lê e sai; entrar é pela função (só enquanto o desafio corre).
grant select, delete on public.desafio_participantes to authenticated;
create policy "participantes: o próprio lê" on public.desafio_participantes for select to authenticated
  using (user_id = (select auth.uid()));
create policy "participantes: o próprio sai" on public.desafio_participantes for delete to authenticated
  using (user_id = (select auth.uid()));

-- O desafio desta semana (ou null).
create function public.desafio_semanal_atual() returns bigint
language sql stable security definer set search_path = '' as $$
  select d.id from public.desafios_semanais d
  where (select auth.uid()) is not null
    and now() >= public.desafio_inicio(d.semana) and now() < public.desafio_fim(d.semana)
$$;
revoke execute on function public.desafio_semanal_atual() from public, anon;
grant execute on function public.desafio_semanal_atual() to authenticated;

-- Entrar no desafio que está a correr (ou mudar a escolha do país). Devolve verdadeiro se
-- ficou dentro. Precisa de perfil.
create function public.entrar_desafio_semanal(p_desafio bigint, p_mostrar_pais boolean) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if p_desafio is null or p_desafio is distinct from public.desafio_semanal_atual()
     or not exists (select 1 from public.profiles p where p.id = u) then
    return false;
  end if;
  insert into public.desafio_participantes (desafio_id, user_id, mostrar_pais)
  values (p_desafio, u, coalesce(p_mostrar_pais, false))
  on conflict (desafio_id, user_id) do update set mostrar_pais = excluded.mostrar_pais;
  return true;
end $$;
revoke execute on function public.entrar_desafio_semanal(bigint, boolean) from public, anon;
grant execute on function public.entrar_desafio_semanal(bigint, boolean) to authenticated;

-- Voltas que contam (uma linha por volta), para a classificação e para as suspeitas.
-- Interna: sem execute para ninguém (só a usam as funções abaixo, como dono).
create function public.desafio_voltas(p_desafio bigint)
returns table (user_id uuid, tempo_ms int, quando timestamptz, numero int, suspeita boolean)
language sql stable security definer set search_path = '' as $$
  select l.user_id, l.tempo_ms, l.criado_em, l.numero, l.tempo_ms < d.tempo_minimo_ms
  from public.desafios_semanais d
  join public.sessions s
    on s.jogo = d.jogo and s.pista = d.pista and s.carro = d.carro
   -- A sessão começou na semana (com folga de um dia antes, para sessões longas que
   -- atravessam a meia-noite de domingo: o que conta é a hora de cada volta).
   and s.created_at >= public.desafio_inicio(d.semana) - interval '1 day' and s.created_at < public.desafio_fim(d.semana)
   and (s.mudada_em is null or s.mudada_em < public.desafio_fim(d.semana))
   and left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), nullif(lower(s.condicoes ->> 'inicio'), ''), 'desconhecida'), 30) = d.condicao
  join public.laps l on l.session_id = s.id and l.user_id = s.user_id
  where d.id = p_desafio
    and l.criado_em >= public.desafio_inicio(d.semana) and l.criado_em < public.desafio_fim(d.semana)
    and (l.mudada_em is null or l.mudada_em < public.desafio_fim(d.semana))
    and l.valida and l.tempo_ms is not null and l.ficheiro_storage is not null
$$;
revoke execute on function public.desafio_voltas(bigint) from public, anon, authenticated;

-- Classificação de um desafio que já começou: só quem entrou; filtros por país (só quem o
-- mostra) e por nível de licença (só licenças públicas). Devolve os 100 primeiros e, se
-- estiver mais abaixo, a linha de quem pergunta. melhoria_ms = primeira volta que contou
-- menos a melhor (quanto melhorou durante a semana).
create function public.classificacao_desafio_semanal(p_desafio bigint, p_pais text default null, p_nivel text default null)
returns table (
  posicao int, nome_publico text, melhor_ms int, voltas int, melhoria_ms int,
  pais text, nivel text, eu boolean, total int
)
language plpgsql stable security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if not exists (
    select 1 from public.desafios_semanais d
    where d.id = p_desafio and now() >= public.desafio_inicio(d.semana)
  ) then
    return;
  end if;
  return query
  with v as (
    select x.* from public.desafio_voltas(p_desafio) x
    join public.desafio_participantes p on p.desafio_id = p_desafio and p.user_id = x.user_id
    where not x.suspeita
  ),
  por_piloto as (
    select v.user_id, min(v.tempo_ms) as melhor, count(*)::int as n,
           (array_agg(v.tempo_ms order by v.quando, v.numero))[1] - min(v.tempo_ms) as melhoria
    from v group by v.user_id
  ),
  -- Desempate: quem enviou primeiro a melhor volta (hora de chegada da volta).
  quando_melhor as (
    select v.user_id, min(v.quando) as quando
    from v join por_piloto pp on pp.user_id = v.user_id and v.tempo_ms = pp.melhor
    group by v.user_id
  ),
  visiveis as (
    select pp.user_id, pr.nome_publico, pp.melhor, pp.n, pp.melhoria, qm.quando,
           case when p.mostrar_pais then a.pais::text end as pais,
           case when public.licenca_publica(pp.user_id) then l.nivel end as nivel
    from por_piloto pp
    join quando_melhor qm on qm.user_id = pp.user_id
    join public.desafio_participantes p on p.desafio_id = p_desafio and p.user_id = pp.user_id
    join public.profiles pr on pr.id = pp.user_id
    left join public.addresses a on a.user_id = pp.user_id
    left join public.licenses l on l.user_id = pp.user_id
  ),
  filtrados as (
    select * from visiveis vi
    where (p_pais is null or vi.pais = upper(p_pais))
      and (p_nivel is null or vi.nivel = p_nivel)
  ),
  ordenados as (
    select f.*, (row_number() over (order by f.melhor, f.quando, f.nome_publico))::int as pos,
           (count(*) over ())::int as tot
    from filtrados f
  )
  select o.pos, o.nome_publico, o.melhor, o.n, o.melhoria::int, o.pais, o.nivel, o.user_id = u, o.tot
  from ordenados o
  where o.pos <= 100 or o.user_id = u
  order by o.pos;
end $$;
revoke execute on function public.classificacao_desafio_semanal(bigint, text, text) from public, anon;
grant execute on function public.classificacao_desafio_semanal(bigint, text, text) to authenticated;

-- ---------------------------------------------------------------------------------------
-- Super Admin
-- ---------------------------------------------------------------------------------------

-- Cria ou muda o desafio de uma semana que ainda não começou.
create function public.definir_desafio_semanal(
  p_semana date, p_jogo text, p_pista text, p_carro text, p_condicao text, p_tempo_minimo_ms int
) returns bigint
language plpgsql security definer set search_path = '' as $$
declare
  novo bigint;
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  if p_semana is null or public.desafio_inicio(p_semana) <= now() then
    raise exception 'semana_ja_comecou' using errcode = 'check_violation';
  end if;
  insert into public.desafios_semanais (semana, jogo, pista, carro, condicao, tempo_minimo_ms, criado_por)
  values (p_semana, p_jogo, p_pista, p_carro, p_condicao, p_tempo_minimo_ms, (select auth.uid()))
  on conflict (semana) do update
    set jogo = excluded.jogo, pista = excluded.pista, carro = excluded.carro, condicao = excluded.condicao,
        tempo_minimo_ms = excluded.tempo_minimo_ms, criado_por = excluded.criado_por, criado_em = now()
  returning id into novo;
  return novo;
end $$;
revoke execute on function public.definir_desafio_semanal(date, text, text, text, text, int) from public, anon;
grant execute on function public.definir_desafio_semanal(date, text, text, text, text, int) to authenticated;

-- Apaga o desafio de uma semana que ainda não começou.
create function public.apagar_desafio_semanal(p_semana date) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  if p_semana is null or public.desafio_inicio(p_semana) <= now() then
    raise exception 'semana_ja_comecou' using errcode = 'check_violation';
  end if;
  delete from public.desafios_semanais d where d.semana = p_semana;
  return found;
end $$;
revoke execute on function public.apagar_desafio_semanal(date) from public, anon;
grant execute on function public.apagar_desafio_semanal(date) to authenticated;

-- Para rever: participantes, voltas que contam e voltas suspeitas (abaixo do tempo mínimo,
-- de quem entrou ou não), com o nome público e o tempo. Só o Super Admin.
create function public.desafio_semanal_revisao(p_desafio bigint)
returns table (nome_publico text, tempo_ms int, quando timestamptz, participante boolean)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  select pr.nome_publico, x.tempo_ms, x.quando,
         exists (select 1 from public.desafio_participantes p where p.desafio_id = p_desafio and p.user_id = x.user_id)
  from public.desafio_voltas(p_desafio) x
  join public.profiles pr on pr.id = x.user_id
  where x.suspeita
  order by x.tempo_ms
  limit 200;
end $$;
revoke execute on function public.desafio_semanal_revisao(bigint) from public, anon;
grant execute on function public.desafio_semanal_revisao(bigint) to authenticated;

create function public.desafio_semanal_contagens(p_desafio bigint)
returns table (participantes bigint, voltas bigint, suspeitas bigint)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  select (select count(*) from public.desafio_participantes p where p.desafio_id = p_desafio),
         (select count(*) from public.desafio_voltas(p_desafio) x
            join public.desafio_participantes p on p.desafio_id = p_desafio and p.user_id = x.user_id
           where not x.suspeita),
         (select count(*) from public.desafio_voltas(p_desafio) x where x.suspeita);
end $$;
revoke execute on function public.desafio_semanal_contagens(bigint) from public, anon;
grant execute on function public.desafio_semanal_contagens(bigint) to authenticated;
