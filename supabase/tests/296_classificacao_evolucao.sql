-- 4.5: filtro por nível nas classificações (só quem mostra a licença) e evolução do mês (só
-- a quem mostra a melhor volta e as datas).
\set ON_ERROR_STOP on

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000296a1'), ('00000000-0000-0000-0000-0000000296a2'),
  ('00000000-0000-0000-0000-0000000296a3');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000296a1', 'Ana', 'A', '1990-01-01', 'ev_ana'),
  ('00000000-0000-0000-0000-0000000296a2', 'Bruno', 'B', '1990-01-01', 'ev_bruno'),
  ('00000000-0000-0000-0000-0000000296a3', 'Carla', 'C', '1990-01-01', 'ev_carla');
insert into public.licenses (user_id, nivel, pontos) values
  ('00000000-0000-0000-0000-0000000296a1', 'nacional', 90),
  ('00000000-0000-0000-0000-0000000296a2', 'nacional', 80),
  ('00000000-0000-0000-0000-0000000296a3', 'kart', 5);
-- Ana mostra tudo; Bruno mostra a melhor volta mas não a licença nem as datas; Carla mostra
-- a melhor volta e a licença, sem datas.
insert into public.public_profile_settings (user_id, mostrar_melhor_volta, mostrar_ultima_volta,
  mostrar_licenca, mostrar_datas, mostrar_pais, pistas_visiveis, todas_pistas) values
  ('00000000-0000-0000-0000-0000000296a1', true, false, true, true, false, '{}', true),
  ('00000000-0000-0000-0000-0000000296a2', true, false, false, false, false, '{}', true),
  ('00000000-0000-0000-0000-0000000296a3', true, false, true, false, false, '{}', true);
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at) values
  ('00000000-0000-0000-0000-00000296b001', '00000000-0000-0000-0000-0000000296a1', 'f1-25', 2025, 'pista:20', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '60 days'),
  ('00000000-0000-0000-0000-00000296b002', '00000000-0000-0000-0000-0000000296a1', 'f1-25', 2025, 'pista:20', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '3 days'),
  ('00000000-0000-0000-0000-00000296b003', '00000000-0000-0000-0000-0000000296a1', 'f1-25', 2025, 'pista:21', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '3 days'),
  ('00000000-0000-0000-0000-00000296b004', '00000000-0000-0000-0000-0000000296a2', 'f1-25', 2025, 'pista:20', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '60 days'),
  ('00000000-0000-0000-0000-00000296b005', '00000000-0000-0000-0000-0000000296a2', 'f1-25', 2025, 'pista:20', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '2 days'),
  ('00000000-0000-0000-0000-00000296b006', '00000000-0000-0000-0000-0000000296a3', 'f1-25', 2025, 'pista:20', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '2 days');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-00000296b001', '00000000-0000-0000-0000-0000000296a1', 1, 92000, true),
  ('00000000-0000-0000-0000-00000296b002', '00000000-0000-0000-0000-0000000296a1', 1, 91500, true),
  ('00000000-0000-0000-0000-00000296b002', '00000000-0000-0000-0000-0000000296a1', 2, 90000, false),
  ('00000000-0000-0000-0000-00000296b003', '00000000-0000-0000-0000-0000000296a1', 1, 80000, true),
  ('00000000-0000-0000-0000-00000296b004', '00000000-0000-0000-0000-0000000296a2', 1, 91000, true),
  ('00000000-0000-0000-0000-00000296b005', '00000000-0000-0000-0000-0000000296a2', 1, 90500, true),
  ('00000000-0000-0000-0000-00000296b006', '00000000-0000-0000-0000-0000000296a3', 1, 95000, true);
-- 4.5: as voltas enviadas pela app levam o ficheiro da telemetria.
update public.laps set ficheiro_storage = 'laps/' || user_id || '/' || session_id || '/' || numero || '.zst'
where ficheiro_storage is null;
-- 4.5: o ficheiro da telemetria de cada volta está no Storage (sem ele a volta é suspeita).
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', substr(l.ficheiro_storage, 6), '{"size": 100000}', now() - interval '30 days' from public.laps l
where l.ficheiro_storage is not null
on conflict (bucket_id, name) do nothing;

