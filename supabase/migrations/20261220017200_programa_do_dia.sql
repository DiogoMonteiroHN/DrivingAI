-- Programa de treino do dia (passo 3.4, briefing em pista): a app pergunta qual é o próximo
-- programa por fazer e o engenheiro di-lo, parado nas boxes, no início de um treino.
--
-- Os MESMOS critérios do site (web/src/lib/programas.ts: avaliar, estadoProgramas e
-- proximoPrograma, com a volta ideal de web/src/lib/microsetores.ts). Um teste gera sessões ao
-- acaso, calcula com o código do site e confere que esta função dá o mesmo
-- (scripts/programas_equivalencia.ts, corrido por scripts/test-supabase.sh).
--
-- Devolve o id do programa ('reconhecimento', 'limites', 'consistencia', 'qualificacao',
-- 'simulacao'), 'feitos' se já fez todos, ou null sem sessão. Só lê as sessões do próprio (as
-- últimas 100 com voltas, como o site).

-- Volta que conta (como `valida` em programas.ts): válida, com tempo e com microssetores
-- medidos que somam o tempo.
create function public.volta_programa_valida(v boolean, t int, m int[]) returns boolean
language sql immutable set search_path = '' as $$
  select coalesce(v, false) and t is not null and t > 0 and m is not null
     and cardinality(m) between 1 and 100
     and array_position(m, null) is null
     and (select bool_and(x between 0 and 3600000) and sum(x) = t from unnest(m) x)
$$;

-- Um programa numa sessão (as voltas por ordem do número).
create function public.programa_feito_na_sessao(p_programa text, p_sessao uuid) returns boolean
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

  return false;
end $$;

create function public.meu_programa_do_dia() returns text
language plpgsql stable security definer set search_path = '' as $$
declare
  eu uuid := (select auth.uid());
  prog text;
begin
  if eu is null then
    return null;
  end if;
  foreach prog in array array['reconhecimento', 'limites', 'consistencia', 'qualificacao', 'simulacao'] loop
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

revoke execute on function public.programa_feito_na_sessao(text, uuid) from public, anon, authenticated;
revoke execute on function public.meu_programa_do_dia() from public, anon;
grant execute on function public.meu_programa_do_dia() to authenticated;
