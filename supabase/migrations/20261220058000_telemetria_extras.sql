-- Extras da volta e concorrentes (app 0.2.3). Contrato: docs/formatos/EXTRAS-DA-VOLTA.md.
--
-- Três peças à parte da volta normal, todas SÓ DO DONO (nem os colegas de equipa, nem com a volta
-- partilhada ou aberta: por isso ficam fora de `laps` e do bucket `laps`):
--   - telemetria/<piloto>/<sessão>/<n>.zst: motor, pneus, travões, bateria e o traçado de até 4
--     rivais, por distância (ficheiro LMEXT);
--   - lap_extras: pneus, danos, componentes e combustível no início e no fim da volta;
--   - sessao_concorrentes: tempos, posição, pneus e paragens de todos os carros da sessão, só com
--     números (nenhum nome de piloto, nem o número de corrida de quem é humano).
--
-- A parte dos OUTROS CARROS nasce DESLIGADA (extras_config, secção 3): enquanto o Diogo não decidir,
-- a app não os grava, a base de dados recusa o quadro e o resto dos extras funciona na mesma. Liga-se
-- no Super Admin, sem migração nem app nova.
--
-- NADA disto entra antes de o piloto aceitar a Política de Privacidade que o descreve (secção 1,
-- extras_versao_minima): até lá o servidor responde "mais tarde" e a app guarda no PC.
--
-- As apps 0.2.1 e 0.2.2 não enviam nada disto e nada do que enviam muda: esta migração não toca
-- em `laps`, `sessions` nem nas políticas do bucket `laps`.
--
-- Como em `laps`, apagar a volta ou a sessão apaga as linhas mas NÃO o ficheiro do Storage: a app
-- apaga o da volta desfeita, e a função `apagar-conta` apaga a pasta toda. Quem lê só usa o
-- ficheiro se a volta e o tempo forem os da linha de `laps`.
--
-- ⚠️ Publicar ANTES a função `apagar-conta` que aceita o bucket `telemetria`: a antiga recusa um
-- ficheiro de um bucket que não conhece e a conta ficava por apagar.
--
-- Funções mudadas (reposição: a definição anterior está no ficheiro indicado):
--   ficheiros_da_conta(uuid, int)    → 20261220023000
--   exportar_resumo()                → 20261220025000
--   exportar_meus_dados(text, int)   → 20261220055050 (por troca de texto; a base é 20261220051050)
--   custos_por_piloto(date, date)    → 20261220003100 (por troca de texto)
--   admin_metricas()                 → 20261220042000 (por troca de texto)

-- ---------------------------------------------------------------------------------------
-- 1. Bucket e políticas
insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types) values
  -- O maior ficheiro possível tem 341 KB antes de comprimir.
  ('telemetria', 'telemetria', false, 512 * 1024, array['application/zstd', 'application/octet-stream'])
on conflict (id) do update set
  public = false,
  file_size_limit = excluded.file_size_limit,
  allowed_mime_types = excluded.allowed_mime_types;

-- Quanto espaço podem ocupar os extras de TODOS os pilotos juntos. No plano grátis há 1 GB para
-- tudo e as voltas normais não podem ficar sem lugar: quando isto enche, são os extras que esperam
-- na app. Ao mudar de plano, uma migração muda só este número (com ele muito alto, a soma feita em
-- cada envio deixa de servir e passa a ser um contador). Cada piloto fica no máximo com um décimo:
-- com 30 MB cabem perto de 3000 voltas dele, e ninguém enche sozinho o lugar de todos.
create function public.telemetria_teto_global() returns bigint
language sql immutable set search_path = '' as $$ select 300::bigint * 1024 * 1024 $$;
revoke execute on function public.telemetria_teto_global() from public, anon, authenticated;
comment on function public.telemetria_teto_global() is
  'Bytes que o bucket telemetria pode ter ao todo, de todos os pilotos (300 MB no plano grátis).';

