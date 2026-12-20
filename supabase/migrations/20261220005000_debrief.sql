-- Debrief com o engenheiro (passo 3.3, PLANO §4.8): depois da sessão, o piloto conversa
-- no site com o engenheiro (IA na cloud) sobre os dados dessa sessão. O engenheiro começa
-- com um resumo, o piloto conta o que sentiu e a conversa acaba em decisões (setup,
-- treino, alvo), que o próximo debrief na mesma pista volta a ler.
--
-- - Só o servidor do site fala com o modelo de IA (a chave nunca sai do servidor).
-- - Só os planos pagos (o mesmo critério da voz da ElevenLabs: tem_plano_pago).
-- - Mensagens e decisões só se escrevem por guardar_debrief (valida tudo e confirma que a
--   sessão é do piloto). O piloto só lê e apaga as suas.
-- - Limites (PROPOSTA do Claude, a afinar com o custo real no beta): por piloto, 6 respostas
--   por minuto e 30 por dia; 20 mensagens do piloto por sessão; todos, 2 000 respostas por
--   hora (teto de custo).

create table public.debrief_mensagens (
  id bigint generated always as identity primary key,
  session_id uuid not null references public.sessions (id) on delete cascade,
  user_id uuid not null references public.profiles (id) on delete cascade,
  papel text not null check (papel in ('piloto', 'engenheiro')),
  texto text not null check (length(texto) between 1 and 2000),
  created_at timestamptz not null default now()
);
create index on public.debrief_mensagens (session_id, id);
create index on public.debrief_mensagens (user_id);

create table public.debrief_decisoes (
  id bigint generated always as identity primary key,
  session_id uuid not null references public.sessions (id) on delete cascade,
  user_id uuid not null references public.profiles (id) on delete cascade,
  tipo text not null check (tipo in ('setup', 'treino', 'alvo', 'nota')),
  texto text not null check (length(texto) between 1 and 300),
  created_at timestamptz not null default now()
);
create index on public.debrief_decisoes (session_id);
create index on public.debrief_decisoes (user_id, created_at desc);

-- Pedidos de uso único: pedir_debrief cria um (já com o plano e os limites verificados) e
-- guardar_debrief só grava se consumir um com menos de 3 minutos. Sem isto, guardar_debrief
-- chamada à mão escapava ao plano e aos limites. Só as funções lhe mexem.
create table public.debrief_pedidos (
  id bigint generated always as identity primary key,
  session_id uuid not null references public.sessions (id) on delete cascade,
  user_id uuid not null references public.profiles (id) on delete cascade,
  criado_em timestamptz not null default now()
);
create index on public.debrief_pedidos (user_id, session_id, criado_em);
alter table public.debrief_pedidos enable row level security;
revoke all on public.debrief_pedidos from public, anon, authenticated;

alter table public.debrief_mensagens enable row level security;
alter table public.debrief_decisoes enable row level security;
revoke all on public.debrief_mensagens, public.debrief_decisoes from public, anon, authenticated;
grant select, delete on public.debrief_mensagens, public.debrief_decisoes to authenticated;
create policy "debrief: o próprio lê" on public.debrief_mensagens for select using (user_id = (select auth.uid()));
create policy "debrief: o próprio apaga" on public.debrief_mensagens for delete using (user_id = (select auth.uid()));
create policy "decisões: o próprio lê" on public.debrief_decisoes for select using (user_id = (select auth.uid()));
create policy "decisões: o próprio apaga" on public.debrief_decisoes for delete using (user_id = (select auth.uid()));

-- Tem plano pago quem tem a sessão? (Para a página mostrar logo o aviso do plano.)
create function public.tenho_debrief() returns boolean
language sql stable security definer set search_path = '' as $$
  select (select auth.uid()) is not null and public.tem_plano_pago((select auth.uid()))
$$;

-- Antes de cada resposta do engenheiro (chamada pelo servidor do site, com a sessão do
-- piloto). Devolve 'ok' (e cria um pedido de uso único), 'plano' (sem plano pago) ou
-- 'cheio' (a conversa desta sessão já tem 20 mensagens do piloto). Limite passado: erro
-- LR429. Sessão que não é do piloto: erro 42501. Quem a chamar à mão só gasta os próprios
-- limites.
create function public.pedir_debrief(p_sessao uuid) returns text
language plpgsql security definer set search_path = '' as $$
declare
  eu uuid := (select auth.uid());
