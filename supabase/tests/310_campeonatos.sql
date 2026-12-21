-- Campeonatos (4.8): só entra quem tem a morada num dos países (e o nível, se houver);
-- pontos por ronda; seleções = soma dos N melhores de cada país; desqualificação por
-- segurança (só o próprio vê); o Super Admin (2FA) só muda antes de começar.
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
-- A (PT), B (ES), C (PT, segurança 30), D (FR), E (PT, sem voltas), F (PT, 2.º português), S (super admin).
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000310a1'), ('00000000-0000-0000-0000-0000000310a2'),
  ('00000000-0000-0000-0000-0000000310a3'), ('00000000-0000-0000-0000-0000000310a4'),
  ('00000000-0000-0000-0000-0000000310a5'), ('00000000-0000-0000-0000-0000000310a6'),
  ('00000000-0000-0000-0000-0000000310a9');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000310a1', 'A', 'A', '1990-01-01', 'cp_a'),
  ('00000000-0000-0000-0000-0000000310a2', 'B', 'B', '1990-01-01', 'cp_b'),
  ('00000000-0000-0000-0000-0000000310a3', 'C', 'C', '1990-01-01', 'cp_c'),
  ('00000000-0000-0000-0000-0000000310a4', 'D', 'D', '1990-01-01', 'cp_d'),
  ('00000000-0000-0000-0000-0000000310a5', 'E', 'E', '1990-01-01', 'cp_e'),
  ('00000000-0000-0000-0000-0000000310a6', 'F', 'F', '1990-01-01', 'cp_f'),
  ('00000000-0000-0000-0000-0000000310a9', 'S', 'S', '1990-01-01', 'cp_s');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '1000-001', 'Lisboa', 'Lisboa',
       case nome when 'B' then 'ES' when 'D' then 'FR' else 'PT' end
from public.profiles where nome_publico like 'cp\_%';
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000310a9');
insert into public.licenses (user_id, nivel, seguranca) values
  ('00000000-0000-0000-0000-0000000310a1', 'nacional', 80),
  ('00000000-0000-0000-0000-0000000310a3', 'nacional', 30);

-- Campeonato Ibérico já a correr (ronda 1 começou; ronda 2 no futuro), outro acabado e
-- outro só para o nível Elite.
insert into public.campeonatos (nome, jogo, carro, paises, seguranca_minima, pontos, pilotos_por_pais, criado_por) values
  ('Ibérico', 'f1-25', 'f1', '{PT,ES}', 50, '{10,6,4}', 1, '00000000-0000-0000-0000-0000000310a9'),
  ('Acabado', 'f1-25', 'f1', '{PT}', null, default, 3, '00000000-0000-0000-0000-0000000310a9');
insert into public.campeonatos (nome, jogo, carro, paises, nivel, criado_por) values
  ('Elite', 'f1-25', 'f1', '{PT}', 'elite', '00000000-0000-0000-0000-0000000310a9');
create temp table ids as select
  (select id from public.campeonatos where nome = 'Ibérico') as ib,
  (select id from public.campeonatos where nome = 'Acabado') as ac,
  (select id from public.campeonatos where nome = 'Elite') as el;
grant select on ids to public;
insert into public.campeonato_rondas (campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms) values
  ((select ib from ids), 1, 'pista:10', 'seco', now() - interval '1 day', now() + interval '1 day', 60000),
  ((select ib from ids), 2, 'pista:11', 'seco', now() + interval '6 days', now() + interval '8 days', 60000),
  ((select ac from ids), 1, 'pista:10', 'seco', now() - interval '10 days', now() - interval '3 days', 60000),
  ((select el from ids), 1, 'pista:10', 'seco', now() + interval '1 day', now() + interval '2 days', 60000);

-- Sem sessão: nada.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.campeonatos$q$) = '42501', 'anon tabela';
  assert pg_temp.sqlstate($q$select public.entrar_campeonato(1)$q$) = '42501', 'anon entrar';
  assert pg_temp.sqlstate($q$select * from public.classificacao_campeonato(1)$q$) = '42501', 'anon classificação';
  assert pg_temp.sqlstate($q$select * from public.classificacao_campeonato_paises(1)$q$) = '42501', 'anon países';
  assert pg_temp.sqlstate($q$select * from public.campeonato_revisao(1)$q$) = '42501', 'anon revisão';
end $$;
reset role;

