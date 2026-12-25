-- Conversa por voz no debrief ("chamada" no código). Contrato: docs/CHAMADA.md, secção 1.
--
-- Nasce DESLIGADA (chamada_config.ligada = false, so_admin = true): esta migração não muda nada
-- do que o piloto vê. Só a base de dados: as funções do Supabase `chamada`, `chamada-modelo` e
-- `chamada-fim` chamam o que está aqui com a service role.
--
-- Como se protege o dinheiro:
--   - pedir_chamada reserva o tempo e o custo à cabeça, um pedido de cada vez (trinco 'chamada');
--   - o acerto troca a reserva pelo que a ElevenLabs diz que se gastou; se ela nunca disser, ao
--     piloto conta só o tempo falado e no total de todos fica a reserva;
--   - o uso fica em tabelas à parte (uso_chamada, uso_chamada_total): apagar a sessão ou a conta
--     não devolve minutos.
--
-- Trincos: quem mexe no uso (pedir, terminar, liquidar, por_acertar) começa pelo trinco 'chamada'
-- e só depois bloqueia a linha da chamada; os outros bloqueiam só a linha. Nunca ao contrário:
-- guardar_turno, que já tem a linha quando dá por que só falta o acerto, tenta o trinco sem esperar.
--
-- Todos os update e delete têm where: nos pedidos pela API o Supabase recusa os que não têm.
--
-- Funções mudadas (reposição: a definição anterior está no ficheiro indicado):
--   pedir_debrief(uuid), guardar_debrief(uuid, text, text, jsonb) → 20261220005000 (troca de texto)
--   exportar_meus_dados(text, int), admin_metricas()             → 20261220058000 (troca de texto)
--   custos_por_piloto(date, date)                                → 20261220003100 + 20261220058000

-- ---------------------------------------------------------------------------------------
-- 1. Configuração (uma linha)

