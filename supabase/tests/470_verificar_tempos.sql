-- 4.5 Verificar os tempos: motivos de suspeita de cada volta (setores, velocidade média,
-- ficheiro da telemetria), voltas suspeitas fora das classificações públicas, do desafio e
-- dos campeonatos, e o Super Admin (com 2FA) vê-as com os motivos. Funções internas e a
-- tabela dos comprimentos fechadas a todos.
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
-- a1 (A) e a2 (B) mostram a melhor volta em todas as pistas; a9 é Super Admin.
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000470a1'), ('00000000-0000-0000-0000-0000000470a2'),
  ('00000000-0000-0000-0000-0000000470a9');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000470a1', 'A', 'A', '1990-01-01', 'vt_a'),
  ('00000000-0000-0000-0000-0000000470a2', 'B', 'B', '1990-01-01', 'vt_b'),
  ('00000000-0000-0000-0000-0000000470a9', 'S', 'S', '1990-01-01', 'vt_s');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000470a9');
insert into public.public_profile_settings (user_id, mostrar_melhor_volta, todas_pistas) values
  ('00000000-0000-0000-0000-0000000470a1', true, true), ('00000000-0000-0000-0000-0000000470a2', true, true);

-- Mónaco (pista:5, mínimo 3 300 m → 39 600 ms) e uma pista sem comprimento (pista:99).
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
  ('00000000-0000-0000-0000-00000470b001', '00000000-0000-0000-0000-0000000470a1', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}'),
  ('00000000-0000-0000-0000-00000470b002', '00000000-0000-0000-0000-0000000470a2', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}'),
  ('00000000-0000-0000-0000-00000470b003', '00000000-0000-0000-0000-0000000470a1', 'f1-25', 2026, 'pista:99', 'f1', 'treino', '{"inicio":"seco"}');

-- Voltas de A no Mónaco: numero = caso.
--  1 boa (75 000, setores somam, ficheiro de 50 000 bytes)
--  2 setores a 10 ms do tempo: passa
--  3 setores a 11 ms: 'setores'
--  4 39 000 ms: 'velocidade' (e ficheiro bom)
--  5 sem caminho do ficheiro: 'sem_ficheiro'
--  6 caminho mas sem objeto no Storage: 'sem_ficheiro'
--  7 tamanho ilegível: 'ficheiro_tamanho'
--  8 pequeno demais (749 < 75 000 / 100 = 750): 'ficheiro_tamanho'
--  9 750 bytes: passa
-- 10 maior que 8 MB: 'ficheiro_tamanho'
-- 11 63 bytes numa volta curta (60 000 / 100 = 600, e nunca menos de 64): 'ficheiro_tamanho'
-- 12 só dois setores (a app não os envia todos): sem verificação de setores
insert into public.laps (session_id, user_id, numero, tempo_ms, s1_ms, s2_ms, s3_ms, valida, ficheiro_storage)
select '00000000-0000-0000-0000-00000470b001', '00000000-0000-0000-0000-0000000470a1', n, t, a, b, c, true,
       case when f then 'laps/00000000-0000-0000-0000-0000000470a1/00000000-0000-0000-0000-00000470b001/' || n || '.zst' end
from (values
  (1, 75000, 25000, 25000, 25000, true),
  (2, 75010, 25000, 25000, 25000, true),
  (3, 75011, 25000, 25000, 25000, true),
  (4, 39000, null, null, null, true),
  (5, 76000, null, null, null, false),
  (6, 76000, null, null, null, true),
  (7, 76000, null, null, null, true),
  (8, 75000, null, null, null, true),
  (9, 75000, null, null, null, true),
  (10, 76000, null, null, null, true),
  (11, 60000, null, null, null, true),
  (12, 76000, 1000, 1000, null, true)
) as x (n, t, a, b, c, f);
insert into storage.objects (bucket_id, name, metadata)
select 'laps', '00000000-0000-0000-0000-0000000470a1/00000000-0000-0000-0000-00000470b001/' || n || '.zst', m::jsonb
from (values (1, '{"size": 50000}'), (2, '{"size": 50000}'), (3, '{"size": 50000}'), (4, '{"size": 50000}'),
             (7, '{"size": "abc"}'), (8, '{"size": 749}'), (9, '{"size": "750"}'), (10, '{"size": 8388609}'),
             (11, '{"size": 63}'), (12, '{"size": 50000}')) as x (n, m);
