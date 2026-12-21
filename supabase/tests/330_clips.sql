-- Clips (1.14): quota por plano verificada no servidor, envio só do reservado, só o próprio
-- vê e apaga, nunca se apaga nada sozinho.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return coalesce(nullif(sqlerrm, ''), sqlstate);
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.erro(text) to public;

-- g = grátis, p = Pro, d = dono Equipa (5 lugares), m = membro com lugar, f = membro fora
-- dos lugares (conta como grátis), o = outro grátis.
begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000003300a1'), ('00000000-0000-0000-0000-0000003300a2'),
  ('00000000-0000-0000-0000-0000003300a3'), ('00000000-0000-0000-0000-0000003300a4'),
  ('00000000-0000-0000-0000-0000003300a5'), ('00000000-0000-0000-0000-0000003300a6');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000003300a1', 'G', 'G', '1990-01-01', 'clip_g'),
  ('00000000-0000-0000-0000-0000003300a2', 'P', 'P', '1990-01-01', 'clip_p'),
  ('00000000-0000-0000-0000-0000003300a3', 'D', 'D', '1990-01-01', 'clip_d'),
  ('00000000-0000-0000-0000-0000003300a4', 'M', 'M', '1990-01-01', 'clip_m'),
  ('00000000-0000-0000-0000-0000003300a5', 'F', 'F', '1990-01-01', 'clip_f'),
  ('00000000-0000-0000-0000-0000003300a6', 'O', 'O', '1990-01-01', 'clip_o');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico like 'clip_%';
insert into public.subscriptions (user_id, fornecedor, estado, plano) values
  ('00000000-0000-0000-0000-0000003300a2', 'stripe', 'ativa', 'pro'),
  ('00000000-0000-0000-0000-0000003300a3', 'stripe', 'ativa', 'equipa');
insert into public.teams (id, nome, owner_id, lugares) values
  ('00000000-0000-0000-0000-00000330f001', 'Clipeiros', '00000000-0000-0000-0000-0000003300a3', 2);
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-0000-0000-00000330f001', '00000000-0000-0000-0000-0000003300a3', 'dono', now() - interval '3 days'),
  ('00000000-0000-0000-0000-00000330f001', '00000000-0000-0000-0000-0000003300a4', 'membro', now() - interval '2 days'),
  ('00000000-0000-0000-0000-00000330f001', '00000000-0000-0000-0000-0000003300a5', 'membro', now() - interval '1 day');
commit;

do $$ begin
  assert (select file_size_limit from storage.buckets where id = 'clips') = 10 * 1024 * 1024,
    'bucket clips devia aceitar só até 10 MB';
end $$;

-- Grátis: reserva, envia o reservado, confirma com o tamanho real.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a1');
do $$
declare r record; c public.clips;
begin
  assert (select plano = 'gratis' and limite_bytes = 1024 ^ 3 and usado_bytes = 0
          and equipa_limite_bytes is null from public.meu_espaco_clips()), 'espaço do grátis';
  select * into r from public.reservar_clip('volta-recorde', 7000000, 18000, now());
  assert r.caminho = '00000000-0000-0000-0000-0000003300a1/' || r.id || '.mp4', 'caminho';
  -- Reservado conta como 10 MB.
  assert (select usado_bytes from public.meu_espaco_clips()) = 10 * 1024 * 1024, 'reserva conta 10 MB';
  -- Confirmar sem ficheiro: erro.
  assert pg_temp.erro(format('select public.confirmar_clip(%L)', r.id)) = 'sem_ficheiro', 'confirmou sem ficheiro';
  -- Só o caminho reservado entra no Storage.
  assert pg_temp.erro($q$insert into storage.objects (bucket_id, name) values
    ('clips', '00000000-0000-0000-0000-0000003300a1/00000000-0000-0000-0000-000000000001.mp4')$q$) is not null,
    'enviou um clip não reservado';
  assert pg_temp.erro($q$insert into storage.objects (bucket_id, name) values
    ('clips', '00000000-0000-0000-0000-0000003300a6/x.mp4')$q$) is not null, 'enviou para a pasta de outro';
  insert into storage.objects (bucket_id, name, metadata)
    values ('clips', r.caminho, jsonb_build_object('size', 6543210));
  assert public.confirmar_clip(r.id), 'não confirmou';
  assert public.confirmar_clip(r.id), 'repetir a confirmação falhou';
  select * into c from public.clips where id = r.id;
  assert c.estado = 'enviado' and c.tamanho_bytes = 6543210, 'tamanho real';
  assert (select usado_bytes from public.meu_espaco_clips()) = 6543210, 'usado depois de confirmar';
  -- Não se escreve na tabela diretamente.
  assert pg_temp.erro($q$update public.clips set tamanho_bytes = 1$q$) is not null, 'mudou o tamanho';
  assert pg_temp.erro($q$insert into public.clips (user_id, momento, tamanho_bytes, duracao_ms, gravado_em)
    values (auth.uid(), 'volta-recorde', 1, 1, now())$q$) is not null, 'inseriu sem quota';
  -- Valores fora do esperado.
  assert pg_temp.erro($q$select public.reservar_clip('volta-recorde', 10 * 1024 * 1024 + 1, 1000, now())$q$) = 'grande', 'grande';
  assert pg_temp.erro($q$select public.reservar_clip('outra', 1000, 1000, now())$q$) = 'dados', 'momento';
  assert pg_temp.erro($q$select public.reservar_clip('volta-recorde', 1000, 31000, now())$q$) = 'dados', 'duração';
  -- Favorito.
  assert public.marcar_clip_favorito(r.id, true), 'favorito';
  assert (select favorito from public.clips where id = r.id), 'favorito não ficou';
