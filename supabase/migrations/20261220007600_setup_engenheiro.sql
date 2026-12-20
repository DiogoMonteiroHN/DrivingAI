-- Engenheiro de setup, parte 2 (passo 3.2): a função do Supabase `setup-engenheiro` pede à
-- IA alterações de setup para uma sessão do piloto e só mostra as que as regras deixam
-- (parc fermé, valores que existem no jogo: _shared/regras.ts).
--
-- - Só o servidor (service_role) chama estas funções: a função do Supabase verifica o JWT do
--   piloto e passa o id dele.
-- - A chave da Anthropic e o modelo são os do Super Admin → IA do debrief (a mesma chave no
--   Vault e o mesmo modelo): um só sítio para os mudar.
-- - Só os planos pagos (o mesmo critério do debrief e da voz: tem_plano_pago).
-- - Limites (PROPOSTA do Claude, a afinar com o custo real no beta): por piloto, 3 pedidos
--   por minuto e 10 respostas da IA por dia; todos, 300 respostas por hora (teto de custo).
-- - A última sugestão de cada sessão fica guardada (o piloto volta a vê-la sem pagar outra).

create table public.setup_sugestoes (
  session_id uuid primary key references public.sessions (id) on delete cascade,
  user_id uuid not null references public.profiles (id) on delete cascade,
  resposta jsonb not null check (jsonb_typeof(resposta) = 'object' and pg_column_size(resposta) < 32768),
  modelo text not null check (modelo ~ '^claude-[a-z0-9-]{3,60}$'),
  created_at timestamptz not null default now()
);
create index on public.setup_sugestoes (user_id);
alter table public.setup_sugestoes enable row level security;
revoke all on public.setup_sugestoes from public, anon, authenticated;
grant select, delete on public.setup_sugestoes to authenticated;
create policy "sugestões de setup: o próprio lê" on public.setup_sugestoes for select to authenticated
  using (user_id = (select auth.uid()));
create policy "sugestões de setup: o próprio apaga" on public.setup_sugestoes for delete to authenticated
  using (user_id = (select auth.uid()));

-- A chave e o modelo da IA, para a função do Supabase (só service_role; nunca para o site).
create function public.config_ia_servico() returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object(
    'chave', (select s.decrypted_secret from vault.decrypted_secrets s where s.name = 'anthropic_api_key'),
    'modelo', (select c.modelo from public.debrief_config c)
  )
$$;

-- Antes de tudo: o limite por minuto (também para quem não tem plano) e o plano. Devolve
-- 'ok' ou 'plano' (sem erro: um erro desfazia a contagem). Limite passado: erro LR429.
create function public.pedir_setup_engenheiro(p_user uuid) returns text
language plpgsql security definer set search_path = '' as $$
begin
  if p_user is null then
    raise exception 'sem piloto' using errcode = '22023';
  end if;
  perform public.subir_contador('setup:min:' || p_user::text, date_trunc('minute', now()), 1, 3);
  if not public.tem_plano_pago(p_user) then
    return 'plano';
  end if;
  return 'ok';
end $$;

-- Mesmo antes de chamar a IA (só quando há alguma coisa que ela possa sugerir): os limites
-- que custam. Limite passado: erro LR429.
create function public.gastar_setup_engenheiro(p_user uuid) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if p_user is null then
    raise exception 'sem piloto' using errcode = '22023';
  end if;
  perform public.subir_contador('setup:dia:' || p_user::text, date_trunc('day', now()), 1, 10);
  perform public.subir_contador('setup:global', date_trunc('hour', now()), 1, 300);
end $$;

