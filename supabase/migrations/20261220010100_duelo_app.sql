-- Duelo em pista (passo 3.12, parte 2): a app pede, para a pista, carro, jogo e condição da
-- sessão em curso, a volta do colega de equipa mais rápido que partilha no duelo (as mesmas
-- regras de `duelo_opcoes`: os dois partilham, só voltas feitas em equipa, condição
-- conhecida). Devolve só o caminho do ficheiro da volta (que a RLS do Storage já deixa ler a
-- colegas) e o tempo: nunca o nome nem o id do colega (a voz não os diz).
create function public.duelo_volta_app(p_jogo text, p_pista text, p_carro text, p_condicao text)
returns table (ficheiro text, tempo_ms int)
language sql stable security definer set search_path = '' as $$
  select l.ficheiro_storage, o.colega_ms
  from public.team_members m
  cross join lateral public.duelo_opcoes(m.team_id) o
  join public.laps l on l.id = o.volta_colega
  where m.user_id = (select auth.uid()) and m.left_at is null
    and o.jogo = p_jogo and o.pista = p_pista and o.carro = p_carro and o.condicao = p_condicao
    and l.ficheiro_storage is not null
  order by o.colega_ms, l.id
  limit 1
$$;
revoke execute on function public.duelo_volta_app(text, text, text, text) from public, anon;
grant execute on function public.duelo_volta_app(text, text, text, text) to authenticated;
