-- Setups públicos sem o id da conta nem o id da volta (com ou sem sessão); a página usa
-- setup_publico (nome público e "é meu") e meus_setups_partilhados (só os do próprio).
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000c5'), ('00000000-0000-0000-0000-0000000000c6');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000c5', 'Autor', 'A', '1990-01-01', 'autor_c'),
  ('00000000-0000-0000-0000-0000000000c6', 'Outro', 'O', '1990-01-01', 'outro_c');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000000e5', '00000000-0000-0000-0000-0000000000c5', 'f1-25', 2026, 'pista:5', 'f1', 'corrida');

do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000c5', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000c5"}', true);
end $$;
set local role authenticated;
insert into public.laps (session_id, numero, tempo_ms, valida, setup) values
  ('00000000-0000-0000-0000-0000000000e5', 3, 90000, true, '{"asa_frente": 30}');
insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores, lap_id)
  select 'f1-25', 'f1', 'pista:5', 'seco', 'corrida', '{"asa_frente": 30}', id from public.laps where numero = 3;
do $$
declare
  v_lap uuid := (select id from public.laps where numero = 3);
  r record;
begin
  -- Nem o próprio lê os ids pela tabela: usa as funções.
  assert pg_temp.negado('select user_id from public.public_setups'), 'user_id não se lê';
  assert pg_temp.negado('select lap_id from public.public_setups'), 'lap_id não se lê';
  select * into r from public.setup_publico((select id from public.public_setups));
  assert r.autor = 'autor_c' and r.meu, 'nome público e é meu';
  assert (select count(*) from public.meus_setups_partilhados(array[v_lap])) = 1, 'o próprio vê o seu';
end $$;
reset role;

-- Outro piloto: sem ids, "não é meu", e meus_setups_partilhados não lhe mostra o do autor.
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000c6', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000c6"}', true);
end $$;
set local role authenticated;
do $$
declare
  r record;
begin
  assert pg_temp.negado('select user_id from public.public_setups');
  assert pg_temp.negado('select lap_id from public.public_setups');
  assert pg_temp.negado('select 1 from public.public_setups where user_id is not null'), 'nem para filtrar';
  select * into r from public.setup_publico((select id from public.public_setups));
  assert r.autor = 'autor_c' and not r.meu;
  assert (select count(*) from public.meus_setups_partilhados(
    array(select '00000000-0000-0000-0000-000000000000'::uuid))) = 0;
end $$;
reset role;

-- Sem sessão: o mesmo, e a função dos próprios setups não está aberta.
set local role anon;
do $$
declare
  r record;
begin
  assert pg_temp.negado('select user_id from public.public_setups');
  assert pg_temp.negado('select lap_id from public.public_setups');
  assert (select count(*) from public.public_setups) = 1, 'o resto continua público';
  select * into r from public.setup_publico((select id from public.public_setups));
  assert r.autor = 'autor_c' and not r.meu;
  assert pg_temp.negado('select * from public.meus_setups_partilhados(array[]::uuid[])');
  -- Nem pelo nome: nome_publico(id da conta) está fechada.
  assert pg_temp.negado($q$select public.nome_publico('00000000-0000-0000-0000-0000000000c5')$q$);
end $$;
reset role;
rollback;

select 'Setups sem ids: todos os testes passaram' as resultado;
