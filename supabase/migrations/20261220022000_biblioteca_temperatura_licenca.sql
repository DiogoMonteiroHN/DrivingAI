-- Biblioteca de setups (2.8, sessão A5): temperatura da pista, licença do autor e limite de
-- setups novos por piloto.
--
-- 1. Temperatura da pista: quando a sessão da volta a tem (a app passa a enviá-la em
--    `sessions.condicoes.temperatura_pista`), vale a da sessão; senão, a que o piloto indicar
--    (opcional), marcada como "indicada pelo piloto". Nunca a que vem no pedido quando a
--    sessão a tem. Atenção: "da sessão" quer dizer "enviada pela app com a sessão"; como os
--    tempos, não é verificada (o piloto escreve as suas sessões pela API). O site di-lo.
-- 2. Licença do autor na lista e no setup: só o nível, e só quando o autor a mostra na página
--    pública (`public_profile_settings.mostrar_licenca`); senão nada.
-- 3. No máximo 10 setups novos por piloto em 24 h (contados à parte: apagar e voltar a criar
--    não dá mais).
--
-- Muda a assinatura de `biblioteca_setups` e `setup_publico` (drop + create): as definições
-- antigas estão em 20261220003600_biblioteca_lista.sql e 20261220006000_setups_sem_ids.sql.

-- 1. Temperatura -------------------------------------------------------------------------
alter table public.public_setups add column temperatura_origem text
  check (temperatura_origem in ('sessao', 'piloto'));
update public.public_setups set temperatura_origem = 'piloto' where temperatura_pista is not null;
alter table public.public_setups add constraint public_setups_temperatura_origem_ok
  check ((temperatura_pista is null) = (temperatura_origem is null));
grant select (temperatura_origem) on public.public_setups to anon, authenticated;

create function public.setup_temperatura() returns trigger
language plpgsql security definer set search_path = '' as $$
declare
  c jsonb;
  t numeric;
begin
  -- A volta apagada (on delete set null) ou desligada não muda de onde veio a temperatura.
  if tg_op = 'UPDATE' and new.lap_id is null and old.lap_id is not null
     and new.temperatura_pista is not distinct from old.temperatura_pista then
    new.temperatura_origem := old.temperatura_origem;
    return new;
  end if;
  new.temperatura_origem := null;
  if new.lap_id is not null then
    select s.condicoes into c
      from public.laps l join public.sessions s on s.id = l.session_id
     where l.id = new.lap_id;
    if jsonb_typeof(c -> 'temperatura_pista') = 'number' then
      t := (c ->> 'temperatura_pista')::numeric;
      if t between -10 and 70 and t = trunc(t) then
        new.temperatura_pista := t::smallint;
        new.temperatura_origem := 'sessao';
        return new;
      end if;
    end if;
  end if;
  if new.temperatura_pista is not null then
    new.temperatura_origem := 'piloto';
  end if;
  return new;
end $$;
revoke execute on function public.setup_temperatura() from public, anon, authenticated;
create trigger public_setups_temperatura before insert or update of temperatura_pista, lap_id
  on public.public_setups for each row execute function public.setup_temperatura();

-- Setups partilhados antes desta migração sem temperatura: a da sessão da volta, se a tiver.
update public.public_setups ps
   set temperatura_pista = (s.condicoes ->> 'temperatura_pista')::numeric::smallint,
       temperatura_origem = 'sessao'
  from public.laps l join public.sessions s on s.id = l.session_id
 where ps.lap_id = l.id and ps.temperatura_pista is null
   and jsonb_typeof(s.condicoes -> 'temperatura_pista') = 'number'
   and (s.condicoes ->> 'temperatura_pista')::numeric between -10 and 70
   and (s.condicoes ->> 'temperatura_pista')::numeric = trunc((s.condicoes ->> 'temperatura_pista')::numeric);

-- 3. Limite de setups novos ----------------------------------------------------------------
-- Um registo por setup criado (só o trigger escreve; ninguém lê pela API).
create table public.setups_criados (
  user_id uuid not null references public.profiles (id) on delete cascade,
  criado_em timestamptz not null default now()
);
create index on public.setups_criados (user_id, criado_em);
alter table public.setups_criados enable row level security;
revoke all on public.setups_criados from anon, authenticated;

create function public.setup_limite_diario() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  -- Dois pedidos ao mesmo tempo do mesmo piloto contam um depois do outro.
  perform pg_advisory_xact_lock(hashtext('setups_criados:' || new.user_id::text));
  delete from public.setups_criados
   where user_id = new.user_id and criado_em < now() - interval '24 hours';
  if (select count(*) from public.setups_criados where user_id = new.user_id) >= 10 then
    raise exception 'limite de 10 setups novos em 24 horas' using errcode = 'SL001';
  end if;
  insert into public.setups_criados (user_id) values (new.user_id);
  return new;
end $$;
revoke execute on function public.setup_limite_diario() from public, anon, authenticated;
create trigger public_setups_limite before insert on public.public_setups
  for each row execute function public.setup_limite_diario();

-- 2. Lista e setup com a licença (se pública) e a origem da temperatura ---------------------
drop function public.biblioteca_setups(text, text, text, text, text, int);
create function public.biblioteca_setups(
  p_jogo text, p_pista text default null, p_condicao text default null, p_tipo text default null,
  p_ordem text default 'tempo', p_limite int default 50,
  p_temp_min smallint default null, p_temp_max smallint default null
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
  order by
    case when p_ordem = 'avaliacao' then s.avaliacao_media end desc nulls last,
    case when p_ordem = 'copias' then s.copias end desc nulls last,
    s.tempo_ms asc nulls last,
    s.id
  limit least(greatest(coalesce(p_limite, 50), 1), 100)
$$;
revoke execute on function public.biblioteca_setups(text, text, text, text, text, int, smallint, smallint) from public;
grant execute on function public.biblioteca_setups(text, text, text, text, text, int, smallint, smallint) to anon, authenticated;

drop function public.setup_publico(uuid);
create function public.setup_publico(sid uuid)
returns table (
  id uuid, autor text, jogo text, carro text, pista text, condicao text,
  temperatura_pista smallint, tipo text, valores jsonb, tempo_ms int,
  avaliacao_media numeric, avaliacoes int, copias int, meu boolean,
  temperatura_origem text, autor_licenca text
)
language sql stable security definer set search_path = '' as $$
  select s.id, p.nome_publico, s.jogo, s.carro, s.pista, s.condicao, s.temperatura_pista, s.tipo,
    s.valores, s.tempo_ms, s.avaliacao_media, s.avaliacoes, s.copias,
    coalesce(s.user_id = (select auth.uid()), false),
    s.temperatura_origem,
    case when coalesce(pps.mostrar_licenca, false) then l.nivel end
  from public.public_setups s
  join public.profiles p on p.id = s.user_id
  left join public.public_profile_settings pps on pps.user_id = s.user_id
  left join public.licenses l on l.user_id = s.user_id
  where s.id = sid
$$;
revoke execute on function public.setup_publico(uuid) from public;
grant execute on function public.setup_publico(uuid) to anon, authenticated;
