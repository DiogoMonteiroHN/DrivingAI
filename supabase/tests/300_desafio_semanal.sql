-- Desafio semanal (4.9): só quem entra aparece; país e licença só se o piloto os mostra;
-- voltas suspeitas, inválidas, sem ficheiro ou de outra pista/semana não contam; o Super
-- Admin (com 2FA) cria só semanas futuras; ninguém sem sessão chega a nada.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal1') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.sqlstate(text) to public;

begin;
-- a1..a4 pilotos; a5 super admin; a6 não entra no desafio.
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000300a1'), ('00000000-0000-0000-0000-0000000300a2'),
  ('00000000-0000-0000-0000-0000000300a3'), ('00000000-0000-0000-0000-0000000300a4'),
  ('00000000-0000-0000-0000-0000000300a5'), ('00000000-0000-0000-0000-0000000300a6');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000300a1', 'A', 'A', '1990-01-01', 'ds_a'),
  ('00000000-0000-0000-0000-0000000300a2', 'B', 'B', '1990-01-01', 'ds_b'),
  ('00000000-0000-0000-0000-0000000300a3', 'C', 'C', '1990-01-01', 'ds_c'),
  ('00000000-0000-0000-0000-0000000300a4', 'D', 'D', '1990-01-01', 'ds_d'),
  ('00000000-0000-0000-0000-0000000300a5', 'E', 'E', '1990-01-01', 'ds_e'),
  ('00000000-0000-0000-0000-0000000300a6', 'F', 'F', '1990-01-01', 'ds_f');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '1000-001', 'Lisboa', 'Lisboa', case when nome = 'B' then 'ES' else 'PT' end
from public.profiles where nome_publico like 'ds\_%';
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000300a5');
-- Licença pública só a de B.
insert into public.licenses (user_id, nivel) values
  ('00000000-0000-0000-0000-0000000300a1', 'iniciacao'), ('00000000-0000-0000-0000-0000000300a2', 'nacional');
insert into public.public_profile_settings (user_id, mostrar_licenca) values
  ('00000000-0000-0000-0000-0000000300a1', false), ('00000000-0000-0000-0000-0000000300a2', true);

-- O desafio desta semana (o servidor criou-o antes de começar) e o da semana passada.
insert into public.desafios_semanais (semana, jogo, pista, carro, condicao, tempo_minimo_ms, criado_por) values
  (date_trunc('week', now() at time zone 'UTC')::date, 'f1-25', 'pista:10', 'f1', 'chuva-fraca', 100000,
   '00000000-0000-0000-0000-0000000300a5'),
  (date_trunc('week', now() at time zone 'UTC')::date - 7, 'f1-25', 'pista:10', 'f1', 'chuva-fraca', 100000,
   '00000000-0000-0000-0000-0000000300a5'),
  (date_trunc('week', now() at time zone 'UTC')::date + 7, 'f1-25', 'pista:11', 'f1', 'seco', 70000,
   '00000000-0000-0000-0000-0000000300a5');
create temp table ids as
  select (select id from public.desafios_semanais where semana = date_trunc('week', now() at time zone 'UTC')::date) as atual,
         (select id from public.desafios_semanais where semana = date_trunc('week', now() at time zone 'UTC')::date - 7) as passado,
         (select id from public.desafios_semanais where semana = date_trunc('week', now() at time zone 'UTC')::date + 7) as futuro;
grant select on ids to public;

-- Sessões: s1 de A (conta), s2 de B (conta), s3 de C (seco: não conta), s4 de D (conta),
-- s5 de F (não entra), s6 de A na semana passada.
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at) values
  ('00000000-0000-0000-0000-0000000300e1', '00000000-0000-0000-0000-0000000300a1', 'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"chuva-fraca"}', now()),
  ('00000000-0000-0000-0000-0000000300e2', '00000000-0000-0000-0000-0000000300a2', 'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"chuva-fraca"}', now()),
  ('00000000-0000-0000-0000-0000000300e3', '00000000-0000-0000-0000-0000000300a3', 'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"seco"}', now()),
  ('00000000-0000-0000-0000-0000000300e4', '00000000-0000-0000-0000-0000000300a4', 'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"chuva-fraca"}', now()),
  ('00000000-0000-0000-0000-0000000300e5', '00000000-0000-0000-0000-0000000300a6', 'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"chuva-fraca"}', now()),
  ('00000000-0000-0000-0000-0000000300e6', '00000000-0000-0000-0000-0000000300a1', 'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"chuva-fraca"}', (date_trunc('week', now() at time zone 'UTC') - interval '7 days' + interval '1 hour') at time zone 'UTC');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, ficheiro_storage, criado_em)
