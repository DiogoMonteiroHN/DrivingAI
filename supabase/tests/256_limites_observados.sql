-- Valores observados (3.2): só os que pelo menos 5 contas usaram, do mesmo jogo, carro e época,
-- das sessões dos últimos 180 dias; só o servidor (service_role) chama a função.
\set ON_ERROR_STOP on

create function pg_temp.negado(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when insufficient_privilege then
  return true;
end $$;
grant execute on function pg_temp.negado(text) to public;

begin;
-- 6 contas (e1…e6), cada uma com uma sessão do F1 25, carro f1, 2026.
insert into auth.users (id)
  select ('00000000-0000-0000-0000-0000000000e' || n)::uuid from generate_series(1, 6) n;
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
  select ('00000000-0000-0000-0000-0000000000e' || n)::uuid, 'P' || n, 'X', '1990-01-01', 'piloto_e' || n
    from generate_series(1, 6) n;
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao)
  select ('00000000-0000-0000-0000-0000000001e' || n)::uuid, ('00000000-0000-0000-0000-0000000000e' || n)::uuid,
         'f1-25', 2026, 'pista:5', 'f1', 'treino'
    from generate_series(1, 6) n;
-- Outro carro e outra época, e uma sessão antiga (mais de 180 dias), todas da conta e1.
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at) values
  ('00000000-0000-0000-0000-0000000002e1', '00000000-0000-0000-0000-0000000000e1', 'f1-25', 2026, 'pista:5', 'f2', 'treino', now()),
  ('00000000-0000-0000-0000-0000000003e1', '00000000-0000-0000-0000-0000000000e1', 'f1-25', 2025, 'pista:5', 'f1', 'treino', now()),
  ('00000000-0000-0000-0000-0000000004e1', '00000000-0000-0000-0000-0000000000e1', 'f1-25', 2026, 'pista:5', 'f1', 'treino', now() - interval '200 days');

-- As contas e1…e5 usam asa 20 e 23, camber -3.5 e -2.7, pressão da frente esq. 25.0 e 25.2.
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, setup)
select ('00000000-0000-0000-0000-0000000001e' || n)::uuid, ('00000000-0000-0000-0000-0000000000e' || n)::uuid, v.k, 90000, true, v.j::jsonb
  from generate_series(1, 5) n
  cross join (values
    (1, '{"asa_frente": 20, "camber_frente": -3.5, "travao_motor": 50, "pneus_psi": {"fe": 25.0}}'),
    (2, '{"asa_frente": 23, "camber_frente": -2.7, "travao_motor": 50, "pneus_psi": {"fe": 25.2}}')
  ) as v(k, j);
