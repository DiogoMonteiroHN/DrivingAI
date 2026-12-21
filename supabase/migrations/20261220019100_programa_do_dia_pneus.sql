-- Programa do dia (3.4) com "Gestão de pneus e combustível": o engenheiro passa a sugeri-lo em
-- pista depois dos outros 5 (frase gravada `programa.pneus`, #326). Os MESMOS critérios do site
-- (web/src/lib/programas.ts: case "pneus" e poupanca), conferidos pelo teste de equivalência
-- (scripts/programas_equivalencia.ts, agora também com consumo por volta).
--
-- Só muda: programa_feito_na_sessao ganha o ramo 'pneus' (o resto do corpo é igual ao da
-- 20261220017200), a função nova programa_pneus_poupa e meu_programa_do_dia com 'pneus' no fim
-- (só para quem tem alguma volta com consumo medido; senão salta-o, como o site).
--
-- Tempo: o ramo 'pneus' cresce com o quadrado das voltas da sessão (medido localmente pela
-- revisão: 100 sessões de 60 voltas ≈ 0,2 s; de 200 voltas ≈ 1,9 s). Se crescer, somar a base
-- uma vez por composto.

-- Um stint de 5 (índices k..k+4 nos arrays da sessão, por ordem do número da volta) poupa
-- `minimo` % de uma medida (combustível ou desgaste) face à base: as outras voltas que contam
-- com a medida e o mesmo composto (pelo menos 3), sem perder mais de 1000 ms por volta. Somas
-- pela ordem das voltas e em float8, como o site (médias = soma / número).
create function public.programa_pneus_poupa(
  v float8[], c int[], t int[], boas boolean[], k int, minimo float8
) returns boolean
language plpgsql immutable set search_path = '' as $$
declare
  composto int := c[k];
  m int;
  nb int := 0;
  sb float8 := 0;
  tb float8 := 0;
  ss float8 := 0;
  ts float8 := 0;
  mb float8;
begin
  if composto is null then
    return false;
  end if;
  for m in k .. k + 4 loop
    if v[m] is null or c[m] is distinct from composto then
      return false;
    end if;
  end loop;
  for m in 1 .. cardinality(boas) loop
    if boas[m] and (m < k or m > k + 4) and v[m] is not null and c[m] = composto then
      sb := sb + v[m];
      tb := tb + t[m];
      nb := nb + 1;
    end if;
  end loop;
  if nb < 3 then
    return false;
  end if;
  mb := sb / nb;
  if not (mb > 0) then
    return false;
  end if;
  for m in k .. k + 4 loop
    ss := ss + v[m];
    ts := ts + t[m];
  end loop;
  return ((mb - ss / 5) / mb) * 100 >= minimo and ts / 5 - tb / nb <= 1000;
end $$;

create or replace function public.programa_feito_na_sessao(p_programa text, p_sessao uuid) returns boolean
language plpgsql stable security definer set search_path = '' as $$
declare
  nums int[];
  tempos int[];
  boas boolean[];
  comt boolean[];
  n int;
  i int;
  j int;
  k int;
  corrida int;
  media numeric;
  desvio numeric;
  ok boolean;
  -- volta ideal
  cont int;
  melhor_n int;
  ideal bigint;
  melhor_volta int;
  -- pneus
  kg float8[];
  pct float8[];
  comp int[];
begin
  select coalesce(array_agg(l.numero order by l.numero), '{}'),
         coalesce(array_agg(l.tempo_ms order by l.numero), '{}'),
         coalesce(array_agg(public.volta_programa_valida(l.valida, l.tempo_ms, l.microsetores_ms) order by l.numero), '{}'),
         coalesce(array_agg((l.tempo_ms is not null and l.tempo_ms > 0) order by l.numero), '{}')
    into nums, tempos, boas, comt
    from public.laps l where l.session_id = p_sessao;
  n := cardinality(nums);

  if p_programa = 'reconhecimento' then
    return (select count(*) from unnest(boas) b where b) >= 3;
  end if;

  if p_programa in ('limites', 'consistencia') then
    -- Sequências de voltas válidas com números seguidos.
    i := 1;
    while i <= n loop
      if not boas[i] then
        i := i + 1;
        continue;
      end if;
      j := i;
      while j + 1 <= n and boas[j + 1] and nums[j + 1] = nums[j] + 1 loop
        j := j + 1;
      end loop;
      corrida := j - i + 1;
      if p_programa = 'limites' and corrida >= 5 then
        return true;
      end if;
      if p_programa = 'consistencia' and corrida >= 5 then
        for k in i .. j - 4 loop
          select avg(x) into media from unnest(tempos[k:k + 4]) x;
          select max(abs(x - media)) into desvio from unnest(tempos[k:k + 4]) x;
          if desvio < 300 then
            return true;
          end if;
        end loop;
      end if;
      i := j + 1;
    end loop;
    return false;
  end if;

  if p_programa = 'simulacao' then
    -- Sequências de voltas com tempo e números seguidos; 10 seguidas com pelo menos 8 válidas.
    i := 1;
    while i <= n loop
      if not comt[i] then
        i := i + 1;
        continue;
      end if;
      j := i;
      while j + 1 <= n and comt[j + 1] and nums[j + 1] = nums[j] + 1 loop
        j := j + 1;
      end loop;
      if j - i + 1 >= 10 then
        for k in i .. j - 9 loop
          select count(*) >= 8 into ok from unnest(boas[k:k + 9]) b where b;
          if ok then
            return true;
          end if;
        end loop;
      end if;
      i := j + 1;
    end loop;
    return false;
  end if;

  if p_programa = 'qualificacao' then
    -- A grelha de microssetores das voltas que contam: a contagem de microssetores com mais
    -- voltas (empate: a maior); pelo menos 3 voltas; a melhor a menos de 0,3 s da ideal.
    select cardinality(l.microsetores_ms), count(*)
      into melhor_n, cont
      from public.laps l
     where l.session_id = p_sessao and public.volta_programa_valida(l.valida, l.tempo_ms, l.microsetores_ms)
     group by 1
     order by 2 desc, 1 desc
     limit 1;
    if melhor_n is null or cont < 3 then
      return false;
    end if;
    select sum(m) into ideal from (
      select min(l.microsetores_ms[g]) m
        from public.laps l, generate_series(1, melhor_n) g
       where l.session_id = p_sessao and cardinality(l.microsetores_ms) = melhor_n
         and public.volta_programa_valida(l.valida, l.tempo_ms, l.microsetores_ms)
       group by g
    ) s;
    select min(l.tempo_ms) into melhor_volta
      from public.laps l
     where l.session_id = p_sessao and cardinality(l.microsetores_ms) = melhor_n
       and public.volta_programa_valida(l.valida, l.tempo_ms, l.microsetores_ms);
    return melhor_volta - ideal < 300;
  end if;

  if p_programa = 'pneus' then
    -- Gestão de pneus e combustível: 5 seguidas que contam (números seguidos) a gastar ≥5 %
    -- menos combustível ou ≥10 % menos desgaste do que ≥3 outras que contam com o mesmo
    -- composto, sem perder mais de 1 s por volta (programa_pneus_poupa).
    -- Pelo texto: o mesmo número que o site recebe no JSON do PostgREST (2.85::real dá
    -- 2.85, e não 2.8499999 como a conversão direta), para os limites darem o mesmo.
    select coalesce(array_agg(c.combustivel_kg::text::float8 order by l.numero), '{}'),
           coalesce(array_agg(c.desgaste_pct::text::float8 order by l.numero), '{}'),
           coalesce(array_agg(c.composto::int order by l.numero), '{}')
      into kg, pct, comp
      from public.laps l left join public.lap_consumo c on c.lap_id = l.id
     where l.session_id = p_sessao;
    i := 1;
    while i <= n loop
      if not boas[i] then
        i := i + 1;
        continue;
      end if;
      j := i;
      while j + 1 <= n and boas[j + 1] and nums[j + 1] = nums[j] + 1 loop
        j := j + 1;
      end loop;
      if j - i + 1 >= 5 then
        for k in i .. j - 4 loop
          if public.programa_pneus_poupa(kg, comp, tempos, boas, k, 5)
             or public.programa_pneus_poupa(pct, comp, tempos, boas, k, 10) then
            return true;
          end if;
        end loop;
      end if;
      i := j + 1;
    end loop;
    return false;
  end if;

  return false;
end $$;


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
  return 'feitos';
end $$;

revoke execute on function public.programa_pneus_poupa(float8[], int[], int[], boolean[], int, float8) from public, anon, authenticated;
revoke execute on function public.programa_feito_na_sessao(text, uuid) from public, anon, authenticated;
revoke execute on function public.meu_programa_do_dia() from public, anon;
grant execute on function public.meu_programa_do_dia() to authenticated;
