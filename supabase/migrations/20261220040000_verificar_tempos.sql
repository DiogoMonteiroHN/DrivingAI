-- 4.5 Verificar os tempos (plausibilidade no servidor).
--
-- As voltas são escritas pela app com a conta do piloto (RLS: o próprio insere). Quem usar
-- a API à mão consegue escrever tempos falsos. Isto NÃO impede uma volta falsa bem feita
-- (tempo plausível + ficheiro com o formato certo); apanha só o que é impossível ou
-- incoerente. Uma volta suspeita:
--   - não entra nas classificações públicas (classificacao, pistas_classificacao), no
--     desafio semanal nem nos campeonatos;
--   - aparece ao Super Admin com os motivos (desafio, campeonatos e uma lista nova para as
--     classificações públicas);
--   - não muda nada na licença nem nas páginas privadas do piloto (suspeita não é prova).
--
-- Motivos (códigos estáveis, o site traduz):
--   'setores'          s1 + s2 + s3 difere do tempo em mais de 10 ms (só com os três setores).
--   'velocidade'       velocidade média acima de 300 km/h no comprimento oficial da pista.
--   'sem_ficheiro'     sem caminho do ficheiro da telemetria ou o ficheiro não está no Storage.
--   'ficheiro_tamanho' tamanho do ficheiro desconhecido, menor que 10 bytes por segundo de
--                      volta (mínimo 64) ou maior que 8 MB (o máximo que a app escreve).
--   'abaixo_minimo'    (só desafio e campeonatos) abaixo do tempo mínimo escolhido pelo Super Admin.
--
-- ⚠️ LIMITES: PROPOSTA, A AFINAR COM VOLTAS REAIS. São largos de propósito (nunca "recordes"):
--   - 300 km/h de média: a volta mais rápida de sempre na F1 (Monza 2020, qualificação) teve
--     cerca de 264 km/h de média; 300 km/h está acima do possível para um F1 em qualquer
--     pista. Em ms por metro: 3600 / 300 = 12 ms/m.
--   - Comprimentos: os oficiais de cada circuito (formula1.com), ARREDONDADOS PARA BAIXO aos
--     100 m (o traçado do jogo pode ser um pouco diferente; arredondar para baixo só deixa
--     passar mais voltas). As pistas invertidas do jogo ficam com o comprimento da normal
--     (⚠️ assumido, por confirmar no jogo). Madrid (Madring): as fontes dão 5,416 e
--     5,474 km; fica o menor. Pistas sem comprimento (iRacing, ACC, ids desconhecidos) não
--     têm esta verificação.
--   - 10 bytes por segundo: o ficheiro (agent/crates/lapfile) tem uma amostra por pacote do
--     jogo (no F1 25, 10 a 60 por segundo) com distância, tempo, velocidade e pedais, em
--     zstd. Uma volta sintética perfeitamente suave a 10 Hz comprimida ao nível da app dá
--     ~52 bytes/s (medido em 21/12/2026 com o mesmo formato); dados reais têm ruído e
--     comprimem pior. 10 bytes/s fica 5× abaixo. O servidor não abre o ficheiro (só vê o
--     tamanho que o Storage registou), por isso um ficheiro inventado com o tamanho certo passa.
--   - 10 ms nos setores: os tempos são inteiros em ms; a app não envia setores hoje (vão
--     nulos), por isso a verificação só se aplica a quem os envia.
--   Limites que já existiam e continuam: tempo e setores entre 1 ms e 1 h, microssetores
--   com soma exatamente igual ao tempo (laps_microsetores_ok), ficheiro até 20 MB no bucket.
--
-- Funções que esta migração muda (guardar antes; a reposição é o ficheiro indicado):
--   classificacao(text,text,text,int,text)  → 20261220018100 (mesma assinatura e permissões)
--   pistas_classificacao(text)              → 20261220008000 (mesma assinatura e permissões)
--   desafio_voltas(bigint)                  → 20261220009000 (interna; nova coluna motivos)
--   desafio_semanal_revisao(bigint)         → 20261220009000 (nova coluna motivos)
--   campeonato_voltas(bigint)               → 20261220009100 (interna; nova coluna motivos)
--   campeonato_revisao(bigint)              → 20261220009100 (nova coluna motivos)

-- ---------------------------------------------------------------------------------------
-- Comprimento mínimo de cada pista (m). Só a base de dados lê (sem grants nem políticas).
create table public.pistas_comprimento (
  jogo text not null check (jogo in ('f1-25')),
  pista text not null check (pista ~ '^pista:[0-9]{1,5}$'),
  comprimento_min_m int not null check (comprimento_min_m between 1000 and 30000),
  nome text not null check (length(nome) between 1 and 60),
  primary key (jogo, pista)
);
alter table public.pistas_comprimento enable row level security;
comment on table public.pistas_comprimento is
  'Comprimento oficial (formula1.com) arredondado para baixo aos 100 m, para a velocidade média máxima plausível (4.5). Proposta: afinar com voltas reais.';