-- Asa 25: as contas e1…e4 (4 contas), e e1 manda-a em 3 voltas (conta uma vez). Asa 30: e1…e4
-- mais a conta e6 (com pneus_psi escalar): 5 contas. Asa 1000 e uma chave de topo com o nome de
-- uma pressão: só e1. Asa de trás 40: e1…e4 (4 contas); 41: e5 + e1 noutro carro, noutra época
-- e numa sessão antiga (só conta e5).
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, setup) values
  ('00000000-0000-0000-0000-0000000001e1', '00000000-0000-0000-0000-0000000000e1', 3, 90000, true, '{"asa_frente": 25}'),
  ('00000000-0000-0000-0000-0000000001e1', '00000000-0000-0000-0000-0000000000e1', 4, 90000, true, '{"asa_frente": 25}'),
  ('00000000-0000-0000-0000-0000000001e1', '00000000-0000-0000-0000-0000000000e1', 5, 90000, true, '{"asa_frente": 25}'),
  ('00000000-0000-0000-0000-0000000001e2', '00000000-0000-0000-0000-0000000000e2', 3, 90000, true, '{"asa_frente": 25}'),
  ('00000000-0000-0000-0000-0000000001e3', '00000000-0000-0000-0000-0000000000e3', 3, 90000, true, '{"asa_frente": 25}'),
  ('00000000-0000-0000-0000-0000000001e4', '00000000-0000-0000-0000-0000000000e4', 3, 90000, true, '{"asa_frente": 25}'),
  ('00000000-0000-0000-0000-0000000001e1', '00000000-0000-0000-0000-0000000000e1', 6, 90000, true, '{"asa_frente": 1000, "pressao_pneu_frente_esq": 99}'),
  ('00000000-0000-0000-0000-0000000001e6', '00000000-0000-0000-0000-0000000000e6', 1, 90000, true, '{"asa_frente": 30, "pneus_psi": 7}'),
  ('00000000-0000-0000-0000-0000000001e1', '00000000-0000-0000-0000-0000000000e1', 7, 90000, true, '{"asa_frente": 30, "asa_tras": 40}'),
  ('00000000-0000-0000-0000-0000000001e2', '00000000-0000-0000-0000-0000000000e2', 4, 90000, true, '{"asa_frente": 30, "asa_tras": 40}'),
  ('00000000-0000-0000-0000-0000000001e3', '00000000-0000-0000-0000-0000000000e3', 4, 90000, true, '{"asa_frente": 30, "asa_tras": 40}'),
  ('00000000-0000-0000-0000-0000000001e4', '00000000-0000-0000-0000-0000000000e4', 4, 90000, true, '{"asa_frente": 30, "asa_tras": 40}'),
  ('00000000-0000-0000-0000-0000000001e5', '00000000-0000-0000-0000-0000000000e5', 3, 90000, true, '{"asa_tras": 41}'),
  ('00000000-0000-0000-0000-0000000002e1', '00000000-0000-0000-0000-0000000000e1', 1, 90000, true, '{"asa_tras": 41}'),
  ('00000000-0000-0000-0000-0000000003e1', '00000000-0000-0000-0000-0000000000e1', 1, 90000, true, '{"asa_tras": 41}'),
  ('00000000-0000-0000-0000-0000000004e1', '00000000-0000-0000-0000-0000000000e1', 1, 90000, true, '{"asa_tras": 41}');

-- Só o servidor.
set local role service_role;
do $$
declare
  r record;
begin
  select * into r from public.valores_setup_observados('f1-25', 'f1', 2026) where valor = 'asa_frente';
  assert r.valores = array[20, 23, 30]::numeric[],
    'só valores de 5 contas (25: 4 contas, mesmo com voltas repetidas; 1000: uma): ' || r::text;
  select * into r from public.valores_setup_observados('f1-25', 'f1', 2026) where valor = 'camber_frente';
  assert r.valores = array[-3.5, -2.7]::numeric[], 'negativos: ' || r::text;
  select * into r from public.valores_setup_observados('f1-25', 'f1', 2026) where valor = 'pneus_psi.fe';
  assert r.valores = array[25.0, 25.2]::numeric[], 'pressões aninhadas: ' || r::text;
  assert not exists (select 1 from public.valores_setup_observados('f1-25', 'f1', 2026) where valor = 'asa_tras'),
    'outro carro, outra época e sessões antigas não contam';
  assert not exists (select 1 from public.valores_setup_observados('f1-25', 'f1', 2026) where valor = 'travao_motor'),
    'um só valor: nada a escolher';
  assert not exists (select 1 from public.valores_setup_observados('f1-25', 'f1', 2026) where valor = 'pressao_pneu_frente_esq'),
    'chave de topo de uma conta só';
end $$;
reset role;

-- O piloto (mesmo com várias contas) e quem não tem sessão não chamam a função.
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000e1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000e1"}', true);
end $$;
set local role authenticated;
do $$ begin
  assert pg_temp.negado($q$select * from public.valores_setup_observados('f1-25', 'f1', 2026)$q$), 'piloto: não';
end $$;
reset role;
set local role anon;
do $$ begin
  assert pg_temp.negado($q$select * from public.valores_setup_observados('f1-25', 'f1', 2026)$q$), 'sem sessão: não';
end $$;
reset role;
rollback;

select 'Valores observados: todos os testes passaram' as resultado;
