-- Valores observados (3.2): só os que pelo menos 3 contas usaram, do mesmo jogo, carro e época.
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
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000000d1'), ('00000000-0000-0000-0000-0000000000d2'),
  ('00000000-0000-0000-0000-0000000000d3');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000d1', 'Um', 'U', '1990-01-01', 'um_d'),
  ('00000000-0000-0000-0000-0000000000d2', 'Dois', 'D', '1990-01-01', 'dois_d'),
  ('00000000-0000-0000-0000-0000000000d3', 'Tres', 'T', '1990-01-01', 'tres_d');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000000f1', '00000000-0000-0000-0000-0000000000d1', 'f1-25', 2026, 'pista:5', 'f1', 'treino'),
  ('00000000-0000-0000-0000-0000000000f2', '00000000-0000-0000-0000-0000000000d2', 'f1-25', 2026, 'pista:5', 'f1', 'treino'),
  ('00000000-0000-0000-0000-0000000000f3', '00000000-0000-0000-0000-0000000000d3', 'f1-25', 2026, 'pista:5', 'f1', 'treino'),
  -- Outro carro e outra época não contam.
  ('00000000-0000-0000-0000-0000000000f4', '00000000-0000-0000-0000-0000000000d1', 'f1-25', 2026, 'pista:5', 'f2', 'treino'),
  ('00000000-0000-0000-0000-0000000000f5', '00000000-0000-0000-0000-0000000000d2', 'f1-25', 2025, 'pista:5', 'f1', 'treino');

-- As 3 contas usam asa 20 e 23, camber -3.5 e -2.7, pressão da frente esq. 25.0 e 25.2.
-- A asa 25 só 2 contas; a d1 manda ainda asa 1000 (de propósito) e uma chave de topo
-- pressao_pneu_frente_esq; a d3 manda pneus_psi como número; travao_motor só com um valor.
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, setup)
select s.id, s.user_id, n, 90000, true, j::jsonb
  from (values
    ('00000000-0000-0000-0000-0000000000f1'::uuid, 1, '{"asa_frente": 20, "camber_frente": -3.5, "travao_motor": 50, "pneus_psi": {"fe": 25.0}}'),
    ('00000000-0000-0000-0000-0000000000f1'::uuid, 2, '{"asa_frente": 23, "camber_frente": -2.7, "travao_motor": 50, "pneus_psi": {"fe": 25.2}}'),
    ('00000000-0000-0000-0000-0000000000f1'::uuid, 3, '{"asa_frente": 25}'),
    ('00000000-0000-0000-0000-0000000000f1'::uuid, 4, '{"asa_frente": 1000, "pressao_pneu_frente_esq": 99}'),
    ('00000000-0000-0000-0000-0000000000f2'::uuid, 1, '{"asa_frente": 20, "camber_frente": -3.5, "travao_motor": 50, "pneus_psi": {"fe": 25.0}}'),
    ('00000000-0000-0000-0000-0000000000f2'::uuid, 2, '{"asa_frente": 23, "camber_frente": -2.7, "pneus_psi": {"fe": 25.2}}'),
    ('00000000-0000-0000-0000-0000000000f2'::uuid, 3, '{"asa_frente": 25}'),
    ('00000000-0000-0000-0000-0000000000f3'::uuid, 1, '{"asa_frente": 20, "camber_frente": -3.5, "travao_motor": 50, "pneus_psi": {"fe": 25.0}}'),
    ('00000000-0000-0000-0000-0000000000f3'::uuid, 2, '{"asa_frente": 23, "camber_frente": -2.7, "pneus_psi": {"fe": 25.2}}'),
    ('00000000-0000-0000-0000-0000000000f3'::uuid, 3, '{"asa_frente": 21, "pneus_psi": 7}'),
    ('00000000-0000-0000-0000-0000000000f4'::uuid, 1, '{"asa_frente": 30}'),
    ('00000000-0000-0000-0000-0000000000f5'::uuid, 1, '{"asa_frente": 30}')
  ) as d(sid, n, j)
  join public.sessions s on s.id = d.sid;

do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000d1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000d1"}', true);
end $$;
set local role authenticated;
do $$
declare
  r record;
begin
  select * into r from public.valores_setup_observados('f1-25', 'f1', 2026) where valor = 'asa_frente';
  assert r.valores = array[20, 23]::numeric[] and r.contas = 3,
    'só valores de 3 contas (nem o 25 de 2 contas, nem o 1000 de uma, nem o 30 de outro carro/época): ' || r::text;
  select * into r from public.valores_setup_observados('f1-25', 'f1', 2026) where valor = 'camber_frente';
  assert r.valores = array[-3.5, -2.7]::numeric[], 'negativos: ' || r::text;
  select * into r from public.valores_setup_observados('f1-25', 'f1', 2026) where valor = 'pneus_psi.fe';
  assert r.valores = array[25.0, 25.2]::numeric[], 'pressões aninhadas: ' || r::text;
  assert not exists (select 1 from public.valores_setup_observados('f1-25', 'f1', 2026) where valor = 'travao_motor'),
    'um só valor: nada a escolher';
  assert not exists (select 1 from public.valores_setup_observados('f1-25', 'f1', 2026) where valor = 'pressao_pneu_frente_esq'),
    'chave de topo de uma conta só';
  assert (select count(*) from public.valores_setup_observados('f1-25', 'f2', 2026)) = 0;
  assert (select count(*) from public.lap_setups) = 5, 'o piloto continua a ler só os seus (4 + 1 de outro carro)';
end $$;
reset role;

set local role anon;
do $$ begin
  assert pg_temp.negado($q$select * from public.valores_setup_observados('f1-25', 'f1', 2026)$q$), 'sem sessão: não';
end $$;
reset role;
rollback;

select 'Valores observados: todos os testes passaram' as resultado;