-- B: a mais rápida é impossível (30 s no Mónaco); a outra é boa.
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, ficheiro_storage)
select '00000000-0000-0000-0000-00000470b002', '00000000-0000-0000-0000-0000000470a2', n, t, true,
       'laps/00000000-0000-0000-0000-0000000470a2/00000000-0000-0000-0000-00000470b002/' || n || '.zst'
from (values (1, 30000), (2, 74000)) as x (n, t);
-- Pista sem comprimento: 20 s não é suspeito pela velocidade (só o ficheiro conta).
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, ficheiro_storage) values
  ('00000000-0000-0000-0000-00000470b003', '00000000-0000-0000-0000-0000000470a1', 1, 20000, true,
   'laps/00000000-0000-0000-0000-0000000470a1/00000000-0000-0000-0000-00000470b003/1.zst');
insert into storage.objects (bucket_id, name, metadata)
select 'laps', substr(l.ficheiro_storage, 6), '{"size": 50000}' from public.laps l
where l.user_id in ('00000000-0000-0000-0000-0000000470a2', '00000000-0000-0000-0000-0000000470a1')
  and l.session_id <> '00000000-0000-0000-0000-00000470b001'
on conflict (bucket_id, name) do nothing;

create temp table motivos as
select l.session_id, l.numero, public.motivos_volta_suspeita(l.id) as m, public.volta_plausivel(l.id) as ok
from public.laps l where l.user_id in ('00000000-0000-0000-0000-0000000470a1', '00000000-0000-0000-0000-0000000470a2');
grant select on motivos to public;

do $$
declare
  a constant uuid := '00000000-0000-0000-0000-00000470b001';
begin
  assert (select m from motivos where session_id = a and numero = 1) = '{}'::text[], 'boa';
  assert (select ok from motivos where session_id = a and numero = 1), 'boa plausível';
  assert (select m from motivos where session_id = a and numero = 2) = '{}'::text[], 'setores a 10 ms';
  assert (select m from motivos where session_id = a and numero = 3) = '{setores}', 'setores a 11 ms';
  assert (select m from motivos where session_id = a and numero = 4) = '{velocidade}', 'velocidade';
  assert (select m from motivos where session_id = a and numero = 5) = '{sem_ficheiro}', 'sem caminho';
  assert (select m from motivos where session_id = a and numero = 6) = '{sem_ficheiro}', 'sem objeto';
  assert (select m from motivos where session_id = a and numero = 7) = '{ficheiro_tamanho}', 'tamanho ilegível';
  assert (select m from motivos where session_id = a and numero = 8) = '{ficheiro_tamanho}', 'pequeno';
  assert (select m from motivos where session_id = a and numero = 9) = '{}'::text[], '750 bytes chega';
  assert (select m from motivos where session_id = a and numero = 10) = '{ficheiro_tamanho}', 'grande';
  assert (select m from motivos where session_id = a and numero = 11) = '{ficheiro_tamanho}', 'mínimo de 64 bytes';
  assert (select m from motivos where session_id = a and numero = 12) = '{}'::text[], 'setores incompletos não contam';
  assert not (select ok from motivos where session_id = a and numero = 3), 'suspeita não é plausível';
  assert (select m from motivos where session_id = '00000000-0000-0000-0000-00000470b002' and numero = 1) = '{velocidade}', 'B 30 s';
  assert (select m from motivos where session_id = '00000000-0000-0000-0000-00000470b003') = '{}'::text[], 'pista sem comprimento';
  -- Vários motivos de uma vez.
  update public.laps set s1_ms = 1, s2_ms = 1, s3_ms = 1 where session_id = a and numero = 4;
  assert (select public.motivos_volta_suspeita(l.id) from public.laps l where l.session_id = a and l.numero = 4)
         = '{setores,velocidade}', 'dois motivos';
  update public.laps set s1_ms = null, s2_ms = null, s3_ms = null where session_id = a and numero = 4;
  -- Uma volta que não existe nunca é plausível.
  assert not public.volta_plausivel(gen_random_uuid()), 'volta inexistente';
  -- Apagar o ficheiro do Storage conta logo.
  delete from storage.objects where name = '00000000-0000-0000-0000-0000000470a1/00000000-0000-0000-0000-00000470b001/9.zst';
  assert (select public.motivos_volta_suspeita(l.id) from public.laps l where l.session_id = a and l.numero = 9) = '{sem_ficheiro}', 'ficheiro apagado';