-- A versão dos textos legais que fala destes dados pela primeira vez (`VERSAO_LEGAL` em
-- web/src/legal/tipos.ts). Quem ainda não aceitou essa versão, ou uma mais nova, não consegue
-- enviar extras. É o ÚNICO sítio onde a data está: para a mudar basta uma migração que volte a
-- criar esta função (ex.: ao publicar o texto que fala dos outros carros). Nunca pode ser maior do
-- que a VERSAO_LEGAL publicada, senão ninguém a consegue aceitar (web/src/legal/legal.test.ts).
create function public.extras_versao_minima() returns text
language sql immutable set search_path = '' as $$ select '2026-12-26' $$;
revoke execute on function public.extras_versao_minima() from public, anon, authenticated;
comment on function public.extras_versao_minima() is
  'Versão dos textos legais (AAAA-MM-DD) a partir da qual o servidor recebe os extras da volta.';

-- O piloto já aceitou essa versão? Compara-se como texto (AAAA-MM-DD ordena-se bem assim): a coluna
-- só tem a forma conferida e um "2026-13-45" convertido para data dava um erro que não é "mais tarde".
-- Fechada a todos: diria a um piloto o que outro aceitou.
create function public.extras_aceites(p_user uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select coalesce((select p.termos_versao collate "C" >= public.extras_versao_minima()
                   from public.profiles p where p.id = p_user), false)
$$;
revoke execute on function public.extras_aceites(uuid) from public, anon, authenticated;

-- Pode enviar este ficheiro? O nome tem de ser o de uma volta que já existe e é do próprio. Passar
-- um teto, ou ainda não ter aceitado a Política de Privacidade, levanta 'limite_envio' em vez de dar
-- false (como pode_enviar_volta): um false é uma recusa definitiva e a app deita fora; com um erro
-- guarda e tenta mais tarde. (O Storage esconde a mensagem e responde 500, que para a app também é
-- "mais tarde".)
create function public.pode_enviar_telemetria(p_bucket text, p_nome text) returns boolean
language plpgsql stable security definer set search_path = '' as $$
declare
  u text := auth.uid()::text;
  partes text[];
  n bigint;
  dia numeric;
  total numeric;
  todos numeric;
begin
  if u is null or p_bucket is distinct from 'telemetria' or p_nome is null
     or p_nome !~ '^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}/[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}/(0|[1-9][0-9]{0,2})\.zst$' then
    return false;
  end if;
  partes := string_to_array(p_nome, '/');
  if partes[1] <> u or not exists (
    select 1 from public.laps l
    where l.session_id = partes[2]::uuid and l.numero = split_part(partes[3], '.', 1)::int and l.user_id = auth.uid()
  ) then
    return false;
  end if;
  if not public.extras_aceites(auth.uid()) then
    raise exception 'limite_envio' using errcode = 'PT429', detail = 'falta aceitar a Política de Privacidade no site';
  end if;
  -- Uma passagem só pelo bucket: com o teto de todos em 300 MB são perto de 15 000 linhas.
  select count(*) filter (where x.meu and x.hoje),
         coalesce(sum(x.b) filter (where x.meu and x.hoje), 0),
         coalesce(sum(x.b) filter (where x.meu), 0),
         coalesce(sum(x.b), 0)
    into n, dia, total, todos
  from (select starts_with(o.name, u || '/') as meu,
               o.created_at > now() - interval '1 day' as hoje,
               -- Sem tamanho conta pelo máximo.
               case when o.metadata ->> 'size' ~ '^[0-9]{1,15}$' then (o.metadata ->> 'size')::numeric else 512 * 1024 end as b
        from storage.objects o where o.bucket_id = 'telemetria') x;
  if n >= 3000 or dia >= 60.0 * 1024 * 1024
     or total >= least(2.0 * 1024 * 1024 * 1024, public.telemetria_teto_global() / 10)
     or todos >= public.telemetria_teto_global() then
    raise exception 'limite_envio' using errcode = 'PT429';
  end if;
  return true;
end $$;
revoke execute on function public.pode_enviar_telemetria(text, text) from public, anon;
grant execute on function public.pode_enviar_telemetria(text, text) to authenticated;

create policy "telemetria: só o dono lê" on storage.objects for select to authenticated
  using (bucket_id = 'telemetria' and (storage.foldername(name))[1] = (select auth.uid())::text);
create policy "telemetria: o próprio envia" on storage.objects for insert to authenticated
  with check (
    bucket_id = 'telemetria'
    and (storage.foldername(name))[1] = (select auth.uid())::text
    -- Só o envio direto, como em `laps`: um link assinado, o S3 ou uma cópia passavam ao lado do teto.
    and storage.operation() in ('storage.object.upload', 'object.upload')
    and public.pode_enviar_telemetria(bucket_id, name)
  );
create policy "telemetria: o próprio apaga" on storage.objects for delete to authenticated
  using (bucket_id = 'telemetria' and (storage.foldername(name))[1] = (select auth.uid())::text);
-- Sem "update": substituir é apagar e enviar outra vez.

-- ---------------------------------------------------------------------------------------
-- 2. Conferir os JSON. Funções puras: dizem verdadeiro ou falso, nunca dão erro.

-- Os campos de um objeto contra uma lista FECHADA de regras: uma chave que não está nas regras
-- recusa. Regras: ["bool"]; ["sim"] (só true); ["obj"] (o conteúdo confere-o quem chama);
-- ["lista", mín, máx] (só o tamanho); e números: ["n", mín, máx, inteiro], ["rodas", …] (4, com
-- null) e ["voltas", …] (1 a 100, com null).
create function public.extras_campos_ok(o jsonb, regras jsonb) returns boolean
language plpgsql immutable set search_path = '' as $$
declare
  k text;
  v jsonb;
  r jsonb;
begin
  if coalesce(jsonb_typeof(o), '') <> 'object' then
    return false;
  end if;
  for k, v in select * from jsonb_each(o) loop
    r := regras -> k;
    case coalesce(r ->> 0, '')
      when 'bool' then
        if jsonb_typeof(v) <> 'boolean' then return false; end if;
      when 'sim' then
        if v <> 'true' then return false; end if;
      when 'obj' then
        if jsonb_typeof(v) <> 'object' then return false; end if;
      when 'lista' then
        if jsonb_typeof(v) <> 'array' then return false; end if;
        if jsonb_array_length(v) not between (r ->> 1)::int and (r ->> 2)::int then return false; end if;
      when 'n', 'rodas', 'voltas' then
        if r ->> 0 = 'n' then
          if jsonb_typeof(v) <> 'number' then return false; end if;
          v := jsonb_build_array(v);
        else
          if jsonb_typeof(v) <> 'array' then return false; end if;
          if (r ->> 0 = 'rodas' and jsonb_array_length(v) <> 4) or jsonb_array_length(v) not between 1 and 100 then
            return false;
          end if;
        end if;
        -- strict: em lax o jsonpath abre as listas de dentro e aceitava [1, [2]].
        if jsonb_path_exists(v,
             'strict $[*] ? (@.type() != "null" && (@.type() != "number" || @ < $a || @ > $b || ($i == true && @.floor() != @)))',
             jsonb_build_object('a', r -> 1, 'b', r -> 2, 'i', r -> 3)) then
          return false;
        end if;
      else
        return false;
    end case;
  end loop;
  return true;
end $$;
revoke execute on function public.extras_campos_ok(jsonb, jsonb) from public, anon;
grant execute on function public.extras_campos_ok(jsonb, jsonb) to authenticated, service_role;

-- A linha do carro (contrato, secção 4).
create function public.extras_carro_ok(r jsonb) returns boolean
language plpgsql immutable set search_path = '' as $$
declare
  c_volta constant jsonb := '{
    "v": ["n", 1, 1, true], "boxes": ["bool"], "ini": ["obj"], "fim": ["obj"],
    "ers_gasto_mj": ["n", 0, 40, false], "ers_mguk_mj": ["n", 0, 40, false], "ers_mguh_mj": ["n", 0, 40, false],
    "rpm_max": ["n", 1, 25000, true], "motor_max_c": ["n", 1, 250, true],
    "pneu_max_c": ["rodas", 1, 200, true], "travao_max_c": ["rodas", 1, 2000, true]}';
  c_momento constant jsonb := '{
    "comp": ["n", 1, 255, true], "comp_real": ["n", 1, 255, true], "idade": ["n", 0, 200, true],
    "comb_kg": ["n", 0, 500, false], "ers_mj": ["n", 0, 10, false],
    "desg": ["rodas", 0, 100, false], "trav": ["rodas", 0, 100, true], "bolhas": ["rodas", 0, 100, true],
    "asa_fe": ["n", 0, 100, true], "asa_fd": ["n", 0, 100, true], "asa_t": ["n", 0, 100, true],
    "fundo": ["n", 0, 100, true], "difusor": ["n", 0, 100, true], "lateral": ["n", 0, 100, true],
    "caixa": ["n", 0, 100, true], "motor": ["n", 0, 100, true], "ice": ["n", 0, 100, true],
    "mguh": ["n", 0, 100, true], "mguk": ["n", 0, 100, true], "es": ["n", 0, 100, true],
    "ce": ["n", 0, 100, true], "tc": ["n", 0, 100, true], "avarias": ["n", 0, 15, true]}';