end $$;
commit;

-- Grátis cheio (contam os ficheiros, mesmo sem linha): recusa e não apaga nada.
begin;
insert into storage.objects (bucket_id, name, metadata)
select 'clips', '00000000-0000-0000-0000-0000003300a1/' || gen_random_uuid() || '.mp4',
  jsonb_build_object('size', 10 * 1024 * 1024)
from generate_series(1, 101);
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a1');
do $$ begin
  assert pg_temp.erro($q$select public.reservar_clip('volta-recorde', 1000, 15000, now())$q$) = 'cheio', 'grátis cheio aceitou';
  assert (select count(*) from public.clips) = 1, 'apagou clips sozinho';
end $$;
rollback;

-- Apagar a linha sem apagar o ficheiro não liberta espaço nem é aceite.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a1');
do $$
declare v uuid; antes bigint;
begin
  select id into v from public.clips limit 1;
  antes := (select usado_bytes from public.meu_espaco_clips());
  assert pg_temp.erro(format('select public.apagar_clip(%L)', v)) = 'ficheiro', 'apagou a linha com o ficheiro lá';
  assert (select usado_bytes from public.meu_espaco_clips()) = antes, 'espaço mudou';
end $$;
reset role;
-- Mesmo que a linha desapareça (ex.: pelo servidor), o ficheiro continua a contar.
delete from public.clips where user_id = '00000000-0000-0000-0000-0000003300a1';
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a1');
do $$ begin
  assert (select usado_bytes from public.meu_espaco_clips()) = 6543210, 'ficheiro sem linha deixou de contar';
end $$;
rollback;

-- Outro piloto: não vê, não confirma, não marca, não apaga os clips do grátis.
begin;
select set_config('t.v', (select id::text from public.clips
  where user_id = '00000000-0000-0000-0000-0000003300a1' limit 1), true);
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a6');
do $$
declare v uuid := current_setting('t.v')::uuid;
begin
  assert (select count(*) from public.clips) = 0, 'vê clips de outro';
  assert pg_temp.erro(format('select public.confirmar_clip(%L)', v)) = 'clip', 'confirmou clip de outro';
  assert public.marcar_clip_favorito(v, false) is null, 'marcou clip de outro';
  assert public.apagar_clip(v) is null, 'apagou clip de outro';
  assert (select count(*) from storage.objects where bucket_id = 'clips') = 0, 'vê ficheiros de outro';
end $$;
rollback;

-- Anónimo: nada.
begin;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.erro($q$select public.reservar_clip('volta-recorde', 1000, 15000, now())$q$) is not null, 'anónimo reservou';
  assert pg_temp.erro($q$select * from public.clips$q$) is not null, 'anónimo leu clips';
  assert pg_temp.erro($q$select * from public.meu_espaco_clips()$q$) is not null, 'anónimo leu espaço';
end $$;
rollback;

-- Pro: 40 GB.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a2');
do $$ begin
  assert (select plano = 'pro' and limite_bytes = 40 * 1024 ^ 3 from public.meu_espaco_clips()), 'espaço do Pro';
