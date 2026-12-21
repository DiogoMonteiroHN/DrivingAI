-- Biblioteca (2.8, A5): temperatura da sessão vs indicada pelo piloto, licença do autor só
-- quando a mostra publicamente, filtro por intervalo e limite de 10 setups novos em 24 h.
\set ON_ERROR_STOP on

create function pg_temp.codigo(q text) returns text language plpgsql as $$
begin
  execute q;
  return 'ok';
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.codigo(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000042b1'), ('00000000-0000-0000-0000-0000000042b2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000042b1', 'Tânia', 'T', '1990-01-01', 'tania_t'),
  ('00000000-0000-0000-0000-0000000042b2', 'Rui', 'R', '1990-01-01', 'rui_r');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico in ('tania_t', 'rui_r');
insert into public.licenses (user_id, nivel) values
  ('00000000-0000-0000-0000-0000000042b1', 'nacional'), ('00000000-0000-0000-0000-0000000042b2', 'elite');
-- A Tânia mostra a licença; o Rui não.
insert into public.public_profile_settings (user_id, mostrar_licenca) values
  ('00000000-0000-0000-0000-0000000042b1', true), ('00000000-0000-0000-0000-0000000042b2', false);
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
  ('00000000-0000-0000-0000-0000000042e1', '00000000-0000-0000-0000-0000000042b1', 'f1-25', 2026, 'pista:7', 'f1', 'corrida',
   '{"inicio": "seco", "temperatura_pista": 38}'),
  ('00000000-0000-0000-0000-0000000042e2', '00000000-0000-0000-0000-0000000042b2', 'f1-25', 2026, 'pista:7', 'f1', 'corrida',
   '{"inicio": "seco"}');
commit;

-- A Tânia: a sessão tem 38 °C; pede 20 °C, fica 38 da sessão.
begin;
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000042b1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000042b1"}', true);
end $$;
set local role authenticated;
insert into public.laps (session_id, numero, tempo_ms, valida, setup)
  select '00000000-0000-0000-0000-0000000042e1', n, 90000 + n, true, '{"asa_frente": 30}' from generate_series(1, 11) n;
insert into public.public_setups (jogo, carro, pista, condicao, temperatura_pista, tipo, valores, lap_id)
  select 'f1-25', 'f1', 'pista:7', 'seco', 20, 'corrida', '{"asa_frente": 30}', l.id
    from public.laps l where l.session_id = '00000000-0000-0000-0000-0000000042e1' and l.numero = 1;
do $$ declare r record; begin
  select * into strict r from public.setup_publico((select id from public.public_setups where tempo_ms = 90001));
  assert r.temperatura_pista = 38 and r.temperatura_origem = 'sessao', format('temperatura da sessão: %s', r);
  assert r.autor_licenca = 'nacional', 'licença pública';
  -- Mudar a temperatura à mão não muda a da sessão.
  update public.public_setups set temperatura_pista = 10 where tempo_ms = 90001;
  assert (select temperatura_pista from public.public_setups where tempo_ms = 90001) = 38;
  -- Desligar a volta não muda de onde veio a temperatura.
  update public.public_setups set lap_id = null where tempo_ms = 90001;
  assert (select temperatura_origem from public.public_setups where temperatura_pista = 38 and tempo_ms is null) = 'sessao', 'origem mantida';
  -- Mais 9 (10 ao todo) passam; o 11.º é recusado com SL001.
  insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores, lap_id)
    select 'f1-25', 'f1', 'pista:7', 'seco', 'corrida', '{"asa_frente": 30}', l.id
      from public.laps l where l.session_id = '00000000-0000-0000-0000-0000000042e1' and l.numero between 2 and 10;
  assert (select count(*) from public.public_setups) = 10;
  assert pg_temp.codigo($q$insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores, lap_id)
    select 'f1-25', 'f1', 'pista:7', 'seco', 'corrida', '{"asa_frente": 30}', l.id
      from public.laps l where l.session_id = '00000000-0000-0000-0000-0000000042e1' and l.numero = 11$q$) = 'SL001', 'limite';
  -- Apagar não devolve a vez.
  delete from public.public_setups where tempo_ms = 90010;
  assert pg_temp.codigo($q$insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores, lap_id)
    select 'f1-25', 'f1', 'pista:7', 'seco', 'corrida', '{"asa_frente": 30}', l.id
      from public.laps l where l.session_id = '00000000-0000-0000-0000-0000000042e1' and l.numero = 11$q$) = 'SL001', 'apagar não conta';
  assert pg_temp.codigo('select * from public.setups_criados') = '42501', 'contagem fechada';