-- Ids do F1 25 (2026 Season Pack) como em web/src/lib/pistas.ts.
insert into public.pistas_comprimento (jogo, pista, comprimento_min_m, nome) values
  ('f1-25', 'pista:0', 5200, 'Melbourne (5,278 km)'),
  ('f1-25', 'pista:2', 5400, 'Shanghai (5,451 km)'),
  ('f1-25', 'pista:3', 5400, 'Sakhir (5,412 km)'),
  ('f1-25', 'pista:4', 4600, 'Catalunya (4,657 km)'),
  ('f1-25', 'pista:5', 3300, 'Monaco (3,337 km)'),
  ('f1-25', 'pista:6', 4300, 'Montreal (4,361 km)'),
  ('f1-25', 'pista:7', 5800, 'Silverstone (5,891 km)'),
  ('f1-25', 'pista:9', 4300, 'Hungaroring (4,381 km)'),
  ('f1-25', 'pista:10', 7000, 'Spa (7,004 km)'),
  ('f1-25', 'pista:11', 5700, 'Monza (5,793 km)'),
  ('f1-25', 'pista:12', 4900, 'Singapore (4,940 km)'),
  ('f1-25', 'pista:13', 5800, 'Suzuka (5,807 km)'),
  ('f1-25', 'pista:14', 5200, 'Abu Dhabi (5,281 km)'),
  ('f1-25', 'pista:15', 5500, 'Texas (5,513 km)'),
  ('f1-25', 'pista:16', 4300, 'Brazil (4,309 km)'),
  ('f1-25', 'pista:17', 4300, 'Austria (4,318 km)'),
  ('f1-25', 'pista:19', 4300, 'Mexico (4,304 km)'),
  ('f1-25', 'pista:20', 6000, 'Baku (6,003 km)'),
  ('f1-25', 'pista:26', 4200, 'Zandvoort (4,259 km)'),
  ('f1-25', 'pista:27', 4900, 'Imola (4,909 km)'),
  ('f1-25', 'pista:29', 6100, 'Jeddah (6,174 km)'),
  ('f1-25', 'pista:30', 5400, 'Miami (5,412 km)'),
  ('f1-25', 'pista:31', 6200, 'Las Vegas (6,201 km)'),
  ('f1-25', 'pista:32', 5400, 'Losail (5,419 km)'),
  ('f1-25', 'pista:39', 5800, 'Silverstone invertida (a da normal)'),
  ('f1-25', 'pista:40', 4300, 'Austria invertida (a da normal)'),
  ('f1-25', 'pista:41', 4200, 'Zandvoort invertida (a da normal)'),
  ('f1-25', 'pista:42', 5400, 'Madrid (5,416 ou 5,474 km)');

-- ---------------------------------------------------------------------------------------
-- Motivos de suspeita de uma volta (vazio = passa). Interna: sem execute para ninguém
-- (as funções abaixo usam-na como dono). Lê o Storage na hora: um ficheiro apagado ou
-- trocado depois conta logo.
create function public.motivos_volta_suspeita(p_volta uuid) returns text[]
language sql stable security definer set search_path = '' as $$
  select array_remove(array[
    case when l.s1_ms is not null and l.s2_ms is not null and l.s3_ms is not null and l.tempo_ms is not null
          and abs(l.s1_ms::bigint + l.s2_ms + l.s3_ms - l.tempo_ms) > 10 then 'setores' end,
    -- 300 km/h = 12 ms por metro.
    case when pc.comprimento_min_m is not null and l.tempo_ms is not null
          and l.tempo_ms::bigint < pc.comprimento_min_m::bigint * 12 then 'velocidade' end,
    case when l.ficheiro_storage is null or o.id is null then 'sem_ficheiro'
         when not coalesce(o.metadata ->> 'size' ~ '^[0-9]{1,15}$', false) then 'ficheiro_tamanho'
         when (o.metadata ->> 'size')::bigint > 8 * 1024 * 1024 then 'ficheiro_tamanho'
         -- 10 bytes por segundo de volta = tempo_ms / 100; nunca menos de 64 bytes.
         when (o.metadata ->> 'size')::bigint < greatest(64, coalesce(l.tempo_ms, 0) / 100) then 'ficheiro_tamanho'
    end
  ]::text[], null)
  from public.laps l
  join public.sessions s on s.id = l.session_id
  left join public.pistas_comprimento pc on pc.jogo = s.jogo and pc.pista = s.pista
  left join storage.objects o
    on o.bucket_id = 'laps' and l.ficheiro_storage is not null
   and o.name = substr(l.ficheiro_storage, 6)  -- tira o 'laps/'
  where l.id = p_volta