-- Entrar.
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a1');
do $$ begin
  assert (select count(*) from public.campeonatos) = 3, 'com sessão vê os campeonatos';
  assert pg_temp.sqlstate($q$select criado_por from public.campeonatos$q$) = '42501', 'criado_por fechado';
  assert pg_temp.sqlstate($q$select * from public.campeonato_voltas(1)$q$) = '42501', 'interna';
  assert pg_temp.sqlstate($q$select * from public.campeonato_resultados(1)$q$) = '42501', 'interna 2';
  assert pg_temp.sqlstate($q$insert into public.campeonato_participantes (campeonato_id, user_id, pais) values (1, '00000000-0000-0000-0000-0000000310a1', 'PT')$q$) = '42501', 'inserir direto';
  assert pg_temp.sqlstate($q$delete from public.campeonato_participantes$q$) = '42501', 'apagar direto';
  assert pg_temp.sqlstate($q$select * from public.campeonato_resultados_fechados$q$) = '42501', 'fechados';
  assert pg_temp.sqlstate($q$select public.fechar_rondas_campeonato()$q$) = '42501', 'fechar só o servidor';
  assert pg_temp.sqlstate($q$select public.criar_campeonato('X', 'f1-25', 'f1', '{PT}', null, null, null, null)$q$) = '42501', 'piloto não cria';
  assert pg_temp.sqlstate($q$select * from public.campeonato_contagens(1)$q$) = '42501', 'piloto não conta';
  assert public.entrar_campeonato((select ib from ids)) = 'ok', 'A entra';
  assert public.entrar_campeonato((select ib from ids)) = 'ok', 'A outra vez';
  assert public.entrar_campeonato((select ac from ids)) = 'fechado', 'acabado';
  assert public.entrar_campeonato((select el from ids)) = 'nivel', 'não é elite';
  assert public.entrar_campeonato(999999) = 'fechado', 'inexistente';
  assert (select pais from public.campeonato_participantes) = 'PT', 'país da morada';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a4');
do $$ begin
  assert public.entrar_campeonato((select ib from ids)) = 'pais', 'FR não entra no Ibérico';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a2');
select public.entrar_campeonato((select ib from ids));
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a3');
select public.entrar_campeonato((select ib from ids));
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a5');
select public.entrar_campeonato((select ib from ids));
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a6');
select public.entrar_campeonato((select ib from ids));
reset role;

-- Voltas da ronda 1: A 90 000; B 91 000 e uma suspeita de 20 000; C 89 000 (desqualificado);
-- F 95 000; D (não entrou) 85 000.
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at)
select ('00000000-0000-0000-0000-0000000310e' || n)::uuid, ('00000000-0000-0000-0000-0000000310a' || n)::uuid,
       'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '1 hour'
from unnest(array['1', '2', '3', '4', '6']) as n;
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, ficheiro_storage, criado_em)
select ('00000000-0000-0000-0000-0000000310e' || n)::uuid, ('00000000-0000-0000-0000-0000000310a' || n)::uuid, k, t, true,
       'laps/00000000-0000-0000-0000-0000000310a' || n || '/00000000-0000-0000-0000-0000000310e' || n || '/' || k || '.zst',
       now() - interval '30 minutes' + k * interval '1 second'
from (values ('1', 1, 90000), ('2', 1, 91000), ('2', 2, 20000), ('3', 1, 89000), ('6', 1, 95000), ('4', 1, 85000)) as x (n, k, t);
-- 4.5: o ficheiro da telemetria de cada volta está no Storage (sem ele a volta é suspeita).
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', substr(l.ficheiro_storage, 6), '{"size": 100000}', now() - interval '30 days' from public.laps l
where l.ficheiro_storage is not null
on conflict (bucket_id, name) do nothing;

