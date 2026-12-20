-- Setup da volta: só números e sim/não, com nomes curtos; texto livre recusado.
\set ON_ERROR_STOP on

create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when check_violation then
  return true;
end $$;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000a7');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000a7', 'Set', 'S', '1990-01-01', 'set_up');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000000d7', '00000000-0000-0000-0000-0000000000a7', 'f1-25', 2026, 'pista:5', 'f1', 'treino');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, setup) values
  ('00000000-0000-0000-0000-0000000000d7', '00000000-0000-0000-0000-0000000000a7', 1, 80000, true,
   '{"asa_frente": 30, "reparticao_travoes": 56, "pneus_psi": {"te": 22.5, "fd": 25}}');
do $$ begin
  assert pg_temp.fails($q$insert into public.laps (session_id, user_id, numero, valida, setup) values
    ('00000000-0000-0000-0000-0000000000d7', '00000000-0000-0000-0000-0000000000a7', 2, true,
     '{"nota": "texto livre"}')$q$), 'texto livre não';
  assert pg_temp.fails($q$insert into public.laps (session_id, user_id, numero, valida, setup) values
    ('00000000-0000-0000-0000-0000000000d7', '00000000-0000-0000-0000-0000000000a7', 3, true,
     '{"a": {"b": {"c": 1}}}')$q$), 'três níveis não';
end $$;
rollback;

select 'Setup da volta: todos os testes passaram' as resultado;
