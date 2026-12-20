-- Biblioteca da comunidade no site (passo 2.8): lista de setups partilhados, com filtros, e o
-- autor só pelo nome público (nunca idade, morada, e-mail ou NIF). Leitura pública, como os
-- setups (a página /<língua>/biblioteca abre sem conta). Sem a data (diria quando o autor
-- andou, como na regra das colunas do anon).
-- A pista dos setups passa a aceitar o formato das sessões ("pista:5", o id do jogo), para
-- um setup se ligar às voltas da mesma pista.
alter table public.public_setups drop constraint public_setups_pista_check;
alter table public.public_setups add constraint public_setups_pista_check
  check (pista ~ '^[[:alnum:] .''():-]{1,60}$');

create function public.biblioteca_setups(
  p_jogo text, p_pista text default null, p_condicao text default null, p_tipo text default null,
  p_ordem text default 'tempo', p_limite int default 50
)
returns table (
  id uuid, autor text, jogo text, carro text, pista text, condicao text,
  temperatura_pista smallint, tipo text, tempo_ms int, avaliacao_media numeric,
  avaliacoes int, copias int
)
language sql stable security definer set search_path = '' as $$
  select s.id, p.nome_publico, s.jogo, s.carro, s.pista, s.condicao, s.temperatura_pista, s.tipo,
    s.tempo_ms, s.avaliacao_media, s.avaliacoes, s.copias
  from public.public_setups s
  join public.profiles p on p.id = s.user_id
  where s.jogo = p_jogo
    and (p_pista is null or s.pista = p_pista)
    and (p_condicao is null or s.condicao = p_condicao)
    and (p_tipo is null or s.tipo = p_tipo)
  order by
    case when p_ordem = 'avaliacao' then s.avaliacao_media end desc nulls last,
    case when p_ordem = 'copias' then s.copias end desc nulls last,
    s.tempo_ms asc nulls last,
    s.id
  limit least(greatest(coalesce(p_limite, 50), 1), 100)
$$;
revoke execute on function public.biblioteca_setups(text, text, text, text, text, int) from public;
grant execute on function public.biblioteca_setups(text, text, text, text, text, int) to anon, authenticated;
