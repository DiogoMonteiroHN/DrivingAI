-- Biblioteca (2.8): filtro "do meu nível" (só autores que mostram a licença) e o setup da
-- biblioteca recomendado para uma sessão do piloto (setup_recomendado).
\set ON_ERROR_STOP on

create function pg_temp.codigo(q text) returns text language plpgsql as $$
begin
  execute q;
  return 'ok';
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.codigo(text) to public;

-- Ana (nacional, mostra), Bruno (nacional, esconde), Carla (elite, mostra), Vera (nacional,
-- quem pede a recomendação) e Zé (sem licença).
begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000046a1'), ('00000000-0000-0000-0000-0000000046a2'),
  ('00000000-0000-0000-0000-0000000046a3'), ('00000000-0000-0000-0000-0000000046a4'),
  ('00000000-0000-0000-0000-0000000046a5');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000046a1', 'Ana', 'A', '1990-01-01', 'ana_46'),
  ('00000000-0000-0000-0000-0000000046a2', 'Bruno', 'B', '1990-01-01', 'bruno_46'),
  ('00000000-0000-0000-0000-0000000046a3', 'Carla', 'C', '1990-01-01', 'carla_46'),
  ('00000000-0000-0000-0000-0000000046a4', 'Vera', 'V', '1990-01-01', 'vera_46'),
  ('00000000-0000-0000-0000-0000000046a5', 'Zé', 'Z', '1990-01-01', 'ze_46');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico like '%\_46';
insert into public.licenses (user_id, nivel) values
  ('00000000-0000-0000-0000-0000000046a1', 'nacional'), ('00000000-0000-0000-0000-0000000046a2', 'nacional'),
  ('00000000-0000-0000-0000-0000000046a3', 'elite'), ('00000000-0000-0000-0000-0000000046a4', 'nacional');
insert into public.public_profile_settings (user_id, mostrar_licenca) values
  ('00000000-0000-0000-0000-0000000046a1', true), ('00000000-0000-0000-0000-0000000046a2', false),
  ('00000000-0000-0000-0000-0000000046a3', true), ('00000000-0000-0000-0000-0000000046a4', true);
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
  -- Ana: 38 °C, seco, corrida.
  ('00000000-0000-0000-0000-0000000046e1', '00000000-0000-0000-0000-0000000046a1', 'f1-25', 2026, 'pista:9', 'f1', 'corrida',
   '{"inicio": "seco", "temperatura_pista": 38}'),
  -- Bruno: sem temperatura (indica 41 ao partilhar).
  ('00000000-0000-0000-0000-0000000046e2', '00000000-0000-0000-0000-0000000046a2', 'f1-25', 2026, 'pista:9', 'f1', 'corrida',
   '{"inicio": "seco"}'),
  -- Carla: 20 °C; também uma sessão de chuva e uma de qualificação.
  ('00000000-0000-0000-0000-0000000046e3', '00000000-0000-0000-0000-0000000046a3', 'f1-25', 2026, 'pista:9', 'f1', 'corrida',
   '{"inicio": "seco", "temperatura_pista": 20}'),
  -- Vera: a sessão para a qual pede a recomendação (40 °C, seco, corrida), e outra sem condição.
  ('00000000-0000-0000-0000-0000000046e4', '00000000-0000-0000-0000-0000000046a4', 'f1-25', 2026, 'pista:9', 'f1', 'corrida',
   '{"inicio": "seco", "temperatura_pista": 40}'),
  ('00000000-0000-0000-0000-0000000046e5', '00000000-0000-0000-0000-0000000046a4', 'f1-25', 2026, 'pista:9', 'f1', 'corrida',
   '{}'),
  -- Zé: sessão na mesma pista (sem licença).
  ('00000000-0000-0000-0000-0000000046e6', '00000000-0000-0000-0000-0000000046a5', 'f1-25', 2026, 'pista:9', 'f1', 'treino',
   '{"inicio": "seco", "temperatura_pista": 40}');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida)
