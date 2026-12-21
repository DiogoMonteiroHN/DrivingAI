-- Biblioteca de setups (2.8, o que faltava): filtro "do meu nível" e o engenheiro recomendar
-- um setup da biblioteca para a pista, o carro e a condição de uma sessão do piloto.
--
-- 1. "Do meu nível": `biblioteca_setups` ganha `p_nivel`. Só entram autores que MOSTRAM a
--    licença na página pública (`public_profile_settings.mostrar_licenca`) e com esse nível;
--    os outros nunca entram, senão o filtro revelava o nível de quem o esconde. O site passa o
--    nível da licença de quem está a ver (qualquer nível válido é aceite: é informação que já
--    aparece na lista).
-- 2. "Fáceis de conduzir": FICA DE FORA. Não guardamos nenhum dado honesto para isso: a
--    avaliação (1–5) é uma nota geral, não "facilidade"; não sabemos se quem copiou chegou a
--    andar com o setup; e os tempos não são verificados. Ver o PR.
-- 3. `setup_recomendado(p_sessao)`: para uma sessão do próprio piloto (só ele), até 3 setups
--    públicos de OUTROS pilotos do mesmo jogo, pista, carro e condição (e do mesmo tipo,
--    qualificação ou corrida, quando a sessão o diz). Fora: os que já não cabem nas regras de
--    agora. Ordem: autor do mesmo nível (só se o mostra), temperatura da pista a 8 °C ou menos,
--    avaliação média (só com avaliações), tempo, id. Sem IA (não custa nada e não inventa) e sem
--    frases novas em pista: só o site. Nunca devolve ids de contas nem de voltas.
--
-- Muda a assinatura de `biblioteca_setups` (drop + create): a definição antiga está em
-- 20261220022000_biblioteca_temperatura_licenca.sql.

drop function public.biblioteca_setups(text, text, text, text, text, int, smallint, smallint);
create function public.biblioteca_setups(
  p_jogo text, p_pista text default null, p_condicao text default null, p_tipo text default null,
  p_ordem text default 'tempo', p_limite int default 50,
  p_temp_min smallint default null, p_temp_max smallint default null,
  p_nivel text default null
)
returns table (
  id uuid, autor text, jogo text, carro text, pista text, condicao text,
  temperatura_pista smallint, tipo text, tempo_ms int, avaliacao_media numeric,
  avaliacoes int, copias int, temperatura_origem text, autor_licenca text
)
language sql stable security definer set search_path = '' as $$
  select s.id, p.nome_publico, s.jogo, s.carro, s.pista, s.condicao, s.temperatura_pista, s.tipo,
    s.tempo_ms, s.avaliacao_media, s.avaliacoes, s.copias, s.temperatura_origem,
    case when coalesce(pps.mostrar_licenca, false) then l.nivel end
  from public.public_setups s
  join public.profiles p on p.id = s.user_id
  left join public.public_profile_settings pps on pps.user_id = s.user_id
  left join public.licenses l on l.user_id = s.user_id
  where s.jogo = p_jogo
    and (p_pista is null or s.pista = p_pista)
    and (p_condicao is null or s.condicao = p_condicao)
    and (p_tipo is null or s.tipo = p_tipo)
    -- Com intervalo, só setups com temperatura conhecida dentro dele.
    and (p_temp_min is null or s.temperatura_pista >= p_temp_min)
    and (p_temp_max is null or s.temperatura_pista <= p_temp_max)
    -- Com nível, só autores que mostram a licença e têm esse nível.
    and (p_nivel is null or (coalesce(pps.mostrar_licenca, false) and l.nivel = p_nivel))
  order by
    case when p_ordem = 'avaliacao' then s.avaliacao_media end desc nulls last,
    case when p_ordem = 'copias' then s.copias end desc nulls last,
    s.tempo_ms asc nulls last,
    s.id
  limit least(greatest(coalesce(p_limite, 50), 1), 100)