select pg_temp.as_user('00000000-0000-0000-0000-0000000310a2');
create temp table c as select * from public.classificacao_campeonato((select ib from ids));
grant select on c to public;
do $$ begin
  -- A 10, B 6, F 4, E 0. C fora (só ele vê). D não entrou.
  assert (select count(*) from c) = 5, 'cinco na classificação';
  assert (select nome_publico from c where posicao = 1) = 'cp_a' and (select pontos from c where posicao = 1) = 10, 'A 10';
  assert (select nome_publico from c where posicao = 2) = 'cp_b' and (select pontos from c where posicao = 2) = 6, 'B 6 (suspeita fora)';
  assert (select nome_publico from c where posicao = 3) = 'cp_f' and (select pontos from c where posicao = 3) = 4, 'F 4';
  assert (select pontos from c where nome_publico = 'cp_e') = 0 and (select posicao from c where nome_publico = 'cp_e') > 3, 'E 0';
  assert (select pais from c where posicao = 2) = 'ES', 'país';
  assert (select eu from c where posicao = 2), 'eu';
  -- C está fora por segurança: aparece com 0 pontos (não pontua), sem os outros saberem porquê.
  assert (select pontos from c where nome_publico = 'cp_c') = 0, 'C sem pontos';
  assert (select bool_and(fora is null) from c), 'fora só para o próprio';
  assert (select bool_and(total = 5) from c), 'total';
  -- Seleções (1 piloto por país): PT 10 (A), ES 6 (B).
  assert (select pais from public.classificacao_campeonato_paises((select ib from ids)) where posicao = 1) = 'PT', 'PT 1.º';
  assert (select pontos from public.classificacao_campeonato_paises((select ib from ids)) where pais = 'PT') = 10, 'PT 10 (só o melhor)';
  assert (select pilotos from public.classificacao_campeonato_paises((select ib from ids)) where pais = 'PT') = 4, 'PT 4 pilotos (A, C, E, F)';
  assert (select pontos from public.classificacao_campeonato_paises((select ib from ids)) where pais = 'ES') = 6, 'ES 6';
  -- Ronda 1.
  assert (select melhor_ms from public.resultado_ronda_campeonato((select ib from ids), 1) where posicao = 1) = 90000, 'ronda 1';
  assert (select count(*) from public.resultado_ronda_campeonato((select ib from ids), 2)) = 0, 'ronda 2 ainda não';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000310a3');
do $$ begin
  assert (select fora from public.classificacao_campeonato((select ib from ids)) where eu) = 'seguranca', 'C vê que está fora';
end $$;
reset role;

-- Super Admin.
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a9', 'aal1');
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.campeonato_contagens(1)$q$) = '42501', 'sem 2FA';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a9', 'aal2');
do $$
declare
  novo bigint;
begin
  assert (select participantes from public.campeonato_contagens((select ib from ids))) = 5, 'participantes';
  assert (select desqualificados from public.campeonato_contagens((select ib from ids))) = 1, 'fora';
  assert (select suspeitas from public.campeonato_contagens((select ib from ids))) = 1, 'suspeitas';
  assert (select nome_publico from public.campeonato_revisao((select ib from ids))) = 'cp_b', 'revisão';
  assert pg_temp.sqlstate(format($q$select public.definir_ronda_campeonato(%s, 3, 'pista:5', 'seco', now() + interval '20 days', now() + interval '21 days', 60000)$q$, (select ib from ids))) = '23514', 'começado não muda';
  assert pg_temp.sqlstate(format($q$select public.apagar_campeonato(%s)$q$, (select ib from ids))) = '23514', 'começado não se apaga';
  assert pg_temp.sqlstate($q$select public.criar_campeonato('X', 'f1-25', 'f1', '{PT,XX}', null, null, null, null)$q$) = '23514', 'país inválido';
  novo := public.criar_campeonato('Lusófono', 'f1-25', 'f1', '{br,pt,PT}', null, 40, null, 2);
  assert (select paises from public.campeonatos where id = novo) = '{BR,PT}', 'países normalizados';
  assert pg_temp.sqlstate(format($q$select public.definir_ronda_campeonato(%s, 1, 'pista:5', 'seco', now() - interval '1 hour', now() + interval '1 day', 60000)$q$, novo)) = '23514', 'ronda no passado';
  assert public.definir_ronda_campeonato(novo, 1, 'pista:5', 'seco', now() + interval '1 day', now() + interval '2 days', 60000), 'ronda';
  assert public.definir_ronda_campeonato(novo, 1, 'pista:6', 'seco', now() + interval '1 day', now() + interval '2 days', 60000), 'muda a ronda';
  assert (select pista from public.campeonato_rondas where campeonato_id = novo) = 'pista:6', 'mudada';
  assert pg_temp.sqlstate(format($q$select public.definir_ronda_campeonato(%s, 2, 'pista:5', 'seco', now() + interval '1 day', now() + interval '40 days', 60000)$q$, novo)) = '23514', 'janela longa demais';
  assert public.apagar_ronda_campeonato(novo, 1), 'apaga ronda';
  assert public.apagar_campeonato(novo), 'apaga';
  assert pg_temp.sqlstate($q$update public.campeonatos set nome = 'x'$q$) = '42501', 'sem update direto';
end $$;
reset role;

-- Seleções com 2 por país: PT = A 10 + F 4 = 14.
update public.campeonatos set pilotos_por_pais = 2 where id = (select ib from ids);
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a2');
do $$ begin
  assert (select pontos from public.classificacao_campeonato_paises((select ib from ids)) where pais = 'PT') = 14, 'PT 14';
