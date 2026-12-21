-- Programas de treino 3.4: travagem, setup A/B e chuva (critérios medidos pela telemetria
-- guardada) e o programa do dia com eles no fim, só para quem tem os dados.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
-- Uma sessão com as voltas dadas (números; todas válidas a 90 000 ms com 3 microssetores, menos
-- as de `mas`, inválidas). Devolve o id.
create function pg_temp.sessao(u uuid, cond jsonb, nums int[], mas int[] default '{}') returns uuid language plpgsql as $$
declare s uuid := gen_random_uuid(); k int;
begin
  insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at)
  values (s, u, 'f1-25', 2026, 'pista:5', 'f1', 'treino', cond, now() - interval '1 day' + (select count(*) from public.sessions) * interval '1 second');
  foreach k in array nums loop
    insert into public.laps (session_id, user_id, numero, tempo_ms, valida, microsetores_ms)
    values (s, u, k, 90000, not (k = any (mas)), '{30000,30000,30000}');
  end loop;
  return s;
end $$;
-- Ponto de travagem numa curva, por volta (pela ordem dos números).
create function pg_temp.travagem(s uuid, c int, m real[]) returns void language plpgsql as $$
declare i int := 0; l record;
begin
  for l in select id, user_id from public.laps where session_id = s order by numero loop
    i := i + 1;
    if m[i] is not null then
      insert into public.corner_metrics (lap_id, user_id, curva, travagem_m) values (l.id, l.user_id, c, m[i]);
    end if;
  end loop;
end $$;
create function pg_temp.setups(s uuid, v jsonb[]) returns void language plpgsql as $$
declare i int := 0; l record;
begin
  for l in select id, user_id from public.laps where session_id = s order by numero loop
    i := i + 1;
    insert into public.lap_setups (lap_id, user_id, setup) values (l.id, l.user_id, v[i]);
  end loop;
end $$;
create function pg_temp.composto(s uuid, c int) returns void language plpgsql as $$
begin
  insert into public.lap_consumo (lap_id, user_id, combustivel_kg, composto)
  select id, user_id, 1.5, c from public.laps where session_id = s;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.sqlstate(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000450a1'), ('00000000-0000-0000-0000-0000000450a2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000450a1', 'P', 'P', '1990-01-01', 'prog_p'),
  ('00000000-0000-0000-0000-0000000450a2', 'Q', 'Q', '1990-01-01', 'prog_q');

-- Travagem.
do $$
declare u uuid := '00000000-0000-0000-0000-0000000450a2'; s uuid;
begin
  -- 5 voltas a travar 3 m mais tarde cada uma, mas a 3.ª não conta.
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5}', '{3}');
  perform pg_temp.travagem(s, 3, '{100,103,106,109,112}');
  assert public.programa_extra_na_sessao('travagem', s) is null, 'volta que não conta';
  -- Um passo de 0,5 m (menos de 1 m) e outra curva com só 9,5 m no total.
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5}');
  perform pg_temp.travagem(s, 3, '{100,100.5,105,108,111}');
  perform pg_temp.travagem(s, 4, '{200,203,206,209,209.5}');
  assert public.programa_extra_na_sessao('travagem', s) is null, 'passo pequeno / pouco no total';
  -- Números não seguidos (falta a 4).
  s := pg_temp.sessao(u, '{}', '{1,2,3,5,6}');
  perform pg_temp.travagem(s, 2, '{300,303,306,309,312}');
  assert public.programa_extra_na_sessao('travagem', s) is null, 'números não seguidos';
  -- Uma volta sem a curva no meio.
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5}');
  perform pg_temp.travagem(s, 2, '{300,303,null,309,312}');
  assert public.programa_extra_na_sessao('travagem', s) is null, 'volta sem a curva';
  -- Cumpre na janela 4–8 da curva 7 (10 m exatos), com 3 voltas de base a 50 m.
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5,6,7,8}');
  perform pg_temp.travagem(s, 7, '{50,50,50,51,53,55,57,61}');
  assert public.programa_extra_na_sessao('travagem', s) = '{"curva": 7, "ganho_m": 10.0}', 'cumpre';
  -- O mesmo bloco sem base (só as 5 voltas): não chega.
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5}');
  perform pg_temp.travagem(s, 7, '{51,53,55,57,61}');
  assert public.programa_extra_na_sessao('travagem', s) is null, 'sem base';
  -- Base antes e depois continua a travar no ponto novo (as voltas de depois não contam).
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5,6,7,8,9,10,11}');
  perform pg_temp.travagem(s, 3, '{100,100,100,101,103,106,109,112,112,112,112}');
  assert public.programa_extra_na_sessao('travagem', s) = '{"curva": 3, "ganho_m": 11.0}', 'continua no ponto novo';
  -- Base só depois do bloco: não chega.
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5,6,7,8}');
  perform pg_temp.travagem(s, 3, '{100,103,106,109,112,100,100,100}');
  assert public.programa_extra_na_sessao('travagem', s) is null, 'base só depois';
  -- Base com muito ruído (desvio ~7,7 m): 12 m de ganho não sai do ruído.
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5,6,7,8,9}');
  perform pg_temp.travagem(s, 7, '{100,112,94,106,100,103,106,109,112}');
  assert public.programa_extra_na_sessao('travagem', s) is null, 'dentro do ruído';
