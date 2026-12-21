-- Validar os setups partilhados pelas regras (passo 2.8, a parte que faltava).
--
-- - Os parâmetros de cada jogo vêm de rules/games/<jogo>.yaml (os mesmos ids da app; teste
--   em supabase/functions/_shared/setups_regras.test.ts confere que batem com o YAML). Os
--   limites (mínimo, máximo, passo) só entram quando estiverem medidos no jogo: hoje nenhum.
-- - Um setup NOVO (ou um setup a que o autor muda os valores) de um jogo com regras é
--   recusado (código SR001) se tiver um parâmetro que o jogo não tem ou repetido, um valor
--   que não é número ou absurdo, ou fora dos limites medidos. Fica marcado:
--     'regras'       todos os parâmetros têm limites medidos e o setup cabe neles;
--     'sem_limites'  os parâmetros são os do jogo, mas os limites ainda não estão medidos;
--     'por_verificar' jogo sem regras (ex.: iRacing), ou setup partilhado antes disto.
-- - A página mostra o estado conferido com as regras de agora (estado_regras_setup): se os
--   limites forem medidos ou mudarem depois, a marca acompanha (sem mexer nos setups).
-- - Os setups já partilhados NÃO se mexem: ficam 'por_verificar' (sem correções em massa).
--   Só voltam a ser conferidos se o autor lhes mudar os valores.

create table public.regras_parametros (
  jogo text not null check (jogo in ('f1-25', 'iracing')),
  parametro text not null check (parametro ~ '^[a-z0-9_]{1,40}$'),
  minimo numeric,
  maximo numeric,
  passo numeric check (passo > 0),
  primary key (jogo, parametro),
  check ((minimo is null) = (maximo is null) and (minimo is null) = (passo is null)),
  check (minimo is null or minimo <= maximo)
);
alter table public.regras_parametros enable row level security;
revoke all on public.regras_parametros from public, anon, authenticated;
grant select on public.regras_parametros to anon, authenticated;
create policy "regras dos parâmetros: todos leem" on public.regras_parametros for select using (true);

-- F1 25: os parâmetros de rules/games/f1-25.yaml (limites ainda por medir).
insert into public.regras_parametros (jogo, parametro) values
  ('f1-25', 'asa_frente'), ('f1-25', 'asa_tras'),
  ('f1-25', 'diferencial_acelerar'), ('f1-25', 'diferencial_sem_acelerar'),
  ('f1-25', 'camber_frente'), ('f1-25', 'camber_tras'),
  ('f1-25', 'convergencia_frente'), ('f1-25', 'convergencia_tras'),
  ('f1-25', 'suspensao_frente'), ('f1-25', 'suspensao_tras'),
  ('f1-25', 'barra_frente'), ('f1-25', 'barra_tras'),
  ('f1-25', 'altura_frente'), ('f1-25', 'altura_tras'),
  ('f1-25', 'pressao_travoes'), ('f1-25', 'reparticao_travoes'), ('f1-25', 'travao_motor'),
  ('f1-25', 'pressao_pneu_frente_esq'), ('f1-25', 'pressao_pneu_frente_dir'),
  ('f1-25', 'pressao_pneu_tras_esq'), ('f1-25', 'pressao_pneu_tras_dir'),
  ('f1-25', 'lastro'), ('f1-25', 'combustivel');

-- Os setups já partilhados ficam 'por_verificar' (o valor por defeito da coluna nova).
alter table public.public_setups add column verificacao text not null default 'por_verificar'
  check (verificacao in ('regras', 'sem_limites', 'por_verificar'));
grant select (verificacao) on public.public_setups to anon, authenticated;

-- Confere valores de um setup pelas regras do jogo. Devolve 'regras' (todos os parâmetros
-- com limites medidos e o setup cabe neles), 'sem_limites' (parâmetros do jogo, limites por
-- medir) ou 'por_verificar' (jogo sem regras). Recusa com o código próprio SR001 (o site
-- distingue-o das outras restrições): parâmetro que o jogo não tem, repetido (ex.: a mesma
-- pressão em pneus_psi e com o id das regras), valor que não é número, absurdo (|x| >= 1e6) ou
-- fora dos limites medidos (com a tolerância de regras.ts), e setup vazio.
create function public.setup_conferir(p_jogo text, p_valores jsonb) returns text
language plpgsql stable security definer set search_path = '' as $$
declare
  e record;
  f record;
  pares text[] := '{}';
  valores jsonb[] := '{}';
  id text;
  r public.regras_parametros;
  x numeric;
  k numeric;
  i int;
  todos_medidos boolean := true;
  -- As pressões chegam como pneus_psi: {te, td, fe, fd} (formato da app).
  rodas constant jsonb := '{"te": "pressao_pneu_tras_esq", "td": "pressao_pneu_tras_dir",
                            "fe": "pressao_pneu_frente_esq", "fd": "pressao_pneu_frente_dir"}';
