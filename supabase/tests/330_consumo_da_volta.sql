-- Consumo da volta (3.4): combustível e desgaste com limites; fica privado (lap_consumo),
-- mesmo numa volta partilhada; voltas sem consumo não criam linha.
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000b7'), ('00000000-0000-0000-0000-0000000000b8');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000b7', 'Cons', 'C', '1990-01-01', 'consumo_c'),
  ('00000000-0000-0000-0000-0000000000b8', 'Outro', 'O', '1990-01-01', 'outro_c');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000000e7', '00000000-0000-0000-0000-0000000000b7', 'f1-25', 2026, 'pista:5', 'f1', 'treino');

-- O dono envia as voltas com o consumo (como a app, com o papel authenticated).
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000b7', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000b7"}', true);
end $$;
set local role authenticated;
insert into public.laps (session_id, numero, tempo_ms, valida, combustivel_kg, desgaste_pct, composto) values
  ('00000000-0000-0000-0000-0000000000e7', 1, 80000, true, 1.62, 1.8, 17),
  ('00000000-0000-0000-0000-0000000000e7', 2, 80100, true, null, 2.1, null);
insert into public.laps (session_id, numero, tempo_ms, valida, composto) values
  ('00000000-0000-0000-0000-0000000000e7', 3, 80200, true, 16);
do $$ begin
  assert (select count(*) from public.laps where combustivel_kg is not null or desgaste_pct is not null or composto is not null) = 0,
    'as colunas ficam vazias';
  assert (select count(*) from public.lap_consumo) = 2, 'volta sem consumo não cria linha';
  assert (select c.combustivel_kg from public.lap_consumo c join public.laps l on l.id = c.lap_id where l.numero = 1) = 1.62::real,
    'o dono lê o combustível';
  assert (select c.composto from public.lap_consumo c join public.laps l on l.id = c.lap_id where l.numero = 1) = 17,
    'e o composto';
  assert (select c.combustivel_kg is null and c.desgaste_pct = 2.1::real from public.lap_consumo c join public.laps l on l.id = c.lap_id where l.numero = 2),
    'só o desgaste';
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, valida, combustivel_kg) values
    ('00000000-0000-0000-0000-0000000000e7', 4, true, 11)$q$), 'combustível acima de 10 kg não';
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, valida, desgaste_pct) values
    ('00000000-0000-0000-0000-0000000000e7', 5, true, -0.5)$q$), 'desgaste negativo não';
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, valida, desgaste_pct) values
    ('00000000-0000-0000-0000-0000000000e7', 6, true, 30)$q$), 'desgaste acima de 25 não';
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, valida, desgaste_pct, composto) values
    ('00000000-0000-0000-0000-0000000000e7', 7, true, 1, 300)$q$), 'composto acima de 255 não';
end $$;
update public.laps set partilhada = true where numero = 1;
reset role;

-- Outro piloto vê a volta partilhada, mas não o consumo.
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000b8', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000b8"}', true);
end $$;
set local role authenticated;
do $$ begin
  assert (select count(*) from public.laps) = 1, 'vê a volta partilhada';
  assert (select combustivel_kg from public.laps) is null;
  assert (select count(*) from public.lap_consumo) = 0, 'não vê o consumo';
end $$;
reset role;
rollback;

select 'Consumo da volta: todos os testes passaram' as resultado;