$$;
revoke execute on function public.motivos_volta_suspeita(uuid) from public, anon, authenticated;

-- Verdadeiro só se a volta existe e não tem motivos. Interna.
create function public.volta_plausivel(p_volta uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select coalesce(cardinality(public.motivos_volta_suspeita(p_volta)) = 0, false)
$$;
revoke execute on function public.volta_plausivel(uuid) from public, anon, authenticated;

-- ---------------------------------------------------------------------------------------
-- Classificações públicas: igual a 20261220018100, mais "volta plausível".
create or replace function public.classificacao(p_jogo text, p_pista text, p_condicao text default null,
  p_limite int default 50, p_nivel text default null)
returns table (posicao bigint, nome_publico text, condicao text, tempo_ms int,
  nivel text, em date)
language sql stable security definer set search_path = '' as $$
  with melhores as (
    select distinct on (p.id) p.id, p.nome_publico, public.condicao_publica(se.condicoes) as condicao,
      l.tempo_ms, se.created_at, s.mostrar_licenca, s.mostrar_datas
    from public.public_profile_settings s
    join public.profiles p on p.id = s.user_id
    join public.sessions se on se.user_id = p.id
    join public.laps l on l.session_id = se.id and l.user_id = p.id
    where s.mostrar_melhor_volta
      and se.jogo = p_jogo and se.pista = p_pista and public.pista_publica(se.jogo, se.pista)
      and (s.todas_pistas or se.pista = any(s.pistas_visiveis))
      and (p_condicao is null or public.condicao_publica(se.condicoes) = p_condicao)
      and l.valida and l.tempo_ms is not null
      and public.volta_plausivel(l.id)
      and (p_nivel is null or (s.mostrar_licenca
        and exists (select 1 from public.licenses li where li.user_id = p.id and li.nivel = p_nivel)))
    order by p.id, l.tempo_ms, se.created_at
  )
  select row_number() over (order by m.tempo_ms, m.created_at, m.nome_publico),
    m.nome_publico, m.condicao, m.tempo_ms,
    case when m.mostrar_licenca then (select l.nivel from public.licenses l where l.user_id = m.id) end,
    case when m.mostrar_datas then (m.created_at at time zone 'UTC')::date end
  from melhores m
  order by m.tempo_ms, m.created_at, m.nome_publico
  limit least(greatest(coalesce(p_limite, 50), 1), 100)
$$;

-- Pistas com classificação: só conta quem tem pelo menos uma volta que entra nela.
create or replace function public.pistas_classificacao(p_jogo text)
returns table (pista text, pilotos bigint)
language sql stable security definer set search_path = '' as $$
  select se.pista, count(distinct se.user_id)
  from public.public_profile_settings s
  join public.sessions se on se.user_id = s.user_id
  where s.mostrar_melhor_volta and se.jogo = p_jogo and public.pista_publica(se.jogo, se.pista)
    and (s.todas_pistas or se.pista = any(s.pistas_visiveis))
    and exists (select 1 from public.laps l where l.session_id = se.id and l.user_id = se.user_id
                and l.valida and l.tempo_ms is not null and public.volta_plausivel(l.id))
  group by se.pista
  order by se.pista
  limit 200
$$;

-- ---------------------------------------------------------------------------------------
-- Desafio semanal: igual a 20261220009000, com a verificação e a coluna motivos.
drop function public.desafio_semanal_revisao(bigint);
drop function public.desafio_voltas(bigint);

create function public.desafio_voltas(p_desafio bigint)
returns table (user_id uuid, tempo_ms int, quando timestamptz, numero int, suspeita boolean, motivos text[])
language sql stable security definer set search_path = '' as $$
  select x.user_id, x.tempo_ms, x.quando, x.numero, cardinality(x.motivos) > 0, x.motivos
  from (
    select l.user_id, l.tempo_ms, l.criado_em as quando, l.numero,
           public.motivos_volta_suspeita(l.id)
             || case when l.tempo_ms < d.tempo_minimo_ms then array['abaixo_minimo'] else array[]::text[] end as motivos
    from public.desafios_semanais d
    join public.sessions s
      on s.jogo = d.jogo and s.pista = d.pista and s.carro = d.carro
     and s.created_at >= public.desafio_inicio(d.semana) - interval '1 day' and s.created_at < public.desafio_fim(d.semana)
     and (s.mudada_em is null or s.mudada_em < public.desafio_fim(d.semana))
     and left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), nullif(lower(s.condicoes ->> 'inicio'), ''), 'desconhecida'), 30) = d.condicao
    join public.laps l on l.session_id = s.id and l.user_id = s.user_id
    where d.id = p_desafio
      and l.criado_em >= public.desafio_inicio(d.semana) and l.criado_em < public.desafio_fim(d.semana)
      and (l.mudada_em is null or l.mudada_em < public.desafio_fim(d.semana))
      and l.valida and l.tempo_ms is not null and l.ficheiro_storage is not null
  ) x