end $$;

-- Ninguém de fora chama as funções internas nem lê os comprimentos.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate($q$select public.motivos_volta_suspeita(gen_random_uuid())$q$) = '42501', 'anon motivos';
  assert pg_temp.sqlstate($q$select public.volta_plausivel(gen_random_uuid())$q$) = '42501', 'anon plausível';
  assert pg_temp.sqlstate($q$select * from public.pistas_comprimento$q$) = '42501', 'anon comprimentos';
  assert pg_temp.sqlstate($q$select * from public.voltas_suspeitas_publicas(30)$q$) = '42501', 'anon lista';
  -- Classificação pública: B (30 s, suspeita) fica com a boa (74 000) e passa à frente de A (75 000).
  assert (select string_agg(nome_publico || '=' || tempo_ms, ',' order by posicao) from public.classificacao('f1-25', 'pista:5'))
         = 'vt_b=74000,vt_a=75000', 'classificação sem as suspeitas';
  assert (select pilotos from public.pistas_classificacao('f1-25') where pista = 'pista:5') = 2, 'pistas';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000470a1');
do $$ begin
  assert pg_temp.sqlstate($q$select public.motivos_volta_suspeita(gen_random_uuid())$q$) = '42501', 'piloto motivos';
  assert pg_temp.sqlstate($q$select public.volta_plausivel(gen_random_uuid())$q$) = '42501', 'piloto plausível';
  assert pg_temp.sqlstate($q$select * from public.pistas_comprimento$q$) = '42501', 'piloto comprimentos';
  assert pg_temp.sqlstate($q$select * from public.voltas_suspeitas_publicas(30)$q$) = '42501', 'piloto lista';
  -- As voltas suspeitas continuam a ser do piloto (nada é apagado nem escondido dele).
  assert (select count(*) from public.laps where session_id = '00000000-0000-0000-0000-00000470b001') = 12, 'o piloto vê as suas';
end $$;
reset role;

-- Pista sem nenhuma volta plausível: fora da lista de pistas.
savepoint nenhuma;
update public.laps set ficheiro_storage = null where session_id = '00000000-0000-0000-0000-00000470b002';
update public.laps set tempo_ms = 1000 where session_id = '00000000-0000-0000-0000-00000470b001';
select pg_temp.as_user(null);
do $$ begin
  assert (select count(*) from public.classificacao('f1-25', 'pista:5')) = 0, 'nenhuma plausível';
  assert not exists (select 1 from public.pistas_classificacao('f1-25') where pista = 'pista:5'), 'pista sai da lista';
end $$;
reset role;
rollback to savepoint nenhuma;

-- B sem ficheiros (as duas voltas) para a lista do Super Admin.
savepoint sem_ficheiros;
update public.laps set ficheiro_storage = null where session_id = '00000000-0000-0000-0000-00000470b002';

-- Super Admin: só com 2FA; vê as suspeitas recentes das classificações com os motivos.
select pg_temp.as_user('00000000-0000-0000-0000-0000000470a9', 'aal1');
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.voltas_suspeitas_publicas(30)$q$) = '42501', 'sem 2FA';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000470a9', 'aal2');
do $$ begin
  assert (select count(*) from public.voltas_suspeitas_publicas(30) where nome_publico = 'vt_b') = 2, 'B: duas sem ficheiro';
  assert (select string_agg(array_to_string(motivos, '+'), ',' order by tempo_ms) from public.voltas_suspeitas_publicas(30) where nome_publico = 'vt_b') = 'velocidade+sem_ficheiro,sem_ficheiro', 'motivos de B';
  assert exists (select 1 from public.voltas_suspeitas_publicas(30) where nome_publico = 'vt_a' and motivos = '{setores}'), 'setores de A';
  assert (select count(*) from public.voltas_suspeitas_publicas(null)) between 1 and 200, 'dias por defeito';
  assert (select count(*) from public.voltas_suspeitas_publicas(-5)) >= 1, 'dias fora dos limites';
end $$;
reset role;
rollback to savepoint sem_ficheiros;