select s, u, n, t, v, case when f then 'laps/' || u || '/' || s || '/' || n || '.zst' end, now() + q * interval '1 second'
from (values
  -- A: 120 000 primeiro, depois 110 000 (melhoria 10 000); uma inválida mais rápida.
  ('00000000-0000-0000-0000-0000000300e1'::uuid, '00000000-0000-0000-0000-0000000300a1'::uuid, 1, 120000, true, true, -30),
  ('00000000-0000-0000-0000-0000000300e1', '00000000-0000-0000-0000-0000000300a1', 2, 110000, true, true, -20),
  ('00000000-0000-0000-0000-0000000300e1', '00000000-0000-0000-0000-0000000300a1', 3, 105000, false, true, -10),
  -- B: 108 000 sem ficheiro (não conta), 112 000 e depois 115 000 (melhoria 0: a primeira já foi a melhor).
  ('00000000-0000-0000-0000-0000000300e2', '00000000-0000-0000-0000-0000000300a2', 1, 108000, true, false, -30),
  ('00000000-0000-0000-0000-0000000300e2', '00000000-0000-0000-0000-0000000300a2', 2, 112000, true, true, -20),
  ('00000000-0000-0000-0000-0000000300e2', '00000000-0000-0000-0000-0000000300a2', 3, 115000, true, true, -10),
  -- C: seco.
  ('00000000-0000-0000-0000-0000000300e3', '00000000-0000-0000-0000-0000000300a3', 1, 100500, true, true, -10),
  -- D: só uma volta suspeita (abaixo do mínimo).
  ('00000000-0000-0000-0000-0000000300e4', '00000000-0000-0000-0000-0000000300a4', 1, 50000, true, true, -10),
  -- F: não entrou.
  ('00000000-0000-0000-0000-0000000300e5', '00000000-0000-0000-0000-0000000300a6', 1, 101000, true, true, -10),
  -- A, semana passada (chegou há 7 dias).
  ('00000000-0000-0000-0000-0000000300e6', '00000000-0000-0000-0000-0000000300a1', 1, 115000, true, true, 0)
) as x (s, u, n, t, v, f, q);
-- 4.5: o ficheiro da telemetria de cada volta está no Storage (sem ele a volta é suspeita).
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', substr(l.ficheiro_storage, 6), '{"size": 100000}', now() - interval '30 days' from public.laps l
where l.ficheiro_storage is not null
on conflict (bucket_id, name) do nothing;
-- A volta da semana passada chegou nessa semana (o trigger não deixa mudar a hora de chegada).
alter table public.laps disable trigger laps_mudada;
update public.laps set criado_em = (select created_at + interval '1 minute' from public.sessions where id = '00000000-0000-0000-0000-0000000300e6')
 where session_id = '00000000-0000-0000-0000-0000000300e6';
alter table public.laps enable trigger laps_mudada;
-- Uma volta de A da sessão da semana passada que só chegou agora: conta para esta semana
-- só se a sessão tiver começado no máximo no dia antes desta semana; esta é de segunda passada: fora.
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, ficheiro_storage)
values ('00000000-0000-0000-0000-0000000300e6', '00000000-0000-0000-0000-0000000300a1', 2, 100100,
        true, 'laps/00000000-0000-0000-0000-0000000300a1/00000000-0000-0000-0000-0000000300e6/2.zst');
