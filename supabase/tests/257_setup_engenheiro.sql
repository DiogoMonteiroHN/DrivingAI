-- Engenheiro de setup, parte 2 (3.2): funções só do servidor, limites, dados da sessão e a
-- sugestão guardada (o piloto só lê e apaga a sua).
\set ON_ERROR_STOP on

-- O código do erro de uma consulta (null se correu bem).
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.erro(text) to public;

begin;
-- e1: Pro, com uma sessão; e2: sem plano, com outra sessão.
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000000e1'), ('00000000-0000-0000-0000-0000000000e2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000e1', 'Pro', 'A', '1990-01-01', 'pro_a'),
  ('00000000-0000-0000-0000-0000000000e2', 'Gratis', 'B', '1990-01-01', 'gratis_b');
insert into public.subscriptions (user_id, fornecedor, estado, plano) values
  ('00000000-0000-0000-0000-0000000000e1', 'stripe', 'ativa', 'pro');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
  ('00000000-0000-0000-0000-0000000001e1', '00000000-0000-0000-0000-0000000000e1', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio": "seco"}'),
  ('00000000-0000-0000-0000-0000000001e2', '00000000-0000-0000-0000-0000000000e2', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{}');
-- Volta 1: 91 s com asa 20; volta 2: 90 s com asa 22 (a melhor); volta 3: 85 s mas inválida
-- (asa 30); volta 4: sem tempo nem setup.
insert into public.laps (id, session_id, user_id, numero, tempo_ms, valida, setup) values
  ('00000000-0000-0000-0000-00000000a001', '00000000-0000-0000-0000-0000000001e1', '00000000-0000-0000-0000-0000000000e1', 1, 91000, true, '{"asa_frente": 20}'),
  ('00000000-0000-0000-0000-00000000a002', '00000000-0000-0000-0000-0000000001e1', '00000000-0000-0000-0000-0000000000e1', 2, 90000, true, '{"asa_frente": 22}'),
  ('00000000-0000-0000-0000-00000000a003', '00000000-0000-0000-0000-0000000001e1', '00000000-0000-0000-0000-0000000000e1', 3, 85000, false, '{"asa_frente": 30}'),
  ('00000000-0000-0000-0000-00000000a004', '00000000-0000-0000-0000-0000000001e1', '00000000-0000-0000-0000-0000000000e1', 4, null, true, null);
-- Curva 1: 100 e 110 km/h nas voltas válidas; 300 na inválida (não conta).
insert into public.corner_metrics (lap_id, user_id, curva, vmin_kmh, travagem_m, delta_ms) values
  ('00000000-0000-0000-0000-00000000a001', '00000000-0000-0000-0000-0000000000e1', 1, 100, 50, 100),
  ('00000000-0000-0000-0000-00000000a002', '00000000-0000-0000-0000-0000000000e1', 1, 110, 60, -100),
  ('00000000-0000-0000-0000-00000000a003', '00000000-0000-0000-0000-0000000000e1', 1, 300, 10, 0),
  ('00000000-0000-0000-0000-00000000a002', '00000000-0000-0000-0000-0000000000e1', 2, 80, 30, 20);

-- O piloto e quem não tem sessão não chamam nenhuma das funções.
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000e1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000e1"}', true);
end $$;
set local role authenticated;
do $$
declare q text;
begin
  foreach q in array array[
    'select public.config_ia_servico()',
    $q$select public.pedir_setup_engenheiro('00000000-0000-0000-0000-0000000000e1')$q$,
    $q$select public.gastar_setup_engenheiro('00000000-0000-0000-0000-0000000000e1')$q$,
    $q$select public.dados_setup_engenheiro('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000001e1')$q$,
    $q$select public.sugestao_setup_guardada('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000001e1')$q$,
    $q$select public.guardar_sugestao_setup('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000001e1', '{}', 'claude-opus-5-5')$q$
  ] loop
    assert pg_temp.erro(q) = '42501', 'piloto: ' || q;
  end loop;
  assert pg_temp.erro($q$insert into public.setup_sugestoes (session_id, user_id, resposta, modelo)
    values ('00000000-0000-0000-0000-0000000001e1', '00000000-0000-0000-0000-0000000000e1', '{}', 'claude-opus-5-5')$q$) = '42501',
    'o piloto não escreve sugestões';
end $$;
reset role;
set local role anon;
do $$ begin
  assert pg_temp.erro('select public.config_ia_servico()') = '42501', 'sem sessão: config';
  assert pg_temp.erro($q$select public.dados_setup_engenheiro('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000001e1')$q$) = '42501', 'sem sessão: dados';
end $$;
reset role;

-- A chave e o modelo do Super Admin (a mesma configuração do debrief).
insert into vault.secrets (secret, name) values ('sk-ant-teste-0123456789abcdefghij', 'anthropic_api_key');
insert into public.debrief_config (modelo) values ('claude-sonnet-5-5');

set local role service_role;
do $$
declare
  d jsonb;
  c jsonb;
  i int;
begin
  c := public.config_ia_servico();
  assert c ->> 'chave' = 'sk-ant-teste-0123456789abcdefghij' and c ->> 'modelo' = 'claude-sonnet-5-5', 'config: ' || c::text;

  -- Plano e limite por minuto (3; também para quem não tem plano).
  assert public.pedir_setup_engenheiro('00000000-0000-0000-0000-0000000000e1') = 'ok';
  assert public.pedir_setup_engenheiro('00000000-0000-0000-0000-0000000000e2') = 'plano';
  assert public.pedir_setup_engenheiro('00000000-0000-0000-0000-0000000000e1') = 'ok';
  assert public.pedir_setup_engenheiro('00000000-0000-0000-0000-0000000000e1') = 'ok';
  assert pg_temp.erro($q$select public.pedir_setup_engenheiro('00000000-0000-0000-0000-0000000000e1')$q$) = 'LR429', '4.º no mesmo minuto';
  assert pg_temp.erro('select public.pedir_setup_engenheiro(null)') = '22023';

  -- 10 respostas da IA por dia.
  for i in 1..10 loop
    perform public.gastar_setup_engenheiro('00000000-0000-0000-0000-0000000000e1');
  end loop;
  assert pg_temp.erro($q$select public.gastar_setup_engenheiro('00000000-0000-0000-0000-0000000000e1')$q$) = 'LR429', '11.ª no mesmo dia';
  assert pg_temp.erro($q$select public.gastar_setup_engenheiro('00000000-0000-0000-0000-0000000000e2')$q$) is null, 'outro piloto: conta à parte';

  -- Os dados: só do dono; o setup da melhor volta válida; médias só das voltas válidas.
  assert public.dados_setup_engenheiro('00000000-0000-0000-0000-0000000000e2', '00000000-0000-0000-0000-0000000001e1') is null, 'sessão de outro';
  assert public.dados_setup_engenheiro(null, '00000000-0000-0000-0000-0000000001e1') is null;
  d := public.dados_setup_engenheiro('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000001e1');
  assert d ->> 'jogo' = 'f1-25' and (d ->> 'ano_regras')::int = 2026 and d ->> 'tipo_sessao' = 'treino', d::text;
  assert d -> 'condicoes' = '{"inicio": "seco"}'::jsonb;
  assert d -> 'setup' = '{"asa_frente": 22}'::jsonb, 'setup da melhor volta válida: ' || (d -> 'setup')::text;
  assert (d ->> 'volta_do_setup')::int = 2;
  assert jsonb_array_length(d -> 'voltas') = 4 and (d -> 'voltas' -> 0 ->> 'numero')::int = 1;
  assert jsonb_array_length(d -> 'curvas') = 2, 'curvas: ' || (d -> 'curvas')::text;
  assert (d -> 'curvas' -> 0 ->> 'curva')::int = 1 and (d -> 'curvas' -> 0 ->> 'voltas')::int = 2;
  assert (d -> 'curvas' -> 0 ->> 'vmin_kmh')::numeric = 105 and (d -> 'curvas' -> 0 ->> 'delta_ms')::numeric = 0,
    'média sem a volta inválida: ' || (d -> 'curvas' -> 0)::text;

  -- Sem volta válida com tempo e setup: o setup da última volta com setup.
  update public.laps set valida = false where session_id = '00000000-0000-0000-0000-0000000001e1';
  d := public.dados_setup_engenheiro('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000001e1');
  assert d -> 'setup' = '{"asa_frente": 30}'::jsonb and (d ->> 'volta_do_setup')::int = 3, 'reserva: ' || d::text;
  assert d -> 'curvas' = '[]'::jsonb;

  -- Guardar: só na sessão do próprio; substitui a anterior.
  assert not public.guardar_sugestao_setup('00000000-0000-0000-0000-0000000000e2', '00000000-0000-0000-0000-0000000001e1', '{"resumo": "x"}', 'claude-opus-5-5');
  assert public.guardar_sugestao_setup('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000001e1', '{"resumo": "1"}', 'claude-opus-5-5');
  assert public.guardar_sugestao_setup('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000001e1', '{"resumo": "2"}', 'claude-sonnet-5-5');
  assert (select count(*) from public.setup_sugestoes) = 1;
  assert public.sugestao_setup_guardada('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000001e1') -> 'resposta' ->> 'resumo' = '2';
  assert public.sugestao_setup_guardada('00000000-0000-0000-0000-0000000000e2', '00000000-0000-0000-0000-0000000001e1') is null, 'de outro: nada';
  assert pg_temp.erro($q$select public.guardar_sugestao_setup('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000001e1', '[]', 'claude-opus-5-5')$q$) = '23514', 'resposta tem de ser um objeto';
  assert pg_temp.erro($q$select public.guardar_sugestao_setup('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000001e1', '{}', 'gpt')$q$) = '23514', 'modelo inválido';
end $$;
reset role;

-- O piloto lê e apaga só a sua sugestão.
insert into public.setup_sugestoes (session_id, user_id, resposta, modelo) values
  ('00000000-0000-0000-0000-0000000001e2', '00000000-0000-0000-0000-0000000000e2', '{"resumo": "de e2"}', 'claude-opus-5-5');
set local role authenticated;
do $$ begin
  assert (select count(*) from public.setup_sugestoes) = 1, 'só a sua';
  assert (select resposta ->> 'resumo' from public.setup_sugestoes) = '2';
  assert pg_temp.erro($q$update public.setup_sugestoes set resposta = '{}'$q$) = '42501', 'não altera';
  delete from public.setup_sugestoes where session_id = '00000000-0000-0000-0000-0000000001e2';
  delete from public.setup_sugestoes where session_id = '00000000-0000-0000-0000-0000000001e1';
end $$;
reset role;
do $$ begin
  assert (select count(*) from public.setup_sugestoes) = 1, 'apagou só a sua';
  assert (select user_id from public.setup_sugestoes) = '00000000-0000-0000-0000-0000000000e2';
end $$;
rollback;

select 'Engenheiro de setup: todos os testes passaram' as resultado;
