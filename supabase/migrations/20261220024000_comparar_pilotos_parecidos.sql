-- 3.6 Perfil de estilo: comparação com pilotos do mesmo nível (PLANO §6C.3), SEMPRE anónima.
--
-- Para cada pista pública do F1 25 e condição onde o piloto tem voltas válidas, compara a
-- melhor volta dele com as dos pilotos do mesmo nível de licença. Devolve só agregados do
-- grupo (número de pilotos, mediana e quartis), que não dependem de quem pergunta; nunca
-- nomes, ids ou tempos de outro piloto, nem a posição dele face a um tempo à escolha (a
-- melhor volta de quem pergunta pode ser editada pela API: uma percentagem face a ela
-- deixava reconstruir os tempos do grupo — revisão do 3.6). O site diz em que quarto do
-- grupo fica a volta do piloto, com estes quartis. Com menos de 20 pilotos no grupo, só a
-- linha do próprio, com os agregados a null (nem o número).
--
-- Quem entra no grupo (decisão do Claude, a mais conservadora; o Diogo pode alargar): só
-- pilotos que já mostram essa melhor volta e o nível em público, com as mesmas regras das
-- classificações (20261220018100): mostrar_melhor_volta, a pista nas pistas visíveis (ou
-- todas as pistas), mostrar_licenca e o mesmo nível, pistas públicas (pista_publica) e a
-- condição pública (condicao_publica). Não há opção para recusar só a comparação: assim só
-- entram tempos que o próprio piloto já tornou públicos com o nome.
--
-- Desempenho: as melhores voltas de todos vêm de uma vista materializada (uma linha por
-- piloto, pista pública e condição), atualizada de hora a hora pelo pg_cron. As definições
-- de partilha e a licença leem-se no momento: desligar a partilha tira o piloto logo. As
-- voltas novas dos outros entram no grupo até uma hora depois; as do próprio, logo.

create materialized view public.melhores_voltas_pista as
  select se.user_id, se.jogo, se.pista, public.condicao_publica(se.condicoes) as condicao,
         min(l.tempo_ms)::int as melhor_ms
  from public.sessions se
  join public.laps l on l.session_id = se.id and l.user_id = se.user_id
  where l.valida and l.tempo_ms is not null
    and public.pista_publica(se.jogo, se.pista)
    and public.condicao_publica(se.condicoes) is not null
  group by 1, 2, 3, 4;
create unique index melhores_voltas_pista_chave on public.melhores_voltas_pista (user_id, jogo, pista, condicao);
create index melhores_voltas_pista_grupo on public.melhores_voltas_pista (jogo, pista, condicao);
-- Ninguém a lê diretamente (só a função abaixo, com agregados).
revoke all on public.melhores_voltas_pista from public, anon, authenticated;

create function public.atualizar_melhores_voltas_pista() returns void
language sql security definer set search_path = '' as $$
  refresh materialized view concurrently public.melhores_voltas_pista
$$;
revoke execute on function public.atualizar_melhores_voltas_pista() from public, anon, authenticated;
grant execute on function public.atualizar_melhores_voltas_pista() to service_role;

do $$
begin
  if exists (select 1 from pg_available_extensions where name = 'pg_cron') then
    create extension if not exists pg_cron;
    execute $c$select cron.schedule('atualizar-melhores-voltas-pista', '23 * * * *',
      'select public.atualizar_melhores_voltas_pista()')$c$;
  end if;
exception when others then
  raise warning 'pg_cron indisponível: agendar atualizar_melhores_voltas_pista() à mão';
end $$;

create function public.comparar_pilotos_parecidos()
returns table (jogo text, pista text, condicao text, nivel text, minha_melhor_ms int,
  pilotos int, mediana_ms int, p25_ms int, p75_ms int)
language sql stable security definer set search_path = '' as $$
  with eu as (
    select li.user_id as id, li.nivel
    from public.licenses li
    where li.user_id = (select auth.uid())
  ),
  meus as (
    select se.jogo, se.pista, public.condicao_publica(se.condicoes) as condicao, min(l.tempo_ms) as melhor
    from eu
    join public.sessions se on se.user_id = eu.id
    join public.laps l on l.session_id = se.id and l.user_id = eu.id
    where l.valida and l.tempo_ms is not null
      and public.pista_publica(se.jogo, se.pista)
      and public.condicao_publica(se.condicoes) is not null
    group by 1, 2, 3
  ),
  grupo as (
    select m.jogo, m.pista, m.condicao, count(*)::int as n,
           percentile_cont(0.5) within group (order by v.melhor_ms) as med,
           percentile_cont(0.25) within group (order by v.melhor_ms) as q1,
           percentile_cont(0.75) within group (order by v.melhor_ms) as q3
    from meus m
    cross join eu
    join public.melhores_voltas_pista v
      on v.jogo = m.jogo and v.pista = m.pista and v.condicao = m.condicao and v.user_id <> eu.id
    join public.licenses lo on lo.user_id = v.user_id and lo.nivel = eu.nivel
    join public.public_profile_settings s on s.user_id = v.user_id
    where s.mostrar_melhor_volta and s.mostrar_licenca
      and (s.todas_pistas or v.pista = any(s.pistas_visiveis))
    group by 1, 2, 3
  )
  select m.jogo, m.pista, m.condicao, eu.nivel, m.melhor::int,
         case when g.n >= 20 then g.n end,
         case when g.n >= 20 then round(g.med::numeric)::int end,
         case when g.n >= 20 then round(g.q1::numeric)::int end,
         case when g.n >= 20 then round(g.q3::numeric)::int end
  from meus m
  cross join eu
  left join grupo g using (jogo, pista, condicao)
  -- Pela ordem do número da pista (pista:2 antes de pista:10) e da condição.
  order by m.jogo, nullif(regexp_replace(m.pista, '\D', '', 'g'), '')::int, m.condicao
$$;
revoke execute on function public.comparar_pilotos_parecidos() from public, anon;
grant execute on function public.comparar_pilotos_parecidos() to authenticated;