-- Os dados da sessão para a IA: a sessão, as voltas (no máximo 80), a média por curva das
-- voltas válidas (no máximo 60 curvas) e o setup atual (o da melhor volta válida com setup;
-- sem ela, o da última volta com setup). null se a sessão não for deste piloto.
create function public.dados_setup_engenheiro(p_user uuid, p_session uuid) returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object(
    'jogo', s.jogo,
    'ano_regras', s.ano_regras,
    'pista', s.pista,
    'carro', s.carro,
    'tipo_sessao', s.tipo_sessao,
    'condicoes', s.condicoes,
    'voltas', coalesce((
      select jsonb_agg(jsonb_build_object(
        'numero', l.numero, 'tempo_ms', l.tempo_ms, 's1_ms', l.s1_ms, 's2_ms', l.s2_ms,
        's3_ms', l.s3_ms, 'valida', l.valida) order by l.numero)
      from (select * from public.laps x where x.session_id = s.id order by x.numero limit 80) l
    ), '[]'::jsonb),
    'curvas', coalesce((
      select jsonb_agg(c order by (c ->> 'curva')::int)
      from (
        select jsonb_build_object(
          'curva', m.curva,
          'voltas', count(*),
          'vmin_kmh', round(avg(m.vmin_kmh)::numeric, 1),
          'vmin_desvio', round(stddev_samp(m.vmin_kmh)::numeric, 1),
          'travagem_m', round(avg(m.travagem_m)::numeric, 1),
          'aceleracao_m', round(avg(m.aceleracao_m)::numeric, 1),
          'delta_ms', round(avg(m.delta_ms)::numeric)
        ) as c
        from public.corner_metrics m
        join public.laps l on l.id = m.lap_id
        where l.session_id = s.id and l.valida
        group by m.curva
        order by m.curva
        limit 60
      ) cs
    ), '[]'::jsonb),
    'setup', coalesce(
      (select ls.setup from public.laps l join public.lap_setups ls on ls.lap_id = l.id
       where l.session_id = s.id and l.valida and l.tempo_ms is not null
       order by l.tempo_ms, l.numero limit 1),
      (select ls.setup from public.laps l join public.lap_setups ls on ls.lap_id = l.id
       where l.session_id = s.id order by l.numero desc limit 1)
    ),
    'volta_do_setup', coalesce(
      (select l.numero from public.laps l join public.lap_setups ls on ls.lap_id = l.id
       where l.session_id = s.id and l.valida and l.tempo_ms is not null
       order by l.tempo_ms, l.numero limit 1),
      (select l.numero from public.laps l join public.lap_setups ls on ls.lap_id = l.id
       where l.session_id = s.id order by l.numero desc limit 1)
    )
  )
  from public.sessions s
  where p_user is not null and s.id = p_session and s.user_id = p_user
$$;

-- A sugestão guardada desta sessão (null se não houver ou se a sessão não for deste piloto).
create function public.sugestao_setup_guardada(p_user uuid, p_session uuid) returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object('resposta', g.resposta, 'modelo', g.modelo, 'criada', g.created_at)
  from public.setup_sugestoes g
  where p_user is not null and g.session_id = p_session and g.user_id = p_user
$$;

-- Guarda (substitui) a sugestão da sessão. Só se a sessão for deste piloto.
create function public.guardar_sugestao_setup(p_user uuid, p_session uuid, p_resposta jsonb, p_modelo text)
returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  if p_user is null or not exists (
    select 1 from public.sessions s where s.id = p_session and s.user_id = p_user
  ) then
    return false;
  end if;
  insert into public.setup_sugestoes (session_id, user_id, resposta, modelo)
  values (p_session, p_user, p_resposta, p_modelo)
  on conflict (session_id) do update
    set resposta = excluded.resposta, modelo = excluded.modelo, created_at = now();
  return true;
end $$;

revoke execute on function public.config_ia_servico() from public, anon, authenticated;
revoke execute on function public.pedir_setup_engenheiro(uuid) from public, anon, authenticated;
revoke execute on function public.gastar_setup_engenheiro(uuid) from public, anon, authenticated;
revoke execute on function public.dados_setup_engenheiro(uuid, uuid) from public, anon, authenticated;
revoke execute on function public.sugestao_setup_guardada(uuid, uuid) from public, anon, authenticated;
revoke execute on function public.guardar_sugestao_setup(uuid, uuid, jsonb, text) from public, anon, authenticated;
grant execute on function public.config_ia_servico() to service_role;
grant execute on function public.pedir_setup_engenheiro(uuid) to service_role;
grant execute on function public.gastar_setup_engenheiro(uuid) to service_role;
grant execute on function public.dados_setup_engenheiro(uuid, uuid) to service_role;
grant execute on function public.sugestao_setup_guardada(uuid, uuid) to service_role;
grant execute on function public.guardar_sugestao_setup(uuid, uuid, jsonb, text) to service_role;