-- {"pt-PT": {"engenheiro": "<voice_id>", "voz1": …, "voz2": …, "voz3": …}}, com as 4 vozes.
create function public.chamada_vozes_ok(v jsonb) returns boolean
language sql immutable set search_path = '' as $$
  select case when jsonb_typeof(v) = 'object' then not exists (
    select 1 from jsonb_each(v) l
    where l.key not in ('pt-PT', 'pt-BR', 'es-ES', 'en-GB')
       or case when jsonb_typeof(l.value) = 'object' then
            (select count(*) from jsonb_each(l.value)) <> 4
            or (select count(*) from jsonb_each(l.value) x
                where x.key in ('engenheiro', 'voz1', 'voz2', 'voz3')
                  and jsonb_typeof(x.value) = 'string' and x.value #>> '{}' ~ '^[A-Za-z0-9]{8,64}$') <> 4
          else true end)
  else false end
$$;
revoke execute on function public.chamada_vozes_ok(jsonb) from public, anon, authenticated;

create table public.chamada_config (
  id boolean primary key default true check (id),
  ligada boolean not null default false,
  so_admin boolean not null default true,
  linguas text[] not null default '{pt-PT}'
    check (cardinality(linguas) between 1 and 4 and linguas <@ array['pt-PT', 'pt-BR', 'es-ES', 'en-GB']),
  minutos_piloto_mes int not null default 30 check (minutos_piloto_mes between 0 and 600),
  minutos_beta_mes int not null default 10 check (minutos_beta_mes between 0 and 600),
  max_segundos int not null default 600 check (max_segundos between 60 and 600),
  max_respostas int not null default 30 check (max_respostas between 1 and 60),
  teto_minutos_mes int not null default 15 check (teto_minutos_mes between 0 and 100000),
  teto_eur_mes numeric(8, 2) not null default 25 check (teto_eur_mes between 0 and 10000),
  teto_eur_piloto numeric(8, 2) not null default 4 check (teto_eur_piloto between 0 and 10000),
  creditos_reserva int not null default 6000 check (creditos_reserva between 0 and 10000000),
  usd_por_eur numeric(8, 4) not null default 1.0695 check (usd_por_eur between 0.5 and 2),
  -- USD por milhão de tokens.
  precos_modelo jsonb not null default '{"entrada": 2, "escrita": 2.5, "leitura": 0.1, "saida": 10}'
    check (precos_modelo ?& array['entrada', 'escrita', 'leitura', 'saida'] and public.extras_campos_ok(precos_modelo,
      '{"entrada": ["n", 0, 1000, false], "escrita": ["n", 0, 1000, false], "leitura": ["n", 0, 1000, false], "saida": ["n", 0, 1000, false]}')),
  -- Quando se desligou o uso dos conteúdos para treino na ElevenLabs. Sem esta data, não liga.
  treino_excluido_em timestamptz,
  modelo text not null default 'claude-sonnet-5-5' check (modelo ~ '^claude-[a-z0-9-]{3,60}$'),
  modelo_voz text not null default 'eleven_v4_turbo' check (modelo_voz ~ '^eleven_[a-z0-9_]{1,40}$'),
  agentes jsonb not null default '{}' check (
    jsonb_typeof(agentes) = 'object' and agentes - array['pt-PT', 'pt-BR', 'es-ES', 'en-GB'] = '{}'
    and not jsonb_path_exists(agentes, 'strict $.* ? (@.type() != "string" || !(@ like_regex "^[A-Za-z0-9_-]{8,80}$"))')),
  vozes jsonb not null default '{}' check (public.chamada_vozes_ok(vozes)),
  -- Ids na ElevenLabs (não são segredos: esses ficam no Vault).
  webhook_id text check (webhook_id ~ '^[A-Za-z0-9_-]{4,80}$'),
  segredo_modelo_id text check (segredo_modelo_id ~ '^[A-Za-z0-9_-]{4,80}$'),
  segredos_em jsonb not null default '{}',
  endereco text check (endereco ~ '^https://[a-z0-9.-]+(:[0-9]+)?/functions/v1/chamada$'),
  -- Última passagem do pg_cron (prova de que a ronda corre).
  ronda_em timestamptz,
  aviso_teto_mes date,
  atualizado_em timestamptz not null default now(),
  atualizado_por uuid references public.profiles (id) on delete set null
);
insert into public.chamada_config (id) values (true);
comment on table public.chamada_config is
  'Conversa por voz no debrief: interruptor, limites e ids. Só o Super Admin lê; só as funções escrevem.';

alter table public.chamada_config enable row level security;
revoke all on public.chamada_config from public, anon, authenticated;
grant select on public.chamada_config to authenticated;
create policy "chamada_config: o Super Admin lê" on public.chamada_config for select to authenticated
  using ((select public.is_super_admin()));
create trigger auditoria_chamada after insert or update or delete on public.chamada_config
  for each row execute function public.auditar_alteracao_admin('chamada', '', '', 'id,endereco,ronda_em,aviso_teto_mes', '');
revoke truncate on public.chamada_config from public, anon, authenticated, service_role;

-- ---------------------------------------------------------------------------------------
-- 2. As chamadas
create table public.debrief_chamadas (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references public.profiles (id) on delete cascade,
  session_id uuid references public.sessions (id) on delete set null,
  lingua text not null check (lingua in ('pt-PT', 'pt-BR', 'es-ES', 'en-GB')),
  estado text not null default 'a_tocar' check (estado in ('a_tocar', 'aberta', 'terminada', 'liquidada', 'sem_efeito')),
  -- O mês (UTC) em que se pediu: é nele que se acerta.
  mes date not null check (extract(day from mes) = 1),
  criada_em timestamptz not null default now(),
  aberta_em timestamptz,
  prazo timestamptz not null,
  fim timestamptz,
  segundos_reservados int not null check (segundos_reservados between 60 and 600),
  eur_reservados numeric(10, 4) not null check (eur_reservados >= 0),
  segundos int check (segundos >= 0),
  custo_eur numeric(10, 4) check (custo_eur >= 0),
  estimado boolean not null default false,
  respostas int not null default 0 check (respostas >= 0),
  motivo_fim text check (motivo_fim in ('despedida', 'prazo', 'respostas', 'interruptor', 'falhas', 'silencio',
    'piloto', 'caiu', 'sem_resposta', 'sem_creditos', 'falhou')),
  participantes jsonb not null default '[]',
  valores jsonb,
  notas text,
  abertura text,
  -- A prova do aviso dado antes de abrir o microfone.
  aviso_versao text not null check (aviso_versao ~ '^[0-9A-Za-z._-]{1,40}$'),
  aviso_em timestamptz not null,
  tokens jsonb not null default '{"entrada": 0, "escrita": 0, "leitura": 0, "saida": 0}'
);
create index on public.debrief_chamadas (user_id, criada_em desc);
create index on public.debrief_chamadas (session_id);
-- Uma de cada vez por piloto.
create unique index debrief_chamadas_uma_aberta on public.debrief_chamadas (user_id) where estado in ('a_tocar', 'aberta');
comment on table public.debrief_chamadas is
  'Uma conversa por voz com o engenheiro. O piloto lê as suas, sem os dados internos; só as funções escrevem.';
comment on column public.debrief_chamadas.valores is
  'Os valores medidos que o engenheiro pode dizer. Com notas e abertura, apaga-se no acerto.';

-- Cada ligação à ElevenLabs. Se a conversa cair e o piloto retomar, há mais do que uma. Se a conta
-- for apagada, fica só o id, sem piloto nem chamada, até a ronda o apagar também na ElevenLabs.
create table public.chamada_conversas (
  conversa_id text primary key check (conversa_id ~ '^[A-Za-z0-9_-]{8,80}$'),
  chamada_id uuid references public.debrief_chamadas (id) on delete set null,
  estado text not null default 'a_tocar' check (estado in ('a_tocar', 'ativa', 'substituida', 'liquidada')),
  criada_em timestamptz not null default now(),
  primeira_em timestamptz,
  ultima_em timestamptz,
  segundos int check (segundos >= 0),
  custo_usd numeric(10, 5) check (custo_usd >= 0),
  lida_em timestamptz,
  apagada_em timestamptz
);
create index on public.chamada_conversas (chamada_id);
comment on column public.chamada_conversas.custo_usd is
  'Nulo numa conversa liquidada = a ElevenLabs nunca respondeu (acerto estimado ao fim de 24 h).';

-- Cada pedido de resposta. Vive só até ao acerto.
create table public.chamada_turnos (
  id bigint generated always as identity primary key,
  chamada_id uuid not null references public.debrief_chamadas (id) on delete cascade,
  conversa_id text not null,
  ordem int not null,
  posicao int not null,
  chave text not null check (chave ~ '^[0-9a-f]{64}$'),
  tipo text check (tipo in ('abertura', 'retomar', 'resposta', 'silencio', 'falha', 'fim')),
  piloto text check (length(piloto) between 1 and 1000),
  frases jsonb not null default '[]',
  -- Quantas frases o piloto ouviu; nulo = todas.
  ouvidas int,
  -- O que a ElevenLabs diz que ele ouviu, se o disse antes de a resposta estar guardada (guardar_turno conta-as).
  ouvido text,
  -- O que o piloto ainda disse depois desta resposta, sem ninguém lhe responder (liquidar_conversa).
  depois text check (length(depois) between 1 and 1000),
  -- Já no debrief: a mensagem com a fala do piloto, e os números guardados para o que chegue mais tarde (a resposta
  -- que ainda se estava a escrever, até 10 mensagens, e um `depois`).
  mensagem bigint,
  lugares bigint[],
  lugar bigint,
  decisoes jsonb not null default '[]',
  fim text check (fim in ('despedida', 'prazo', 'respostas', 'interruptor', 'falhas', 'silencio')),
  estado text not null default 'em_curso' check (estado in ('em_curso', 'feito', 'substituido')),
  pedido_em timestamptz not null default now(),
  feito_em timestamptz,
  unique (chamada_id, ordem)
);
create unique index chamada_turnos_posicao on public.chamada_turnos (conversa_id, posicao) where estado <> 'substituido';

-- O que se gastou por mês, já com as reservas. À parte das chamadas, de propósito.
create table public.uso_chamada (
  user_id uuid not null references auth.users (id) on delete cascade,
  mes date not null check (extract(day from mes) = 1),
  segundos int not null default 0 check (segundos >= 0),
  eur numeric(10, 4) not null default 0 check (eur >= 0),
  tentativas int not null default 0 check (tentativas >= 0),
  primary key (user_id, mes)
);
create table public.uso_chamada_total (
  mes date primary key check (extract(day from mes) = 1),
  segundos int not null default 0 check (segundos >= 0),
  eur numeric(10, 4) not null default 0 check (eur >= 0)
);

alter table public.debrief_chamadas enable row level security;
alter table public.chamada_conversas enable row level security;
alter table public.chamada_turnos enable row level security;
alter table public.uso_chamada enable row level security;
alter table public.uso_chamada_total enable row level security;
revoke all on public.debrief_chamadas, public.chamada_conversas, public.chamada_turnos, public.uso_chamada,
  public.uso_chamada_total from public, anon, authenticated;
grant select (id, session_id, lingua, estado, criada_em, aberta_em, fim, segundos, motivo_fim)
  on public.debrief_chamadas to authenticated;
create policy "chamadas: o próprio lê" on public.debrief_chamadas for select to authenticated
  using (user_id = (select auth.uid()));
grant select on public.uso_chamada_total to authenticated;
create policy "uso_chamada_total: o Super Admin lê" on public.uso_chamada_total for select to authenticated
  using ((select public.is_super_admin()));

-- ---------------------------------------------------------------------------------------
-- 3. Mudanças em tabelas que já existem
alter table public.debrief_mensagens
  add column origem text not null default 'texto' check (origem in ('texto', 'voz')),
  add column especialista text check (especialista in
    ('performance', 'spotter', 'diretor', 'pneus', 'energia', 'estratega', 'meteorologia', 'setup', 'sistemas')),
  add column chamada_id uuid references public.debrief_chamadas (id) on delete set null;
create index on public.debrief_mensagens (chamada_id);

-- A estimativa usada nas reservas. O custo a sério fica em debrief_chamadas.custo_eur.
alter table public.custos_precos
  add column eur_por_minuto_chamada numeric(10, 4) not null default 0.11 check (eur_por_minuto_chamada between 0 and 10);

alter table public.avisos drop constraint avisos_tipo_check,
  add constraint avisos_tipo_check check (tipo in ('licenca_nivel', 'pc_ligado', 'equipa_entrou', 'beta_decisao', 'recompensa',
    'plano_pago', 'plano_acaba', 'livre_resolucao', 'chamada_teto'));

-- ---------------------------------------------------------------------------------------
-- 4. Peças internas (ninguém as chama de fora)

-- O que falta para se poder ligar.
create function public.chamada_falta() returns text[]
language sql stable security definer set search_path = '' as $$
  select array_remove(array[
    case when c.treino_excluido_em is null then 'treino' end,
    case when (select count(*) from vault.secrets s
               where s.name in ('chamada_elevenlabs', 'chamada_modelo', 'chamada_webhook')) < 3 then 'segredos' end,
    case when not c.agentes ?& c.linguas then 'agentes' end,
    case when not c.vozes ?& c.linguas then 'vozes' end,
    case when c.ronda_em is null or c.ronda_em < now() - interval '15 minutes' then 'ronda' end
  ], null)
  from public.chamada_config c
$$;

-- Este piloto pode falar agora? Devolve a `Disponibilidade` do contrato. Uma chamada com o prazo
-- passado não conta como "em curso": pedir_chamada fecha-a antes.
create function public.chamada_disponivel(p_user uuid, p_lingua text) returns jsonb
language plpgsql stable security definer set search_path = '' as $$
declare
  c public.chamada_config;
  v_preco numeric := (select p.eur_por_minuto_chamada from public.custos_precos p);
  v_mes date := date_trunc('month', now() at time zone 'utc')::date;
  v_aberta uuid;
  v_hora int;
  v_dia int;
  v_hora_todas int;
  v_dia_todas int;
  v_piloto numeric;
  v_todos numeric;
  v_motivo text;
begin
  select * into c from public.chamada_config;
  v_motivo := case
    when not c.ligada or c.treino_excluido_em is null or not p_lingua = any (c.linguas)
      or not c.agentes ? p_lingua or not c.vozes ? p_lingua
      or (c.so_admin and not exists (select 1 from public.super_admins a where a.user_id = p_user)) then 'desligada'
    when not public.tem_plano_pago(p_user) then 'plano'
    when not exists (select 1 from public.profiles p
                     where p.id = p_user and p.data_nascimento <= current_date - interval '18 years') then 'idade' end;
  if v_motivo is not null then
    return jsonb_build_object('disponivel', false, 'motivo', v_motivo, 'minutos_restantes', 0, 'max_s', 0);
  end if;

  select d.id into v_aberta from public.debrief_chamadas d
   where d.user_id = p_user and d.estado in ('a_tocar', 'aberta') and d.prazo > now();
  -- As canceladas contam. As que falharam por nossa causa só contam para um limite mais folgado.
  select count(*) filter (where x.conta and x.recente), count(*) filter (where x.conta), count(*) filter (where x.recente), count(*)
    into v_hora, v_dia, v_hora_todas, v_dia_todas
    from (select coalesce(d.motivo_fim, '') not in ('sem_creditos', 'falhou') as conta, d.criada_em > now() - interval '1 hour' as recente
          from public.debrief_chamadas d where d.user_id = p_user and d.criada_em > now() - interval '24 hours') x;
  -- O que sobra, em segundos: ao piloto e a todos, em minutos e em euros (sem preço, só minutos).
  select least(l.s - coalesce(u.segundos, 0), (c.teto_eur_piloto - coalesce(u.eur, 0)) * 60 / nullif(v_preco, 0)) into v_piloto
    from (select 60 * case when public.plano_pago_real(p_user) then c.minutos_piloto_mes else c.minutos_beta_mes end as s) l
    left join public.uso_chamada u on u.user_id = p_user and u.mes = v_mes;
  select least(c.teto_minutos_mes * 60 - coalesce(sum(u.segundos), 0), (c.teto_eur_mes - coalesce(sum(u.eur), 0)) * 60 / nullif(v_preco, 0))
    into v_todos from public.uso_chamada_total u where u.mes = v_mes;

  v_motivo := case
    when v_aberta is not null then 'em_curso'
    when v_hora >= 3 or v_dia >= 6 or v_hora_todas >= 10 or v_dia_todas >= 30 then 'tentativas'
    when v_piloto < 60 then 'limite_piloto'
    when v_todos < 60 then 'teto' end;
  return jsonb_strip_nulls(jsonb_build_object(
    'disponivel', v_motivo is null,
    'motivo', v_motivo,
    'minutos_restantes', floor(greatest(0, least(v_piloto, v_todos)) / 60)::int,
    'max_s', case when v_motivo is null then floor(least(c.max_segundos, v_piloto, v_todos))::int else 0 end,
    'chamada_por_terminar', v_aberta));
end $$;

-- Quantas frases couberam inteiras no que o piloto ouviu. Compara só letras e algarismos, sem as
-- etiquetas de voz. Nulo se o que se ouviu não for o início do que se disse (não se sabe).
create function public.frases_ouvidas(p_frases jsonb, p_ouvido text) returns int
language plpgsql immutable set search_path = '' as $$
declare
  ouvido text := regexp_replace(lower(regexp_replace(p_ouvido, '<[^>]*>', '', 'g')), '[^[:alnum:]]', '', 'g');
  dito text := '';
  n int := 0;
  f text;
begin
  for f in select x.j ->> 'falado' from jsonb_array_elements(p_frases) with ordinality x (j, i) order by x.i loop
    dito := dito || regexp_replace(lower(regexp_replace(f, '<[^>]*>', '', 'g')), '[^[:alnum:]]', '', 'g');
    if length(dito) <= length(ouvido) then
      n := n + 1;
    end if;
  end loop;
  return case when starts_with(dito, ouvido) then n end;
end $$;

-- Só as palavras de uma fala, em minúsculas e com um espaço de cada lado, para comparar falas.
create function public.palavras_chamada(p_fala text) returns text
language sql immutable set search_path = '' as $$
  select regexp_replace(lower(' ' || p_fala || ' '), '[^[:alnum:]]+', ' ', 'g')
$$;

-- As frases ouvidas de um turno, juntas por quem fala seguido (`de` e `ate`: que frases são).
create function public.chamada_falas(p_frases jsonb, p_ouvidas int)
returns table (especialista text, texto text, de int, ate int)
language sql immutable set search_path = '' as $$
  select x.quem, left(string_agg(x.texto, ' ' order by x.i), 2000), min(x.i)::int, max(x.i)::int
  from (select f.i, f.j ->> 'especialista' as quem, f.j ->> 'texto' as texto,
               f.i - row_number() over (partition by f.j ->> 'especialista' order by f.i) as grupo
        from jsonb_array_elements(p_frases) with ordinality f (j, i)
        where p_ouvidas is null or f.i <= p_ouvidas) x
  group by x.quem, x.grupo
  order by min(x.i)
$$;

-- Põe no debrief o que o piloto ouviu da resposta de um turno, uma mensagem por quem fala seguido, nos números
-- guardados para ela, se os há. Devolve as frases com a mensagem onde ficou cada uma, para fim_da_conversa a corrigir.
create function public.chamada_resposta_no_debrief(c public.debrief_chamadas, t public.chamada_turnos) returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  g record;
  m bigint;
begin
  for g in select f.*, row_number() over (order by f.de) as n from public.chamada_falas(t.frases, t.ouvidas) f order by f.de loop
    m := coalesce(t.lugares[g.n], nextval(pg_get_serial_sequence('public.debrief_mensagens', 'id')));
    insert into public.debrief_mensagens (id, session_id, user_id, papel, texto, created_at, origem, especialista, chamada_id)
    overriding system value values (m, c.session_id, c.user_id, 'engenheiro', g.texto, c.fim, 'voz', g.especialista, c.id);
    for i in g.de .. g.ate loop
      t.frases := jsonb_set(t.frases, array[(i - 1)::text, 'mensagem'], to_jsonb(m));
    end loop;
  end loop;
  return t.frases;
end $$;

-- Junta as decisões de uma resposta às da sessão, até haver 10.
create function public.chamada_decisoes_no_debrief(c public.debrief_chamadas, p_decisoes jsonb) returns void
language sql security definer set search_path = '' as $$
  insert into public.debrief_decisoes (session_id, user_id, tipo, texto)
  select c.session_id, c.user_id, d.j ->> 'tipo', d.j ->> 'texto' from jsonb_array_elements(p_decisoes) with ordinality d (j, i)
   order by d.i limit greatest(0, 10 - (select count(*) from public.debrief_decisoes x where x.session_id = c.session_id))
$$;

-- O piloto apagou a conversa do debrief? Algum turno tem lá mensagens, e já não está nenhuma. As que saíram por ele não
-- as ter ouvido não contam (fim_da_conversa tira-lhes a marca).
create function public.chamada_apagada(p_chamada uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.chamada_turnos t
                 where t.chamada_id = p_chamada and (t.mensagem is not null or t.frases @? '$[*].mensagem'))
     and not exists (select 1 from public.debrief_mensagens m where m.chamada_id = p_chamada)
$$;

-- Fecha uma chamada por acabar e copia a conversa para o debrief, também a fala do piloto a que ainda
-- ninguém respondeu. Quem chama já bloqueou a linha e, se tiver o trinco 'chamada', chama a seguir
-- acertar_chamada (é lá que uma chamada sem conversas passa a sem_efeito, com a reserva de volta).
create function public.fechar_chamada(p_chamada uuid, p_motivo text) returns void
language plpgsql security definer set search_path = '' as $$
declare
  c public.debrief_chamadas;
  t public.chamada_turnos;
  m bigint;
begin
  update public.debrief_chamadas x set estado = 'terminada', fim = now(), motivo_fim = p_motivo
   where x.id = p_chamada and x.estado in ('a_tocar', 'aberta') returning * into c;
  if not found then
    return;
  end if;
  if c.session_id is not null then
    -- O mesmo trinco do debrief escrito: as duas conversas não se misturam.
    perform pg_advisory_xact_lock(hashtextextended('debrief:' || c.user_id::text, 0));
    for t in select * from public.chamada_turnos x where x.chamada_id = c.id and x.estado <> 'substituido' order by x.ordem loop
      if t.piloto is not null then
        insert into public.debrief_mensagens (session_id, user_id, papel, texto, origem, chamada_id)
        values (c.session_id, c.user_id, 'piloto', t.piloto, 'voz', c.id) returning id into t.mensagem;
      end if;
      -- O que ainda falta chega depois de a chamada acabar, e o piloto pode já ter escrito mais no debrief: guardam-se
      -- os lugares, para não mudar a ordem. Os da resposta que se está a escrever (guardar_turno), e o da última fala.
      if t.estado = 'em_curso' then
        t.lugares := array(select nextval(pg_get_serial_sequence('public.debrief_mensagens', 'id')) from generate_series(1, 10));
      else
        t.frases := public.chamada_resposta_no_debrief(c, t);
      end if;
      if t.depois is not null then
        insert into public.debrief_mensagens (session_id, user_id, papel, texto, origem, chamada_id)
        values (c.session_id, c.user_id, 'piloto', t.depois, 'voz', c.id) returning id into m;
        t.mensagem := coalesce(t.mensagem, m);
      else
        t.lugar := nextval(pg_get_serial_sequence('public.debrief_mensagens', 'id'));
      end if;
      update public.chamada_turnos x set frases = t.frases, mensagem = t.mensagem, lugares = t.lugares, lugar = t.lugar where x.id = t.id;
      perform public.chamada_decisoes_no_debrief(c, t.decisoes);
    end loop;
  end if;
  update public.chamada_turnos x set estado = 'substituido' where x.chamada_id = c.id and x.estado = 'em_curso';
end $$;

-- Troca a reserva pelo que se gastou, quando a chamada já acabou e não falta saber de nenhuma
-- conversa. Por uma resposta que ainda se está a escrever espera-se até 1 minuto, ou 20 s se for uma
-- frase fixa, sem IA (se não vier, acerta a ronda). Devolve o estado em que ficou. Quem chama tem o
-- trinco 'chamada'.
create function public.acertar_chamada(p_chamada uuid) returns text
language plpgsql security definer set search_path = '' as $$
declare
  c public.debrief_chamadas;
  cfg public.chamada_config;
  v_preco numeric := (select p.eur_por_minuto_chamada from public.custos_precos p);
  v_segundos int;
  v_usd numeric;
  v_eur numeric;
  -- Uma conversa sem resposta da ElevenLabs em 24 h.
  v_sem_resposta boolean;
begin
  select * into c from public.debrief_chamadas x where x.id = p_chamada for update;
  if c.estado is distinct from 'terminada'
     or exists (select 1 from public.chamada_conversas v where v.chamada_id = c.id and v.estado <> 'liquidada')
     or exists (select 1 from public.chamada_turnos t where t.chamada_id = c.id and t.lugares is not null and t.feito_em is null
                  and t.pedido_em > now() - case when t.piloto is null then interval '20 seconds' else interval '1 minute' end) then
    return c.estado;
  end if;
  select * into cfg from public.chamada_config;
  select coalesce(sum(v.segundos), 0), coalesce(bool_or(v.custo_usd is null), false),
         coalesce(sum(coalesce(v.custo_usd, v.segundos / 60.0 * v_preco * cfg.usd_por_eur)), 0)
    into v_segundos, v_sem_resposta, v_usd
    from public.chamada_conversas v where v.chamada_id = c.id;
  if c.aberta_em is null and v_segundos = 0 and not v_sem_resposta then
    c.estado := 'sem_efeito';
    v_eur := 0;
  else
    c.estado := 'liquidada';
    v_eur := round((v_usd + (select sum((c.tokens ->> p.key)::numeric * p.value::numeric) / 1000000
                             from jsonb_each_text(cfg.precos_modelo) p)) / cfg.usd_por_eur, 4);
  end if;
  if v_sem_resposta then
    -- Ao piloto nunca se cobra mais do que a reserva; no total de todos, a reserva fica como está.
    v_segundos := least(v_segundos, c.segundos_reservados);
    v_eur := least(v_eur, c.eur_reservados);
  else
    update public.uso_chamada_total u
       set segundos = greatest(0, u.segundos - c.segundos_reservados + v_segundos),
           eur = greatest(0, u.eur - c.eur_reservados + v_eur)
     where u.mes = c.mes;
  end if;
  update public.uso_chamada u
     set segundos = greatest(0, u.segundos - c.segundos_reservados + v_segundos),
         eur = greatest(0, u.eur - c.eur_reservados + v_eur)
   where u.user_id = c.user_id and u.mes = c.mes;
  delete from public.chamada_turnos t where t.chamada_id = c.id;
  update public.debrief_chamadas x
     set estado = c.estado, segundos = v_segundos, custo_eur = v_eur, estimado = x.estimado or v_sem_resposta,
         valores = null, notas = null, abertura = null
   where x.id = c.id;

  -- Aviso no sino dos Super Admins ao passar 70% de um dos tetos, uma vez por mês.
  if coalesce(cfg.aviso_teto_mes, '-infinity') < c.mes and exists (
       select 1 from public.uso_chamada_total u
       where u.mes = c.mes and (u.segundos >= 0.7 * 60 * cfg.teto_minutos_mes or u.eur >= 0.7 * cfg.teto_eur_mes)) then
    update public.chamada_config set aviso_teto_mes = c.mes where id;
    perform public.criar_aviso(s.user_id, 'chamada_teto', 'admin', '{"pct": 70}')
      from public.super_admins s join public.profiles p on p.id = s.user_id;
  end if;
  return c.estado;
end $$;

-- O que a ronda tem para fazer na base de dados: chamadas a fechar (com o motivo) e chamadas
-- terminadas a que só falta o acerto (motivo nulo).
create function public.chamadas_a_fechar() returns table (id uuid, motivo text)
language sql stable security definer set search_path = '' as $$
  select x.id, x.motivo from (
    select c.id, c.estado, case
      when c.estado = 'a_tocar' and c.prazo <= now() then 'sem_resposta'
      when c.estado = 'aberta' and c.prazo <= now() - interval '60 seconds' then 'prazo'
      when c.estado = 'aberta' and not exists (
        select 1 from public.chamada_conversas v
        where v.chamada_id = c.id
          and (v.estado in ('a_tocar', 'ativa') or coalesce(v.ultima_em, v.criada_em) > now() - interval '2 minutes')) then 'caiu'
      end as motivo
    from public.debrief_chamadas c where c.estado in ('a_tocar', 'aberta', 'terminada')) x
  where x.motivo is not null
     or (x.estado = 'terminada' and not exists (
           select 1 from public.chamada_conversas v where v.chamada_id = x.id and v.estado <> 'liquidada'))
$$;

-- …e na ElevenLabs: conversas a perguntar (`ler`) e a apagar. As que esperam há mais tempo primeiro.
create function public.conversas_a_ver() returns table (conversa_id text, acao text, criada_em timestamptz, com_falas boolean)
language sql stable security definer set search_path = '' as $$
  select v.conversa_id, case when v.estado = 'liquidada' or c.id is null then 'apagar' else 'ler' end, v.criada_em, v.primeira_em is not null
  from public.chamada_conversas v left join public.debrief_chamadas c on c.id = v.chamada_id
  where (v.lida_em is null or v.lida_em < now() - interval '2 minutes')
    and case when c.id is null then  -- A conta foi apagada. Em meia hora, já não está a decorrer.
                  v.apagada_em is null and v.criada_em between now() - interval '3 days' and now() - interval '30 minutes'
             when v.estado = 'liquidada' then v.apagada_em is null and v.criada_em > now() - interval '3 days'
             else v.estado = 'substituida' or c.estado not in ('a_tocar', 'aberta') end
  order by coalesce(v.lida_em, v.criada_em), v.conversa_id
  limit 10
$$;

revoke execute on function public.chamada_falta(), public.chamada_disponivel(uuid, text), public.frases_ouvidas(jsonb, text),
  public.palavras_chamada(text), public.chamada_falas(jsonb, int),
  public.chamada_resposta_no_debrief(public.debrief_chamadas, public.chamada_turnos),
  public.chamada_decisoes_no_debrief(public.debrief_chamadas, jsonb), public.chamada_apagada(uuid),
  public.fechar_chamada(uuid, text), public.acertar_chamada(uuid),
  public.chamadas_a_fechar(), public.conversas_a_ver()
  from public, anon, authenticated, service_role;

-- ---------------------------------------------------------------------------------------
-- 5. Funções do servidor (só service_role)

-- Pede uma conversa: valida, vê os limites e reserva o tempo e o custo. Um pedido de cada vez.
create function public.pedir_chamada(p_user uuid, p_sessao uuid, p_lingua text, p_valores jsonb, p_notas text,
  p_participantes jsonb, p_abertura text, p_aviso text) returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  c_especialistas constant text[] :=
    array['performance', 'spotter', 'diretor', 'pneus', 'energia', 'estratega', 'meteorologia', 'setup', 'sistemas'];
  cfg public.chamada_config;
  v_mes date := date_trunc('month', now() at time zone 'utc')::date;
  v_valores jsonb;
  v_ok boolean;
  v_velha record;
  v_pode jsonb;
  v_segundos int;
  v_eur numeric;
  v_id uuid;
begin
  if p_user is null or p_sessao is null
     or p_lingua is null or p_lingua not in ('pt-PT', 'pt-BR', 'es-ES', 'en-GB')
     or coalesce(jsonb_typeof(p_valores), '') <> 'array' or coalesce(jsonb_typeof(p_participantes), '') <> 'array'
     or length(p_notas) > 12000
     or p_abertura is null or length(p_abertura) not between 1 and 600
     or p_aviso is null or p_aviso !~ '^[0-9A-Za-z._-]{1,40}$' then
    raise exception 'pedido inválido' using errcode = '22023';
  end if;
  if jsonb_array_length(p_valores) > 250 or jsonb_array_length(p_participantes) > 3
     or exists (select 1 from jsonb_array_elements(p_participantes) x (v)
                where jsonb_typeof(x.v) <> 'string' or not x.v #>> '{}' = any (c_especialistas))
     or (select count(distinct x.v) <> count(*) from jsonb_array_elements(p_participantes) x (v)) then
    raise exception 'pedido inválido' using errcode = '22023';
  end if;
  -- Guardam-se só os três campos do contrato.
  select jsonb_agg(jsonb_build_object('ref', x.v ->> 'ref', 'texto', x.v ->> 'texto', 'especialista', x.v ->> 'especialista') order by x.i),
         count(distinct x.v ->> 'ref') = count(*) and coalesce(bool_and(coalesce(
           jsonb_typeof(x.v -> 'ref') = 'string' and x.v ->> 'ref' ~ '^[a-z0-9_]{1,40}$'
           and jsonb_typeof(x.v -> 'texto') = 'string' and length(x.v ->> 'texto') between 1 and 160
           and (x.v ->> 'especialista' is null or x.v ->> 'especialista' = any (c_especialistas)), false)), true)
    into v_valores, v_ok
    from jsonb_array_elements(p_valores) with ordinality x (v, i);
  if not v_ok then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  if not exists (select 1 from public.sessions s where s.id = p_sessao and s.user_id = p_user) then
    raise exception 'sessão desconhecida' using errcode = '42501';
  end if;
  if v_valores is null then
    return jsonb_build_object('ok', false, 'erro', 'sem_dados');
  end if;

  perform pg_advisory_xact_lock(hashtextextended('chamada', 0));
  -- A anterior, com o prazo passado, fecha-se aqui: não obriga o piloto a esperar pela ronda.
  for v_velha in select d.id, d.estado from public.debrief_chamadas d
                  where d.user_id = p_user and d.estado in ('a_tocar', 'aberta') and d.prazo <= now() for update loop
    perform public.fechar_chamada(v_velha.id, case v_velha.estado when 'a_tocar' then 'sem_resposta' else 'prazo' end);
    perform public.acertar_chamada(v_velha.id);
  end loop;
  v_pode := public.chamada_disponivel(p_user, p_lingua);
  if v_pode ? 'motivo' then
    return jsonb_strip_nulls(jsonb_build_object('ok', false, 'erro', v_pode ->> 'motivo', 'chamada', v_pode ->> 'chamada_por_terminar'));
  end if;

  v_segundos := (v_pode ->> 'max_s')::int;
  v_eur := round(v_segundos / 60.0 * (select p.eur_por_minuto_chamada from public.custos_precos p), 4);
  insert into public.debrief_chamadas (user_id, session_id, lingua, mes, prazo, segundos_reservados, eur_reservados,
    participantes, valores, notas, abertura, aviso_versao, aviso_em)
  values (p_user, p_sessao, p_lingua, v_mes, now() + interval '2 minutes', v_segundos, v_eur,
    p_participantes, v_valores, coalesce(p_notas, ''), p_abertura, p_aviso, now())
  returning id into v_id;
  insert into public.uso_chamada as u (user_id, mes, segundos, eur, tentativas) values (p_user, v_mes, v_segundos, v_eur, 1)
  on conflict (user_id, mes) do update
    set segundos = u.segundos + excluded.segundos, eur = u.eur + excluded.eur, tentativas = u.tentativas + 1;
  insert into public.uso_chamada_total as u (mes, segundos, eur) values (v_mes, v_segundos, v_eur)
  on conflict (mes) do update set segundos = u.segundos + excluded.segundos, eur = u.eur + excluded.eur;

  select * into cfg from public.chamada_config;
  return jsonb_build_object('ok', true, 'chamada', v_id, 'lingua', p_lingua, 'max_s', v_segundos,
    'agente', cfg.agentes ->> p_lingua, 'vozes', cfg.vozes -> p_lingua, 'participantes', p_participantes);
end $$;

-- A conversa caiu e o piloto quer continuar: a mesma chamada, com o tempo que resta.
create function public.retomar_chamada(p_user uuid, p_chamada uuid) returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  c public.debrief_chamadas;
  cfg public.chamada_config;
begin
  select * into c from public.debrief_chamadas x where x.id = p_chamada and x.user_id = p_user for update;
  if not found or c.estado not in ('a_tocar', 'aberta') or c.prazo < now() + interval '15 seconds' then
    return jsonb_build_object('ok', false, 'erro', 'terminada');
  end if;
  select * into cfg from public.chamada_config;
  if not cfg.ligada or not cfg.agentes ? c.lingua or not cfg.vozes ? c.lingua then
    return jsonb_build_object('ok', false, 'erro', 'desligada');
  end if;
  if (select count(*) from public.chamada_conversas v where v.chamada_id = c.id) >= 5 then
    return jsonb_build_object('ok', false, 'erro', 'tentativas');
  end if;
  if c.estado = 'a_tocar' then
    -- Mais 2 minutos para ligar, mas a reserva não se segura para lá de 10 depois do primeiro pedido.
    update public.debrief_chamadas x set prazo = least(now() + interval '2 minutes', x.criada_em + interval '10 minutes')
     where x.id = c.id;
  end if;
  return jsonb_build_object('ok', true, 'chamada', c.id, 'lingua', c.lingua,
    'max_s', case c.estado when 'a_tocar' then c.segundos_reservados else floor(extract(epoch from c.prazo - now()))::int end,
    'agente', cfg.agentes ->> c.lingua, 'vozes', cfg.vozes -> c.lingua, 'participantes', c.participantes);
end $$;

-- Junta à chamada a conversa que a ElevenLabs abriu. Só depois disto se entrega o bilhete.
create function public.ligar_conversa(p_chamada uuid, p_conversa text) returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  c public.debrief_chamadas;
  v_dona uuid;
begin
  if p_conversa is null or p_conversa !~ '^[A-Za-z0-9_-]{8,80}$' then
    raise exception 'conversa inválida' using errcode = '22023';
  end if;
  select * into c from public.debrief_chamadas x where x.id = p_chamada for update;
  if not found then
    return jsonb_build_object('ok', false, 'motivo', 'desconhecida');
  end if;
  select v.chamada_id into v_dona from public.chamada_conversas v where v.conversa_id = p_conversa;
  if v_dona = c.id then
    return jsonb_build_object('ok', true);
  end if;
  if v_dona is null then
    if c.estado not in ('a_tocar', 'aberta') then
      return jsonb_build_object('ok', false, 'motivo', 'terminada');
    -- Aqui, com a chamada bloqueada: dois `religar` ao mesmo tempo passam os dois em retomar_chamada.
    elsif (select count(*) from public.chamada_conversas v where v.chamada_id = c.id) >= 5 then
      return jsonb_build_object('ok', false, 'motivo', 'tentativas');
    end if;
    update public.chamada_conversas v set estado = 'substituida' where v.chamada_id = c.id and v.estado in ('a_tocar', 'ativa');
    insert into public.chamada_conversas (conversa_id, chamada_id) values (p_conversa, c.id) on conflict do nothing;
    if found then
      return jsonb_build_object('ok', true);
    end if;
  end if;
  raise exception 'conversa de outra chamada' using errcode = '22023';
end $$;

-- Um pedido de resposta da ElevenLabs: o que se tem de dizer? Pode vir repetido, atrasado, ou com o
-- piloto ainda a falar (a mesma posição com outra fala).
create function public.turno_chamada(p_conversa text, p_posicao int, p_chave text, p_piloto text, p_ouvido text) returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  c public.debrief_chamadas;
  v public.chamada_conversas;
  t public.chamada_turnos;
  cfg public.chamada_config;
  v_acao text;
  v_motivo text;
  v_repetir boolean;
  v_na_chamada int;
  v_na_conversa int;
  v_falhas int;
  v_silencios int := 0;
  v_resta int;
  v_avisar boolean;
  v_historico jsonb;
begin
  if p_posicao is null or p_posicao not between 0 and 10000 or p_chave is null or p_chave !~ '^[0-9a-f]{64}$'
     or length(p_piloto) not between 1 and 1000 then
    raise exception 'turno inválido' using errcode = '22023';
  end if;
  select * into c from public.debrief_chamadas x
   where x.id = (select y.chamada_id from public.chamada_conversas y where y.conversa_id = p_conversa) for update;
  if not found then
    return jsonb_build_object('acao', 'fim', 'motivo', 'desconhecida');
  end if;
  select * into v from public.chamada_conversas x where x.conversa_id = p_conversa;

  -- Uma resposta que ninguém acabou caduca em 20 s: se a voltarem a pedir, faz-se outra (mais abaixo, na mesma
  -- posição). O turno fica, para não se perder o que o piloto disse nele ou depois dele.
  select * into t from public.chamada_turnos x
   where x.conversa_id = p_conversa and x.posicao = p_posicao and x.chave = p_chave
     and (x.estado = 'feito' or x.estado = 'em_curso' and x.pedido_em > now() - interval '20 seconds');
  if t.estado = 'em_curso' then
    return jsonb_build_object('acao', 'esperar');
  end if;
  v_repetir := found;
  if not v_repetir then
    if v.estado = 'substituida' then
      return jsonb_build_object('acao', 'fim', 'motivo', 'substituida');
    elsif v.estado = 'liquidada' or c.estado not in ('a_tocar', 'aberta') then
      return jsonb_build_object('acao', 'fim', 'motivo', 'terminada');
    end if;
    -- Posição menor do que a do último turno: uma fala que já cá esteve é um pedido atrasado e
    -- repete esse último; outra é nova (a ElevenLabs encurtou o histórico) e fica a seguir a ele.
    select * into t from public.chamada_turnos x
     where x.conversa_id = p_conversa and x.estado <> 'substituido'
       and (x.estado = 'feito' or x.piloto is not null or x.pedido_em > now() - interval '20 seconds') order by x.ordem desc limit 1;
    if p_posicao < t.posicao then
      v_repetir := t.chave = p_chave or exists (
        select 1 from public.chamada_turnos x where x.conversa_id = p_conversa and x.posicao = p_posicao and x.chave = p_chave);
      if v_repetir and t.estado = 'em_curso' then
        return jsonb_build_object('acao', 'esperar');
      end if;
      p_posicao := t.posicao + 1;
    elsif p_piloto is not null and exists (
        select 1 from public.chamada_turnos x where x.conversa_id = p_conversa and x.posicao = p_posicao - 1 and x.estado <> 'substituido'
           and x.ordem = (select max(y.ordem) from public.chamada_turnos y where y.conversa_id = p_conversa and y.posicao < p_posicao)) then
      -- Entre o turno de antes (em que o piloto estava calado) e esta fala, o pedido não traz resposta nenhuma:
      -- ele falou por cima dela antes de a ouvir.
      p_ouvido := '';
    end if;
  end if;
  if v_repetir then
    -- A ligação tinha caído a meio da última resposta: agora o piloto ouve-a toda, e uma despedida já vale.
    if v.estado = 'ativa' and not exists (select 1 from public.chamada_turnos x
         where x.conversa_id = p_conversa and x.ordem > t.ordem and x.estado <> 'substituido') then
      update public.chamada_turnos x set ouvidas = null where x.id = t.id;
      if t.fim is not null then
        perform public.fechar_chamada(c.id, t.fim);
      end if;
    end if;
    return jsonb_build_object('acao', 'repetir', 'fim', t.fim,
      'frases', (select jsonb_agg(f.j - 'mensagem' order by f.i) from jsonb_array_elements(t.frases) with ordinality f (j, i)));
  end if;

  update public.chamada_conversas x set estado = 'ativa', primeira_em = coalesce(x.primeira_em, now()), ultima_em = now()
   where x.conversa_id = p_conversa;
  if c.estado = 'a_tocar' then
    c.estado := 'aberta';
    c.aberta_em := now();
    c.prazo := now() + make_interval(secs => c.segundos_reservados);
  end if;
  -- O piloto continuou a falar: a resposta anterior a esta posição deixa de valer.
  update public.chamada_turnos x set estado = 'substituido'
   where x.conversa_id = p_conversa and x.posicao = p_posicao and x.estado <> 'substituido';
  -- O que o piloto ouviu é da resposta anterior, também se ela ainda estiver a ser feita: nunca da que veio antes dela.
  if p_ouvido is not null then
    p_ouvido := left(p_ouvido, 20000);
    update public.chamada_turnos x set ouvido = p_ouvido, ouvidas = coalesce(public.frases_ouvidas(x.frases, p_ouvido), x.ouvidas)
     where x.estado <> 'substituido' and x.id = (select y.id from public.chamada_turnos y
                   where y.conversa_id = p_conversa and y.posicao < p_posicao order by y.ordem desc limit 1);
  end if;

  select count(*), count(*) filter (where x.conversa_id = p_conversa), count(*) filter (where x.tipo = 'falha' and x.ouvidas is distinct from 0)
    into v_na_chamada, v_na_conversa, v_falhas
    from public.chamada_turnos x where x.chamada_id = c.id and x.estado <> 'substituido'
     -- Se a conversa caiu antes de se ouvir alguma coisa, a nova ainda recebe a abertura.
     and (x.estado = 'feito' or x.piloto is not null or x.ouvido ~ '[[:alnum:]]' or x.pedido_em > now() - interval '20 seconds');
  if p_piloto is null then
    select 1 + count(*) into v_silencios from public.chamada_turnos x
     where x.chamada_id = c.id and x.estado = 'feito' and x.tipo = 'silencio'
       and x.ordem > coalesce((select max(y.ordem) from public.chamada_turnos y
                               where y.chamada_id = c.id and y.estado = 'feito' and y.tipo <> 'silencio'), 0);
  end if;
  v_resta := greatest(0, floor(extract(epoch from c.prazo - now())))::int;
  select * into cfg from public.chamada_config;
  v_motivo := case
    when c.prazo <= now() then 'prazo'
    when not cfg.ligada then 'interruptor'
    when v_na_conversa = 0 then null
    when p_piloto is null then case when v_silencios >= 3 then 'silencio' end
    when c.respostas + 1 >= cfg.max_respostas then 'respostas' end;
  v_acao := case
    when v_motivo is not null then 'despedir'
    when v_na_chamada = 0 then 'abertura'
    when v_na_conversa = 0 then 'retomar'
    when p_piloto is null then 'silencio'
    else 'responder' end;
  -- O aviso do último minuto: uma vez, contando só as respostas que valeram. Se a que o levava foi
  -- substituída (o piloto continuou a falar), vai na seguinte.
  v_avisar := v_acao in ('responder', 'silencio') and v_resta <= 60 and not exists (
    select 1 from public.chamada_turnos x
    where x.chamada_id = c.id and x.estado = 'feito' and x.tipo in ('resposta', 'silencio', 'falha')
      and x.pedido_em > c.prazo - interval '61 seconds');
  update public.debrief_chamadas x
     set estado = c.estado, aberta_em = c.aberta_em, prazo = c.prazo,
         respostas = x.respostas + (v_acao = 'responder')::int
   where x.id = c.id;

  -- Com as falas do piloto a que ninguém respondeu: resposta largada a meio, ou ligação que caiu.
  select coalesce(jsonb_agg(jsonb_build_object('tipo', coalesce(h.tipo, 'resposta'), 'piloto', h.piloto, 'decisoes', h.decisoes,
           'frases', (select coalesce(jsonb_agg(f.j order by f.i), '[]') from jsonb_array_elements(h.frases) with ordinality f (j, i)
                      where h.ouvidas is null or f.i <= h.ouvidas)) order by h.ordem, h.i), '[]')
    into v_historico
    from (select x.ordem, y.* from public.chamada_turnos x
          cross join lateral (values (0, x.tipo, x.piloto, x.frases, x.ouvidas, x.decisoes),
                                     (1, null, x.depois, '[]', null, '[]')) y (i, tipo, piloto, frases, ouvidas, decisoes)
          where x.chamada_id = c.id and x.estado <> 'substituido' and (y.piloto is not null or y.frases <> '[]')
          order by x.ordem desc, y.i desc limit 30) h;
  insert into public.chamada_turnos (chamada_id, conversa_id, ordem, posicao, chave, piloto)
  values (c.id, p_conversa, (select coalesce(max(x.ordem), 0) + 1 from public.chamada_turnos x where x.chamada_id = c.id),
          p_posicao, p_chave, p_piloto)
  returning * into t;
  return jsonb_build_object('acao', v_acao, 'turno', t.id, 'ordem', t.ordem, 'motivo', v_motivo, 'lingua', c.lingua,
    'resta_s', v_resta, 'avisar_fim', v_avisar, 'falhas', v_falhas, 'silencios', v_silencios,
    'participantes', c.participantes, 'valores', c.valores, 'notas', c.notas, 'abertura', c.abertura, 'historico', v_historico);
end $$;

-- Guarda a resposta de um turno. Os tokens contam sempre; com p_fim, fecha a chamada. Se a ligação
-- caiu a meio, p_ouvidas diz quantas frases saíram: se o mesmo pedido vier outra vez, repete-se a
-- resposta inteira, e só aí é que um p_fim fecha a chamada (turno_chamada). Se a ElevenLabs já disse o
-- que o piloto ouviu desta resposta, vale isso. Se ele terminou entretanto, a resposta ainda se guarda,
-- mas só entra no debrief o que se souber que ele ouviu: agora ou com a transcrição (fim_da_conversa).
create function public.guardar_turno(p_turno bigint, p_tipo text, p_frases jsonb, p_decisoes jsonb, p_uso jsonb, p_fim text, p_ouvidas int default null)
returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  c public.debrief_chamadas;
  t public.chamada_turnos;
  v_frases jsonb;
  v_decisoes jsonb;
  v_ok boolean;
begin
  if p_tipo is null or p_tipo not in ('abertura', 'retomar', 'resposta', 'silencio', 'falha', 'fim')
     or p_fim not in ('despedida', 'prazo', 'respostas', 'interruptor', 'falhas', 'silencio') or p_ouvidas < 0
     or coalesce(jsonb_typeof(p_frases), '') <> 'array' or jsonb_typeof(p_decisoes) not in ('array', 'null')
     or not coalesce(p_uso ?& array['entrada', 'escrita', 'leitura', 'saida'] and public.extras_campos_ok(p_uso,
       '{"entrada": ["n", 0, 10000000, true], "escrita": ["n", 0, 10000000, true], "leitura": ["n", 0, 10000000, true], "saida": ["n", 0, 10000000, true]}'), false) then
    raise exception 'turno inválido' using errcode = '22023';
  end if;
  select jsonb_agg(jsonb_build_object('fonte', x.f ->> 'fonte', 'texto', x.f ->> 'texto', 'falado', x.f ->> 'falado',
                                      'especialista', x.f ->> 'especialista') order by x.i),
         count(*) between 1 and 10 and sum(length(x.f ->> 'texto')) <= 2000 and bool_and(coalesce(
           jsonb_typeof(x.f -> 'fonte') = 'string' and length(x.f ->> 'fonte') between 1 and 1200
           and jsonb_typeof(x.f -> 'texto') = 'string' and length(x.f ->> 'texto') between 1 and 1200
           and jsonb_typeof(x.f -> 'falado') = 'string' and length(x.f ->> 'falado') between 1 and 1200, false))
    into v_frases, v_ok
    from jsonb_array_elements(p_frases) with ordinality x (f, i);
  if v_ok is not true then
    raise exception 'frases inválidas' using errcode = '22023';
  end if;
  select coalesce(jsonb_agg(jsonb_build_object('tipo', x.d ->> 'tipo', 'texto', x.d ->> 'texto') order by x.i), '[]'),
         count(*) <= 3 and coalesce(bool_and(coalesce(
           x.d ->> 'tipo' in ('setup', 'treino', 'alvo', 'nota')
           and jsonb_typeof(x.d -> 'texto') = 'string' and length(x.d ->> 'texto') between 1 and 300, false)), true)
    into v_decisoes, v_ok
    from jsonb_array_elements(case when jsonb_typeof(p_decisoes) = 'array' then p_decisoes else '[]' end) with ordinality x (d, i);
  if not v_ok then
    raise exception 'decisões inválidas' using errcode = '22023';
  end if;

  select * into c from public.debrief_chamadas x
   where x.id = (select y.chamada_id from public.chamada_turnos y where y.id = p_turno) for update;
  select * into t from public.chamada_turnos x where x.id = p_turno;
  if not found then
    return jsonb_build_object('guardado', false, 'motivo', 'desconhecido');
  end if;
  if exists (select 1 from jsonb_array_elements(v_frases) x (f)
             where x.f ->> 'especialista' is not null and not c.participantes ? (x.f ->> 'especialista')) then
    raise exception 'especialista inválido' using errcode = '22023';
  end if;
  update public.debrief_chamadas x
     set tokens = (select jsonb_object_agg(u.key, u.value::bigint + (p_uso ->> u.key)::bigint) from jsonb_each_text(x.tokens) u)
   where x.id = c.id;
  if c.estado not in ('a_tocar', 'aberta') then
    if t.lugares is not null and t.feito_em is null then
      if c.session_id is not null and not public.chamada_apagada(c.id) then
        t.frases := v_frases;
        t.ouvidas := coalesce(public.frases_ouvidas(v_frases, t.ouvido), 0);
        -- O trinco do debrief escrito, por causa do limite das decisões.
        perform pg_advisory_xact_lock(hashtextextended('debrief:' || c.user_id::text, 0));
        t.frases := public.chamada_resposta_no_debrief(c, t);
        perform public.chamada_decisoes_no_debrief(c, v_decisoes);
      end if;
      update public.chamada_turnos x set feito_em = now(), tipo = p_tipo, frases = t.frases, ouvidas = t.ouvidas where x.id = t.id;
      -- Se já só se esperava por ela, acerta-se agora, para a reserva não ficar presa até à ronda. Sem esperar pelo
      -- trinco: quem o tem pode estar à espera desta linha (e então, se for o aviso do fim, acerta ele).
      if pg_try_advisory_xact_lock(hashtextextended('chamada', 0)) then
        perform public.acertar_chamada(c.id);
      end if;
    end if;
    return jsonb_build_object('guardado', false, 'motivo', 'terminada');
  elsif t.estado <> 'em_curso' then
    return jsonb_build_object('guardado', false, 'motivo', case t.estado when 'feito' then 'repetido' else 'substituido' end);
  end if;
  p_ouvidas := coalesce(public.frases_ouvidas(v_frases, t.ouvido), p_ouvidas);
  update public.chamada_turnos x
     set estado = 'feito', feito_em = now(), tipo = p_tipo, frases = v_frases, decisoes = v_decisoes, fim = p_fim, ouvidas = p_ouvidas
   where x.id = t.id;
  if p_fim is not null and p_ouvidas is null then
    perform public.fechar_chamada(c.id, p_fim);
  end if;
  return jsonb_build_object('guardado', true);
end $$;

-- O piloto carregou em "Terminar conversa", ou falhámos antes de lhe dar o bilhete.
create function public.terminar_chamada(p_user uuid, p_chamada uuid, p_motivo text) returns jsonb
language plpgsql security definer set search_path = '' as $$
begin
  if p_motivo is null or p_motivo not in ('piloto', 'sem_creditos', 'falhou') then
    raise exception 'motivo inválido' using errcode = '22023';
  end if;
  -- Primeiro o dono: quem não o é não chega ao trinco de todos. Depois dele, outra vez, porque a
  -- conta pode ter sido apagada enquanto se esperava.
  perform 1 from public.debrief_chamadas x where x.id = p_chamada and x.user_id = p_user;
  if found then
    perform pg_advisory_xact_lock(hashtextextended('chamada', 0));
    perform 1 from public.debrief_chamadas x where x.id = p_chamada and x.user_id = p_user for update;
  end if;
  if not found then
    return jsonb_build_object('estado', 'desconhecida');
  end if;
  perform public.fechar_chamada(p_chamada, p_motivo);
  return jsonb_build_object('estado', public.acertar_chamada(p_chamada));
end $$;

-- O que a transcrição diz do fim de uma conversa: a última resposta (`p_antes`: vazia se não traz nenhuma, nula se não há
-- transcrição; e `p_ouvido`, se foi interrompida: é o que se ouviu dela) e o que o piloto disse a seguir (`p_fala`). A fala
-- pode já cá estar, do pedido que se fez; pode estar cá só o princípio; ou nunca ter chegado a haver pedido.
create function public.fim_da_conversa(c public.debrief_chamadas, p_conversa text, p_ouvido text, p_fala text, p_antes text) returns void
language plpgsql security definer set search_path = '' as $$
declare
  u public.chamada_turnos;  -- o último turno
  a public.chamada_turnos;  -- o anterior a que pertence a última resposta da transcrição, se não é a do último
  v_resposta text := left(coalesce(p_ouvido, p_antes), 20000);
  v_tem_letras constant boolean := coalesce(v_resposta ~ '[[:alnum:]]', false);
  v_nova text := case when p_fala ~ '[[:alnum:]]' then public.palavras_chamada(p_fala) end;
  v_havia text;
  v_outras text;
  v_ouviu int;
  v_ouvidas int;
  v_mesma boolean;
  v_depois boolean;
  -- Vê-se antes de tirar do debrief o que ele não ouviu.
  v_apagada constant boolean := public.chamada_apagada(c.id);
  g record;
begin
  select * into u from public.chamada_turnos x
   where x.conversa_id = p_conversa and (x.estado <> 'substituido' or x.lugar is not null) order by x.ordem desc limit 1;
  if not found then
    return;
  end if;
  v_havia := public.palavras_chamada(u.piloto);
  v_ouvidas := public.frases_ouvidas(u.frases, v_resposta);
  -- O último turno, antes desse, de que ele ouviu alguma coisa. Se falou mais vezes desde aí, a transcrição pode trazer
  -- as falas todas juntas: as de trás já cá estão, e só interessa da do último turno em diante.
  select coalesce(max(x.ordem), 0) into v_ouviu from public.chamada_turnos x
   where x.conversa_id = p_conversa and x.ordem < u.ordem
     and (x.ouvido ~ '[[:alnum:]]' or x.estado = 'feito' and x.ouvidas is distinct from 0);
  select public.palavras_chamada(string_agg(x.piloto, ' ' order by x.ordem)) into v_outras from public.chamada_turnos x
   where x.conversa_id = p_conversa and x.ordem > v_ouviu and x.ordem < u.ordem and (x.estado <> 'substituido' or x.lugar is not null);
  if starts_with(v_nova, v_outras || substr(v_havia, 2)) then
    p_fala := substr(p_fala, regexp_instr(p_fala, '[[:alnum:]]+', 1, regexp_count(v_outras, '[[:alnum:]]+') + 1));
    v_nova := public.palavras_chamada(p_fala);
  end if;

  -- A fala é a do último turno, ou começa por ela. De uma muito comprida só se guarda o fim: aí contam as últimas letras.
  v_mesma := coalesce(starts_with(v_nova, v_havia) or length(v_havia) > 200 and strpos(v_nova, right(v_havia, 200)) > 0, false);
  -- Então a resposta que vem antes dela é a de um turno anterior, e a do último ele não a chegou a ouvir. O mesmo se a
  -- resposta não é a que lá está. (Se foi interrompida e a do último ainda se está a escrever, pode ser essa.)
  if v_tem_letras and (v_mesma or v_ouvidas is null and (u.piloto is null or p_ouvido is null or u.frases <> '[]')) then
    -- Se um pedido já disse o que ele ouviu de uma delas, `igual`: 1 é isso mesmo; 0 é só o princípio, e então só é essa
    -- se a fala que vem a seguir é a do último turno.
    select x.* into a from public.chamada_turnos x
      cross join lateral (select public.frases_ouvidas(jsonb_build_array(jsonb_build_object('falado', x.ouvido)), v_resposta)) o (igual)
     where x.conversa_id = p_conversa and x.ordem between v_ouviu and u.ordem - 1 and (x.estado <> 'substituido' or x.lugar is not null)
       and (o.igual = 1 or (v_mesma or o.igual is null) and public.frases_ouvidas(x.frases, v_resposta) is not null)
     order by x.ordem desc limit 1;
  end if;
  -- Ouviu alguma coisa da última (a que está cá, ou a que ainda se está a escrever): o que disse a seguir é outra fala,
  -- mesmo com as mesmas palavras.
  v_depois := a.id is null and v_tem_letras and (v_ouvidas is not null or u.frases = '[]');
  update public.chamada_turnos x set ouvido = o.ouvido, ouvidas = coalesce(public.frases_ouvidas(x.frases, o.ouvido), x.ouvidas)
    from (values (u.id, case when a.id is not null then '' when p_ouvido is not null or v_depois then v_resposta end),
                 -- Se podia ser das duas, a anterior fica como estava: já a corrigiu o pedido seguinte.
                 (a.id, case when v_ouvidas is null then p_ouvido end)) o (id, ouvido)
   where x.id = o.id and o.ouvido is not null;
  -- E se a transcrição não traz resposta nenhuma, não ouviu nenhuma, a não ser que um pedido já tenha dito que sim.
  update public.chamada_turnos x set ouvido = '', ouvidas = 0
   where x.conversa_id = p_conversa and p_ouvido is null and p_antes is not null and not v_tem_letras
     and not exists (select 1 from public.chamada_turnos y where y.conversa_id = p_conversa and y.ouvido ~ '[[:alnum:]]');

  if v_nova is null or not v_depois and right(v_havia, length(v_nova)) = v_nova then
    null;  -- Já cá está, ou é o fim da que cá está (o pedido pode trazer também o que ele disse antes).
  elsif not v_depois and v_mesma then
    -- Só cá estava o princípio.
    update public.chamada_turnos x set piloto = p_fala where x.id = u.id;
    update public.debrief_mensagens m set texto = p_fala where m.id = u.mensagem and m.chamada_id = c.id;
  elsif u.lugar is null then
    update public.chamada_turnos x set depois = p_fala where x.id = u.id;
  elsif c.session_id is not null and not v_apagada then
    -- Já está tudo no debrief, e o piloto não o apagou entretanto.
    insert into public.debrief_mensagens (id, session_id, user_id, papel, texto, created_at, origem, chamada_id)
    overriding system value values (u.lugar, c.session_id, c.user_id, 'piloto', p_fala, c.fim, 'voz', c.id);
    update public.chamada_turnos x set mensagem = coalesce(x.mensagem, x.lugar) where x.id = u.id;
  end if;

  -- No debrief fica só o que ele ouviu.
  for g in select x.id as turno, (f.j ->> 'mensagem')::bigint as id,
                  left(string_agg(f.j ->> 'texto', ' ' order by f.i) filter (where f.i <= x.ouvidas), 2000) as texto
             from public.chamada_turnos x cross join lateral jsonb_array_elements(x.frases) with ordinality f (j, i)
            where x.conversa_id = p_conversa and x.ouvidas is not null and f.j ? 'mensagem' group by 1, 2 loop
    if g.texto is not null then
      update public.debrief_mensagens m set texto = g.texto where m.id = g.id and m.chamada_id = c.id;
      continue;
    end if;
    delete from public.debrief_mensagens m where m.id = g.id and m.chamada_id = c.id;
    if found then
      update public.chamada_turnos x
         set frases = (select jsonb_agg(case when f.j -> 'mensagem' = to_jsonb(g.id) then f.j - 'mensagem' else f.j end order by f.i)
                         from jsonb_array_elements(x.frases) with ordinality f (j, i))
       where x.id = g.turno;
    end if;
  end loop;
  -- E entra o que ele ouviu de uma resposta que se acabou de escrever depois de ele terminar.
  if c.session_id is not null and not v_apagada then
    update public.chamada_turnos x set frases = public.chamada_resposta_no_debrief(c, x)
     where x.conversa_id = p_conversa and x.lugares is not null and x.ouvidas > 0 and not x.frases @? '$[*].mensagem';
  end if;
end $$;

revoke execute on function public.fim_da_conversa(public.debrief_chamadas, text, text, text, text)
  from public, anon, authenticated, service_role;

-- O que uma conversa durou e custou (do aviso final ou da ronda), e o que a transcrição diz do fim: a
-- última resposta, o que se ouviu dela, se foi interrompida, e a última fala do piloto, se ninguém lhe
-- respondeu. Pode chegar antes ou depois de a chamada acabar, e repetido.
create function public.liquidar_conversa(p_conversa text, p_segundos int, p_custo_usd numeric, p_ouvido text,
  p_fala text default null, p_antes text default null) returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  c public.debrief_chamadas;
  v public.chamada_conversas;
begin
  if p_segundos is null or p_segundos not between 0 and 3600 or p_custo_usd not between 0 and 50
     or length(p_fala) > 1000 then
    raise exception 'acerto inválido' using errcode = '22023';
  end if;
  perform pg_advisory_xact_lock(hashtextextended('chamada', 0));
  select * into c from public.debrief_chamadas x
   where x.id = (select y.chamada_id from public.chamada_conversas y where y.conversa_id = p_conversa) for update;
  if not found then
    return jsonb_build_object('ok', false, 'motivo', 'desconhecida');
  end if;
  select * into v from public.chamada_conversas x where x.conversa_id = p_conversa;
  if v.estado = 'liquidada' then
    return jsonb_build_object('ok', true, 'repetida', true, 'estado', public.acertar_chamada(c.id));
  end if;
  update public.chamada_conversas x
     set estado = 'liquidada', segundos = p_segundos,
         -- Sem custo da ElevenLabs, calcula-se (nunca fica nulo: isso é a falta de resposta em 24 h).
         custo_usd = coalesce(p_custo_usd, p_segundos / 60.0 * (select p.eur_por_minuto_chamada from public.custos_precos p)
                                           * (select k.usd_por_eur from public.chamada_config k))
   where x.conversa_id = p_conversa;
  if p_custo_usd is null then
    update public.debrief_chamadas x set estimado = true where x.id = c.id;
  end if;

  perform public.fim_da_conversa(c, p_conversa, p_ouvido, p_fala, p_antes);

  -- Ainda aberta: se houve pedidos há pouco, o piloto pode estar a retomar.
  if (select max(coalesce(x.ultima_em, x.criada_em)) from public.chamada_conversas x where x.chamada_id = c.id)
     <= now() - interval '2 minutes' then
    perform public.fechar_chamada(c.id, 'caiu');
  end if;
  return jsonb_build_object('ok', true, 'repetida', false, 'estado', public.acertar_chamada(c.id));
end $$;

create function public.conversa_apagada(p_conversa text) returns void
language sql security definer set search_path = '' as $$
  delete from public.chamada_conversas v where v.conversa_id = p_conversa and v.chamada_id is null;
  update public.chamada_conversas v set apagada_em = coalesce(v.apagada_em, now())
   where v.conversa_id = p_conversa and v.estado = 'liquidada'
$$;

-- A ronda: fecha o que ficou aberto, acerta por estimativa o que a ElevenLabs nunca disse e devolve
-- o que há a perguntar-lhe ou a pedir-lhe que apague. Repetir não faz nada: o endereço é público.
create function public.chamadas_por_acertar() returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  r record;
  v_lista jsonb;
begin
  perform pg_advisory_xact_lock(hashtextextended('chamada', 0));
  for r in select * from public.chamadas_a_fechar() loop
    if r.motivo is not null then
      perform public.fechar_chamada(r.id, r.motivo);
    end if;
    perform public.acertar_chamada(r.id);
  end loop;
  for r in select c.id from public.debrief_chamadas c
            where c.estado = 'terminada' and exists (select 1 from public.chamada_conversas v where v.chamada_id = c.id
              and v.estado <> 'liquidada' and v.criada_em < now() - interval '24 hours') for update loop
    -- Custo nulo: acertar_chamada calcula-o e deixa a reserva no total de todos.
    update public.chamada_conversas v
       set estado = 'liquidada', segundos = least(3600, coalesce(ceil(extract(epoch from v.ultima_em - v.primeira_em)), 0))
     where v.chamada_id = r.id and v.estado <> 'liquidada' and v.criada_em < now() - interval '24 hours';
    perform public.acertar_chamada(r.id);
  end loop;
  with x as materialized (select * from public.conversas_a_ver()),
       m as (update public.chamada_conversas v set lida_em = now() from x where v.conversa_id = x.conversa_id)
  select jsonb_agg(jsonb_build_object('conversa', x.conversa_id, 'acao', x.acao,
           'idade_s', floor(extract(epoch from now() - x.criada_em))::int, 'com_falas', x.com_falas))
    into v_lista from x;
  return coalesce(v_lista, '[]');
end $$;

create function public.config_chamada_servidor() returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object(
    'ligada', c.ligada, 'modelo', c.modelo, 'modelo_voz', c.modelo_voz, 'max_segundos', c.max_segundos,
    'creditos_reserva', c.creditos_reserva, 'agentes', c.agentes, 'vozes', c.vozes,
    'webhook_id', c.webhook_id, 'segredo_modelo_id', c.segredo_modelo_id,
    'chave_elevenlabs', (select s.decrypted_secret from vault.decrypted_secrets s where s.name = 'chamada_elevenlabs'),
    'segredo_modelo', (select s.decrypted_secret from vault.decrypted_secrets s where s.name = 'chamada_modelo'),
    'segredo_webhook', (select s.decrypted_secret from vault.decrypted_secrets s where s.name = 'chamada_webhook'))
  from public.chamada_config c
$$;

create function public.guardar_endereco_chamada(p_endereco text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if p_endereco is null or p_endereco !~ '^https://[a-z0-9.-]+(:[0-9]+)?/functions/v1/chamada$' then
    raise exception 'endereço inválido' using errcode = '22023';
  end if;
  update public.chamada_config set endereco = p_endereco where id;
end $$;

-- De 5 em 5 minutos: só chama a função do Supabase se houver trabalho. O endereço não leva dados.
create function public.rever_chamadas() returns boolean
language plpgsql volatile security definer set search_path = '' as $$
declare v_url text;
begin
  select c.endereco into v_url from public.chamada_config c;
  if v_url is null or to_regproc('net.http_post') is null then
    return false;
  end if;
  update public.chamada_config set ronda_em = now() where id;
  -- De contas apagadas: já se apagaram na ElevenLabs, ou ela nunca respondeu.
  delete from public.chamada_conversas v
   where v.chamada_id is null and (v.apagada_em is not null or v.criada_em < now() - interval '3 days');
  if not exists (select 1 from public.chamadas_a_fechar()) and not exists (select 1 from public.conversas_a_ver()) then
    return false;
  end if;
  execute 'select net.http_post(url := $1, body := ''{}''::jsonb, timeout_milliseconds := 30000)' using v_url || '/ronda';
  return true;
end $$;

revoke execute on function
  public.pedir_chamada(uuid, uuid, text, jsonb, text, jsonb, text, text), public.retomar_chamada(uuid, uuid),
  public.ligar_conversa(uuid, text), public.turno_chamada(text, int, text, text, text),
  public.guardar_turno(bigint, text, jsonb, jsonb, jsonb, text, int), public.terminar_chamada(uuid, uuid, text),
  public.liquidar_conversa(text, int, numeric, text, text, text), public.conversa_apagada(text), public.chamadas_por_acertar(),
  public.config_chamada_servidor(), public.guardar_endereco_chamada(text), public.rever_chamadas()
  from public, anon, authenticated;
grant execute on function
  public.pedir_chamada(uuid, uuid, text, jsonb, text, jsonb, text, text), public.retomar_chamada(uuid, uuid),
  public.ligar_conversa(uuid, text), public.turno_chamada(text, int, text, text, text),
  public.guardar_turno(bigint, text, jsonb, jsonb, jsonb, text, int), public.terminar_chamada(uuid, uuid, text),
  public.liquidar_conversa(text, int, numeric, text, text, text), public.conversa_apagada(text), public.chamadas_por_acertar(),
  public.config_chamada_servidor(), public.guardar_endereco_chamada(text), public.rever_chamadas()
  to service_role;

do $$
begin
  if exists (select 1 from pg_available_extensions where name = 'pg_net') and exists (select 1 from pg_available_extensions where name = 'pg_cron') then
    create extension if not exists pg_net;
    execute $c$select cron.schedule('rever-chamadas', '*/5 * * * *', 'select public.rever_chamadas()')$c$;
  end if;
exception when others then
  raise warning 'pg_net/pg_cron indisponíveis: chamar a ronda das chamadas à mão';
end $$;

-- ---------------------------------------------------------------------------------------
-- 6. O piloto: pode falar agora? E, com o id de uma chamada dele, a conversa até ao momento. É a única
--    função da conversa que se chama com o token do piloto; quem tem 2FA tem de o ter passado. A app do
--    PC não a usa, por isso a sessão de um PC ligado também não serve.
create function public.estado_chamada(p_chamada uuid default null, p_lingua text default 'pt-PT') returns jsonb
language plpgsql stable security definer set search_path = '' as $$
declare
  eu uuid := (select auth.uid());
  c public.debrief_chamadas;
  v_falas jsonb;
  v_decisoes jsonb := '[]';
begin
  if eu is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if public.falta_2fa() then
    raise exception 'precisa_2fa' using errcode = '42501';
  end if;
  if p_chamada is null then
    if p_lingua is null or p_lingua not in ('pt-PT', 'pt-BR', 'es-ES', 'en-GB') then
      raise exception 'língua inválida' using errcode = '22023';
    end if;
    return public.chamada_disponivel(eu, p_lingua);
  end if;
  select * into c from public.debrief_chamadas x where x.id = p_chamada and x.user_id = eu;
  if not found then
    return null;
  end if;
  if c.estado in ('a_tocar', 'aberta') then
    select jsonb_agg(jsonb_build_object('papel', f.papel, 'especialista', f.especialista, 'texto', f.texto) order by t.ordem, f.i)
      into v_falas
      from public.chamada_turnos t
      cross join lateral (
        select 0 as i, 'piloto' as papel, null as especialista, t.piloto as texto where t.piloto is not null
        union all
        select g.de, 'engenheiro', g.especialista, g.texto from public.chamada_falas(t.frases, t.ouvidas) g
        union all
        select 1000, 'piloto', null, t.depois where t.depois is not null) f
     where t.chamada_id = c.id and t.estado <> 'substituido';
    select coalesce(jsonb_agg(d.j order by t.ordem, d.i), '[]') into v_decisoes
      from public.chamada_turnos t cross join lateral jsonb_array_elements(t.decisoes) with ordinality d (j, i)
     where t.chamada_id = c.id and t.estado = 'feito';
  else
    select jsonb_agg(jsonb_build_object('papel', m.papel, 'especialista', m.especialista, 'texto', m.texto) order by m.id)
      into v_falas from public.debrief_mensagens m where m.chamada_id = c.id;
  end if;
  return jsonb_build_object('estado', c.estado,
    'resta_s', case c.estado when 'a_tocar' then c.segundos_reservados
                             when 'aberta' then greatest(0, floor(extract(epoch from c.prazo - now())))::int else 0 end,
    'falas', coalesce(v_falas, '[]'), 'decisoes', v_decisoes);
end $$;
revoke execute on function public.estado_chamada(uuid, text) from public, anon;
grant execute on function public.estado_chamada(uuid, text) to authenticated;

-- ---------------------------------------------------------------------------------------
-- 7. Super Admin (com 2FA). A configuração fica na auditoria (gatilho); os segredos só no Vault.
create function public.definir_chamada_config(p jsonb) returns void
language plpgsql security definer set search_path = '' as $$
declare
  c public.chamada_config;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  if coalesce(jsonb_typeof(p), '') <> 'object' then
    raise exception 'configuração inválida' using errcode = '22023';
  end if;
  if p - array['ligada', 'so_admin', 'linguas', 'minutos_piloto_mes', 'minutos_beta_mes', 'max_segundos', 'max_respostas',
       'teto_minutos_mes', 'teto_eur_mes', 'teto_eur_piloto', 'creditos_reserva', 'usd_por_eur', 'precos_modelo',
       'treino_excluido_em', 'modelo', 'modelo_voz', 'agentes', 'vozes', 'webhook_id', 'segredo_modelo_id',
       'eur_por_minuto_chamada'] <> '{}' then
    raise exception 'chave desconhecida' using errcode = '22023';
  end if;
  begin
    select * into c from public.chamada_config for update;
    -- As chaves que não vierem ficam como estavam.
    c := jsonb_populate_record(c, p);
    update public.chamada_config set
      ligada = c.ligada, so_admin = c.so_admin, linguas = c.linguas, minutos_piloto_mes = c.minutos_piloto_mes,
      minutos_beta_mes = c.minutos_beta_mes, max_segundos = c.max_segundos, max_respostas = c.max_respostas,
      teto_minutos_mes = c.teto_minutos_mes, teto_eur_mes = c.teto_eur_mes, teto_eur_piloto = c.teto_eur_piloto,
      creditos_reserva = c.creditos_reserva, usd_por_eur = c.usd_por_eur, precos_modelo = c.precos_modelo,
      treino_excluido_em = c.treino_excluido_em, modelo = c.modelo, modelo_voz = c.modelo_voz, agentes = c.agentes,
      vozes = c.vozes, webhook_id = c.webhook_id, segredo_modelo_id = c.segredo_modelo_id,
      atualizado_em = now(), atualizado_por = (select auth.uid())
     where id;
    if p ? 'eur_por_minuto_chamada' then
      update public.custos_precos set eur_por_minuto_chamada = (p ->> 'eur_por_minuto_chamada')::numeric, atualizado_em = now()
       where id;
    end if;
  exception when data_exception or integrity_constraint_violation then
    raise exception 'valor fora dos limites' using errcode = '22023';
  end;
  -- Pelo valor gravado, não pelo pedido: "true" entre aspas também liga.
  if p ? 'ligada' and c.ligada and cardinality(public.chamada_falta()) > 0 then
    raise exception 'falta: %', array_to_string(public.chamada_falta(), ', ') using errcode = 'P0001';
  end if;
end $$;

create function public.guardar_segredo_chamada(p_nome text, p_valor text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  if not coalesce(p_valor ~ case p_nome when 'elevenlabs' then '^[A-Za-z0-9_-]{20,200}$'
                                        when 'modelo' then '^[A-Za-z0-9_-]{43,128}$'
                                        when 'webhook' then '^[A-Za-z0-9_-]{16,200}$' end, false) then
    raise exception 'segredo inválido' using errcode = '22023';
  end if;
  perform public.guardar_segredo_debrief('chamada_' || p_nome, p_valor, 'Conversa por voz no debrief: ' || p_nome);
  update public.chamada_config
     set segredos_em = segredos_em || jsonb_build_object(p_nome, now()),
         -- Um segredo novo do modelo precisa de outro registo na ElevenLabs: aplicar_agente cria-o.
         segredo_modelo_id = case when p_nome <> 'modelo' then segredo_modelo_id end,
         atualizado_em = now(), atualizado_por = (select auth.uid())
   where id;
end $$;

create function public.admin_chamada() returns jsonb
language plpgsql stable security definer set search_path = '' as $$
declare
  c public.chamada_config;
  u public.uso_chamada_total;
  v_mes date := date_trunc('month', now() at time zone 'utc')::date;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  select * into c from public.chamada_config;
  select * into u from public.uso_chamada_total x where x.mes = v_mes;
  return jsonb_build_object(
    'config', to_jsonb(c),
    'segredos', (select jsonb_object_agg(n, exists (select 1 from vault.secrets s where s.name = 'chamada_' || n))
                 from unnest(array['elevenlabs', 'modelo', 'webhook']) n),
    'falta', to_jsonb(public.chamada_falta()),
    'mes', jsonb_build_object('segundos', coalesce(u.segundos, 0), 'eur', coalesce(u.eur, 0),
      'chamadas', (select count(*) from public.debrief_chamadas d where d.mes = v_mes and d.estado <> 'sem_efeito'),
      -- Um teto a zero está sempre cheio.
      'pct', round(100 * greatest(coalesce(coalesce(u.segundos, 0) / nullif(60.0 * c.teto_minutos_mes, 0), 1),
                                  coalesce(coalesce(u.eur, 0) / nullif(c.teto_eur_mes, 0), 1)))::int));
end $$;

revoke execute on function public.definir_chamada_config(jsonb), public.guardar_segredo_chamada(text, text), public.admin_chamada()
  from public, anon;
grant execute on function public.definir_chamada_config(jsonb), public.guardar_segredo_chamada(text, text), public.admin_chamada()
  to authenticated;

-- ---------------------------------------------------------------------------------------
-- 8. Funções que já existem. Por troca de texto, com verificação: se uma não for a esperada, a
-- migração pára e nada muda.
do $do$
declare
  t record;
  v_def text;
begin
  for t in select * from (values
    -- O limite de 20 mensagens por sessão é do debrief escrito: as faladas têm os seus limites.
    ('public.pedir_debrief(uuid)',
     $m$m.session_id = p_sessao and m.papel = 'piloto')$m$,
     $n$m.session_id = p_sessao and m.papel = 'piloto' and m.origem = 'texto')$n$),
    ('public.guardar_debrief(uuid, text, text, jsonb)',
     $m$m.session_id = p_sessao and m.papel = 'piloto')$m$,
     $n$m.session_id = p_sessao and m.papel = 'piloto' and m.origem = 'texto')$n$),
    ('public.exportar_meus_dados(text, int)',
     $m$      'uso_voz', coalesce((select jsonb_agg($m$,
     $n$      -- Conversas por voz: as falas vão com as mensagens do debrief; aqui, sem os dados internos.
      'debrief_chamadas', coalesce((select jsonb_agg(to_jsonb(x) - array['user_id', 'valores', 'notas', 'abertura'] order by x.criada_em, x.id)
                                    from public.debrief_chamadas x where x.user_id = eu), '[]'),
      'uso_chamada', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.mes) from public.uso_chamada x where x.user_id = eu), '[]'),
      'uso_voz', coalesce((select jsonb_agg($n$),
    ('public.admin_metricas()',
     $m$    'saude', jsonb_build_object($m$,
     $n$    -- Conversas por voz no debrief, este mês (já com o que está reservado).
    'chamadas_mes', (select jsonb_build_object(
        'segundos', coalesce(sum(u.segundos), 0), 'eur', coalesce(sum(u.eur), 0),
        'chamadas', (select count(*) from public.debrief_chamadas d where d.mes = date_trunc('month', hoje)::date and d.estado <> 'sem_efeito'),
        'teto_segundos', (select 60 * cc.teto_minutos_mes from public.chamada_config cc),
        'teto_eur', (select cc.teto_eur_mes from public.chamada_config cc))
      from public.uso_chamada_total u where u.mes = date_trunc('month', hoje)::date),
    'saude', jsonb_build_object($n$)
  ) x (funcao, marca, novo)
  loop
    v_def := pg_get_functiondef(t.funcao::regprocedure);
    if length(v_def) - length(replace(v_def, t.marca, '')) <> length(t.marca) then
      raise exception '% não é a esperada', t.funcao;
    end if;
    execute replace(v_def, t.marca, t.novo);
  end loop;
end $do$;

-- Custos por piloto: a da 20261220003100 com o espaço da 20261220058000, mais as conversas por voz
-- (segundos e euros já acertados). Muda a saída, por isso apaga-se e cria-se.
drop function public.custos_por_piloto(date, date);
create function public.custos_por_piloto(p_desde date, p_ate date)
returns table (
  user_id uuid,
  nome_publico text,
  sessoes int,
  voltas int,
  bytes bigint,
  caracteres_voz int,
  eur_armazenamento numeric,
  eur_voz numeric,
  segundos_chamada int,
  eur_chamada numeric
)
language plpgsql stable security definer set search_path = '' as $$
declare
  pr public.custos_precos%rowtype;
  v_inicio timestamptz;
  v_fim timestamptz;  -- `fim` é uma coluna de debrief_chamadas
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin com 2FA' using errcode = '42501';
  end if;
  if p_desde is null or p_ate is null or p_ate < p_desde or p_ate - p_desde >= 366 then
    raise exception 'período inválido' using errcode = '22023';
  end if;
  -- Dias UTC, seja qual for o fuso da sessão da base de dados.
  v_inicio := p_desde::timestamp at time zone 'utc';
  v_fim := (p_ate + 1)::timestamp at time zone 'utc';
  select * into pr from public.custos_precos where id;
  -- Cada fonte agregada uma só vez (não por piloto).
  return query
  with s as (
    select x.user_id, count(*)::int as n from public.sessions x
    where x.created_at >= v_inicio and x.created_at < v_fim group by x.user_id
  ), v as (
    -- As voltas não têm data própria: contam pela data da sessão.
    select l.user_id, count(*)::int as n from public.laps l
    join public.sessions x on x.id = l.session_id
    where x.created_at >= v_inicio and x.created_at < v_fim group by l.user_id
  ), b as (
    select split_part(o.name, '/', 1) as dono,
      sum(case when o.metadata ->> 'size' ~ '^[0-9]{1,15}$' then (o.metadata ->> 'size')::bigint else 0 end)::bigint as n
    from storage.objects o where o.bucket_id in ('laps', 'telemetria') group by 1
  ), c as (
    select u.user_id, sum(u.caracteres)::int as n from public.uso_voz u
    where u.dia between p_desde and p_ate group by u.user_id
  ), d as (
    select x.user_id, sum(x.segundos)::int as n, sum(x.custo_eur) as eur from public.debrief_chamadas x
    where x.criada_em >= v_inicio and x.criada_em < v_fim and x.estado = 'liquidada' group by x.user_id
  ), uso as (
    select p.id, p.nome_publico,
      coalesce(s.n, 0) as sessoes, coalesce(v.n, 0) as voltas,
      coalesce(b.n, 0)::bigint as bytes, coalesce(c.n, 0) as caracteres_voz,
      coalesce(d.n, 0) as segundos_chamada, coalesce(d.eur, 0) as eur_chamada
    from public.profiles p
    left join s on s.user_id = p.id
    left join v on v.user_id = p.id
    left join b on b.dono = p.id::text
    left join c on c.user_id = p.id
    left join d on d.user_id = p.id
    where s.n is not null or v.n is not null or b.n > 0 or c.n is not null or d.n is not null
  )
  select u.id, u.nome_publico, u.sessoes, u.voltas, u.bytes, u.caracteres_voz,
    round(u.bytes / 1e9 * pr.eur_por_gb_mes, 4),
    round(u.caracteres_voz / 1000.0 * pr.eur_por_mil_caracteres, 4),
    u.segundos_chamada, u.eur_chamada
  from uso u
  order by coalesce(round(u.bytes / 1e9 * pr.eur_por_gb_mes, 4), 0)
         + coalesce(round(u.caracteres_voz / 1000.0 * pr.eur_por_mil_caracteres, 4), 0) + u.eur_chamada desc,
    u.bytes + u.caracteres_voz desc, u.segundos_chamada desc, u.id
  limit 500;
end $$;
revoke execute on function public.custos_por_piloto(date, date) from public, anon;
grant execute on function public.custos_por_piloto(date, date) to authenticated;
