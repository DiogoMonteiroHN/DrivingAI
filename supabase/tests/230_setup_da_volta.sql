-- Setup da volta: só números e sim/não; fica privado (lap_setups), mesmo numa volta partilhada.
\set ON_ERROR_STOP on

create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when check_violation then
  return true;
end $$;
grant execute on function pg_temp.fails(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000a7'), ('00000000-0000-0000-0000-0000000000a8');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000a7', 'Set', 'S', '1990-01-01', 'set_up'),
  ('00000000-0000-0000-0000-0000000000a8', 'Outro', 'O', '1990-01-01', 'outro_o');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000000d7', '00000000-0000-0000-0000-0000000000a7', 'f1-25', 2026, 'pista:5', 'f1', 'treino');

-- O dono envia a volta com o setup (como a app, com o papel authenticated).
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000a7', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000a7"}', true);
end $$;
set local role authenticated;
insert into public.laps (session_id, numero, tempo_ms, valida, setup) values
  ('00000000-0000-0000-0000-0000000000d7', 1, 80000, true,
   '{"asa_frente": 30, "reparticao_travoes": 56, "pneus_psi": {"te": 22.5, "fd": 25}}');
do $$ begin
  assert (select setup from public.laps where numero = 1) is null, 'a coluna fica vazia';
  assert (select setup ->> 'asa_frente' from public.lap_setups) = '30', 'o dono lê o setup';
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, valida, setup) values
    ('00000000-0000-0000-0000-0000000000d7', 2, true, '{"nota": "texto livre"}')$q$), 'texto livre não';
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, valida, setup) values
    ('00000000-0000-0000-0000-0000000000d7', 3, true, '{"a": {"b": {"c": 1}}}')$q$), 'três níveis não';
end $$;
update public.laps set partilhada = true where numero = 1;
reset role;

-- Outro piloto vê a volta partilhada, mas não o setup.
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000a8', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000a8"}', true);
end $$;
set local role authenticated;
do $$ begin
  assert (select count(*) from public.laps) = 1, 'vê a volta partilhada';
  assert (select setup from public.laps) is null;
  assert (select count(*) from public.lap_setups) = 0, 'não vê o setup';
end $$;
reset role;
rollback;

select 'Setup da volta: todos os testes passaram' as resultado;