$$;
revoke execute on function public.biblioteca_setups(text, text, text, text, text, int, smallint, smallint, text) from public;
grant execute on function public.biblioteca_setups(text, text, text, text, text, int, smallint, smallint, text) to anon, authenticated;

-- 3. Recomendação para uma sessão do piloto ------------------------------------------------
create function public.setup_recomendado(p_sessao uuid)
returns table (
  id uuid, autor text, condicao text, tipo text, temperatura_pista smallint,
  temperatura_origem text, tempo_ms int, avaliacao_media numeric, avaliacoes int, copias int,
  autor_licenca text, mesmo_nivel boolean, temperatura_perto boolean, estado_regras text
)
language plpgsql stable security definer set search_path = '' as $$
declare
  uid uuid := (select auth.uid());
  sess record;
  cond text;
  tipo_s text;
  temp_s numeric;
  meu_nivel text;
begin
  if uid is null then
    return;
  end if;
  -- Só uma sessão do próprio (a de outro piloto dá vazio, como uma que não existe).
  select s.jogo, s.pista, s.carro, s.tipo_sessao, s.condicoes into sess
    from public.sessions s where s.id = p_sessao and s.user_id = uid;
  if not found then
    return;
  end if;
  cond := public.condicao_publica(sess.condicoes);
  if cond is null then
    return;  -- Sem condição conhecida não se recomenda (um setup de seco à chuva, não).
  end if;
  tipo_s := case sess.tipo_sessao
    when 'qualificacao' then 'qualificacao'
    when 'corrida' then 'corrida'
    when 'sprint' then 'corrida'
    else null end;
  if jsonb_typeof(sess.condicoes -> 'temperatura_pista') = 'number' then
    temp_s := (sess.condicoes ->> 'temperatura_pista')::numeric;
    if temp_s not between -10 and 70 then
      temp_s := null;
    end if;
  end if;
  select l.nivel into meu_nivel from public.licenses l where l.user_id = uid;

  return query
  with c as (
    select s.id, p.nome_publico, s.condicao, s.tipo, s.temperatura_pista, s.temperatura_origem,
      s.tempo_ms, s.avaliacao_media, s.avaliacoes, s.copias,
      case when coalesce(pps.mostrar_licenca, false) then l.nivel end as nivel_publico,
      public.estado_regras_setup(s.id) as estado
    from public.public_setups s
    join public.profiles p on p.id = s.user_id
    left join public.public_profile_settings pps on pps.user_id = s.user_id
    left join public.licenses l on l.user_id = s.user_id
    where s.jogo = sess.jogo and s.pista = sess.pista and s.carro = sess.carro
      and s.condicao = cond
      and (tipo_s is null or s.tipo = tipo_s)
      and s.user_id <> uid
  )
  select c.id, c.nome_publico, c.condicao, c.tipo, c.temperatura_pista, c.temperatura_origem,
    c.tempo_ms, c.avaliacao_media, c.avaliacoes, c.copias, c.nivel_publico,
    coalesce(meu_nivel is not null and c.nivel_publico = meu_nivel, false),
    coalesce(temp_s is not null and c.temperatura_pista is not null
             and abs(c.temperatura_pista - temp_s) <= 8, false),
    c.estado
  from c
  where c.estado is distinct from 'fora_das_regras'
  order by
    coalesce(meu_nivel is not null and c.nivel_publico = meu_nivel, false) desc,
    coalesce(temp_s is not null and c.temperatura_pista is not null
             and abs(c.temperatura_pista - temp_s) <= 8, false) desc,
    case when c.avaliacoes > 0 then c.avaliacao_media end desc nulls last,
    c.tempo_ms asc nulls last,
    c.id
  limit 3;
end $$;
revoke execute on function public.setup_recomendado(uuid) from public, anon;
grant execute on function public.setup_recomendado(uuid) to authenticated;