begin
  if eu is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if not exists (select 1 from public.sessions s where s.id = p_sessao and s.user_id = eu) then
    raise exception 'sessão desconhecida' using errcode = '42501';
  end if;
  -- Primeiro o limite por minuto (também para quem não tem plano), depois o plano.
  perform public.subir_contador('debrief:min:' || eu::text, date_trunc('minute', now()), 1, 6);
  if not public.tem_plano_pago(eu) then
    return 'plano';
  end if;
  if (select count(*) from public.debrief_mensagens m
      where m.session_id = p_sessao and m.papel = 'piloto') >= 20 then
    return 'cheio';
  end if;
  perform public.subir_contador('debrief:dia:' || eu::text, date_trunc('day', now()), 1, 30);
  perform public.subir_contador('debrief:global', date_trunc('hour', now()), 1, 2000);
  delete from public.debrief_pedidos p where p.criado_em < now() - interval '1 day';
  insert into public.debrief_pedidos (session_id, user_id) values (p_sessao, eu);
  return 'ok';
end $$;

-- Guarda uma volta da conversa: a mensagem do piloto (nula na abertura), a resposta do
-- engenheiro e até 3 decisões novas ([{tipo, texto}]; no máximo 10 por sessão, as que
-- passarem não se guardam). Valida tudo aqui: o servidor não é a única defesa. Precisa de
-- um pedido de pedir_debrief (erro 42501 sem ele); a abertura só entra numa conversa vazia
-- e a mensagem do piloto só até às 20 (erro P0001: dois separadores ao mesmo tempo).
create function public.guardar_debrief(p_sessao uuid, p_piloto text, p_engenheiro text, p_decisoes jsonb)
returns void
language plpgsql security definer set search_path = '' as $$
declare
  eu uuid := (select auth.uid());
  d jsonb;
  ja int;
begin
  if eu is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if not exists (select 1 from public.sessions s where s.id = p_sessao and s.user_id = eu) then
    raise exception 'sessão desconhecida' using errcode = '42501';
  end if;
  if p_engenheiro is null or length(p_engenheiro) not between 1 and 2000
     or (p_piloto is not null and length(p_piloto) not between 1 and 1000) then
    raise exception 'texto inválido' using errcode = '22023';
  end if;
  if p_decisoes is null then
    p_decisoes := '[]'::jsonb;
  end if;
  if jsonb_typeof(p_decisoes) <> 'array' or jsonb_array_length(p_decisoes) > 3 then
    raise exception 'decisões inválidas' using errcode = '22023';
  end if;
  -- Uma conversa de cada vez por piloto (dois separadores ao mesmo tempo não baralham a ordem).
  perform pg_advisory_xact_lock(hashtextextended('debrief:' || eu::text, 0));
  delete from public.debrief_pedidos p
  where p.id = (
    select q.id from public.debrief_pedidos q
    where q.user_id = eu and q.session_id = p_sessao and q.criado_em > now() - interval '3 minutes'
    order by q.criado_em limit 1
  );
  if not found then
    raise exception 'sem pedido' using errcode = '42501';
  end if;
  if p_piloto is null and exists (select 1 from public.debrief_mensagens m where m.session_id = p_sessao) then
    raise exception 'debrief já começado' using errcode = 'P0001';
  end if;
  if p_piloto is not null and (select count(*) from public.debrief_mensagens m
      where m.session_id = p_sessao and m.papel = 'piloto') >= 20 then
    raise exception 'conversa cheia' using errcode = 'P0001';
  end if;
  if p_piloto is not null then
    insert into public.debrief_mensagens (session_id, user_id, papel, texto)
    values (p_sessao, eu, 'piloto', p_piloto);
  end if;
  insert into public.debrief_mensagens (session_id, user_id, papel, texto)
  values (p_sessao, eu, 'engenheiro', p_engenheiro);
  select count(*) into ja from public.debrief_decisoes x where x.session_id = p_sessao;
  for d in select * from jsonb_array_elements(p_decisoes) loop
    if jsonb_typeof(d) <> 'object'
       or jsonb_typeof(d -> 'tipo') <> 'string' or jsonb_typeof(d -> 'texto') <> 'string'
       or (d ->> 'tipo') not in ('setup', 'treino', 'alvo', 'nota')
       or length(d ->> 'texto') not between 1 and 300 then
      raise exception 'decisão inválida' using errcode = '22023';
    end if;
    exit when ja >= 10;
    insert into public.debrief_decisoes (session_id, user_id, tipo, texto)
    values (p_sessao, eu, d ->> 'tipo', d ->> 'texto');
    ja := ja + 1;
  end loop;
end $$;

revoke execute on function public.tenho_debrief() from public, anon;
grant execute on function public.tenho_debrief() to authenticated;
revoke execute on function public.pedir_debrief(uuid) from public, anon;
revoke execute on function public.guardar_debrief(uuid, text, text, jsonb) from public, anon;
grant execute on function public.pedir_debrief(uuid) to authenticated;
grant execute on function public.guardar_debrief(uuid, text, text, jsonb) to authenticated;
