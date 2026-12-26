-- Clips (1.14): o piloto nunca envia diretamente para o bucket; a função `clips` (service
-- role) reserva com a quota do plano, confirma e esquece; só o próprio vê e apaga; nunca se
-- apaga nada sozinho; o espaço conta os ficheiros que existem.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.servidor() returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', '', true);
  execute 'set local role service_role';
end $$;
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return coalesce(nullif(sqlerrm, ''), sqlstate);
end $$;
-- Um ficheiro no bucket (como o Storage o regista depois de um envio).
create function pg_temp.ficheiro(caminho text, tamanho bigint, tipo text default 'video/mp4')
returns void language sql as $$
  insert into storage.objects (bucket_id, name, metadata, owner)
  values ('clips', caminho, jsonb_build_object('size', tamanho, 'mimetype', tipo),
          split_part(caminho, '/', 1)::uuid)
$$;
grant execute on function pg_temp.as_user(uuid), pg_temp.servidor(), pg_temp.erro(text),
  pg_temp.ficheiro(text, bigint, text) to public;
grant select, insert, update, delete on storage.objects to service_role;
grant select on public.clips to service_role;

-- g = grátis, p = Pro, d = dono Equipa A (2 lugares: d + m), m = membro com lugar em A e
-- em B, f = membro fora dos lugares, o = outro grátis, e = dono Equipa B.
begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000003300a1'), ('00000000-0000-0000-0000-0000003300a2'),
  ('00000000-0000-0000-0000-0000003300a3'), ('00000000-0000-0000-0000-0000003300a4'),
  ('00000000-0000-0000-0000-0000003300a5'), ('00000000-0000-0000-0000-0000003300a6'),
  ('00000000-0000-0000-0000-0000003300a7');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000003300a1', 'G', 'G', '1990-01-01', 'clip_g'),
  ('00000000-0000-0000-0000-0000003300a2', 'P', 'P', '1990-01-01', 'clip_p'),
  ('00000000-0000-0000-0000-0000003300a3', 'D', 'D', '1990-01-01', 'clip_d'),
  ('00000000-0000-0000-0000-0000003300a4', 'M', 'M', '1990-01-01', 'clip_m'),
  ('00000000-0000-0000-0000-0000003300a5', 'F', 'F', '1990-01-01', 'clip_f'),
  ('00000000-0000-0000-0000-0000003300a6', 'O', 'O', '1990-01-01', 'clip_o'),
  ('00000000-0000-0000-0000-0000003300a7', 'E', 'E', '1990-01-01', 'clip_e');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico like 'clip_%';
insert into public.subscriptions (user_id, fornecedor, estado, plano) values
  ('00000000-0000-0000-0000-0000003300a2', 'stripe', 'ativa', 'pro'),
  ('00000000-0000-0000-0000-0000003300a3', 'stripe', 'ativa', 'equipa'),
  ('00000000-0000-0000-0000-0000003300a7', 'stripe', 'ativa', 'equipa');
insert into public.teams (id, nome, owner_id, lugares) values
  ('00000000-0000-0000-0000-00000330f001', 'Clipeiros A', '00000000-0000-0000-0000-0000003300a3', 2),
  ('00000000-0000-0000-0000-00000330f002', 'Clipeiros B', '00000000-0000-0000-0000-0000003300a7', 3);
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-0000-0000-00000330f001', '00000000-0000-0000-0000-0000003300a3', 'dono', now() - interval '3 days'),
  ('00000000-0000-0000-0000-00000330f001', '00000000-0000-0000-0000-0000003300a4', 'membro', now() - interval '2 days'),
  ('00000000-0000-0000-0000-00000330f001', '00000000-0000-0000-0000-0000003300a5', 'membro', now() - interval '1 day'),
  ('00000000-0000-0000-0000-00000330f002', '00000000-0000-0000-0000-0000003300a7', 'dono', now() - interval '3 days'),
  ('00000000-0000-0000-0000-00000330f002', '00000000-0000-0000-0000-0000003300a4', 'membro', now() - interval '2 days');
