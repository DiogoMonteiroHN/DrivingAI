-- "A tua equipa" (passo 3.5): o que cada especialista da equipa virtual fez numa sessão,
-- enviado pela app no fim da sessão. Só o próprio piloto lê e escreve (na dúvida sobre a
-- partilha com colegas, só o próprio; decisão da coordenadora, 21/12).
--
-- Formato: {"especialistas": [{"id": "spotter", "observacoes": 12, "ditas": 10,
--   "ultima": ["spot.clear"], "importante": ["spot.left"]}, …]} — as frases vão como ids
-- dos pedaços de voz (o site mostra-as na língua de quem vê).

-- Função pura: verifica o documento (nunca dá erro, só verdadeiro ou falso).
create function public.sessao_equipa_ok(r jsonb) returns boolean
language plpgsql immutable set search_path = '' as $$
declare
  e jsonb;
  ids text[] := '{}';
begin
  if r is null or jsonb_typeof(r) <> 'object' or length(r::text) > 16384 then
    return false;
  end if;
  if exists (select 1 from jsonb_object_keys(r) k where k <> 'especialistas') then
    return false;
  end if;
  if coalesce(jsonb_typeof(r -> 'especialistas'), '') <> 'array'
     or jsonb_array_length(r -> 'especialistas') not between 1 and 9 then
    return false;
  end if;
  for e in select * from jsonb_array_elements(r -> 'especialistas') loop
    if jsonb_typeof(e) <> 'object'
       or exists (select 1 from jsonb_object_keys(e) k
                  where k not in ('id', 'observacoes', 'ditas', 'ultima', 'importante')) then
      return false;
    end if;
    if coalesce(e ->> 'id', '') not in ('performance', 'spotter', 'diretor', 'pneus', 'energia',
         'estratega', 'meteorologia', 'setup', 'sistemas')
       or (e ->> 'id') = any (ids) then
      return false;
    end if;
    ids := ids || (e ->> 'id');
    if jsonb_typeof(e -> 'observacoes') is distinct from 'number'
       or jsonb_typeof(e -> 'ditas') is distinct from 'number' then
      return false;
    end if;
    if (e ->> 'observacoes')::numeric not between 0 and 100000
       or (e ->> 'ditas')::numeric not between 0 and (e ->> 'observacoes')::numeric
       or (e ->> 'observacoes')::numeric <> trunc((e ->> 'observacoes')::numeric)
       or (e ->> 'ditas')::numeric <> trunc((e ->> 'ditas')::numeric) then
      return false;
    end if;
    if jsonb_typeof(e -> 'ultima') is distinct from 'array'
       or jsonb_typeof(e -> 'importante') is distinct from 'array'
       or jsonb_array_length(e -> 'ultima') > 12 or jsonb_array_length(e -> 'importante') > 12 then
      return false;
    end if;
    if exists (
      select 1
      from (select jsonb_array_elements(e -> 'ultima') as p
            union all select jsonb_array_elements(e -> 'importante')) x
      where jsonb_typeof(x.p) <> 'string' or (x.p #>> '{}') !~ '^[a-z0-9._]{1,60}$'
    ) then
      return false;
    end if;
  end loop;
  return true;
end
$$;
grant execute on function public.sessao_equipa_ok(jsonb) to authenticated, service_role;

create table public.sessao_equipa (
  session_id uuid primary key references public.sessions (id) on delete cascade,
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  resumo jsonb not null check (public.sessao_equipa_ok(resumo)),
  atualizado_em timestamptz not null default now()
);
alter table public.sessao_equipa enable row level security;
revoke all on public.sessao_equipa from anon, authenticated;
grant select, delete on public.sessao_equipa to authenticated;
-- update também em session_id: o "upsert" do PostgREST (on_conflict) escreve as colunas todas.
grant insert (session_id, resumo), update (session_id, resumo) on public.sessao_equipa to authenticated;

comment on table public.sessao_equipa is
  'O que cada especialista da equipa virtual fez numa sessão (passo 3.5). Só o próprio.';

-- Só o próprio, e só numa sessão sua.
create policy "equipa da sessão: o próprio lê" on public.sessao_equipa for select
  using (user_id = (select auth.uid()));
create policy "equipa da sessão: o próprio escreve" on public.sessao_equipa for insert
  with check (
    user_id = (select auth.uid())
    and exists (select 1 from public.sessions s where s.id = session_id and s.user_id = (select auth.uid()))
  );
create policy "equipa da sessão: o próprio muda" on public.sessao_equipa for update
  using (user_id = (select auth.uid()))
  with check (
    user_id = (select auth.uid())
    and exists (select 1 from public.sessions s where s.id = session_id and s.user_id = (select auth.uid()))
  );
create policy "equipa da sessão: o próprio apaga" on public.sessao_equipa for delete
  using (user_id = (select auth.uid()));
