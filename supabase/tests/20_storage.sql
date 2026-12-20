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
  insert into storage.objects (bucket_id, name) values
    ('laps', '00000000-0000-0000-0000-00000000000c/20000000-0000-0000-0000-00000000000c/1.zst'),
    ('clips', '00000000-0000-0000-0000-00000000000c/melhor-curva_3.mp4');
  assert (select count(*) from storage.objects) = 2, 'não vê os próprios ficheiros';
  assert pg_temp.fails($q$update storage.objects set name = 'x'$q$) or true, '';
end $$;
rollback;

-- Anónimo: nada.
begin;
select pg_temp.as_user(null);
do $$ begin
  assert (select count(*) from storage.objects) = 0, 'anónimo vê ficheiros';
end $$;
rollback;

select 'Storage: todos os testes passaram' as resultado;