-- Desafio semanal (Mónaco, mínimo 60 s): A e B entram. A tem a volta 3 (setores) mais
-- rápida que a boa; B tem a de 30 s. Contam só as plausíveis acima do mínimo.
update public.sessions set condicoes = '{"inicio":"seco"}' where user_id in ('00000000-0000-0000-0000-0000000470a1', '00000000-0000-0000-0000-0000000470a2');
update public.laps set tempo_ms = 74500 where session_id = '00000000-0000-0000-0000-00000470b001' and numero = 3;
update public.laps set s1_ms = 24000, s2_ms = 24000, s3_ms = 24000 where session_id = '00000000-0000-0000-0000-00000470b001' and numero = 3;
insert into public.desafios_semanais (semana, jogo, pista, carro, condicao, tempo_minimo_ms, criado_por) values
  (date_trunc('week', now() at time zone 'UTC')::date, 'f1-25', 'pista:5', 'f1', 'seco', 60000, '00000000-0000-0000-0000-0000000470a9');
insert into public.desafio_participantes (desafio_id, user_id)
select d.id, u from public.desafios_semanais d,
  unnest(array['00000000-0000-0000-0000-0000000470a1', '00000000-0000-0000-0000-0000000470a2']::uuid[]) u
where d.semana = date_trunc('week', now() at time zone 'UTC')::date;
create temp table ids as select id as d from public.desafios_semanais
where semana = date_trunc('week', now() at time zone 'UTC')::date;
grant select on ids to public;

select pg_temp.as_user('00000000-0000-0000-0000-0000000470a1');
do $$ begin
  assert (select string_agg(nome_publico || '=' || melhor_ms, ',' order by posicao)
          from public.classificacao_desafio_semanal((select d from ids))) = 'vt_b=74000,vt_a=75000', 'desafio sem suspeitas';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000470a9', 'aal2');
do $$ begin
  assert exists (select 1 from public.desafio_semanal_revisao((select d from ids))
                 where nome_publico = 'vt_b' and tempo_ms = 30000 and motivos = '{velocidade,abaixo_minimo}' and participante),
         'revisão: velocidade e abaixo do mínimo';
  assert exists (select 1 from public.desafio_semanal_revisao((select d from ids))
                 where nome_publico = 'vt_a' and tempo_ms = 74500 and motivos = '{setores}'), 'revisão: setores';
  assert (select suspeitas from public.desafio_semanal_contagens((select d from ids)))
         = (select count(*) from public.desafio_semanal_revisao((select d from ids))), 'contagem = revisão';
end $$;
reset role;

-- Campeonato com uma ronda a correr no Mónaco: a revisão traz os motivos.
insert into public.campeonatos (nome, jogo, carro, paises, criado_por) values
  ('Verificar tempos', 'f1-25', 'f1', '{PT}', '00000000-0000-0000-0000-0000000470a9');
insert into public.campeonato_rondas (campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms)
select id, 1, 'pista:5', 'seco', now() - interval '1 day', now() + interval '1 day', 60000
from public.campeonatos where nome = 'Verificar tempos';
select pg_temp.as_user('00000000-0000-0000-0000-0000000470a9', 'aal2');
do $$ begin
  assert exists (select 1 from public.campeonato_revisao((select id from public.campeonatos where nome = 'Verificar tempos'))
                 where nome_publico = 'vt_b' and motivos = '{velocidade,abaixo_minimo}'), 'campeonato: motivos';
  assert not exists (select 1 from public.campeonato_revisao((select id from public.campeonatos where nome = 'Verificar tempos'))
                     where nome_publico = 'vt_b' and tempo_ms = 74000), 'campeonato: a boa não é suspeita';
  assert (select suspeitas from public.campeonato_contagens((select id from public.campeonatos where nome = 'Verificar tempos')))
         = (select count(*) from public.campeonato_revisao((select id from public.campeonatos where nome = 'Verificar tempos'))), 'contagem';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000470a1');
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.campeonato_revisao(1)$q$) = '42501', 'piloto revisão';
  assert pg_temp.sqlstate($q$select * from public.desafio_semanal_revisao(1)$q$) = '42501', 'piloto revisão desafio';
end $$;
reset role;

-- Campeonato: uma volta acima do mínimo mas suspeita (B, 74 000 sem ficheiro) não conta no
-- resultado ao vivo; a de 30 s também não.
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select u, 'Rua', '1', '1000-001', 'Lisboa', 'Lisboa', 'PT'
from unnest(array['00000000-0000-0000-0000-0000000470a1', '00000000-0000-0000-0000-0000000470a2']::uuid[]) u;
insert into public.campeonato_participantes (campeonato_id, user_id, pais)
select c.id, u, 'PT' from public.campeonatos c,
  unnest(array['00000000-0000-0000-0000-0000000470a1', '00000000-0000-0000-0000-0000000470a2']::uuid[]) u
