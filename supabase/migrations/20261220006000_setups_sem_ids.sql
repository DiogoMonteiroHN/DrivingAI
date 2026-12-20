-- Biblioteca de setups (2.8): a leitura pública deixa de mostrar o id da conta do autor e o
-- id da volta (juntavam setups da mesma conta pela API e ligavam-nos a uma volta). A página
-- só precisa do nome público e de saber se o setup é de quem está a ver: dão-nos as funções
-- abaixo, sem os ids.

-- Um setup para a página pública: os valores, o nome público do autor e se é de quem vê.
create function public.setup_publico(sid uuid)
returns table (
  id uuid, autor text, jogo text, carro text, pista text, condicao text,
  temperatura_pista smallint, tipo text, valores jsonb, tempo_ms int,
  avaliacao_media numeric, avaliacoes int, copias int, meu boolean
)
language sql stable security definer set search_path = '' as $$
  select s.id, p.nome_publico, s.jogo, s.carro, s.pista, s.condicao, s.temperatura_pista, s.tipo,
    s.valores, s.tempo_ms, s.avaliacao_media, s.avaliacoes, s.copias,
    coalesce(s.user_id = (select auth.uid()), false)
  from public.public_setups s
  join public.profiles p on p.id = s.user_id
  where s.id = sid
$$;
revoke execute on function public.setup_publico(uuid) from public;
grant execute on function public.setup_publico(uuid) to anon, authenticated;

-- Os setups que o próprio partilhou a partir destas voltas (página da sessão; não duplicar).
create function public.meus_setups_partilhados(p_laps uuid[])
returns table (lap_id uuid, id uuid)
language sql stable security definer set search_path = '' as $$
  select s.lap_id, s.id
  from public.public_setups s
  where s.user_id = (select auth.uid())
    and s.lap_id = any (p_laps[1:500])
$$;
revoke execute on function public.meus_setups_partilhados(uuid[]) from public, anon;
grant execute on function public.meus_setups_partilhados(uuid[]) to authenticated;

-- O setup é de quem pede (a regra das avaliações: nunca ao próprio). A regra deixa de ler
-- public_setups.user_id diretamente, que quem tem sessão já não pode ler.
create function public.setup_do_proprio(sid uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1 from public.public_setups s where s.id = sid and s.user_id = (select auth.uid())
  )
$$;
revoke execute on function public.setup_do_proprio(uuid) from public, anon;
grant execute on function public.setup_do_proprio(uuid) to authenticated;

drop policy "avaliacoes: a própria" on public.setup_ratings;
create policy "avaliacoes: a própria" on public.setup_ratings for all to authenticated
  using (user_id = (select auth.uid()))
  with check (
    user_id = (select auth.uid())
    and not public.setup_do_proprio(setup_id)
    and exists (
      select 1 from public.setup_copies c where c.setup_id = setup_ratings.setup_id and c.user_id = (select auth.uid())
    )
  );

-- As permissões foram dadas coluna a coluna (0800 e 3700): tiram-se coluna a coluna.
revoke select (user_id, lap_id) on public.public_setups from anon, authenticated;

-- nome_publico(id da conta) também ligava uma conta (o id vem de uma volta partilhada ou de
-- uma licença pública) aos setups dela. O site já não a usa: a página do setup tem o nome
-- por setup_publico. Fica só para uso interno (funções do próprio Postgres).
revoke execute on function public.nome_publico(uuid) from public, anon, authenticated;
