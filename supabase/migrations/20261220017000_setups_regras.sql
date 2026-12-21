-- Validar os setups partilhados pelas regras (passo 2.8, a parte que faltava).
--
-- - Os parâmetros de cada jogo vêm de rules/games/<jogo>.yaml (os mesmos ids da app; teste
--   em supabase/functions/_shared/setups_regras.test.ts confere que batem com o YAML). Os
--   limites (mínimo, máximo, passo) só entram quando estiverem medidos no jogo: hoje nenhum.
-- - Um setup NOVO (ou um setup a que o autor muda os valores) de um jogo com regras é
--   recusado se tiver um parâmetro que o jogo não tem, um valor que não é número, ou um
--   valor fora dos limites medidos. Fica marcado:
--     'regras'       todos os parâmetros têm limites medidos e o setup cabe neles;
--     'sem_limites'  os parâmetros são os do jogo, mas os limites ainda não estão medidos;
--     'por_verificar' jogo sem regras (ex.: iRacing), ou setup partilhado antes disto.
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

-- Confere o setup pelas regras do jogo e marca-o. Recusa (23514) o que não cabe.
create function public.setup_pelas_regras() returns trigger
language plpgsql security definer set search_path = '' as $$
declare
  e record;
  f record;
  id text;
  r public.regras_parametros;
  todos_medidos boolean := true;
  n int := 0;
  -- As pressões chegam como pneus_psi: {te, td, fe, fd} (formato da app).
  rodas constant jsonb := '{"te": "pressao_pneu_tras_esq", "td": "pressao_pneu_tras_dir",
                            "fe": "pressao_pneu_frente_esq", "fd": "pressao_pneu_frente_dir"}';
begin
  if not exists (select 1 from public.regras_parametros p where p.jogo = new.jogo) then
    new.verificacao := 'por_verificar';
    return new;
  end if;
  for e in select key, value from jsonb_each(new.valores) loop
    if e.key = 'pneus_psi' then
      if jsonb_typeof(e.value) <> 'object' then
        raise exception 'pneus_psi inválido' using errcode = 'check_violation';
      end if;
      for f in select key, value from jsonb_each(e.value) loop
        id := rodas ->> f.key;
        if id is null then
          raise exception 'roda desconhecida: %', f.key using errcode = 'check_violation';
        end if;
        perform public.setup_valor_pelas_regras(new.jogo, id, f.value);
        n := n + 1;
        select * into r from public.regras_parametros p where p.jogo = new.jogo and p.parametro = id;
        todos_medidos := todos_medidos and r.minimo is not null;
      end loop;
    else
      perform public.setup_valor_pelas_regras(new.jogo, e.key, e.value);
      n := n + 1;
      select * into r from public.regras_parametros p where p.jogo = new.jogo and p.parametro = e.key;
      todos_medidos := todos_medidos and r.minimo is not null;
    end if;
  end loop;
  if n = 0 then
    raise exception 'setup sem valores' using errcode = 'check_violation';
  end if;
  new.verificacao := case when todos_medidos then 'regras' else 'sem_limites' end;
  return new;
end $$;

-- Um valor: parâmetro do jogo, número, e dentro dos limites medidos (se houver).
create function public.setup_valor_pelas_regras(p_jogo text, p_parametro text, v jsonb) returns void
language plpgsql stable security definer set search_path = '' as $$
declare
  r public.regras_parametros;
  x numeric;
  k numeric;
begin
  select * into r from public.regras_parametros p where p.jogo = p_jogo and p.parametro = p_parametro;
  if not found then
    raise exception 'parâmetro que o jogo não tem: %', p_parametro using errcode = 'check_violation';
  end if;
  if jsonb_typeof(v) <> 'number' then
    raise exception 'valor que não é número: %', p_parametro using errcode = 'check_violation';
  end if;
  x := (v #>> '{}')::numeric;
  if r.minimo is not null then
    if x < r.minimo or x > r.maximo then
      raise exception 'valor fora dos limites do jogo: %', p_parametro using errcode = 'check_violation';
    end if;
    k := (x - r.minimo) / r.passo;
    if abs(k - round(k)) > 0.0001 then
      raise exception 'valor fora do passo do jogo: %', p_parametro using errcode = 'check_violation';
    end if;
  end if;
end $$;
revoke execute on function public.setup_valor_pelas_regras(text, text, jsonb) from public, anon, authenticated;

create trigger public_setups_regras before insert or update of valores, jogo, verificacao
  on public.public_setups for each row execute function public.setup_pelas_regras();