where c.nome = 'Verificar tempos';
do $$
declare
  c bigint := (select id from public.campeonatos where nome = 'Verificar tempos');
begin
  assert (select string_agg(user_id::text || '=' || melhor_ms, ',' order by melhor_ms) from public.campeonato_resultados_vivos(c))
         = '00000000-0000-0000-0000-0000000470a2=74000,00000000-0000-0000-0000-0000000470a1=75000', 'ao vivo com as duas boas';
  delete from storage.objects where name = '00000000-0000-0000-0000-0000000470a2/00000000-0000-0000-0000-00000470b002/2.zst';
  assert (select string_agg(user_id::text || '=' || melhor_ms, ',') from public.campeonato_resultados_vivos(c))
         = '00000000-0000-0000-0000-0000000470a1=75000', 'B sem ficheiro sai';
  -- O ficheiro chega depois do fim da ronda: continua a não contar.
  insert into storage.objects (bucket_id, name, metadata, created_at) values
    ('laps', '00000000-0000-0000-0000-0000000470a2/00000000-0000-0000-0000-00000470b002/2.zst', '{"size": 50000}', now() + interval '2 days');
  assert (select string_agg(user_id::text || '=' || melhor_ms, ',') from public.campeonato_resultados_vivos(c))
         = '00000000-0000-0000-0000-0000000470a1=75000', 'ficheiro depois do fim';
  update storage.objects set created_at = now() where name = '00000000-0000-0000-0000-0000000470a2/00000000-0000-0000-0000-00000470b002/2.zst';
  assert (select count(*) from public.campeonato_resultados_vivos(c)) = 2, 'ficheiro a tempo volta a contar';
end $$;

-- Página pública do piloto e comparação anónima: a de 30 s de B não aparece.
update public.public_profile_settings set mostrar_datas = true where user_id = '00000000-0000-0000-0000-0000000470a2';
select pg_temp.as_user(null);
do $$ begin
  assert (select melhor_ms from public.voltas_piloto('vt_b') where pista = 'pista:5') = 74000, 'página do piloto';
end $$;
reset role;
refresh materialized view public.melhores_voltas_pista;
do $$ begin
  assert (select melhor_ms from public.melhores_voltas_pista
          where user_id = '00000000-0000-0000-0000-0000000470a2' and pista = 'pista:5') = 74000, 'comparação anónima';
end $$;

-- Metadata hostil do Storage: nunca rebenta, é sempre 'ficheiro_tamanho'.
do $$ begin
  assert public.motivos_volta(75000, null, null, null, null, true, '99999999999999999999') = '{ficheiro_tamanho}', '20 dígitos';
  assert public.motivos_volta(75000, null, null, null, null, true, '-5') = '{ficheiro_tamanho}', 'negativo';
  assert public.motivos_volta(75000, null, null, null, null, true, '5000.5') = '{ficheiro_tamanho}', 'decimal';
  assert public.motivos_volta(75000, null, null, null, null, true, '{"a": 1}') = '{ficheiro_tamanho}', 'objeto';
  assert public.motivos_volta(75000, null, null, null, null, true, null) = '{ficheiro_tamanho}', 'sem tamanho';
  assert public.motivos_volta(75000, null, null, null, null, null, '5000') = '{sem_ficheiro}', 'ficheiro null';
  assert public.motivos_volta(null, null, null, null, 5000, true, '5000') = '{}'::text[], 'sem tempo';
  assert public.motivos_volta(3600000, 2000000000, 2000000000, 2000000000, 5000, true, '999999999999999') = '{setores,ficheiro_tamanho}', 'sem overflow';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000470a1');
do $$ begin
  assert pg_temp.sqlstate($q$select public.motivos_volta(1, null, null, null, null, true, '1')$q$) = '42501', 'piloto motivos_volta';
  assert pg_temp.sqlstate($q$select * from public.melhores_voltas_pista$q$) = '42501', 'piloto vista';
end $$;
reset role;

rollback;
select 'Verificar os tempos: todos os testes passaram';
