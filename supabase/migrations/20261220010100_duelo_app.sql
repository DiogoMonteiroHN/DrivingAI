-- Duelo em pista (passo 3.12, parte 2): a app pede, para a pista, carro, jogo e condição da
-- sessão em curso, a volta do colega de equipa mais rápido que partilha no duelo. As regras
-- são as de `duelo_opcoes` (os dois partilham nesta passagem pela equipa, só voltas feitas
-- em equipa, válidas, com ficheiro, condição conhecida), mas com o filtro da pista, carro,
-- jogo e condição antes do limite (numa equipa grande, o limite de `duelo_opcoes` podia
-- deixar esta pista de fora). Devolve só o caminho do ficheiro (que a RLS do Storage já deixa
-- ler a colegas; o caminho tem o id do colega, que os membros já veem em team_members) e o
-- tempo: nunca o nome do colega.
create function public.duelo_volta_app(p_jogo text, p_pista text, p_carro text, p_condicao text)
returns table (ficheiro text, tempo_ms int)
language sql stable security definer set search_path = '' as $$
  with eu as (
    select m.team_id, m.joined_at from public.team_members m
    join public.duelo_partilha d on d.team_id = m.team_id and d.user_id = m.user_id and d.criado_em >= m.joined_at
    where m.user_id = (select auth.uid()) and m.left_at is null
  ),
  colegas as (
    select m.user_id, min(greatest(m.joined_at, eu.joined_at)) as desde
    from eu
    join public.team_members m on m.team_id = eu.team_id and m.left_at is null and m.user_id <> (select auth.uid())
    join public.duelo_partilha d on d.team_id = m.team_id and d.user_id = m.user_id and d.criado_em >= m.joined_at
    group by m.user_id
  )
  select l.ficheiro_storage, l.tempo_ms
  from colegas c
  join public.sessions s on s.user_id = c.user_id and s.created_at >= c.desde
  join public.laps l on l.session_id = s.id
  where s.jogo = p_jogo and s.pista = p_pista and s.carro = p_carro
    and left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), nullif(lower(s.condicoes ->> 'inicio'), '')), 30) = p_condicao
    and l.valida and l.tempo_ms is not null and l.ficheiro_storage is not null
  order by l.tempo_ms, l.id
  limit 1
$$;
revoke execute on function public.duelo_volta_app(text, text, text, text) from public, anon;
grant execute on function public.duelo_volta_app(text, text, text, text) to authenticated;
