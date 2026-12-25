-- Onde a volta foi anulada: a app grava-o com a volta, com limites; vê-o quem vê a volta.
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000062b1'), ('00000000-0000-0000-0000-0000000062b2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000062b1', 'Anu', 'A', '1990-01-01', 'anulada_a'),
  ('00000000-0000-0000-0000-0000000062b2', 'Outro', 'O', '1990-01-01', 'anulada_o');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000062e1', '00000000-0000-0000-0000-0000000062b1', 'f1-25', 2026, 'pista:3', 'f1', 'contra-relogio');

-- O dono envia as voltas (como a app, com o papel authenticated). A 4 é de uma app antiga.
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000062b1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000062b1"}', true);
end $$;
set local role authenticated;
insert into public.laps (session_id, numero, tempo_ms, valida, anulada_m) values
  ('00000000-0000-0000-0000-0000000062e1', 1, 94853, false, 2310.3),
  ('00000000-0000-0000-0000-0000000062e1', 2, 98552, false, 0),
  ('00000000-0000-0000-0000-0000000062e1', 3, 95306, true, null);
insert into public.laps (session_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-0000000062e1', 4, 93739, false);
do $$ begin
  assert (select array_agg(anulada_m order by numero) from public.laps
          where session_id = '00000000-0000-0000-0000-0000000062e1') = array[2310.3, 0, null, null]::real[],
    'o dono lê onde foi anulada';
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, valida, anulada_m) values
    ('00000000-0000-0000-0000-0000000062e1', 5, false, -1)$q$), 'metros negativos não';
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, valida, anulada_m) values
    ('00000000-0000-0000-0000-0000000062e1', 6, false, 30001)$q$), 'acima de 30 km não';
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, valida, anulada_m) values
    ('00000000-0000-0000-0000-0000000062e1', 7, false, 'NaN')$q$), 'NaN não';
end $$;
reset role;

-- Outro piloto (sem equipa em comum) não vê nada.
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000062b2', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000062b2"}', true);
end $$;
set local role authenticated;
do $$ begin
  assert (select count(*) from public.laps where session_id = '00000000-0000-0000-0000-0000000062e1') = 0;
end $$;
reset role;
rollback;

select 'Onde a volta foi anulada: todos os testes passaram' as resultado;