begin
  if not exists (select 1 from public.regras_parametros p where p.jogo = p_jogo) then
    return 'por_verificar';
  end if;
  if jsonb_typeof(p_valores) is distinct from 'object' then
    raise exception 'setup inválido' using errcode = 'SR001';
  end if;
  -- Os pares (id das regras, valor), com as pressões tiradas de pneus_psi.
  for e in select key, value from jsonb_each(p_valores) loop
    if e.key = 'pneus_psi' then
      if jsonb_typeof(e.value) <> 'object' then
        raise exception 'pneus_psi inválido' using errcode = 'SR001';
      end if;
      for f in select key, value from jsonb_each(e.value) loop
        id := rodas ->> f.key;
        if id is null then
          raise exception 'roda desconhecida: %', f.key using errcode = 'SR001';
        end if;
        pares := pares || id;
        valores := valores || f.value;
      end loop;
    else
      pares := pares || e.key;
      valores := valores || e.value;
    end if;
  end loop;
  if cardinality(pares) = 0 then
    raise exception 'setup sem valores' using errcode = 'SR001';
  end if;
  for i in 1 .. cardinality(pares) loop
    if pares[i] = any (pares[1:i - 1]) then
      raise exception 'parâmetro repetido: %', pares[i] using errcode = 'SR001';
    end if;
    select * into r from public.regras_parametros p where p.jogo = p_jogo and p.parametro = pares[i];
    if not found then
      raise exception 'parâmetro que o jogo não tem: %', pares[i] using errcode = 'SR001';
    end if;
    if jsonb_typeof(valores[i]) <> 'number' then
      raise exception 'valor que não é número: %', pares[i] using errcode = 'SR001';
    end if;
    x := (valores[i] #>> '{}')::numeric;
    if abs(x) >= 1000000 then
      raise exception 'valor absurdo: %', pares[i] using errcode = 'SR001';
    end if;
    if r.minimo is null then
      todos_medidos := false;
    else
      if x < r.minimo - 0.000001 or x > r.maximo + 0.000001 then
        raise exception 'valor fora dos limites do jogo: %', pares[i] using errcode = 'SR001';
      end if;
      k := (x - r.minimo) / r.passo;
      if abs(k - round(k)) > 0.0001 then
        raise exception 'valor fora do passo do jogo: %', pares[i] using errcode = 'SR001';
      end if;
    end if;
  end loop;
  return case when todos_medidos then 'regras' else 'sem_limites' end;
end $$;
revoke execute on function public.setup_conferir(text, jsonb) from public, anon, authenticated;

-- O gatilho: confere cada setup novo (ou com valores mudados pelo autor) e marca-o.
create function public.setup_pelas_regras() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  new.verificacao := public.setup_conferir(new.jogo, new.valores);
  return new;
end $$;
revoke execute on function public.setup_pelas_regras() from public, anon, authenticated;

create trigger public_setups_regras before insert or update of valores, jogo, verificacao
  on public.public_setups for each row execute function public.setup_pelas_regras();

-- O que a página mostra: conferido com as regras de AGORA (os limites podem ter sido medidos
-- ou mudado depois da partilha), sem mexer no setup guardado. 'por_verificar' para os
-- partilhados antes disto; 'fora_das_regras' se os valores já não cabem nas regras atuais;
-- null se o setup não existe.
create function public.estado_regras_setup(sid uuid) returns text
language plpgsql stable security definer set search_path = '' as $$
declare
  s record;
begin
  select p.jogo, p.valores, p.verificacao into s from public.public_setups p where p.id = sid;
  if not found then
    return null;
  end if;
  if s.verificacao = 'por_verificar' then
    return 'por_verificar';
  end if;
  return public.setup_conferir(s.jogo, s.valores);
exception when sqlstate 'SR001' then
  return 'fora_das_regras';
end $$;
revoke execute on function public.estado_regras_setup(uuid) from public;
grant execute on function public.estado_regras_setup(uuid) to anon, authenticated;
