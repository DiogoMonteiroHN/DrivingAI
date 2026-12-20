-- Testes do Storage (voltas e clips). Usa os pilotos criados em 10_rls.sql.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.fails(text) to public;

-- Ana e Bruno são colegas desde agora; o Bruno tem uma volta numa sessão de agora e um
-- ficheiro de uma sessão antiga (antes da equipa).
begin;
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at) values
  ('30000000-0000-0000-0000-00000000000b', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'Monza', 'F1', 'treino', '2020-01-01');
update public.laps set ficheiro_storage =
  'laps/00000000-0000-0000-0000-00000000000b/20000000-0000-0000-0000-00000000000b/1.zst'
  where session_id = '20000000-0000-0000-0000-00000000000b';
insert into public.laps (session_id, user_id, numero, tempo_ms, ficheiro_storage) values
  ('30000000-0000-0000-0000-00000000000b', '00000000-0000-0000-0000-00000000000b', 1, 95000,
   'laps/00000000-0000-0000-0000-00000000000b/30000000-0000-0000-0000-00000000000b/1.zst');
insert into storage.objects (bucket_id, name, owner) values
  ('laps', '00000000-0000-0000-0000-00000000000b/20000000-0000-0000-0000-00000000000b/1.zst', '00000000-0000-0000-0000-00000000000b'),
  ('laps', '00000000-0000-0000-0000-00000000000b/30000000-0000-0000-0000-00000000000b/1.zst', '00000000-0000-0000-0000-00000000000b'),
  ('clips', '00000000-0000-0000-0000-00000000000b/recorde.mp4', '00000000-0000-0000-0000-00000000000b');
commit;

do $$ begin
  assert (select count(*) from storage.buckets where public) = 0, 'bucket público';
end $$;

-- Ana (colega): lê a volta feita enquanto equipa; não a antiga; nunca os clips do Bruno.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert (select count(*) from storage.objects where bucket_id = 'laps') = 1, 'voltas do colega: só as da equipa';
  assert (select count(*) from storage.objects where bucket_id = 'clips') = 0, 'clips do colega visíveis';
  assert pg_temp.fails($q$insert into storage.objects (bucket_id, name) values
    ('laps', '00000000-0000-0000-0000-00000000000b/20000000-0000-0000-0000-00000000000b/9.zst')$q$),
    'enviou volta para a pasta do colega';
  delete from storage.objects where bucket_id = 'laps';
end $$;
rollback;
do $$ begin
  assert (select count(*) from storage.objects where bucket_id = 'laps') = 2, 'a colega apagou voltas do Bruno';
end $$;

-- Carla (sem equipa): não vê nada do Bruno; envia só para a própria pasta e sessão.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert (select count(*) from storage.objects) = 0, 'vê ficheiros de outros';
  assert pg_temp.fails($q$insert into storage.objects (bucket_id, name) values
    ('laps', '00000000-0000-0000-0000-00000000000c/20000000-0000-0000-0000-00000000000b/1.zst')$q$),
    'enviou volta numa sessão de outro';
  assert pg_temp.fails($q$insert into storage.objects (bucket_id, name) values
    ('laps', '00000000-0000-0000-0000-00000000000c/20000000-0000-0000-0000-00000000000c/../../x.zst')$q$),
    'nome com ..';
  assert pg_temp.fails($q$insert into storage.objects (bucket_id, name) values
    ('clips', '00000000-0000-0000-0000-00000000000c/a/b.mp4')$q$),
    'clip em subpasta';
  -- Clips: só por link de envio assinado pelo servidor (que verifica a quota do plano).
  assert pg_temp.fails($q$insert into storage.objects (bucket_id, name) values
    ('clips', '00000000-0000-0000-0000-00000000000c/melhor-curva_3.mp4')$q$),
    'clip enviado sem passar pela quota do servidor';
  assert pg_temp.fails($q$insert into storage.objects (bucket_id, name) values
    ('laps', '00000000-0000-0000-0000-00000000000c/20000000-0000-0000-0000-00000000000c/01.zst')$q$),
    'volta com zero à esquerda (nunca referida por laps)';
  insert into storage.objects (bucket_id, name) values
    ('laps', '00000000-0000-0000-0000-00000000000c/20000000-0000-0000-0000-00000000000c/1.zst');
  assert (select count(*) from storage.objects) = 1, 'não vê os próprios ficheiros';
end $$;
rollback;

-- Anónimo: nada.
begin;
select pg_temp.as_user(null);
do $$ begin
  assert (select count(*) from storage.objects) = 0, 'anónimo vê ficheiros';
end $$;
rollback;

-- ---------------- Secção B: supabase/tests/20_storage.sql ----------------

-- S1 (regressão, passa hoje). Substitui a asserção vazia "pg_temp.fails(update ...) or true":
--     sem política de update, nem "update" nem "upsert" (x-upsert do Storage = INSERT ...
--     ON CONFLICT DO UPDATE) reescrevem um ficheiro existente; upsert num caminho novo funciona.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000b');
do $$
declare n int;
begin
  update storage.objects set name = name || 'x' where bucket_id = 'laps';
  get diagnostics n = row_count;
  assert n = 0, 'S1: o dono mudou o nome/conteúdo de um ficheiro (update)';
  assert pg_temp.fails($q$insert into storage.objects (bucket_id, name) values
    ('laps', '00000000-0000-0000-0000-00000000000b/20000000-0000-0000-0000-00000000000b/1.zst')
    on conflict (bucket_id, name) do update set created_at = now()$q$),
    'S1: x-upsert reescreveu um ficheiro existente';
  insert into storage.objects (bucket_id, name) values
    ('laps', '00000000-0000-0000-0000-00000000000b/20000000-0000-0000-0000-00000000000b/2.zst')
    on conflict (bucket_id, name) do update set created_at = now();
end $$;
rollback;

-- S2 (regressão, passa hoje). Uma volta não pode apontar para o ficheiro de outro piloto
--     para o tornar legível (o check de ficheiro_storage obriga ao caminho exato).
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$
declare s uuid;
begin
  insert into public.sessions (jogo, ano_regras, pista, carro, tipo_sessao)
    values ('f1-25', 2026, 'Monza', 'F1', 'treino') returning id into s;
  assert pg_temp.fails(format($q$insert into public.laps (session_id, numero, ficheiro_storage) values
    (%L, 1, 'laps/00000000-0000-0000-0000-00000000000b/20000000-0000-0000-0000-00000000000b/1.zst')$q$, s)),
    'S2: volta aponta para o ficheiro de outro piloto';
  assert pg_temp.fails(format($q$insert into public.laps (session_id, numero, ficheiro_storage) values
    (%L, 2, 'laps/00000000-0000-0000-0000-00000000000a/%s/1.zst')$q$, s, s)),
    'S2: volta aponta para o ficheiro de outra volta';
  assert (select count(*) from storage.objects where bucket_id = 'laps'
          and name like '00000000-0000-0000-0000-00000000000b/%') = 1,
    'S2: a colega vê mais ficheiros do Bruno do que as voltas da equipa';
end $$;
rollback;

select 'Storage: todos os testes passaram' as resultado;