select s.id, s.user_id, n, 90000 + n + (case s.user_id when '00000000-0000-0000-0000-0000000046a1' then 500
  when '00000000-0000-0000-0000-0000000046a2' then 300 when '00000000-0000-0000-0000-0000000046a3' then 100 else 0 end), true
  from public.sessions s, generate_series(1, 4) n
 where s.id::text like '00000000-0000-0000-0000-0000000046e%';
-- Setups (como cada autor: user_id explícito; os gatilhos dão o tempo, a temperatura e as regras).
insert into public.public_setups (user_id, jogo, carro, pista, condicao, temperatura_pista, tipo, valores, lap_id)
select l.user_id, 'f1-25', 'f1', 'pista:9', x.condicao, x.temp, x.tipo, '{"asa_frente": 30}', l.id
  from (values
    ('00000000-0000-0000-0000-0000000046e1'::uuid, 1, 'seco', null::smallint, 'corrida'),
    ('00000000-0000-0000-0000-0000000046e2'::uuid, 1, 'seco', 41::smallint, 'corrida'),
    ('00000000-0000-0000-0000-0000000046e3'::uuid, 1, 'seco', null::smallint, 'corrida'),
    ('00000000-0000-0000-0000-0000000046e3'::uuid, 2, 'chuva-fraca', null::smallint, 'corrida'),
    ('00000000-0000-0000-0000-0000000046e3'::uuid, 3, 'seco', null::smallint, 'qualificacao'),
    ('00000000-0000-0000-0000-0000000046e3'::uuid, 4, 'seco', null::smallint, 'corrida'),
    ('00000000-0000-0000-0000-0000000046e4'::uuid, 1, 'seco', null::smallint, 'corrida')
  ) as x(sessao, numero, condicao, temp, tipo)
  join public.laps l on l.session_id = x.sessao and l.numero = x.numero;
-- O 4.º da Carla deixa de caber nas regras de agora (parâmetro que as regras não conhecem).
alter table public.public_setups disable trigger public_setups_regras;
update public.public_setups set valores = '{"parametro_inventado": 1}'
 where lap_id = (select id from public.laps where session_id = '00000000-0000-0000-0000-0000000046e3' and numero = 4);
alter table public.public_setups enable trigger public_setups_regras;
-- A Carla tem a melhor avaliação (escrita aqui à mão: só interessa a ordem).
update public.public_setups set avaliacoes = 3, avaliacao_media = 4.5
 where lap_id = (select id from public.laps where session_id = '00000000-0000-0000-0000-0000000046e3' and numero = 1);
commit;

-- Filtro "do meu nível": só quem mostra a licença com esse nível (o Bruno esconde-a).
begin;
set local role anon;
do $$ begin
  assert (select count(*) from public.biblioteca_setups('f1-25', 'pista:9')) = 7, 'sem filtro';
  assert (select array_agg(distinct autor) from public.biblioteca_setups('f1-25', 'pista:9', p_nivel => 'nacional'))
    = array['ana_46', 'vera_46'], 'nacional: Ana e Vera, nunca o Bruno';
  assert (select count(*) from public.biblioteca_setups('f1-25', 'pista:9', p_nivel => 'elite')) = 4, 'elite: Carla';
  assert (select count(*) from public.biblioteca_setups('f1-25', 'pista:9', p_nivel => 'kart')) = 0;
  assert (select count(*) from public.biblioteca_setups('f1-25', 'pista:9', p_nivel => 'qualquer coisa')) = 0;
  -- Com os outros filtros.
  assert (select count(*) from public.biblioteca_setups('f1-25', 'pista:9', 'seco', 'corrida', p_nivel => 'elite')) = 2;
  -- Visitante sem conta não pede recomendações.
  assert pg_temp.codigo($q$select * from public.setup_recomendado('00000000-0000-0000-0000-0000000046e4')$q$) = '42501', 'anon';
end $$;
rollback;

