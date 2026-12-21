-- Programas de treino (3.4) passam a dar pontos para a licença (PLANO §6D: "cada programa
-- cumprido dá pontos"; §4.11: "treinos cumpridos dão pontos").
--
-- O PLANO não fixa quantos. Decisão do Claude (21/12/2026, o Diogo pode mudar): a opção mais
-- conservadora. Cada um dos 9 programas dá pontos UMA SÓ VEZ por piloto (para sempre, mesmo que
-- o volte a fazer ou que a sessão seja apagada), o mesmo valor de um "treino cumprido" (3,
-- definido em supabase/functions/_shared/licenca.ts: PONTOS.programa_cumprido, que é quem
-- manda o valor para aqui). No máximo 9 × 3 = 27 pontos no total.
--
-- Só o servidor dá os pontos: a função resumo-sessao (service role), quando a app envia o
-- resumo de uma sessão, chama atribuir_pontos_programas e depois recalcula a licença. O piloto
-- (browser ou app) não tem acesso a nenhuma destas funções nem escreve em license_events.
-- Os critérios são os da página "Treino" e do programa do dia (programa_feito_na_sessao e
-- programa_extra_na_sessao, sem mudanças), sobre as mesmas últimas 100 sessões com voltas.
--
-- ⚠️ Tal como os tempos e os resumos, as voltas vêm da app com a conta do piloto (não são
--    verificadas); por isso o valor é pequeno e cada programa só conta uma vez.
--
-- Muda: license_events (coluna `programa`, tipo 'programa_cumprido', índice único por piloto e
-- programa), licenses (coluna programas_ate), resumos_para_licenca (create or replace, a partir
-- da 20261220002600: junta os programas à lista, por ordem de tempo) e gravar_licenca (passa a
-- ter p_programas; a de 6 argumentos é substituída). Nova: atribuir_pontos_programas.

-- 1. Os pontos de cada programa ficam no histórico da licença, uma linha por piloto e programa.
alter table public.license_events add column programa text check (programa in (
  'reconhecimento', 'limites', 'consistencia', 'qualificacao', 'simulacao', 'pneus', 'travagem', 'setupAB', 'chuva'
));
alter table public.license_events drop constraint license_events_tipo_check;
alter table public.license_events add constraint license_events_tipo_check check (
  tipo in ('corrida_limpa', 'treino_cumprido', 'incidente_causado', 'contacto', 'volta_apagada', 'penalizacao',
           'programa_cumprido')
);
-- Um evento de programa tem sempre o programa e pontos positivos; os outros nunca têm programa.
alter table public.license_events add constraint license_events_programa_coerente check (
  (tipo = 'programa_cumprido') = (programa is not null) and (programa is null or pontos > 0)
);
-- Os mesmos pontos nunca duas vezes pelo mesmo programa (também com pedidos em paralelo).
create unique index license_events_programa_uma_vez on public.license_events (user_id, programa)
  where programa is not null;

-- 2. Dá os pontos dos programas que o piloto já cumpriu e que ainda não deram pontos. Devolve
-- quantos programas deram pontos agora. A sessão guardada é a primeira (por data) que o
-- cumpriu, como na página "Treino". Só o servidor (service role) a chama.
create function public.atribuir_pontos_programas(p_user uuid, p_pontos int) returns int
language plpgsql security definer set search_path = '' as $$
declare
  prog text;
  s record;
  feito boolean;
  novo bigint;
  n int := 0;
begin
  if p_user is null or p_pontos is null or p_pontos not between 1 and 10 then
    return 0;
  end if;
  -- Já deu pontos por todos: nada a medir (o caso normal ao fim de algum tempo).
  if (select count(*) from public.license_events e
       where e.user_id = p_user and e.programa is not null) >= 9 then
    return 0;
  end if;
  -- Medir os programas custa (até 100 sessões por programa): no máximo 60 vezes por dia e
  -- por piloto (a função é chamada em cada resumo, também nos repetidos).
  if not public.subir_limite('programas:' || p_user::text, interval '1 day', 60) then
    return 0;
  end if;
  foreach prog in array array['reconhecimento', 'limites', 'consistencia', 'qualificacao', 'simulacao',
                              'pneus', 'travagem', 'setupAB', 'chuva'] loop
    if exists (select 1 from public.license_events e where e.user_id = p_user and e.programa = prog) then
      continue;
    end if;
    if prog in ('travagem', 'setupAB', 'chuva') and not public.programa_extra_disponivel(p_user, prog) then
      continue;
    end if;
    for s in
      select u.id from (
        select x.id, x.created_at from public.sessions x
         where x.user_id = p_user and exists (select 1 from public.laps l where l.session_id = x.id)
         order by x.created_at desc limit 100) u
       order by u.created_at, u.id
    loop
      feito := case when prog in ('travagem', 'setupAB', 'chuva')
                    then public.programa_extra_na_sessao(prog, s.id) is not null
                    else public.programa_feito_na_sessao(prog, s.id) end;
      if feito then
        novo := null;
        insert into public.license_events (user_id, session_id, tipo, pontos, programa)
        values (p_user, s.id, 'programa_cumprido', p_pontos, prog)
        on conflict (user_id, programa) where programa is not null do nothing
        returning id into novo;
        if novo is not null then
          n := n + 1;
        end if;
        exit;
      end if;
    end loop;
  end loop;
  return n;
end $$;
revoke execute on function public.atribuir_pontos_programas(uuid, int) from public, anon, authenticated;
grant execute on function public.atribuir_pontos_programas(uuid, int) to service_role;

-- 3. Os resumos para a licença passam a trazer os programas (como itens da lista, por ordem
-- de tempo, sem km nem contagens, com o evento 'programa_cumprido') e quantos são.
create or replace function public.resumos_para_licenca(p_user uuid) returns jsonb
language sql stable security definer set search_path = '' as $$
  with itens as (
    select r.criado_em, 0 as ordem, r.id, jsonb_build_object(
      'dia', to_char(r.criado_em at time zone 'UTC', 'YYYY-MM-DD'),
      'tipo', r.tipo, 'km', r.km, 'incidentes', r.incidentes, 'contactos', r.contactos,
      'saidas_pista', r.saidas_pista, 'acidentes_causados', r.acidentes_causados,
      'penalizacoes', r.penalizacoes, 'eventos', to_jsonb(r.eventos)
    ) as j
    from public.session_summaries r where r.user_id = p_user
    union all
    select e.criado_em, 1, e.id, jsonb_build_object(
      'dia', to_char(e.criado_em at time zone 'UTC', 'YYYY-MM-DD'),
      'tipo', 'programa', 'km', 0, 'incidentes', 0, 'contactos', 0, 'saidas_pista', 0,
      'acidentes_causados', 0, 'penalizacoes', 0, 'eventos', jsonb_build_array('programa_cumprido')
    )
    from public.license_events e where e.user_id = p_user and e.programa is not null
  )
  select jsonb_build_object(
    'ate', (select coalesce(max(r.id), 0) from public.session_summaries r where r.user_id = p_user),
    'programas', (select count(*) from itens where ordem = 1),
    'lista', coalesce((select jsonb_agg(j order by criado_em, ordem, id) from itens), '[]'::jsonb)
  )
$$;

-- 4. A licença guardada lembra-se de quantos programas já contou: um cálculo com menos resumos
-- OU menos programas do que o guardado não o substitui (dois pedidos cruzados nunca tiram
-- pontos que já lá estão; o seguinte recálculo junta tudo). Sem p_programas (a função
-- resumo-sessao antiga, com 6 argumentos) só se compara os resumos e programas_ate fica: a
-- licença nunca fica parada se a função voltar à versão anterior.
alter table public.licenses add column programas_ate int not null default 0;

drop function public.gravar_licenca(uuid, bigint, text, int, int, int);
create function public.gravar_licenca(
  p_user uuid, p_ate bigint, p_nivel text, p_pontos int, p_seguranca int, p_corridas int, p_programas int default null
)
returns void
language sql security definer set search_path = '' as $$
  insert into public.licenses (user_id, nivel, pontos, seguranca, corridas_limpas, resumo_ate, programas_ate, atualizado_em)
  values (p_user, p_nivel, greatest(p_pontos, 0), p_seguranca, greatest(p_corridas, 0), p_ate,
          greatest(coalesce(p_programas, 0), 0), now())
  on conflict (user_id) do update set nivel = excluded.nivel, pontos = excluded.pontos,
    seguranca = excluded.seguranca, corridas_limpas = excluded.corridas_limpas,
    resumo_ate = excluded.resumo_ate,
    programas_ate = coalesce(p_programas, public.licenses.programas_ate), atualizado_em = now()
  where public.licenses.resumo_ate <= excluded.resumo_ate
    and (p_programas is null or public.licenses.programas_ate <= p_programas)
$$;
revoke execute on function public.gravar_licenca(uuid, bigint, text, int, int, int, int) from public, anon, authenticated;
grant execute on function public.gravar_licenca(uuid, bigint, text, int, int, int, int) to service_role;