begin
  -- O tamanho interno primeiro (não custa nada); o do texto só no fim: um número como 1e130000
  -- ocupa 10 bytes por dentro e 130 KB em texto.
  if r is null or pg_column_size(r) > 32768 then return false; end if;
  if not public.extras_campos_ok(r, c_volta) or not r ?& array['v', 'boxes'] then return false; end if;
  if r ? 'ini' and not public.extras_campos_ok(r -> 'ini', c_momento) then return false; end if;
  if r ? 'fim' and not public.extras_campos_ok(r -> 'fim', c_momento) then return false; end if;
  return length(r::text) <= 4096;
end $$;
revoke execute on function public.extras_carro_ok(jsonb) from public, anon;
grant execute on function public.extras_carro_ok(jsonb) to authenticated, service_role;

-- O quadro dos concorrentes (contrato, secção 3).
create function public.sessao_concorrentes_ok(r jsonb) returns boolean
language plpgsql immutable set search_path = '' as $$
declare
  c_quadro constant jsonb := '{"v": ["n", 1, 1, true], "final": ["bool"], "carros": ["lista", 1, 24]}';
  c_carro constant jsonb := '{
    "carro": ["n", 0, 23, true], "ia": ["bool"], "eu": ["sim"], "equipa": ["n", 0, 999, true],
    "piloto": ["n", 0, 999, true], "numero": ["n", 1, 255, true], "grelha": ["n", 1, 24, true],
    "pos": ["n", 1, 24, true], "estado": ["n", 2, 7, true], "paragens": ["n", 0, 99, true],
    "pen_s": ["n", 0, 255, true], "avisos": ["n", 0, 255, true], "voltas": ["obj"]}';
  c_voltas constant jsonb := '{
    "t": ["voltas", 1, 3600000, true], "s1": ["voltas", 1, 3600000, true],
    "s2": ["voltas", 1, 3600000, true], "s3": ["voltas", 1, 3600000, true],
    "ok": ["voltas", 0, 1, true], "meta": ["voltas", 0, 86400000, true], "pos": ["voltas", 1, 24, true],
    "comp": ["voltas", 1, 255, true], "idade": ["voltas", 0, 200, true], "box": ["voltas", 0, 99, true],
    "pen": ["voltas", 0, 255, true]}';
  c jsonb;
  n numeric;
  vistos numeric[] := '{}';
  eus int := 0;
  texto int := 0;