-- 4.5: o ficheiro da telemetria de cada volta está no Storage (sem ele a volta é suspeita).
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', substr(l.ficheiro_storage, 6), '{"size": 100000}', now() - interval '30 days' from public.laps l
where l.ficheiro_storage is not null
on conflict (bucket_id, name) do nothing;
-- O trigger guarda a hora de chegada e marca as mudanças.
do $$ begin
  assert (select mudada_em is null from public.laps where session_id = '00000000-0000-0000-0000-0000000300e6' and numero = 1), 'nova sem mudança';
end $$;

-- Sem sessão: nada.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.desafios_semanais$q$) = '42501', 'anon tabela';
  assert pg_temp.sqlstate($q$select public.desafio_semanal_atual()$q$) = '42501', 'anon atual';
  assert pg_temp.sqlstate($q$select * from public.classificacao_desafio_semanal(1)$q$) = '42501', 'anon classificação';
  assert pg_temp.sqlstate($q$select public.entrar_desafio_semanal(1, true)$q$) = '42501', 'anon entrar';
  assert pg_temp.sqlstate($q$select * from public.desafio_semanal_revisao(1)$q$) = '42501', 'anon revisão';
  assert pg_temp.sqlstate($q$select public.apagar_desafio_semanal(current_date)$q$) = '42501', 'anon apagar';
end $$;
reset role;

-- Piloto: vê os desafios começados, não o futuro; não lê as voltas internas nem escreve direto.
select pg_temp.as_user('00000000-0000-0000-0000-0000000300a1');
do $$ begin
  assert (select count(*) from public.desafios_semanais) = 2, 'só os começados';
  assert public.desafio_semanal_atual() = (select atual from ids), 'atual';
  assert pg_temp.sqlstate($q$select criado_por from public.desafios_semanais$q$) = '42501', 'criado_por fechado';
  assert pg_temp.sqlstate($q$select * from public.desafio_voltas(1)$q$) = '42501', 'função interna';
  assert pg_temp.sqlstate($q$insert into public.desafio_participantes (desafio_id, user_id) values (1, '00000000-0000-0000-0000-0000000300a1')$q$) = '42501', 'inserir direto';
  assert pg_temp.sqlstate($q$select public.definir_desafio_semanal(current_date + 14, 'f1-25', 'pista:1', 'f1', 'seco', 60000)$q$) = '42501', 'piloto não define';
  assert pg_temp.sqlstate($q$select public.apagar_desafio_semanal(current_date + 14)$q$) = '42501', 'piloto não apaga';
  assert pg_temp.sqlstate($q$select * from public.desafio_semanal_revisao(1)$q$) = '42501', 'piloto não revê';
  assert pg_temp.sqlstate($q$select * from public.desafio_semanal_contagens(1)$q$) = '42501', 'piloto não conta';
  -- Só o desafio a correr: nem o passado nem o futuro.
  assert public.entrar_desafio_semanal((select passado from ids), true) = false, 'passado';
  assert public.entrar_desafio_semanal((select futuro from ids), true) = false, 'futuro';
  assert public.entrar_desafio_semanal(null, true) = false, 'nulo';
  assert public.entrar_desafio_semanal((select atual from ids), false) = true, 'A entra sem país';
  -- Ainda ninguém mais entrou: só A.
  assert (select count(*) from public.classificacao_desafio_semanal((select atual from ids))) = 1, 'só A';
  -- O futuro não tem classificação.
  assert (select count(*) from public.classificacao_desafio_semanal((select futuro from ids))) = 0, 'futuro vazio';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000300a2');
