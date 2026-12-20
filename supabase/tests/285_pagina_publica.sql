-- Página pública e classificações: privado por defeito, só o que o piloto liga, nunca o id.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.sqlstate(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000285a1'), ('00000000-0000-0000-0000-0000000285a2'),
  ('00000000-0000-0000-0000-0000000285a3');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000285a1', 'Ana', 'A', '1990-01-01', 'pub_ana'),
  ('00000000-0000-0000-0000-0000000285a2', 'Bruno', 'B', '1990-01-01', 'pub_bruno'),
  ('00000000-0000-0000-0000-0000000285a3', 'Carla', 'C', '1990-01-01', 'pub_carla');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
  select '00000000-0000-0000-0000-0000000285a1', 'Rua', '1', '1000-001', 'Lisboa', 'Lisboa', code
  from public.countries where estado = 'aberto' order by code limit 1;
insert into public.licenses (user_id, nivel, pontos) values
  ('00000000-0000-0000-0000-0000000285a1', 'nacional', 90),
  ('00000000-0000-0000-0000-0000000285a2', 'kart', 5);
-- Ana mostra tudo menos a última volta, só em Spa; Bruno mostra a melhor volta (sem datas
-- nem licença); Carla não ligou nada.
insert into public.public_profile_settings (user_id, mostrar_melhor_volta, mostrar_ultima_volta,
  mostrar_licenca, mostrar_datas, mostrar_pais, pistas_visiveis) values
  ('00000000-0000-0000-0000-0000000285a1', true, false, true, true, true, '{Spa}'),
  ('00000000-0000-0000-0000-0000000285a2', true, false, false, false, false, '{}'),
  ('00000000-0000-0000-0000-0000000285a3', false, false, false, false, false, '{}');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
  ('00000000-0000-0000-0000-00000285b001', '00000000-0000-0000-0000-0000000285a1', 'f1-25', 2025, 'Spa', 'Ferrari', 'treino', '{"inicio":"seco-quente"}'),
  ('00000000-0000-0000-0000-00000285b002', '00000000-0000-0000-0000-0000000285a1', 'f1-25', 2025, 'Monza', 'Ferrari', 'treino', '{"inicio":"seco"}'),
  ('00000000-0000-0000-0000-00000285b003', '00000000-0000-0000-0000-0000000285a2', 'f1-25', 2025, 'Spa', 'McLaren', 'treino', '{"inicio":"seco"}'),
  ('00000000-0000-0000-0000-00000285b004', '00000000-0000-0000-0000-0000000285a3', 'f1-25', 2025, 'Spa', 'Mercedes', 'treino', '{"inicio":"seco"}');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-00000285b001', '00000000-0000-0000-0000-0000000285a1', 1, 105000, true),
  ('00000000-0000-0000-0000-00000285b001', '00000000-0000-0000-0000-0000000285a1', 2, 104000, true),
  ('00000000-0000-0000-0000-00000285b001', '00000000-0000-0000-0000-0000000285a1', 3, 99000, false),
  ('00000000-0000-0000-0000-00000285b002', '00000000-0000-0000-0000-0000000285a1', 1, 81000, true),
  ('00000000-0000-0000-0000-00000285b003', '00000000-0000-0000-0000-0000000285a2', 1, 103500, true),
  ('00000000-0000-0000-0000-00000285b003', '00000000-0000-0000-0000-0000000285a2', 2, null, true),
  ('00000000-0000-0000-0000-00000285b004', '00000000-0000-0000-0000-0000000285a3', 1, 100000, true);

select pg_temp.as_user(null);
do $$ begin
  -- Página da Ana: país, licença, melhor volta e datas.
  assert (select licenca and melhor_volta and not ultima_volta and datas and pais is not null
          from public.piloto_publico('PUB_ANA')), 'página da Ana';
  -- Carla não ligou nada: sem página (nem diz que o nome existe).
  assert (select count(*) from public.piloto_publico('pub_carla')) = 0, 'Carla privada';
  assert (select count(*) from public.piloto_publico('nao_existe')) = 0, 'inexistente';
  -- Bruno: sem país.
  assert (select pais is null and not licenca from public.piloto_publico('pub_bruno')), 'Bruno sem país nem licença';
  -- Voltas da Ana: só Spa (Monza não está nas visíveis), melhor válida 104000, sem última.
  assert (select count(*) from public.voltas_piloto('pub_ana')) = 1, 'só Spa';
  assert (select melhor_ms = 104000 and melhor_em is not null and ultima_ms is null and condicao = 'seco'
          from public.voltas_piloto('pub_ana')), 'melhor válida da Ana';
  -- Bruno sem datas; a volta sem tempo não conta.
  assert (select melhor_ms = 103500 and melhor_em is null from public.voltas_piloto('pub_bruno')), 'Bruno';
  assert (select count(*) from public.voltas_piloto('pub_carla')) = 0, 'Carla sem voltas';
  -- Classificação de Spa: Bruno 1.º, Ana 2.º; Carla não aparece. Nível só da Ana.
  assert (select count(*) from public.classificacao('f1-25', 'Spa')) = 2, 'dois na classificação';
  assert (select nome_publico from public.classificacao('f1-25', 'Spa') where posicao = 1) = 'pub_bruno', 'Bruno 1.º';
  assert (select nivel = 'nacional' and em is not null from public.classificacao('f1-25', 'Spa') where nome_publico = 'pub_ana'), 'nível e data da Ana';
  assert (select nivel is null and em is null from public.classificacao('f1-25', 'Spa') where nome_publico = 'pub_bruno'), 'Bruno sem nível nem data';
  assert (select count(*) from public.classificacao('f1-25', 'Spa', 'chuva-forte')) = 0, 'filtro de condição';
  -- Monza: a Ana escondeu-a.
  assert (select count(*) from public.classificacao('f1-25', 'Monza')) = 0, 'Monza escondida';
  assert (select array_agg(pista order by pista) from public.pistas_classificacao('f1-25')) = '{Spa}', 'pistas';
  -- Nada de ids nem tabelas por trás.
  assert pg_temp.sqlstate($q$select * from public.piloto_por_nome('pub_ana')$q$) = '42501', 'função interna';
  assert pg_temp.sqlstate($q$select public.minhas_pistas()$q$) = '42501', 'anon minhas pistas';
  assert pg_temp.sqlstate($q$select * from public.public_profile_settings$q$) = '42501', 'definições';
end $$;
reset role;

-- O próprio vê as suas pistas; o limite das pistas visíveis.
select pg_temp.as_user('00000000-0000-0000-0000-0000000285a1');
do $$ begin
  assert (select count(*) from public.minhas_pistas()) = 2, 'minhas pistas';
  assert pg_temp.sqlstate($q$update public.public_profile_settings set pistas_visiveis = (select array_agg(i::text) from generate_series(1, 301) i)$q$) = '23514', 'limite de pistas';
end $$;
reset role;
rollback;
