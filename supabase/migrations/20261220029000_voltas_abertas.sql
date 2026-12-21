-- Voltas abertas para estudar (2.8, sessão A5): o piloto abre uma volta sua e quem tem sessão
-- iniciada a compara curva a curva com a sua.
--
-- Antes, uma volta com `partilhada` deixava qualquer pessoa com sessão ler a LINHA INTEIRA
-- (com o id da conta e da sessão) e as curvas dela, e, pela política "laps: ler" do Storage,
-- o ficheiro (o caminho tem os dois ids). Passa a ser servida só pelo que é preciso:
--   - `voltas_abertas` / `volta_aberta` (nome público, pista, carro, condição, tempo; sem ids
--     de conta nem de sessão);
--   - o ficheiro da telemetria pela função `volta-aberta` do Supabase (servidor), que só o
--     devolve para voltas abertas e nunca mostra o caminho.
-- Não muda "voltas: ler", "curvas: ler" (próprio e colegas de equipa) nem o Storage.
-- Definições antigas das políticas apagadas: 20261220000800_biblioteca.sql, linhas 217-221.

drop policy "voltas: partilhadas, quem tem sessão lê" on public.laps;
drop policy "curvas: de voltas partilhadas" on public.corner_metrics;

-- Só se abre uma volta válida, com tempo e com a telemetria enviada. Se deixar de o ser (o
-- tempo ou o ficheiro mudam), fecha-se sozinha.
create function public.volta_aberta_ok() returns trigger
language plpgsql set search_path = '' as $$
begin
  if new.partilhada and not (new.valida and new.tempo_ms is not null and new.ficheiro_storage is not null) then
    if tg_op = 'UPDATE' and old.partilhada then
      new.partilhada := false;
    else
      raise exception 'só se abrem voltas válidas, com tempo e com a telemetria enviada' using errcode = 'VA001';
    end if;
  end if;
  return new;
end $$;
revoke execute on function public.volta_aberta_ok() from public, anon, authenticated;
create trigger laps_volta_aberta before update of partilhada, valida, tempo_ms, ficheiro_storage
  on public.laps for each row execute function public.volta_aberta_ok();

-- Lista das voltas abertas (só quem tem sessão), mais rápidas primeiro.
create function public.voltas_abertas(p_jogo text, p_pista text default null, p_limite int default 50)
returns table (id uuid, autor text, jogo text, pista text, carro text, condicao text, tempo_ms int, minha boolean)
language sql stable security definer set search_path = '' as $$
  select l.id, p.nome_publico, s.jogo, s.pista, s.carro, s.condicoes ->> 'inicio', l.tempo_ms,
    l.user_id = (select auth.uid())
  from public.laps l
  join public.sessions s on s.id = l.session_id
  join public.profiles p on p.id = l.user_id
  where l.partilhada and l.valida and l.tempo_ms is not null and l.ficheiro_storage is not null
    and (select auth.uid()) is not null
    and s.jogo = p_jogo
    and (p_pista is null or s.pista = p_pista)
  order by l.tempo_ms, l.id
  limit least(greatest(coalesce(p_limite, 50), 1), 100)
$$;
revoke execute on function public.voltas_abertas(text, text, int) from public, anon;
grant execute on function public.voltas_abertas(text, text, int) to authenticated;

-- Uma volta aberta (para a página de comparação); nada se não estiver aberta.
create function public.volta_aberta(p_volta uuid)
returns table (id uuid, autor text, jogo text, pista text, carro text, condicao text, tempo_ms int, minha boolean)
language sql stable security definer set search_path = '' as $$
  select l.id, p.nome_publico, s.jogo, s.pista, s.carro, s.condicoes ->> 'inicio', l.tempo_ms,
    l.user_id = (select auth.uid())
  from public.laps l
  join public.sessions s on s.id = l.session_id
  join public.profiles p on p.id = l.user_id
  where l.id = p_volta
    and l.partilhada and l.valida and l.tempo_ms is not null and l.ficheiro_storage is not null
    and (select auth.uid()) is not null
$$;
revoke execute on function public.volta_aberta(uuid) from public, anon;
grant execute on function public.volta_aberta(uuid) to authenticated;

-- Limite de pedidos à função `volta-aberta`: no máximo 120 ficheiros por piloto por hora
-- (cada comparação lê um). Só a função (service_role) conta; ninguém lê pela API.
create table public.volta_aberta_pedidos (
  user_id uuid not null references public.profiles (id) on delete cascade,
  criado_em timestamptz not null default now()
);
create index on public.volta_aberta_pedidos (user_id, criado_em);
alter table public.volta_aberta_pedidos enable row level security;
revoke all on public.volta_aberta_pedidos from anon, authenticated;

create function public.volta_aberta_pedido(p_user uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  perform pg_advisory_xact_lock(hashtext('volta_aberta_pedidos:' || p_user::text));
  delete from public.volta_aberta_pedidos where user_id = p_user and criado_em < now() - interval '1 hour';
  if (select count(*) from public.volta_aberta_pedidos where user_id = p_user) >= 120 then
    return false;
  end if;
  insert into public.volta_aberta_pedidos (user_id) values (p_user);
  return true;
end $$;
revoke execute on function public.volta_aberta_pedido(uuid) from public, anon, authenticated;
grant execute on function public.volta_aberta_pedido(uuid) to service_role;