commit;

do $$ begin
  assert (select file_size_limit from storage.buckets where id = 'clips') = 10 * 1024 * 1024,
    'bucket clips devia aceitar só até 10 MB';
end $$;

-- O piloto não envia nada diretamente (nem para um caminho reservado) nem chama as funções
-- do servidor.
begin;
select pg_temp.servidor();
select set_config('t.c', (select caminho from public.reservar_clip_servidor(
  '00000000-0000-0000-0000-0000003300a1', 'volta-recorde', 7000000, 18000, now())), true);
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a1');
do $$ begin
  assert pg_temp.erro(format($q$insert into storage.objects (bucket_id, name) values ('clips', %L)$q$,
    current_setting('t.c'))) is not null, 'piloto enviou diretamente para o bucket';
  assert pg_temp.erro($q$select public.reservar_clip_servidor(auth.uid(), 'volta-recorde', 1000, 15000, now())$q$) is not null,
    'piloto reservou sem passar pela função';
  assert pg_temp.erro($q$select public.confirmar_clip_servidor(auth.uid(), gen_random_uuid())$q$) is not null,
    'piloto confirmou sem passar pela função';
  assert pg_temp.erro($q$insert into public.clips (user_id, momento, tamanho_bytes, duracao_ms, gravado_em)
    values (auth.uid(), 'volta-recorde', 1, 1, now())$q$) is not null, 'inseriu na tabela';
  assert pg_temp.erro($q$update public.clips set estado = 'enviado'$q$) is not null, 'mudou o estado';
end $$;
rollback;