begin
  if r is null or pg_column_size(r) > 2 * 1024 * 1024 then return false; end if;
  if not public.extras_campos_ok(r, c_quadro) or not r ?& array['v', 'final', 'carros'] then return false; end if;
  for c in select * from jsonb_array_elements(r -> 'carros') loop
    if not public.extras_campos_ok(c, c_carro) or not c ?& array['carro', 'ia'] then return false; end if;
    n := (c ->> 'carro')::numeric;
    if n = any (vistos) then return false; end if;
    vistos := vistos || n;
    if c ? 'eu' then eus := eus + 1; end if;
    -- De uma pessoa nunca se guarda o número de corrida nem a identificação de piloto.
    if (c ? 'piloto' or c ? 'numero') and c -> 'ia' <> 'true' then return false; end if;
    if c ? 'voltas' and not public.extras_campos_ok(c -> 'voltas', c_voltas) then return false; end if;
    -- Carro a carro, para nunca montar um texto enorme (ver extras_carro_ok).
    texto := texto + length(c::text);
    if texto > 262144 then return false; end if;
  end loop;
  return eus <= 1 and length(r::text) <= 262144;
end $$;
revoke execute on function public.sessao_concorrentes_ok(jsonb) from public, anon;
grant execute on function public.sessao_concorrentes_ok(jsonb) to authenticated, service_role;

-- ---------------------------------------------------------------------------------------
-- 3. Tabelas