-- Vera: recomendação para a sua sessão (40 °C, seco, corrida, nacional).
begin;
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000046a4', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000046a4"}', true);
end $$;
set local role authenticated;
do $$ declare r record; ordem text[]; begin
  select array_agg(autor order by n) into ordem
    from (select autor, row_number() over () n from public.setup_recomendado('00000000-0000-0000-0000-0000000046e4')) x;
  -- Ana (mesmo nível e 38 °C), Bruno (41 °C; nível escondido), Carla (avaliada mas 20 °C).
  -- Fora: o da Vera (é dela), chuva, qualificação e o que já não cabe nas regras.
  assert ordem = array['ana_46', 'bruno_46', 'carla_46'], format('ordem: %s', ordem);
  select * into strict r from public.setup_recomendado('00000000-0000-0000-0000-0000000046e4') where autor = 'ana_46';
  assert r.mesmo_nivel and r.temperatura_perto and r.temperatura_pista = 38 and r.autor_licenca = 'nacional', format('ana: %s', r);
  assert r.tempo_ms = 90501 and r.condicao = 'seco' and r.tipo = 'corrida';
  select * into strict r from public.setup_recomendado('00000000-0000-0000-0000-0000000046e4') where autor = 'bruno_46';
  assert not r.mesmo_nivel and r.autor_licenca is null and r.temperatura_perto, format('bruno: %s', r);
  select * into strict r from public.setup_recomendado('00000000-0000-0000-0000-0000000046e4') where autor = 'carla_46';
  assert not r.mesmo_nivel and not r.temperatura_perto and r.avaliacoes = 3 and r.estado_regras <> 'fora_das_regras', format('carla: %s', r);
  -- Sessão sem condição conhecida: nada.
  assert (select count(*) from public.setup_recomendado('00000000-0000-0000-0000-0000000046e5')) = 0, 'sem condição';
  -- Sessão de outro piloto (Ana) e sessão que não existe: nada.
  assert (select count(*) from public.setup_recomendado('00000000-0000-0000-0000-0000000046e1')) = 0, 'sessão alheia';
  assert (select count(*) from public.setup_recomendado('00000000-0000-0000-0000-0000000046ff')) = 0, 'não existe';
  -- Não devolve ids de contas nem de voltas.
  assert not exists (
    select 1 from information_schema.routines ro join information_schema.parameters p using (specific_name)
     where ro.routine_schema = 'public' and ro.routine_name = 'setup_recomendado' and p.parameter_mode = 'OUT'
       and p.parameter_name in ('user_id', 'lap_id')
  ), 'sem ids';
end $$;
rollback;

-- Zé (sem licença, sessão de treino: qualquer tipo): sem "mesmo nível"; a qualificação entra.
begin;
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000046a5', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000046a5"}', true);
end $$;
set local role authenticated;
do $$ begin
  assert (select count(*) from public.setup_recomendado('00000000-0000-0000-0000-0000000046e6')) = 3, 'limite de 3';
  assert not exists (select 1 from public.setup_recomendado('00000000-0000-0000-0000-0000000046e6') where mesmo_nivel);
  assert not exists (select 1 from public.setup_recomendado('00000000-0000-0000-0000-0000000046e6') where condicao <> 'seco');
end $$;
rollback;

-- Permissões: só authenticated executa a recomendação; a lista continua aberta.
do $$ begin
  assert not has_function_privilege('anon', 'public.setup_recomendado(uuid)', 'execute');
  assert has_function_privilege('authenticated', 'public.setup_recomendado(uuid)', 'execute');
  assert has_function_privilege('anon', 'public.biblioteca_setups(text, text, text, text, text, int, smallint, smallint, text)', 'execute');
  assert (select count(*) from pg_proc where proname = 'biblioteca_setups' and pronamespace = 'public'::regnamespace) = 1, 'uma só lista';
  assert (select prosecdef and proconfig = array['search_path=""'] from pg_proc where proname = 'setup_recomendado'), 'security definer, search_path vazio';
end $$;

-- Limpa (outros testes contam as linhas da biblioteca).
delete from auth.users where id::text like '00000000-0000-0000-0000-0000000046a%';
delete from public.profiles where id::text like '00000000-0000-0000-0000-0000000046a%';
do $$ begin
  assert (select count(*) from public.public_setups where pista = 'pista:9' and carro = 'f1') = 0, 'limpo';
end $$;

select 'ok 460_biblioteca_nivel_recomendacao';