-- Grátis: reserva, ficheiro, confirma com o tamanho real.
begin;
select pg_temp.servidor();
do $$
declare r record; c public.clips;
begin
  select * into r from public.reservar_clip_servidor(
    '00000000-0000-0000-0000-0000003300a1', 'volta-recorde', 7000000, 18000, now());
  assert r.caminho = '00000000-0000-0000-0000-0000003300a1/' || r.id || '.mp4', 'caminho';
  assert public.clip_reservado_servidor('00000000-0000-0000-0000-0000003300a1', r.id) = r.caminho, 'link da reserva';
  assert public.clip_reservado_servidor('00000000-0000-0000-0000-0000003300a6', r.id) is null, 'link para outro';
  assert (select usado_bytes from public.clips_espaco_de('00000000-0000-0000-0000-0000003300a1')) = 10 * 1024 * 1024,
    'reserva conta 10 MB';
  assert public.confirmar_clip_servidor('00000000-0000-0000-0000-0000003300a1', r.id) = 'sem_ficheiro', 'confirmou sem ficheiro';
  assert public.confirmar_clip_servidor('00000000-0000-0000-0000-0000003300a6', r.id) = 'clip', 'confirmou clip de outro';
  perform pg_temp.ficheiro(r.caminho, 6543210);
  assert public.clip_reservado_servidor('00000000-0000-0000-0000-0000003300a1', r.id) is null, 'link com ficheiro já lá';
  assert public.confirmar_clip_servidor('00000000-0000-0000-0000-0000003300a1', r.id) = 'ok', 'não confirmou';
  assert public.confirmar_clip_servidor('00000000-0000-0000-0000-0000003300a1', r.id) = 'ok', 'repetir falhou';
  select * into c from public.clips where id = r.id;
  assert c.estado = 'enviado' and c.tamanho_bytes = 6543210, 'tamanho real';
  assert (select usado_bytes from public.clips_espaco_de('00000000-0000-0000-0000-0000003300a1')) = 6543210, 'usado';
  -- Valores fora do esperado.
  assert pg_temp.erro($q$select public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a1', 'volta-recorde', 10 * 1024 * 1024 + 1, 1000, now())$q$) = 'grande', 'grande';
  assert pg_temp.erro($q$select public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a1', 'outra', 1000, 1000, now())$q$) = 'dados', 'momento';
  assert pg_temp.erro($q$select public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a1', 'volta-recorde', 1000, 31000, now())$q$) = 'dados', 'duração';
  assert pg_temp.erro($q$select public.reservar_clip_servidor(gen_random_uuid(), 'volta-recorde', 1000, 1000, now())$q$) = 'dados', 'piloto inexistente';
end $$;
commit;

-- Só estes momentos se aceitam (os dois últimos desde 20261220063000).
begin;
select pg_temp.servidor();
do $$
declare
  m text;
  v uuid;
begin
  foreach m in array array['volta-recorde', 'melhor-curva', 'desafio-semanal', 'ultrapassagem', 'chegada'] loop
    select id into v from public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a6', m, 1000, 15000, now());
    assert (select momento from public.clips where id = v) = m, m;
  end loop;
  foreach m in array array['Chegada', 'ultrapassagem ', 'dobragem', '', null] loop
    assert pg_temp.erro(format('select public.reservar_clip_servidor(%L, %L, 1000, 15000, now())',
      '00000000-0000-0000-0000-0000003300a6', m)) = 'dados', 'aceitou ' || coalesce(m, 'nulo');
  end loop;
end $$;
rollback;
begin;
do $$ begin
  -- A tabela também os recusa, por si só.
  assert pg_temp.erro($q$insert into public.clips (user_id, momento, tamanho_bytes, duracao_ms, gravado_em)
    values ('00000000-0000-0000-0000-0000003300a6', 'dobragem', 1, 1, now())$q$) like '%clips_momento_check%', 'a tabela aceitou';
  -- E a reserva continua só do servidor, com o search_path fechado.
  assert (select p.prosecdef and p.proconfig = array['search_path=""'] from pg_proc p
          where p.oid = 'public.reservar_clip_servidor(uuid,text,bigint,int,timestamptz)'::regprocedure), 'segurança da função';
  assert has_function_privilege('service_role', 'public.reservar_clip_servidor(uuid,text,bigint,int,timestamptz)', 'execute')
     and not has_function_privilege('authenticated', 'public.reservar_clip_servidor(uuid,text,bigint,int,timestamptz)', 'execute')
     and not has_function_privilege('anon', 'public.reservar_clip_servidor(uuid,text,bigint,int,timestamptz)', 'execute'), 'permissões da função';
end $$;
rollback;

-- O piloto vê, marca e (depois de apagar o ficheiro) apaga o seu clip.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a1');
do $$
declare v uuid;
begin
  assert (select plano = 'gratis' and limite_bytes = 1024 ^ 3 and usado_bytes = 6543210
          from public.meu_espaco_clips()), 'espaço do grátis';
  select id into v from public.clips limit 1;
  assert public.marcar_clip_favorito(v, true), 'favorito';
  assert pg_temp.erro(format('select public.apagar_clip(%L)', v)) = 'ficheiro', 'apagou a linha com o ficheiro lá';
  delete from storage.objects where bucket_id = 'clips';
  -- Linha recente sem ficheiro: conta 10 MB (só deixa de contar ao fim de 3 h).
  assert (select usado_bytes from public.meu_espaco_clips()) = 10 * 1024 * 1024, 'espaço depois de apagar o ficheiro';
  assert public.apagar_clip(v), 'não apagou o próprio';
  -- Recente: fica escondida e a contar 10 MB (um link de envio ainda a podia usar).
  assert (select estado from public.clips where id = v) = 'apagado', 'clip não ficou apagado';
  assert (select usado_bytes from public.meu_espaco_clips()) = 10 * 1024 * 1024, 'apagado recente deixou de contar';
end $$;
rollback;

-- Ficheiro inválido (grande, outro tipo, sem tamanho): 'invalido'; depois de a função apagar
-- o ficheiro, a linha esquece-se.
begin;
select pg_temp.servidor();
do $$
declare r record;
begin
  for i in 1..3 loop
    select * into r from public.reservar_clip_servidor(
      '00000000-0000-0000-0000-0000003300a2', 'melhor-curva', 1000, 15000, now());
    if i = 1 then perform pg_temp.ficheiro(r.caminho, 20 * 1024 * 1024);
    elsif i = 2 then perform pg_temp.ficheiro(r.caminho, 5000, 'video/mp4; a=b');
    else insert into storage.objects (bucket_id, name, metadata) values ('clips', r.caminho, '{}');
    end if;
    assert public.confirmar_clip_servidor('00000000-0000-0000-0000-0000003300a2', r.id) = 'invalido', 'aceitou inválido ' || i;
    assert public.esquecer_clip_servidor('00000000-0000-0000-0000-0000003300a2', r.id) is null, 'esqueceu com o ficheiro lá';
    delete from storage.objects where name = r.caminho;
    assert public.esquecer_clip_servidor('00000000-0000-0000-0000-0000003300a2', r.id), 'não esqueceu';
    assert (select estado from public.clips where id = r.id) = 'apagado', 'esquecido recente saiu';
    assert public.confirmar_clip_servidor('00000000-0000-0000-0000-0000003300a2', r.id) = 'clip', 'confirmou apagado';
  end loop;
  -- Os três continuam a contar 10 MB cada durante 3 h (os links ainda os podiam usar).
  assert (select usado_bytes from public.clips_espaco_de('00000000-0000-0000-0000-0000003300a2')) = 30 * 1024 * 1024,
    'esquecidos deixaram de contar';
end $$;
rollback;

-- Grátis cheio (contam os ficheiros, mesmo sem linha): recusa e não apaga nada.
begin;
select pg_temp.servidor();
select pg_temp.ficheiro('00000000-0000-0000-0000-0000003300a1/' || gen_random_uuid() || '.mp4', 10 * 1024 * 1024)
from generate_series(1, 101);
do $$ begin
  assert pg_temp.erro($q$select public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a1', 'volta-recorde', 1000, 15000, now())$q$) = 'cheio',
    'grátis cheio aceitou';
  assert (select count(*) from storage.objects where bucket_id = 'clips'
          and name like '00000000-0000-0000-0000-0000003300a1/%') = 102, 'apagou ficheiros sozinho';
end $$;
rollback;

-- Outro piloto: não vê, não marca, não apaga os clips do grátis.
begin;
select set_config('t.v', (select id::text from public.clips
  where user_id = '00000000-0000-0000-0000-0000003300a1' limit 1), true);
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a6');
do $$
declare v uuid := current_setting('t.v')::uuid;
begin
  assert (select count(*) from public.clips) = 0, 'vê clips de outro';
  assert public.marcar_clip_favorito(v, false) is null, 'marcou clip de outro';
  assert public.apagar_clip(v) is null, 'apagou clip de outro';
  assert (select count(*) from storage.objects where bucket_id = 'clips') = 0, 'vê ficheiros de outro';
end $$;
rollback;

-- Anónimo: nada.
begin;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.erro($q$select * from public.clips$q$) is not null, 'anónimo leu clips';
  assert pg_temp.erro($q$select * from public.meu_espaco_clips()$q$) is not null, 'anónimo leu espaço';
end $$;
rollback;

-- Pro: 40 GB. Equipa A (2 lugares): d e m partilham 100 GB; f está fora (grátis). Com 5
-- lugares: 120 GB.
begin;
select pg_temp.servidor();
do $$ begin
  assert (select plano = 'pro' and limite_bytes = 40 * 1024 ^ 3
          from public.clips_espaco_de('00000000-0000-0000-0000-0000003300a2')), 'Pro';
  assert (select plano = 'equipa' and limite_bytes = 40 * 1024 ^ 3 and equipa_limite_bytes = 100 * 1024 ^ 3
          from public.clips_espaco_de('00000000-0000-0000-0000-0000003300a4')), 'membro';
  assert (select plano = 'gratis' from public.clips_espaco_de('00000000-0000-0000-0000-0000003300a5')), 'fora dos lugares';
end $$;
reset role;
update public.teams set lugares = 5 where id = '00000000-0000-0000-0000-00000330f001';
select pg_temp.servidor();
do $$ begin
  assert (select limite from public.clips_equipa_espaco('00000000-0000-0000-0000-00000330f001')) = 120 * 1024 ^ 3,
    '5 lugares = 120 GB';
end $$;
rollback;

-- M está em A e em B: com B cheia (pelo dono de B), M é recusado mesmo com A vazia.
begin;
select pg_temp.servidor();
select pg_temp.ficheiro('00000000-0000-0000-0000-0000003300a7/' || gen_random_uuid() || '.mp4', 10 * 1024 * 1024)
from generate_series(1, 10240);
do $$ begin
  assert pg_temp.erro($q$select public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a4', 'volta-recorde', 1000, 15000, now())$q$) = 'cheio',
    'equipa B cheia aceitou';
  -- D (só na equipa A) continua a poder.
  assert pg_temp.erro($q$select public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a3', 'volta-recorde', 1000, 15000, now())$q$) is null,
    'equipa A recusou sem estar cheia';
end $$;
rollback;

-- No máximo 20 reservas sem ficheiro.
begin;
select pg_temp.servidor();
do $$ begin
  for i in 1..20 loop
    perform public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a2', 'volta-recorde', 1000, 15000, now());
  end loop;
  assert pg_temp.erro($q$select public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a2', 'volta-recorde', 1000, 15000, now())$q$) = 'muitos',
    'reservas sem fim';
end $$;
rollback;

-- Reservas velhas sem ficheiro: não contam e são esquecidas; com ficheiro por confirmar
-- passam a enviadas; link só na primeira hora.
begin;
insert into public.clips (id, user_id, momento, tamanho_bytes, duracao_ms, gravado_em, created_at) values
  ('00000000-0000-0000-0000-0000033000c1', '00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now(), now() - interval '4 hours'),
  ('00000000-0000-0000-0000-0000033000c2', '00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now(), now() - interval '2 hours'),
  ('00000000-0000-0000-0000-0000033000c3', '00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now(), now() - interval '5 hours');
select pg_temp.servidor();
select pg_temp.ficheiro('00000000-0000-0000-0000-0000003300a6/00000000-0000-0000-0000-0000033000c3.mp4', 5000000);
reset role;
-- Chegou dentro do prazo (1 h depois da reserva).
update storage.objects set created_at = now() - interval '4 hours'
  where name = '00000000-0000-0000-0000-0000003300a6/00000000-0000-0000-0000-0000033000c3.mp4';
select pg_temp.servidor();
do $$ begin
  assert (select usado_bytes from public.clips_espaco_de('00000000-0000-0000-0000-0000003300a6'))
    = 10 * 1024 * 1024 + 5000000, 'contagem das reservas';
  assert public.clip_reservado_servidor('00000000-0000-0000-0000-0000003300a6', '00000000-0000-0000-0000-0000033000c2') is null,
    'link de reserva com 2 h';
  perform public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now());
  assert not exists (select 1 from public.clips where id = '00000000-0000-0000-0000-0000033000c1'), 'reserva velha ficou';
  assert exists (select 1 from public.clips where id = '00000000-0000-0000-0000-0000033000c2'), 'reserva de 2 h esquecida';
  assert (select estado = 'enviado' from public.clips where id = '00000000-0000-0000-0000-0000033000c3'),
    'reserva com ficheiro não ficou enviada';
end $$;
rollback;

-- Ataque do link reutilizado: reservar → ficheiro pequeno → confirmar → apagar ficheiro e
-- linha, em ciclo. As linhas recentes continuam a contar 10 MB: o Grátis enche por volta
-- dos 100 ciclos em vez de ficar com links ilimitados.
begin;
select pg_temp.servidor();
do $$
declare r record; n int := 0;
begin
  loop
    begin
      select * into r from public.reservar_clip_servidor(
        '00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now());
    exception when others then
      assert sqlerrm = 'cheio', 'erro inesperado: ' || sqlerrm;
      exit;
    end;
    n := n + 1;
    perform pg_temp.ficheiro(r.caminho, 1000);
    assert public.confirmar_clip_servidor('00000000-0000-0000-0000-0000003300a6', r.id) = 'ok', 'confirmar';
    delete from storage.objects where name = r.caminho;
    perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000003300a6', true);
    reset role;
    perform pg_temp.as_user('00000000-0000-0000-0000-0000003300a6');
    assert public.apagar_clip(r.id), 'apagar';
    perform pg_temp.servidor();
    exit when n > 200;
  end loop;
  assert n between 95 and 103, 'ciclos até encher: ' || n;
end $$;
rollback;

-- Ficheiro por confirmar com tipo errado não passa a enviado na reserva seguinte.
begin;
select pg_temp.servidor();
do $$
declare r record;
begin
  select * into r from public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now());
  perform pg_temp.ficheiro(r.caminho, 1000, 'video/MP4; x=y');
  perform public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now());
  assert (select estado from public.clips where id = r.id) = 'reservado', 'inválido ficou enviado';
end $$;
rollback;

-- Ficheiro inválido por confirmar (e linha apagada com ficheiro que chegou depois): aparecem
-- como "por resolver" e o piloto apaga-os pelo site; um válido numa linha apagada volta a
-- enviado.
begin;
select pg_temp.servidor();
select set_config('t.a', (select id::text from public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now())), true);
select set_config('t.b', (select id::text from public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now())), true);
select pg_temp.ficheiro('00000000-0000-0000-0000-0000003300a6/' || current_setting('t.a') || '.mp4', 1000, 'video/mp4; x=y');
reset role;
update public.clips set estado = 'apagado' where id = current_setting('t.b')::uuid;
select pg_temp.servidor();
select pg_temp.ficheiro('00000000-0000-0000-0000-0000003300a6/' || current_setting('t.b') || '.mp4', 2000);
select public.reservar_clip_servidor('00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now());
select pg_temp.as_user('00000000-0000-0000-0000-0000003300a6');
do $$
declare a uuid := current_setting('t.a')::uuid; b uuid := current_setting('t.b')::uuid;
begin
  assert (select estado from public.clips where id = b) = 'enviado', 'apagado com ficheiro válido não voltou';
  assert (select array_agg(id) from public.meus_ficheiros_por_resolver()) = array[a], 'por resolver';
  delete from storage.objects where name = '00000000-0000-0000-0000-0000003300a6/' || a || '.mp4';
  assert public.apagar_clip(a), 'não apagou o por resolver';
  assert (select count(*) from public.meus_ficheiros_por_resolver()) = 0, 'continua por resolver';
end $$;
rollback;

-- Ficheiro chegado depois do prazo dos links: inválido na confirmação.
begin;
insert into public.clips (id, user_id, momento, tamanho_bytes, duracao_ms, gravado_em, created_at) values
  ('00000000-0000-0000-0000-0000033000d1', '00000000-0000-0000-0000-0000003300a6', 'volta-recorde', 1000, 15000, now(), now() - interval '3 hours');
select pg_temp.servidor();
select pg_temp.ficheiro('00000000-0000-0000-0000-0000003300a6/00000000-0000-0000-0000-0000033000d1.mp4', 1000);
do $$ begin
  assert public.confirmar_clip_servidor('00000000-0000-0000-0000-0000003300a6', '00000000-0000-0000-0000-0000033000d1') = 'invalido',
    'aceitou ficheiro tardio';
  -- Tamanho que não é número: conta 10 MB, sem rebentar.
  perform pg_temp.ficheiro('00000000-0000-0000-0000-0000003300a6/' || gen_random_uuid() || '.mp4', 0);
  update storage.objects set metadata = '{"size": "abc"}' where name like '00000000-0000-0000-0000-0000003300a6/%' and metadata ->> 'size' = '0';
  assert (select usado_bytes from public.clips_espaco_de('00000000-0000-0000-0000-0000003300a6')) = 1000 + 10 * 1024 * 1024,
    'tamanho estranho';
end $$;
rollback;