select public.entrar_desafio_semanal((select atual from ids), true);
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000300a3');
select public.entrar_desafio_semanal((select atual from ids), true);
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000300a4');
select public.entrar_desafio_semanal((select atual from ids), true);
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000300a2');
create temp table c as select * from public.classificacao_desafio_semanal((select atual from ids));
grant select on c to public;
do $$ begin
  -- A 110 000 (1.º), B 112 000 (2.º); C (seco) e D (suspeita) e F (não entrou) fora.
  assert (select count(*) from c) = 2, 'dois na classificação';
  assert (select nome_publico from c where posicao = 1) = 'ds_a', 'A primeiro';
  assert (select melhor_ms from c where posicao = 1) = 110000, 'tempo de A (a inválida não conta)';
  assert (select melhoria_ms from c where posicao = 1) = 10000, 'melhoria de A';
  assert (select voltas from c where posicao = 1) = 2, 'voltas de A (a que chegou tarde de outra semana não conta)';
  assert (select melhor_ms from c where posicao = 2) = 112000, 'B sem a volta sem ficheiro';
  assert (select melhoria_ms from c where posicao = 2) = 0, 'B: a primeira volta foi a melhor';
  -- A não mostrou o país nem tem licença pública; B mostra os dois.
  assert (select pais is null and nivel is null from c where posicao = 1), 'A sem país nem nível';
  assert (select pais = 'ES' and nivel = 'nacional' from c where posicao = 2), 'B com país e nível';
  assert (select eu from c where posicao = 2) and not (select eu from c where posicao = 1), 'eu';
  assert (select bool_and(total = 2) from c), 'total';
  -- Filtros: por país só quem o mostra; por nível só licenças públicas.
  assert (select count(*) from public.classificacao_desafio_semanal((select atual from ids), 'PT')) = 0, 'PT: A não mostra';
  assert (select posicao from public.classificacao_desafio_semanal((select atual from ids), 'es')) = 1, 'ES: B primeiro';
  assert (select count(*) from public.classificacao_desafio_semanal((select atual from ids), null, 'iniciacao')) = 0, 'licença privada';
  assert (select count(*) from public.classificacao_desafio_semanal((select atual from ids), null, 'nacional')) = 1, 'nacional';
  -- Só vê a própria participação.
  assert (select count(*) from public.desafio_participantes) = 1, 'participação própria';
end $$;
reset role;

-- Semana passada: A tinha 115 000; mudar o tempo depois do fim tira a volta (o resultado fecha).
select pg_temp.as_user('00000000-0000-0000-0000-0000000300a1');
select public.entrar_desafio_semanal((select atual from ids), false);
reset role;
insert into public.desafio_participantes (desafio_id, user_id) values ((select passado from ids), '00000000-0000-0000-0000-0000000300a1');
select pg_temp.as_user('00000000-0000-0000-0000-0000000300a2');
do $$ begin
  assert (select melhor_ms from public.classificacao_desafio_semanal((select passado from ids))) = 115000, 'passada: 115 000';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000300a1');
update public.laps set tempo_ms = 90000 where session_id = '00000000-0000-0000-0000-0000000300e6' and numero = 1;
reset role;
do $$ begin
  assert (select mudada_em is not null and criado_em < now() - interval '1 day' from public.laps
          where session_id = '00000000-0000-0000-0000-0000000300e6' and numero = 1), 'mudada marcada, chegada mantida';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000300a2');
do $$ begin
  assert (select count(*) from public.classificacao_desafio_semanal((select passado from ids))) = 0, 'mudada depois do fim: fora';
end $$;
reset role;

-- A sai: deixa de aparecer.
select pg_temp.as_user('00000000-0000-0000-0000-0000000300a1');
delete from public.desafio_participantes where desafio_id = (select atual from ids);
do $$ begin
  assert (select count(*) from public.classificacao_desafio_semanal((select atual from ids))) = 1, 'A saiu';
end $$;
reset role;

-- Super admin sem 2FA: nada. Com 2FA: vê o futuro, a revisão e define só semanas futuras.
select pg_temp.as_user('00000000-0000-0000-0000-0000000300a5', 'aal1');
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.desafio_semanal_revisao(1)$q$) = '42501', 'sem 2FA';
  assert (select count(*) from public.desafios_semanais) = 2, 'sem 2FA não vê o futuro';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000300a5', 'aal2');
do $$
declare
  seg date := date_trunc('week', now() at time zone 'UTC')::date;