-- Uma linha com o interruptor dos concorrentes. Ninguém a lê nem escreve diretamente: a app e o site
-- perguntam por extras_concorrentes(), o Super Admin muda por definir_extras_concorrentes().
create table public.extras_config (
  id boolean primary key default true check (id),
  concorrentes boolean not null default false,
  atualizado_em timestamptz not null default now()
);
insert into public.extras_config (id) values (true);
alter table public.extras_config enable row level security;
revoke all on public.extras_config from public, anon, authenticated;
comment on table public.extras_config is
  'Extras da volta: guardar (ou não) dados dos outros carros. Desligado por omissão.';

-- A app pergunta ao arrancar e de 10 em 10 minutos; só um true liga. Mais tarde pode responder por
-- piloto (é por isso que não é um endereço público).
create function public.extras_concorrentes() returns boolean
language sql stable security definer set search_path = '' as $$
  select coalesce((select c.concorrentes from public.extras_config c where c.id), false)
$$;
revoke execute on function public.extras_concorrentes() from public, anon;
grant execute on function public.extras_concorrentes() to authenticated;

create function public.definir_extras_concorrentes(p_ligado boolean) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin com 2FA' using errcode = '42501';
  end if;
  if p_ligado is null then
    raise exception 'valor em falta' using errcode = '22023';
  end if;
  insert into public.extras_config as c (id, concorrentes) values (true, p_ligado)
  on conflict (id) do update set concorrentes = excluded.concorrentes, atualizado_em = now()
    where c.concorrentes is distinct from excluded.concorrentes;
end $$;
revoke execute on function public.definir_extras_concorrentes(boolean) from public, anon;
grant execute on function public.definir_extras_concorrentes(boolean) to authenticated;

create trigger auditoria_extras after insert or update or delete on public.extras_config
  for each row execute function public.auditar_alteracao_admin('extras', '', '', 'id', '');
revoke truncate on public.extras_config from public, anon, authenticated, service_role;

-- Super Admin: quanto espaço ocupam os extras de todos e quanto podem ocupar (o aviso dos 70 % é do
-- site). Só contagens: nada de um piloto em particular.
create function public.admin_extras() returns jsonb
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin com 2FA' using errcode = '42501';
  end if;
  return (
    select jsonb_build_object(
      -- A mesma conta de pode_enviar_telemetria: sem tamanho conta pelo máximo.
      'bytes', coalesce(sum(case when o.metadata ->> 'size' ~ '^[0-9]{1,15}$' then (o.metadata ->> 'size')::numeric else 512 * 1024 end), 0),
      'teto', public.telemetria_teto_global(),
      'ficheiros', count(*),
      'quadros', (select count(*) from public.sessao_concorrentes),
      'concorrentes', public.extras_concorrentes())
    from storage.objects o where o.bucket_id = 'telemetria');
end $$;
revoke execute on function public.admin_extras() from public, anon;
grant execute on function public.admin_extras() to authenticated;

create table public.lap_extras (
  session_id uuid not null,
  numero int not null,
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  carro jsonb not null check (public.extras_carro_ok(carro)),
  criado_em timestamptz not null default now(),
  primary key (session_id, numero),
  foreign key (session_id, numero) references public.laps (session_id, numero) on delete cascade
);
create index lap_extras_user on public.lap_extras (user_id);
comment on table public.lap_extras is
  'O carro do piloto numa volta: pneus, danos, componentes e combustível no início e no fim, e máximos. Só o dono lê.';
comment on column public.lap_extras.carro is
  'Contrato em docs/formatos/EXTRAS-DA-VOLTA.md, secção 4. Chave que falta = não se sabe (nunca 0).';

create table public.sessao_concorrentes (
  session_id uuid primary key references public.sessions (id) on delete cascade,
  user_id uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  dados jsonb not null check (public.sessao_concorrentes_ok(dados)),
  criado_em timestamptz not null default now()
);
create index sessao_concorrentes_user on public.sessao_concorrentes (user_id);
comment on table public.sessao_concorrentes is
  'Os carros de uma sessão, por volta: tempos, posição, pneus, paragens e penalizações. Sem nomes: das pessoas só o índice do carro e a equipa. Só o dono lê.';
comment on column public.sessao_concorrentes.dados is
  'Contrato em docs/formatos/EXTRAS-DA-VOLTA.md, secção 3. Chave que falta ou null = não se sabe (nunca 0).';