$$;
revoke execute on function public.desafio_voltas(bigint) from public, anon, authenticated;

create function public.desafio_semanal_revisao(p_desafio bigint)
returns table (nome_publico text, tempo_ms int, quando timestamptz, participante boolean, motivos text[])
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  select pr.nome_publico, x.tempo_ms, x.quando,
         exists (select 1 from public.desafio_participantes p where p.desafio_id = p_desafio and p.user_id = x.user_id),
         x.motivos
  from public.desafio_voltas(p_desafio) x
  join public.profiles pr on pr.id = x.user_id
  where x.suspeita
  order by x.tempo_ms
  limit 200;
end $$;
revoke execute on function public.desafio_semanal_revisao(bigint) from public, anon;
grant execute on function public.desafio_semanal_revisao(bigint) to authenticated;

-- ---------------------------------------------------------------------------------------
-- Campeonatos: igual a 20261220009100, com a verificação e a coluna motivos.
drop function public.campeonato_revisao(bigint);
drop function public.campeonato_voltas(bigint);

create function public.campeonato_voltas(p_id bigint)
returns table (numero smallint, user_id uuid, tempo_ms int, quando timestamptz, suspeita boolean, motivos text[])
language sql stable security definer set search_path = '' as $$
  select x.numero, x.user_id, x.tempo_ms, x.quando, cardinality(x.motivos) > 0, x.motivos
  from (
    select r.numero, l.user_id, l.tempo_ms, l.criado_em as quando,
           public.motivos_volta_suspeita(l.id)
             || case when l.tempo_ms < r.tempo_minimo_ms then array['abaixo_minimo'] else array[]::text[] end as motivos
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
  ) x
$$;
revoke execute on function public.campeonato_voltas(bigint) from public, anon, authenticated;

create function public.campeonato_revisao(p_id bigint)
returns table (numero smallint, nome_publico text, tempo_ms int, quando timestamptz, participante boolean, motivos text[])
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  select x.numero, pr.nome_publico, x.tempo_ms, x.quando,
         exists (select 1 from public.campeonato_participantes p where p.campeonato_id = p_id and p.user_id = x.user_id),
         x.motivos
  from public.campeonato_voltas(p_id) x
  join public.profiles pr on pr.id = x.user_id
  where x.suspeita
  order by x.numero, x.tempo_ms
  limit 200;
end $$;
revoke execute on function public.campeonato_revisao(bigint) from public, anon;
grant execute on function public.campeonato_revisao(bigint) to authenticated;

-- ---------------------------------------------------------------------------------------
-- Super Admin: voltas suspeitas que, sem a verificação, podiam entrar nas classificações
-- públicas (perfil que mostra a melhor volta, pista pública e visível, válida e com tempo),
-- chegadas nos últimos p_dias (1 a 365). As 200 mais recentes.
create function public.voltas_suspeitas_publicas(p_dias int default 30)
returns table (nome_publico text, jogo text, pista text, condicao text, tempo_ms int,
  quando timestamptz, motivos text[])
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  select p.nome_publico, se.jogo, se.pista, public.condicao_publica(se.condicoes), l.tempo_ms,
         l.criado_em, m.motivos
  from public.public_profile_settings s
  join public.profiles p on p.id = s.user_id
  join public.sessions se on se.user_id = p.id
  join public.laps l on l.session_id = se.id and l.user_id = p.id
  cross join lateral (select public.motivos_volta_suspeita(l.id) as motivos) m
  where s.mostrar_melhor_volta and public.pista_publica(se.jogo, se.pista)
    and (s.todas_pistas or se.pista = any(s.pistas_visiveis))
    and l.valida and l.tempo_ms is not null
    and l.criado_em >= now() - make_interval(days => least(greatest(coalesce(p_dias, 30), 1), 365))
    and cardinality(m.motivos) > 0
  order by l.criado_em desc
  limit 200;
end $$;
revoke execute on function public.voltas_suspeitas_publicas(int) from public, anon;
grant execute on function public.voltas_suspeitas_publicas(int) to authenticated;
