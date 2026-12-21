-- Programas de treino livre (3.4), parte que faltava: calibração da travagem, setup A/B e chuva
-- (PLANO §6D). Como o de pneus (#335): o objetivo mede-se com a telemetria que já guardamos,
-- nada inventado. Os critérios vivem só aqui (o site lê-os por `meus_programas_extra`, não os
-- recalcula), por isso não entram no teste de equivalência do site.
--
-- O que se mede, numa só sessão, e com que dados:
-- - travagem: numa curva, 5 voltas que contam com números seguidos, cada uma a começar a
--   travar pelo menos 1 m mais tarde do que a anterior e pelo menos 10 m mais tarde no total
--   (corner_metrics.travagem_m: metros desde a meta onde começa a travagem; a numeração das
--   curvas é fixa dentro da sessão). E acima do ruído dessa curva na sessão: a base são as
--   voltas que contam com essa curva ANTES do bloco (pelo menos 3; as de depois não contam,
--   para quem continua a travar no ponto novo não falhar); a média das 5 tem de ficar
--   max(5 m, 2 desvios-padrão da base) depois da média da base, e a última max(10 m, 3 desvios).
--   Sem isto, a variação normal entre voltas (3–5 m) dava o programa como feito por acaso
--   (medido pela revisão com pontos ao acaso). Mede o ponto de travagem a avançar com as
--   voltas a contar (sem sair dos limites). NÃO mede a pressão no pedal ao longo da travagem nem "até onde o
--   piloto trava com confiança": isso fica para quando se analisar o ficheiro da volta.
-- - setupAB: dois setups na mesma sessão, cada um em pelo menos 3 voltas que contam, que
--   diferem num só item (lap_setups.setup; os 4 pneus_psi contam como um item; o combustível
--   não conta, porque pode ser o do carro e não o do setup: ⚠️ por confirmar no código da app).
--   Mede que se fez o teste; NÃO diz qual dos setups foi melhor (isso é o 3.10).
--   A repartição dos travões e os diferenciais mudam-se em pista: 3 voltas para cada lado
--   dessa mudança também contam como teste A/B.
-- - chuva: 5 voltas que contam com números seguidos em molhado: com pneu intermédio ou de chuva
--   (lap_consumo.composto 7 ou 8) ou, sem composto medido, numa sessão que começou com chuva
--   (sessions.condicoes->>'inicio' chuva-fraca/chuva-forte). A condição da sessão é só a do
--   início (a app não manda a condição de cada volta).
--
-- Só se sugerem a quem tem os dados (como os pneus): travagem com corner_metrics, setupAB com
-- lap_setups, chuva com consumo medido por volta (lap_consumo: só o F1 25 o envia; a condição
-- da sessão não serve, porque nos outros jogos a app manda sempre "seco"). Ordem do
-- programa do dia: os 6 de antes, depois travagem, setupAB e chuva. Pontos e licença: não
-- (ver ESTADO).
--
-- Muda uma função existente: meu_programa_do_dia (só acrescenta os 3 no fim; com os 3 sem
-- dados devolve o mesmo que antes). programa_feito_na_sessao não muda.

-- O que a sessão cumpriu num destes programas: o detalhe (jsonb) ou null.
create function public.programa_extra_na_sessao(p_programa text, p_sessao uuid) returns jsonb
language plpgsql stable security definer set search_path = '' as $$
declare
  nums int[];
  boas boolean[];
  ids uuid[];
  n int;
  i int;
  j int;
  k int;
  c int;
  t real[];
  r record;
  base record;
  chuva_inicio boolean;
  molhada boolean[];
begin
  select coalesce(array_agg(l.numero order by l.numero), '{}'),
         coalesce(array_agg(public.volta_programa_valida(l.valida, l.tempo_ms, l.microsetores_ms) order by l.numero), '{}'),
         coalesce(array_agg(l.id order by l.numero), '{}')
    into nums, boas, ids
    from public.laps l where l.session_id = p_sessao;
  n := cardinality(nums);

  if p_programa = 'travagem' then
    -- Por curva, o ponto de travagem de cada volta (null se a volta não tem essa curva).
    for c in select distinct m.curva from public.corner_metrics m
              where m.lap_id = any (ids) and m.travagem_m is not null order by 1 loop
      select array_agg(m.travagem_m order by x.ord) into t
        from unnest(ids) with ordinality as x (id, ord)
        left join public.corner_metrics m on m.lap_id = x.id and m.curva = c;
      for i in 1 .. n - 4 loop
        <<ok_bloco>> begin
          for k in i .. i + 4 loop
            if not boas[k] or t[k] is null or (k > i and (nums[k] <> nums[k - 1] + 1 or t[k] - t[k - 1] < 1)) then
              exit ok_bloco;
            end if;
          end loop;
          if t[i + 4] - t[i] >= 10 then
            -- A base: as voltas que contam com esta curva antes do bloco (as de depois não,
            -- porque quem continua a travar no ponto novo subia a base e falhava).
            select count(*) as n, avg(x.v) as media, coalesce(stddev_samp(x.v), 0) as dp into base
              from unnest(t, boas) with ordinality as x (v, boa, o)
             where x.boa and x.v is not null and x.o < i;
            if base.n >= 3
               and (t[i] + t[i + 1] + t[i + 2] + t[i + 3] + t[i + 4]) / 5 >= base.media + greatest(5, 2 * base.dp)
               and t[i + 4] >= base.media + greatest(10, 3 * base.dp) then
              return jsonb_build_object('curva', c, 'ganho_m', round((t[i + 4] - t[i])::numeric, 1));
            end if;
          end if;
        end ok_bloco;
      end loop;
    end loop;
    return null;
  end if;

  if p_programa = 'setupAB' then
    -- Os setups da sessão (sem o combustível) e quantas voltas que contam teve cada um.
    for r in
      with s as (
        select x.setup - 'combustivel' as setup, count(*) as voltas
          from unnest(ids, boas) as v (id, boa)
          join public.lap_setups x on x.lap_id = v.id
         where v.boa
         group by 1
        having count(*) >= 3
      )
      -- Os itens que mudam entre os dois (um item que só um tem também conta como mudança).
      select a.voltas as va, b.voltas as vb,
             (select array_agg(u.k order by u.k)
                from (select jsonb_object_keys(a.setup) union select jsonb_object_keys(b.setup)) as u (k)
               where a.setup -> u.k is distinct from b.setup -> u.k) as dif
        from s a join s b on a.setup::text < b.setup::text
       order by a.voltas + b.voltas desc, a.setup::text, b.setup::text
    loop
      if cardinality(r.dif) = 1 then
        return jsonb_build_object('item', r.dif[1], 'voltas_a', r.va, 'voltas_b', r.vb);
      end if;
    end loop;
    return null;
  end if;

  if p_programa = 'chuva' then
    select coalesce(lower(s.condicoes ->> 'inicio') in ('chuva-fraca', 'chuva-forte'), false)
      into chuva_inicio from public.sessions s where s.id = p_sessao;
    select coalesce(array_agg(case when co.composto is null then chuva_inicio else co.composto in (7, 8) end
                              order by x.ord), '{}')
      into molhada
      from unnest(ids) with ordinality as x (id, ord)
      left join public.lap_consumo co on co.lap_id = x.id;
    for i in 1 .. n - 4 loop
      <<ok_bloco>> begin
        for k in i .. i + 4 loop
          if not boas[k] or not molhada[k] or (k > i and nums[k] <> nums[k - 1] + 1) then
            exit ok_bloco;
          end if;
        end loop;
        return jsonb_build_object('voltas', 5);
      end ok_bloco;
    end loop;
    return null;
  end if;

  return null;
end $$;
revoke execute on function public.programa_extra_na_sessao(text, uuid) from public, anon, authenticated;

-- Tem o piloto os dados deste programa nas últimas 100 sessões com voltas?
create function public.programa_extra_disponivel(p_user uuid, p_programa text) returns boolean
language sql stable security definer set search_path = '' as $$
  with ultimas as (
    select s.id from public.sessions s
     where s.user_id = p_user and exists (select 1 from public.laps l where l.session_id = s.id)
     order by s.created_at desc limit 100
  )
  select case p_programa
    when 'travagem' then exists (select 1 from ultimas u join public.laps l on l.session_id = u.id
                                  join public.corner_metrics m on m.lap_id = l.id)
    when 'setupAB' then exists (select 1 from ultimas u join public.laps l on l.session_id = u.id
                                 join public.lap_setups x on x.lap_id = l.id)
    when 'chuva' then exists (select 1 from ultimas u join public.laps l on l.session_id = u.id
                               join public.lap_consumo c on c.lap_id = l.id)
    else false
  end
$$;
revoke execute on function public.programa_extra_disponivel(uuid, text) from public, anon, authenticated;

-- Para o site (página do treino): por programa, se há dados e a primeira sessão (por data,
-- entre as últimas 100) que o cumpriu, com o detalhe.
create function public.meus_programas_extra()
returns table (programa text, disponivel boolean, sessao uuid, quando timestamptz, pista text, jogo text, detalhe jsonb)
language plpgsql stable security definer set search_path = '' as $$
declare
  eu uuid := (select auth.uid());
  prog text;
  d jsonb;
  s record;
begin
  if eu is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  foreach prog in array array['travagem', 'setupAB', 'chuva'] loop
    programa := prog;
    disponivel := public.programa_extra_disponivel(eu, prog);
    sessao := null; quando := null; pista := null; jogo := null; detalhe := null;
    if disponivel then
      for s in
        select u.id, u.created_at, u.pista, u.jogo from (
          select x.id, x.created_at, x.pista, x.jogo from public.sessions x
           where x.user_id = eu and exists (select 1 from public.laps l where l.session_id = x.id)
           order by x.created_at desc limit 100) u
         order by u.created_at
      loop
        d := public.programa_extra_na_sessao(prog, s.id);
        if d is not null then
          sessao := s.id; quando := s.created_at; pista := s.pista; jogo := s.jogo; detalhe := d;
          exit;
        end if;
      end loop;
    end if;
    return next;
  end loop;
end $$;
revoke execute on function public.meus_programas_extra() from public, anon;
grant execute on function public.meus_programas_extra() to authenticated;

-- O programa do dia: os 6 de antes (igual à 20261220019100) e depois os 3 novos, só com dados.
create or replace function public.meu_programa_do_dia() returns text
language plpgsql stable security definer set search_path = '' as $$
declare
  eu uuid := (select auth.uid());
  prog text;
begin
  if eu is null then
    return null;
  end if;
  foreach prog in array array['reconhecimento', 'limites', 'consistencia', 'qualificacao', 'simulacao', 'pneus'] loop
    -- Pneus e combustível só para quem tem alguma volta com consumo medido nestas sessões
    -- (a app só o mede no F1 25), como o site (estadoProgramas).
    if prog = 'pneus' and not exists (
      select 1
        from (select s.id from public.sessions s
               where s.user_id = eu and exists (select 1 from public.laps l where l.session_id = s.id)
               order by s.created_at desc limit 100) ultimas
        join public.laps l on l.session_id = ultimas.id
        join public.lap_consumo c on c.lap_id = l.id
    ) then
      continue;
    end if;
    if not exists (
      select 1
        from (select s.id from public.sessions s
               where s.user_id = eu and exists (select 1 from public.laps l where l.session_id = s.id)
               order by s.created_at desc limit 100) ultimas
       where public.programa_feito_na_sessao(prog, ultimas.id)
    ) then
      return prog;
    end if;
  end loop;
  -- Travagem, setup A/B e chuva (2026-12-21): só para quem tem os dados.
  foreach prog in array array['travagem', 'setupAB', 'chuva'] loop
    if not public.programa_extra_disponivel(eu, prog) then
      continue;
    end if;
    if not exists (
      select 1
        from (select s.id from public.sessions s
               where s.user_id = eu and exists (select 1 from public.laps l where l.session_id = s.id)
               order by s.created_at desc limit 100) ultimas
       where public.programa_extra_na_sessao(prog, ultimas.id) is not null
    ) then
      return prog;
    end if;
  end loop;
  return 'feitos';
end $$;
revoke execute on function public.meu_programa_do_dia() from public, anon;
grant execute on function public.meu_programa_do_dia() to authenticated;