alter table public.lap_extras enable row level security;
alter table public.sessao_concorrentes enable row level security;
revoke all on public.lap_extras, public.sessao_concorrentes from public, anon, authenticated;
grant select, delete on public.lap_extras, public.sessao_concorrentes to authenticated;
grant insert (session_id, numero, carro) on public.lap_extras to authenticated;
-- update também em session_id: o "upsert" do PostgREST (on_conflict) escreve as colunas todas.
grant insert (session_id, dados), update (session_id, dados) on public.sessao_concorrentes to authenticated;

create policy "extras da volta: só o dono lê" on public.lap_extras for select to authenticated
  using (user_id = (select auth.uid()));
create policy "extras da volta: o próprio escreve" on public.lap_extras for insert to authenticated
  with check (
    user_id = (select auth.uid())
    and exists (select 1 from public.laps l
                where l.session_id = lap_extras.session_id and l.numero = lap_extras.numero and l.user_id = (select auth.uid()))
  );
create policy "extras da volta: o próprio apaga" on public.lap_extras for delete to authenticated
  using (user_id = (select auth.uid()));

create policy "concorrentes: só o dono lê" on public.sessao_concorrentes for select to authenticated
  using (user_id = (select auth.uid()));
-- Escrever pede também o interruptor: desligado, a resposta é 403 e a app deita o quadro fora (a quem
-- ainda não aceitou a Política de Privacidade responde-se antes, com 429). Ler e apagar não dependem
-- dele (o que é do piloto continua a poder sair e desaparecer).
create policy "concorrentes: o próprio escreve" on public.sessao_concorrentes for insert to authenticated
  with check (
    user_id = (select auth.uid())
    and (select public.extras_concorrentes())
    and exists (select 1 from public.sessions s where s.id = session_id and s.user_id = (select auth.uid()))
  );
create policy "concorrentes: o próprio muda" on public.sessao_concorrentes for update to authenticated
  using (user_id = (select auth.uid()))
  with check (
    user_id = (select auth.uid())
    and (select public.extras_concorrentes())
    and exists (select 1 from public.sessions s where s.id = session_id and s.user_id = (select auth.uid()))
  );
create policy "concorrentes: o próprio apaga" on public.sessao_concorrentes for delete to authenticated
  using (user_id = (select auth.uid()));

-- Sem a Política de Privacidade aceite, nem linhas nem quadros. Num trigger e não nas políticas: uma
-- política que recusa dá 403, que para a app é definitivo e perdia os dados; com o 429 ('limite_envio')
-- ela guarda e volta a tentar. Corre antes das políticas e, pelo nome, antes dos limites por dia. Só
-- olha para quem escreve: ler, exportar e apagar não passam por aqui.
create function public.extras_exigir_aceitacao() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if not public.extras_aceites(new.user_id) then
    raise exception 'limite_envio' using errcode = 'PT429', detail = 'falta aceitar a Política de Privacidade no site';
  end if;
  return new;
end $$;
revoke execute on function public.extras_exigir_aceitacao() from public, anon, authenticated;
create trigger lap_extras_aceitacao before insert on public.lap_extras
  for each row execute function public.extras_exigir_aceitacao();
create trigger sessao_concorrentes_aceitacao before insert or update on public.sessao_concorrentes
  for each row execute function public.extras_exigir_aceitacao();

create trigger lap_extras_limite_diario before insert on public.lap_extras
  for each row execute function public.limite_diario('extras', '3000');
-- Um quadro por sessão (200 por dia), e o dobro para os que voltam a ir quando o piloto regressa à
-- sessão: até 256 KB cada, aqui 3000 por dia enchiam a base de dados. (Um "upsert" conta nos dois.)
create trigger sessao_concorrentes_limite_diario before insert on public.sessao_concorrentes
  for each row execute function public.limite_diario('concorrentes', '400');
-- Mudar também conta, à parte: sem isto, um PATCH direto passava ao lado do teto.
create trigger sessao_concorrentes_limite_mudar before update on public.sessao_concorrentes
  for each row execute function public.limite_diario('concorrentes-mudar', '400');