end $$;
commit;

-- O Rui: sessão sem temperatura; indica 45 (fica "piloto"); fora do intervalo é recusado.
begin;
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000042b2', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000042b2"}', true);
end $$;
set local role authenticated;
insert into public.laps (session_id, numero, tempo_ms, valida, setup) values
  ('00000000-0000-0000-0000-0000000042e2', 1, 95000, true, '{"asa_frente": 25}'),
  ('00000000-0000-0000-0000-0000000042e2', 2, 95500, true, '{"asa_frente": 25}');
insert into public.public_setups (jogo, carro, pista, condicao, temperatura_pista, tipo, valores, lap_id)
  select 'f1-25', 'f1', 'pista:7', 'seco', 45, 'qualificacao', '{"asa_frente": 25}', l.id
    from public.laps l where l.session_id = '00000000-0000-0000-0000-0000000042e2' and l.numero = 1;
do $$ declare r record; begin
  select * into strict r from public.setup_publico((select id from public.public_setups where tempo_ms = 95000));
  assert r.temperatura_pista = 45 and r.temperatura_origem = 'piloto', 'indicada pelo piloto';
  assert r.autor_licenca is null, 'licença escondida';
  assert pg_temp.codigo($q$insert into public.public_setups (jogo, carro, pista, condicao, temperatura_pista, tipo, valores, lap_id)
    select 'f1-25', 'f1', 'pista:7', 'seco', 90, 'qualificacao', '{"asa_frente": 25}', l.id
      from public.laps l where l.session_id = '00000000-0000-0000-0000-0000000042e2' and l.numero = 2$q$) = '23514', 'fora do intervalo';
  -- Sem temperatura: fica sem origem.
  insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores, lap_id)
    select 'f1-25', 'f1', 'pista:7', 'seco', 'qualificacao', '{"asa_frente": 25}', l.id
      from public.laps l where l.session_id = '00000000-0000-0000-0000-0000000042e2' and l.numero = 2;
  assert (select temperatura_origem from public.setup_publico((select id from public.public_setups where tempo_ms = 95500))) is null;
end $$;
commit;

-- Visitante sem conta: lista e filtro por intervalo.
begin;
set local role anon;
do $$ begin
  assert (select count(*) from public.biblioteca_setups('f1-25', 'pista:7')) = 11;
  assert (select count(*) from public.biblioteca_setups('f1-25', 'pista:7', p_temp_min => 40::smallint)) = 1, '>= 40';
  assert (select count(*) from public.biblioteca_setups('f1-25', 'pista:7', p_temp_min => 35::smallint, p_temp_max => 40::smallint)) = 9, '35–40';
  assert (select count(*) from public.biblioteca_setups('f1-25', 'pista:7') where autor = 'rui_r' and autor_licenca is not null) = 0;
  assert (select count(*) from public.biblioteca_setups('f1-25', 'pista:7') where autor = 'tania_t' and autor_licenca = 'nacional') = 9;
end $$;
rollback;

-- Limpa (outros testes contam as linhas da biblioteca).
delete from auth.users where id in ('00000000-0000-0000-0000-0000000042b1', '00000000-0000-0000-0000-0000000042b2');
delete from public.profiles where id in ('00000000-0000-0000-0000-0000000042b1', '00000000-0000-0000-0000-0000000042b2');
do $$ begin
  assert (select count(*) from public.public_setups where carro = 'f1' and pista = 'pista:7') = 0, 'limpo';
end $$;

select 'ok 420_biblioteca_temperatura';
