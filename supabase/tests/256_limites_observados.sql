-- Limites observados (3.2): agregados dos setups reais, só com amostras suficientes.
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
  ('00000000-0000-0000-0000-0000000000f4', '00000000-0000-0000-0000-0000000000d3', 'iracing', 2026, 'pista:5', 'f1', 'treino');
-- 6 voltas de 3 contas: asa_frente 20, 23, 25, 20, 23, 25 (passo visto 2); travao_motor sempre
-- 50 (um só valor: sem passo); lastro só numa conta (poucas contas); pressões aninhadas.
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, setup) values
  ('00000000-0000-0000-0000-0000000000f1', '00000000-0000-0000-0000-0000000000d1', 1, 90000, true,
   '{"asa_frente": 20, "travao_motor": 50, "lastro": 3, "pneus_psi": {"fe": 25.0, "te": 22.5}}'),
  ('00000000-0000-0000-0000-0000000000f1', '00000000-0000-0000-0000-0000000000d1', 2, 90000, true,
   '{"asa_frente": 23, "travao_motor": 50, "lastro": 5, "pneus_psi": {"fe": 25.4, "te": 22.5}}'),
  ('00000000-0000-0000-0000-0000000000f2', '00000000-0000-0000-0000-0000000000d2', 1, 90000, true,
   '{"asa_frente": 25, "travao_motor": 50, "pneus_psi": {"fe": 25.2, "te": 22.5}}'),
  ('00000000-0000-0000-0000-0000000000f2', '00000000-0000-0000-0000-0000000000d2', 2, 90000, true,
   '{"asa_frente": 20, "travao_motor": 50, "pneus_psi": {"fe": 25.0, "te": 22.5}}'),
  ('00000000-0000-0000-0000-0000000000f3', '00000000-0000-0000-0000-0000000000d3', 1, 90000, true,
   '{"asa_frente": 23, "travao_motor": 50, "pneus_psi": {"fe": 25.6, "te": 22.5}}'),
  ('00000000-0000-0000-0000-0000000000f3', '00000000-0000-0000-0000-0000000000d3', 2, 90000, true,
   '{"asa_frente": 25, "travao_motor": 50, "pneus_psi": {"fe": 25.0, "te": 22.5}}'),
  -- Outro jogo não conta.
  ('00000000-0000-0000-0000-0000000000f4', '00000000-0000-0000-0000-0000000000d3', 1, 90000, true,
   '{"asa_frente": 99}');

do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000d1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000d1"}', true);
end $$;
set local role authenticated;
do $$
declare
  r record;
begin
  select * into r from public.limites_setup_observados('f1-25') where valor = 'asa_frente';
  assert (r.minimo, r.maximo, r.passo, r.setups, r.contas) = (20, 25, 2, 6, 3), 'asa_frente: ' || r::text;
  select * into r from public.limites_setup_observados('f1-25') where valor = 'pneus_psi.fe';
  assert (r.minimo, r.maximo, r.passo) = (25.0, 25.6, 0.2), 'pneus_psi.fe: ' || r::text;
  assert not exists (select 1 from public.limites_setup_observados('f1-25') where valor = 'travao_motor'),
    'um só valor visto: sem passo';
  assert not exists (select 1 from public.limites_setup_observados('f1-25') where valor = 'pneus_psi.te'),
    'um só valor visto (aninhado)';
  assert not exists (select 1 from public.limites_setup_observados('f1-25') where valor = 'lastro'),
    'poucos setups e uma só conta';
  assert (select count(*) from public.limites_setup_observados('iracing')) = 0, 'outro jogo: poucas amostras';
  -- O piloto continua sem ler os setups dos outros.
  assert (select count(*) from public.lap_setups) = 2, 'só os seus';
end $$;
reset role;

set local role anon;
do $$ begin
  assert pg_temp.negado($q$select * from public.limites_setup_observados('f1-25')$q$), 'sem sessão: não';
end $$;
reset role;
rollback;

select 'Limites observados: todos os testes passaram' as resultado;