-- ---------------------------------------------------------------------------------------
-- 4. Apagar a conta: igual à 20261220023000, mais o bucket `telemetria`.
create or replace function public.ficheiros_da_conta(p_user uuid, p_limite int) returns table (bucket text, nome text)
language sql stable security definer set search_path = '' as $$
  select o.bucket_id, o.name
  from storage.objects o
  where p_user is not null and o.bucket_id in ('laps', 'clips', 'telemetria')
    and starts_with(o.name, p_user::text || '/')
  order by o.bucket_id, o.name
  limit least(greatest(coalesce(p_limite, 100), 1), 1000)
$$;
revoke execute on function public.ficheiros_da_conta(uuid, int) from public, anon, authenticated;
grant execute on function public.ficheiros_da_conta(uuid, int) to service_role;

-- ---------------------------------------------------------------------------------------
-- 5. Exportar os meus dados. As páginas de 'ficheiros' são tantas quantas as da lista maior
-- (voltas ou telemetria completa). Igual à 20261220025000 no resto.
create or replace function public.exportar_resumo() returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object(
    'voltas', ceil((select count(*) from public.laps where user_id = auth.uid()) / 200.0)::int,
    'conversas', ceil((select count(*) from public.sessions where user_id = auth.uid()) / 20.0)::int,
    'ficheiros', greatest(1,
      ceil((select count(*) from public.laps where user_id = auth.uid() and ficheiro_storage is not null) / 1000.0)::int,
      ceil((select count(*) from storage.objects o where o.bucket_id = 'telemetria'
            and starts_with(o.name, auth.uid()::text || '/')) / 1000.0)::int))
  where auth.uid() is not null
$$;
revoke execute on function public.exportar_resumo() from public, anon;
grant execute on function public.exportar_resumo() to authenticated;

-- 6. As funções grandes mudam por troca de texto, com verificação: se uma não for a esperada, a
-- migração pára e nada muda.
--   - exportar_meus_dados: lap_extras com as voltas, sessao_concorrentes com as conversas (que vai
--     por páginas de 20 sessões) e os nomes dos ficheiros. Os ficheiros vêm do Storage e não de
--     `laps`: assim também sai o que ficou de uma volta apagada.
--   - custos_por_piloto e admin_metricas: os bytes de `telemetria` somam-se aos de `laps`.
do $do$
declare
  t record;
  v_def text;
begin
  for t in select * from (values
    ('public.exportar_meus_dados(text, int)',
     $m$      'lap_consumo', coalesce((select jsonb_agg($m$,
     $n$      'lap_extras', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.session_id, x.numero)
                              from public.lap_extras x where x.user_id = eu and (x.session_id, x.numero) in (select session_id, numero from v)), '[]'),
      'lap_consumo', coalesce((select jsonb_agg($n$),
    ('public.exportar_meus_dados(text, int)',
     $m$      'debrief_mensagens', coalesce((select jsonb_agg($m$,
     $n$      'sessao_concorrentes', coalesce((select jsonb_agg(to_jsonb(x) - 'user_id' order by x.session_id)
                                       from public.sessao_concorrentes x where x.user_id = eu and x.session_id in (select id from s)), '[]'),
      'debrief_mensagens', coalesce((select jsonb_agg($n$),
    ('public.exportar_meus_dados(text, int)',
     $m$      -- Só os clips com ficheiro enviado$m$,
     $n$      'telemetria', coalesce((select jsonb_agg('telemetria/' || f.name order by f.name) from (
                 select o.name from storage.objects o where o.bucket_id = 'telemetria' and starts_with(o.name, eu::text || '/')
                 order by o.name limit 1000 offset pag * 1000) f), '[]'),
      -- Só os clips com ficheiro enviado$n$),
    ('public.custos_por_piloto(date, date)',
     $m$from storage.objects o where o.bucket_id = 'laps' group by 1$m$,
     $n$from storage.objects o where o.bucket_id in ('laps', 'telemetria') group by 1$n$),
    ('public.admin_metricas()',
     $m$into v_bytes from storage.objects o where o.bucket_id = 'laps';$m$,
     $n$into v_bytes from storage.objects o where o.bucket_id in ('laps', 'telemetria');$n$)
  ) x (funcao, marca, novo)
  loop
    v_def := pg_get_functiondef(t.funcao::regprocedure);
    if length(v_def) - length(replace(v_def, t.marca, '')) <> length(t.marca) then
      raise exception '% não é a esperada', t.funcao;
    end if;
    execute replace(v_def, t.marca, t.novo);
  end loop;
end $do$;