set local role anon;
do $$ begin
  -- Sem filtro: Bruno, Ana, Carla.
  assert (select string_agg(nome_publico, ',' order by posicao) from public.classificacao('f1-25', 'pista:20')) = 'ev_bruno,ev_ana,ev_carla', 'todos';
  -- Nacional: só a Ana (o Bruno é nacional mas não mostra a licença), e fica em 1.º.
  assert (select string_agg(nome_publico || ':' || posicao, ',') from public.classificacao('f1-25', 'pista:20', null, 50, 'nacional')) = 'ev_ana:1', 'nacional';
  assert (select string_agg(nome_publico, ',') from public.classificacao('f1-25', 'pista:20', null, 50, 'kart')) = 'ev_carla', 'kart';
  assert (select count(*) from public.classificacao('f1-25', 'pista:20', null, 50, 'elite')) = 0, 'elite vazio';
  assert (select count(*) from public.classificacao('f1-25', 'pista:20', null, 50, 'inventado')) = 0, 'nível inventado';
  -- Evolução: Ana em pista:20 (92 000 antes, 91 500 no mês; a inválida não conta); pista:21
  -- só tem voltas no mês, não entra.
  assert (select count(*) from public.evolucao_piloto('EV_ANA')) = 1, 'uma pista';
  assert (select antes_ms = 92000 and mes_ms = 91500 and pista = 'pista:20' from public.evolucao_piloto('ev_ana')), 'Ana';
  -- Bruno não mostra datas; Carla também não: nada.
  assert (select count(*) from public.evolucao_piloto('ev_bruno')) = 0, 'Bruno sem datas';
  assert (select count(*) from public.evolucao_piloto('ev_carla')) = 0, 'Carla sem datas';
  assert (select count(*) from public.evolucao_piloto('nao_existe')) = 0, 'inexistente';
end $$;
reset role;

-- Só pistas visíveis e públicas: a Ana passa a mostrar só pista:21 (sem evolução), e uma
-- pista em texto livre nunca entra.
update public.public_profile_settings set todas_pistas = false, pistas_visiveis = '{pista:21}'
where user_id = '00000000-0000-0000-0000-0000000296a1';
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at) values
  ('00000000-0000-0000-0000-00000296b007', '00000000-0000-0000-0000-0000000296a2', 'f1-25', 2025, 'Spa livre', 'f1', 'treino', '{}', now() - interval '60 days'),
  ('00000000-0000-0000-0000-00000296b008', '00000000-0000-0000-0000-0000000296a2', 'f1-25', 2025, 'Spa livre', 'f1', 'treino', '{}', now() - interval '1 day');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-00000296b007', '00000000-0000-0000-0000-0000000296a2', 1, 99000, true),
  ('00000000-0000-0000-0000-00000296b008', '00000000-0000-0000-0000-0000000296a2', 1, 98000, true);
-- 4.5: as voltas enviadas pela app levam o ficheiro da telemetria.
update public.laps set ficheiro_storage = 'laps/' || user_id || '/' || session_id || '/' || numero || '.zst'
where ficheiro_storage is null;
-- 4.5: o ficheiro da telemetria de cada volta está no Storage (sem ele a volta é suspeita).
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', substr(l.ficheiro_storage, 6), '{"size": 100000}', now() - interval '30 days' from public.laps l
where l.ficheiro_storage is not null
on conflict (bucket_id, name) do nothing;
update public.public_profile_settings set mostrar_datas = true where user_id = '00000000-0000-0000-0000-0000000296a2';
set local role anon;
do $$ begin
  assert (select count(*) from public.evolucao_piloto('ev_ana')) = 0, 'pista:20 deixou de estar visível';
  assert (select string_agg(pista, ',') from public.evolucao_piloto('ev_bruno')) = 'pista:20', 'pista em texto livre não entra';
end $$;
reset role;
update public.public_profile_settings set todas_pistas = true where user_id = '00000000-0000-0000-0000-0000000296a1';

-- Sem mostrar a melhor volta, nada (mesmo com datas).
update public.public_profile_settings set mostrar_melhor_volta = false where user_id = '00000000-0000-0000-0000-0000000296a1';
set local role anon;
do $$ begin
  assert (select count(*) from public.evolucao_piloto('ev_ana')) = 0, 'sem melhor volta';
end $$;
reset role;
rollback;