end $$;

-- Setup A/B.
do $$
declare
  u uuid := '00000000-0000-0000-0000-0000000450a2'; s uuid;
  x jsonb := '{"asa_frente": 5, "asa_tras": 5, "pneus_psi": {"fe": 23.5, "fd": 23.5}, "combustivel": 10}';
  y jsonb := '{"asa_frente": 6, "asa_tras": 5, "pneus_psi": {"fe": 23.5, "fd": 23.5}, "combustivel": 9.2}';
  z jsonb := '{"asa_frente": 6, "asa_tras": 6, "pneus_psi": {"fe": 23.5, "fd": 23.5}, "combustivel": 8}';
  w jsonb := '{"asa_frente": 5, "asa_tras": 5, "pneus_psi": {"fe": 24, "fd": 24}, "combustivel": 7}';
begin
  -- Uma só mudança (asa da frente; o combustível não conta), 3 + 3 voltas que contam.
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5,6}');
  perform pg_temp.setups(s, array[x, x, x, y, y, y]);
  assert public.programa_extra_na_sessao('setupAB', s) = '{"item": "asa_frente", "voltas_a": 3, "voltas_b": 3}', 'uma mudança';
  -- Duas mudanças: não.
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5,6}');
  perform pg_temp.setups(s, array[x, x, x, z, z, z]);
  assert public.programa_extra_na_sessao('setupAB', s) is null, 'duas mudanças';
  -- Só 2 voltas que contam com o segundo setup (a 6.ª não conta).
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5,6}', '{6}');
  perform pg_temp.setups(s, array[x, x, x, y, y, y]);
  assert public.programa_extra_na_sessao('setupAB', s) is null, 'só 2 voltas que contam';
  -- As pressões dos pneus contam como um item.
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5,6}');
  perform pg_temp.setups(s, array[w, w, w, x, x, x]);
  assert public.programa_extra_na_sessao('setupAB', s) ->> 'item' = 'pneus_psi', 'pressões';
  -- Um item a mais num dos setups também é uma mudança.
  s := pg_temp.sessao(u, '{}', '{1,2,3,4,5,6}');
  perform pg_temp.setups(s, array[x, x, x, x || '{"lastro": 2}', x || '{"lastro": 2}', x || '{"lastro": 2}']);
  assert public.programa_extra_na_sessao('setupAB', s) ->> 'item' = 'lastro', 'item a mais';
end $$;

-- Chuva.
do $$
declare u uuid := '00000000-0000-0000-0000-0000000450a2'; s uuid;
begin
  s := pg_temp.sessao(u, '{"inicio": "chuva-forte"}', '{1,2,3,4,5}');
  assert public.programa_extra_na_sessao('chuva', s) = '{"voltas": 5}', 'começou com chuva, sem composto';
  s := pg_temp.sessao(u, '{"inicio": "chuva-fraca"}', '{1,2,3,4,5}');
  perform pg_temp.composto(s, 16);
  assert public.programa_extra_na_sessao('chuva', s) is null, 'chuva no início mas com slicks';
  s := pg_temp.sessao(u, '{"inicio": "seco"}', '{1,2,3,4,5}');
  perform pg_temp.composto(s, 7);
  assert public.programa_extra_na_sessao('chuva', s) = '{"voltas": 5}', 'intermédios';
  s := pg_temp.sessao(u, '{"inicio": "chuva-forte"}', '{1,2,3,4}');
  assert public.programa_extra_na_sessao('chuva', s) is null, 'só 4 voltas';
  s := pg_temp.sessao(u, '{"inicio": "seco"}', '{1,2,3,4,5}');
  assert public.programa_extra_na_sessao('chuva', s) is null, 'seco';
