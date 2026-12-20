-- Biblioteca no site: filtros, ordem e só o nome público do autor.
\set ON_ERROR_STOP on

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000b8'), ('00000000-0000-0000-0000-0000000000b9');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000b8', 'Rui', 'R', '1990-01-01', 'rui_set'),
  ('00000000-0000-0000-0000-0000000000b9', 'Ana', 'A', '1990-01-01', 'ana_set');
insert into public.public_setups (user_id, jogo, carro, pista, condicao, tipo, valores, avaliacao_media, copias) values
  ('00000000-0000-0000-0000-0000000000b8', 'f1-25', 'f1', 'pista:5', 'seco', 'corrida', '{"asa_frente": 30}', 4.5, 3),
  ('00000000-0000-0000-0000-0000000000b9', 'f1-25', 'f1', 'pista:5', 'chuva-forte', 'qualificacao', '{"asa_frente": 40}', 3.0, 9),
  ('00000000-0000-0000-0000-0000000000b9', 'f1-25', 'f1', 'pista:7', 'seco', 'corrida', '{"asa_frente": 20}', 0, 0);

set local role anon;
do $$
declare r record;
begin
  assert (select count(*) from public.biblioteca_setups('f1-25')) = 3;
  assert (select count(*) from public.biblioteca_setups('f1-25', 'pista:5')) = 2;
  select * into strict r from public.biblioteca_setups('f1-25', 'pista:5', 'seco');
  assert r.autor = 'rui_set' and r.copias = 3, format('%s', r);
  assert (select autor from public.biblioteca_setups('f1-25', p_ordem => 'copias') limit 1) = 'ana_set';
  assert (select avaliacao_media from public.biblioteca_setups('f1-25', p_ordem => 'avaliacao') limit 1) = 4.5;
  assert (select count(*) from public.biblioteca_setups('f1-25', p_limite => 1)) = 1;
  assert (select count(*) from public.biblioteca_setups('iracing')) = 0;
end $$;
reset role;
rollback;

select 'Biblioteca (lista): todos os testes passaram' as resultado;