begin
  assert (select count(*) from public.desafios_semanais) = 3, 'admin vê o futuro';
  assert (select count(*) from public.desafio_semanal_revisao((select atual from ids))) = 1, 'uma suspeita';
  assert (select nome_publico from public.desafio_semanal_revisao((select atual from ids))) = 'ds_d', 'suspeita de D';
  assert (select participantes from public.desafio_semanal_contagens((select atual from ids))) = 3, 'participantes';
  assert (select voltas from public.desafio_semanal_contagens((select atual from ids))) = 2, 'voltas que contam (só as 2 de B)';
  assert pg_temp.sqlstate(format($q$select public.definir_desafio_semanal(%L, 'f1-25', 'pista:1', 'f1', 'seco', 60000)$q$, seg)) = '23514', 'semana a correr';
  assert pg_temp.sqlstate(format($q$select public.apagar_desafio_semanal(%L)$q$, seg)) = '23514', 'não apaga a correr';
  assert pg_temp.sqlstate(format($q$select public.definir_desafio_semanal(%L, 'f1-25', 'pista:1', 'f1', 'seco', 60000)$q$, seg + 15)) = '23514', 'não é segunda';
  assert public.definir_desafio_semanal(seg + 7, 'f1-25', 'pista:12', 'f1', 'seco', 80000) = (select futuro from ids), 'muda o futuro';
  assert (select pista from public.desafios_semanais where semana = seg + 7) = 'pista:12', 'mudado';
  assert public.definir_desafio_semanal(seg + 14, 'f1-25', 'pista:5', 'f1', 'chuva-forte', 70000) is not null, 'cria';
  assert public.apagar_desafio_semanal(seg + 14), 'apaga o futuro';
  assert pg_temp.sqlstate($q$update public.desafios_semanais set pista = 'x'$q$) = '42501', 'sem update direto';
end $$;
reset role;

-- Empate: C e D (sessão nova nesta semana, condição certa) fazem o mesmo tempo; ganha quem
-- enviou primeiro. Uma volta que chega no fim exato da semana já não conta.
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at) values
  ('00000000-0000-0000-0000-0000000300e7', '00000000-0000-0000-0000-0000000300a3', 'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"chuva-fraca"}', now()),
  ('00000000-0000-0000-0000-0000000300e8', '00000000-0000-0000-0000-0000000300a4', 'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"chuva-fraca"}', now() - interval '1 hour');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, ficheiro_storage, criado_em) values
  ('00000000-0000-0000-0000-0000000300e7', '00000000-0000-0000-0000-0000000300a3', 1, 111000, true,
   'laps/00000000-0000-0000-0000-0000000300a3/00000000-0000-0000-0000-0000000300e7/1.zst', now() - interval '5 seconds'),
  ('00000000-0000-0000-0000-0000000300e8', '00000000-0000-0000-0000-0000000300a4', 1, 111000, true,
   'laps/00000000-0000-0000-0000-0000000300a4/00000000-0000-0000-0000-0000000300e8/1.zst', now() - interval '1 second'),
  ('00000000-0000-0000-0000-0000000300e8', '00000000-0000-0000-0000-0000000300a4', 2, 100000, true,
   'laps/00000000-0000-0000-0000-0000000300a4/00000000-0000-0000-0000-0000000300e8/2.zst',
   public.desafio_fim(date_trunc('week', now() at time zone 'UTC')::date));
-- 4.5: o ficheiro da telemetria de cada volta está no Storage (sem ele a volta é suspeita).
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', substr(l.ficheiro_storage, 6), '{"size": 100000}', now() - interval '30 days' from public.laps l
where l.ficheiro_storage is not null
on conflict (bucket_id, name) do nothing;
select pg_temp.as_user('00000000-0000-0000-0000-0000000300a2');
do $$ begin
  -- A saiu: C (enviou primeiro) 1.º, D 2.º com o mesmo tempo, B 3.º.
  assert (select nome_publico from public.classificacao_desafio_semanal((select atual from ids)) where posicao = 1) = 'ds_c', 'empate: C';
  assert (select nome_publico from public.classificacao_desafio_semanal((select atual from ids)) where posicao = 2) = 'ds_d', 'empate: D';
  assert (select melhor_ms from public.classificacao_desafio_semanal((select atual from ids)) where posicao = 2) = 111000, 'fim exato não conta';
end $$;
reset role;

rollback;