end $$;
rollback;

-- Equipa com 2 lugares: dono e membro M partilham 100 GB (cada um até 40 GB); F está fora
-- dos lugares (grátis). Com 5 lugares: 120 GB.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a4');
do $$ begin
  assert (select plano = 'equipa' and limite_bytes = 40 * 1024 ^ 3
          and equipa_limite_bytes = 100 * 1024 ^ 3 from public.meu_espaco_clips()), 'espaço do membro';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a5');
do $$ begin
  assert (select plano = 'gratis' from public.meu_espaco_clips()), 'fora dos lugares devia ser grátis';
end $$;
reset role;
update public.teams set lugares = 5 where id = '00000000-0000-0000-0000-00000330f001';
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a3');
do $$ begin
  assert (select equipa_limite_bytes = 120 * 1024 ^ 3 from public.meu_espaco_clips()), '5 lugares = 120 GB';
end $$;
rollback;

-- Equipa cheia: o membro M recusa por causa do total da equipa, mesmo abaixo dos 40 GB dele.
begin;
insert into storage.objects (bucket_id, name, metadata)
select 'clips', '00000000-0000-0000-0000-0000003300a3/' || gen_random_uuid() || '.mp4',
  jsonb_build_object('size', 10 * 1024 * 1024)
from generate_series(1, 10240);
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a4');
do $$ begin
  assert pg_temp.erro($q$select public.reservar_clip('volta-recorde', 1000, 15000, now())$q$) = 'cheio', 'equipa cheia aceitou';
end $$;
rollback;

-- Apagar o próprio: primeiro o ficheiro, depois a linha.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a1');
do $$
declare v uuid;
begin
  select id into v from public.clips limit 1;
  delete from storage.objects where bucket_id = 'clips';
  assert (select usado_bytes from public.meu_espaco_clips()) = 0, 'espaço depois de apagar o ficheiro';
  assert public.apagar_clip(v), 'não apagou o próprio';
  assert (select count(*) from public.clips) = 0, 'clip ficou';
end $$;
rollback;

-- Reservas a mais (sem enviar): no máximo 20 à espera.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a2');
do $$ begin
  for i in 1..20 loop
    perform public.reservar_clip('volta-recorde', 1000, 15000, now());
  end loop;
  assert pg_temp.erro($q$select public.reservar_clip('volta-recorde', 1000, 15000, now())$q$) = 'muitos', 'reservas sem fim';
end $$;
rollback;

-- Reservas velhas sem ficheiro são esquecidas; envio para uma reserva velha é recusado.
begin;
insert into public.clips (id, user_id, momento, tamanho_bytes, duracao_ms, gravado_em, created_at) values
  ('00000000-0000-0000-0000-0000033000c1', '00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now(), now() - interval '25 hours'),
  ('00000000-0000-0000-0000-0000033000c2', '00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now(), now() - interval '2 hours'),
  ('00000000-0000-0000-0000-0000033000c3', '00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now(), now() - interval '3 hours');
-- c3: enviado mas a confirmação perdeu-se.
insert into storage.objects (bucket_id, name, metadata, owner) values
  ('clips', '00000000-0000-0000-0000-0000003300a6/00000000-0000-0000-0000-0000033000c3.mp4',
   '{"size": 5000000}', '00000000-0000-0000-0000-0000003300a6');
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a6');
do $$ begin
  assert pg_temp.erro($q$insert into storage.objects (bucket_id, name) values
    ('clips', '00000000-0000-0000-0000-0000003300a6/00000000-0000-0000-0000-0000033000c1.mp4')$q$) is not null,
    'enviou para reserva velha';
  perform public.reservar_clip('volta-recorde', 1000, 15000, now());
  assert not exists (select 1 from public.clips where id = '00000000-0000-0000-0000-0000033000c1'), 'reserva velha ficou';
  -- Com 2 h ainda fica (nenhum envio pode ter ficado a meio para trás).
  assert exists (select 1 from public.clips where id = '00000000-0000-0000-0000-0000033000c2'), 'reserva de 2 h esquecida';
  assert (select estado = 'enviado' and tamanho_bytes = 5000000 from public.clips
          where id = '00000000-0000-0000-0000-0000033000c3'), 'reserva com ficheiro não ficou enviada';
end $$;
rollback;