end $$;

-- Programa do dia: P fez os 5 primeiros numa sessão de 10 voltas iguais (pneus não conta: sem
-- consumo). Sem dados dos novos: 'feitos', como antes.
select pg_temp.sessao('00000000-0000-0000-0000-0000000450a1', '{}', '{1,2,3,4,5,6,7,8,9,10}');
select pg_temp.as_user('00000000-0000-0000-0000-0000000450a1');
do $$ begin
  assert public.meu_programa_do_dia() = 'feitos', 'sem dados dos novos';
  assert (select bool_and(not disponivel) from public.meus_programas_extra()), 'nenhum disponível';
end $$;
reset role;
-- Com pontos de travagem (sem cumprir): travagem.
do $$
declare s uuid := pg_temp.sessao('00000000-0000-0000-0000-0000000450a1', '{}', '{1,2,3,4,5}');
begin
  perform pg_temp.travagem(s, 1, '{100,100,100,100,100}');
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000450a1');
do $$ begin
  assert public.meu_programa_do_dia() = 'travagem', 'travagem';
  assert (select disponivel and sessao is null from public.meus_programas_extra() where programa = 'travagem'), 'travagem por fazer';
end $$;
reset role;
-- Cumpre a travagem e tem setups: setupAB. A condição "seco" guardada não torna a chuva
-- disponível (os outros jogos mandam sempre "seco"); só o consumo medido.
do $$
declare
  p uuid := '00000000-0000-0000-0000-0000000450a1';
  s uuid := pg_temp.sessao(p, '{"inicio": "seco"}', '{1,2,3,4,5,6,7,8,9}');
begin
  perform pg_temp.travagem(s, 2, '{300,300,300,300,303,306,309,312,315}');
  perform pg_temp.setups(s, array_fill('{"asa_frente": 5}'::jsonb, array[9]));
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000450a1');
do $$ begin
  assert public.meu_programa_do_dia() = 'setupAB', 'setupAB';
  assert (select detalhe = '{"curva": 2, "ganho_m": 12.0}' and pista = 'pista:5' and jogo = 'f1-25'
          from public.meus_programas_extra() where programa = 'travagem'), 'travagem feita, com o detalhe';
end $$;
reset role;
do $$
declare s uuid := pg_temp.sessao('00000000-0000-0000-0000-0000000450a1', '{}', '{1,2,3,4,5,6}');
begin
  perform pg_temp.setups(s, array['{"asa_frente": 5}', '{"asa_frente": 5}', '{"asa_frente": 5}',
                                  '{"asa_frente": 4}', '{"asa_frente": 4}', '{"asa_frente": 4}']::jsonb[]);
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000450a1');
do $$ begin
  assert public.meu_programa_do_dia() = 'feitos', 'sem consumo: a chuva não se sugere';
  assert (select not disponivel from public.meus_programas_extra() where programa = 'chuva'), 'chuva sem dados';
  assert (select count(*) from public.meus_programas_extra() where sessao is not null) = 2, 'travagem e setupAB feitos';
  -- As funções internas não se chamam de fora.
  assert pg_temp.sqlstate($q$select public.programa_extra_na_sessao('chuva', gen_random_uuid())$q$) = '42501', 'interna';
  assert pg_temp.sqlstate($q$select public.programa_extra_disponivel(auth.uid(), 'chuva')$q$) = '42501', 'interna 2';
end $$;
reset role;
-- Q não vê os programas de P, e sem sessão não há lista.
select pg_temp.as_user('00000000-0000-0000-0000-0000000450a2');
do $$ begin
  assert (select count(*) from public.meus_programas_extra() where sessao is not null) = 3, 'os de Q (dele)';
  assert (select disponivel from public.meus_programas_extra() where programa = 'chuva'), 'Q tem consumo: chuva disponível';
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.meus_programas_extra()$q$) = '42501', 'anon';
end $$;
reset role;
rollback;