end $$;
reset role;

-- A muda a morada para ES: não pontua nas rondas abertas e não reentra como ES.
update public.addresses set pais = 'ES' where user_id = '00000000-0000-0000-0000-0000000310a1';
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a1');
do $$ begin
  assert (select fora from public.classificacao_campeonato((select ib from ids)) where eu) = 'morada', 'A fora pela morada';
  assert (select pontos from public.classificacao_campeonato((select ib from ids)) where eu) = 0, 'A sem pontos';
  assert public.sair_campeonato((select ib from ids)), 'sai';
  assert public.entrar_campeonato((select ib from ids)) = 'pais', 'não volta como ES';
end $$;
reset role;
update public.addresses set pais = 'PT' where user_id = '00000000-0000-0000-0000-0000000310a1';
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a1');
do $$ begin
  assert public.entrar_campeonato((select ib from ids)) = 'ok', 'volta';
  assert (select pais from public.campeonato_participantes where campeonato_id = (select ib from ids)) = 'PT', 'mesmo país';
  assert (select pontos from public.classificacao_campeonato((select ib from ids)) where eu) = 10, 'A volta a pontuar';
end $$;
reset role;

-- A ronda 1 acaba e fecha: depois disso, nem a segurança nem as voltas apagadas a mudam.
update public.campeonato_rondas set fim = now() where campeonato_id = (select ib from ids) and numero = 1;
do $$ begin
  assert public.fechar_rondas_campeonato() >= 1, 'fechou';
  assert public.fechar_rondas_campeonato() = 0, 'só uma vez';
end $$;
update public.licenses set seguranca = 10 where user_id = '00000000-0000-0000-0000-0000000310a1';
update public.licenses set seguranca = 90 where user_id = '00000000-0000-0000-0000-0000000310a3';
delete from public.laps where session_id = '00000000-0000-0000-0000-0000000310e2';
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a2');
do $$ begin
  assert (select nome_publico from public.resultado_ronda_campeonato((select ib from ids), 1) where posicao = 1) = 'cp_a', 'fechada: A continua 1.º';
  assert (select melhor_ms from public.resultado_ronda_campeonato((select ib from ids), 1) where posicao = 2) = 91000, 'fechada: B mantém o tempo apagado';
  assert not exists (select 1 from public.resultado_ronda_campeonato((select ib from ids), 1) where nome_publico = 'cp_c'), 'C não entra depois';
end $$;
reset role;

-- Sair tira de todas as classificações, as fechadas incluídas.
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a1');
do $$ begin
  assert public.sair_campeonato((select ib from ids)), 'A sai';
  assert public.sair_campeonato((select ib from ids)) = false, 'já saiu';
  assert (select nome_publico from public.classificacao_campeonato((select ib from ids)) where posicao = 1) = 'cp_b', 'A saiu: B lidera';
  assert not exists (select 1 from public.resultado_ronda_campeonato((select ib from ids), 1) where nome_publico = 'cp_a'), 'A fora da ronda fechada';
  -- A seleção não muda: PT continua com os 14 da ronda fechada (A 10 + F 4).
  assert (select pontos from public.classificacao_campeonato_paises((select ib from ids)) where pais = 'PT') = 14, 'PT fechado';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a9', 'aal2');
do $$ begin
  assert (select count(*) from public.campeonato_rondas_por_fechar()) = 0, 'nada por fechar';
  assert public.fechar_rondas_campeonato_admin() = 0, 'admin fecha à mão';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a2');
do $$ begin
  assert pg_temp.sqlstate($q$select public.fechar_rondas_campeonato_admin()$q$) = '42501', 'piloto não fecha';
end $$;
reset role;

-- Rondas sobrepostas não entram.
select pg_temp.as_user('00000000-0000-0000-0000-0000000310a9', 'aal2');
do $$
declare
  novo bigint := public.criar_campeonato('Teste', 'f1-25', 'f1', '{PT}', null, null, null, null);
begin
  perform public.definir_ronda_campeonato(novo, 1, 'pista:5', 'seco', now() + interval '1 day', now() + interval '3 days', 60000);
  assert pg_temp.sqlstate(format($q$select public.definir_ronda_campeonato(%s, 2, 'pista:5', 'seco', now() + interval '2 days', now() + interval '4 days', 60000)$q$, novo)) = '23514', 'sobreposta';
  assert public.definir_ronda_campeonato(novo, 2, 'pista:5', 'seco', now() + interval '3 days', now() + interval '4 days', 60000), 'seguida';
end $$;
reset role;

rollback;
