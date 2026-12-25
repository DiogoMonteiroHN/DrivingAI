-- Extras da volta e concorrentes (20261220058000, contrato em docs/formatos/EXTRAS-DA-VOLTA.md):
-- só o dono lê e escreve (nem colegas, nem o dono da equipa, nem com a volta aberta ou o duelo
-- ligado, nem o Super Admin); o ficheiro só para uma volta que existe, com tetos; JSON fechado e
-- dentro dos limites; apagar a volta, a sessão e a conta; exportação e custos. Os concorrentes nascem
-- desligados: aí a base de dados recusa o quadro e o resto dos extras entra na mesma. Nada entra
-- antes de o piloto aceitar a Política de Privacidade que fala disto: a resposta é "mais tarde".
\set ON_ERROR_STOP on

create function pg_temp.como(u uuid, aal text default 'aal1') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal, 'session_id', u,
    'amr', json_build_array(json_build_object('method', 'otp', 'timestamp', extract(epoch from now())::bigint - 5)))::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.codigo(q text) returns text language plpgsql as $$
begin
  execute q;
  return 'ok';
exception when others then
  return sqlstate || ' ' || sqlerrm;
end $$;
-- Quantas linhas mudou ou apagou.
create function pg_temp.linhas(q text) returns int language plpgsql as $$
declare n int;
begin
  execute q;
  get diagnostics n = row_count;
  return n;
end $$;
-- Enviar um ficheiro como a app: 'ok' ou o código do erro. Não grava (só confere).
create function pg_temp.envia(p_nome text, p_grava boolean default false) returns text language plpgsql as $$
begin
  insert into storage.objects (bucket_id, name, metadata) values ('telemetria', p_nome, '{"size": 20000}');
  if not p_grava then raise exception 'desfazer' using errcode = 'UNDO0'; end if;
  return 'ok';
exception
  when sqlstate 'UNDO0' then return 'ok';
  when others then return sqlstate || ' ' || sqlerrm;
end $$;
grant execute on function pg_temp.como(uuid, text), pg_temp.codigo(text), pg_temp.linhas(text), pg_temp.envia(text, boolean) to public;

-- ---------------------------------------------------------------------------------------
-- 1. Os JSON do contrato, à letra, e o que se recusa.
create temp table ex (nome text primary key, j jsonb);
insert into ex values ('carro', '{
  "v": 1,
  "boxes": false,
  "ini": {
    "comp": 17, "comp_real": 19, "idade": 4, "comb_kg": 61.42, "ers_mj": 3.91,
    "desg": [5.12, 5.3, 6.01, 5.77], "trav": [0, 0, 1, 1], "bolhas": [0, 0, 0, 0],
    "asa_fe": 0, "asa_fd": 0, "asa_t": 0, "fundo": 0, "difusor": 0, "lateral": 0,
    "caixa": 2, "motor": 1, "ice": 12, "mguh": 8, "mguk": 7, "es": 5, "ce": 6, "tc": 9,
    "avarias": 0
  },
  "fim": {
    "comp": 17, "comp_real": 19, "idade": 5, "comb_kg": 59.98, "ers_mj": 3.2,
    "desg": [6.48, 6.7, 7.52, null], "trav": [0, 0, 1, 1], "bolhas": [0, 0, 0, 0],
    "asa_fe": 4, "asa_fd": 0, "asa_t": 0, "fundo": 0, "difusor": 0, "lateral": 0,
    "caixa": 2, "motor": 1, "ice": 12, "mguh": 8, "mguk": 7, "es": 5, "ce": 6, "tc": 9,
    "avarias": 0
  },
  "ers_gasto_mj": 3.35, "ers_mguk_mj": 2.64, "rpm_max": 12480, "motor_max_c": 118,
  "pneu_max_c": [104, 105, 101, 100], "travao_max_c": [720, 731, 905, 911]
}'), ('quadro', '{
  "v": 1,
  "final": false,
  "carros": [
    {
      "carro": 0, "ia": false, "eu": true, "equipa": 478, "grelha": 3, "pos": 2, "estado": 2,
      "paragens": 0, "pen_s": 0, "avisos": 1,
      "voltas": {
        "t": [93120, 90514], "s1": [31200, 29880], "s2": [34020, 33344], "s3": [27900, 27290],
        "ok": [1, 1], "meta": [93120, 183634], "pos": [2, 2], "comp": [17, 17],
        "idade": [1, 2], "box": [0, 0], "pen": [0, 0]
      }
    },
    {
      "carro": 6, "ia": false, "equipa": 477, "grelha": 1, "pos": 1, "estado": 2,
      "paragens": 0, "pen_s": 0, "avisos": 0,
      "voltas": {
        "t": [91870, 90122], "s1": [30510, null], "s2": [33660, null], "s3": [27700, null],
        "ok": [1, 1], "meta": [91870, 181992], "pos": [1, 1], "comp": [16, 16],
        "idade": [1, 2], "box": [0, 0], "pen": [0, 0]
      }
    },
    {
      "carro": 11, "ia": true, "equipa": 484, "piloto": 112, "numero": 81, "grelha": 2,
      "pos": 3, "estado": 7, "voltas": { "t": [94055], "pos": [3], "comp": [17] }
    }
  ]
}');

-- Troca (ou põe) um valor num sítio do exemplo e diz se passa.
create function pg_temp.carro(caminho text, valor text) returns boolean language sql as $$
  select public.extras_carro_ok(jsonb_set(j, caminho::text[], valor::jsonb)) from ex where nome = 'carro' $$;
create function pg_temp.quadro(caminho text, valor text) returns boolean language sql as $$
  select public.sessao_concorrentes_ok(jsonb_set(j, caminho::text[], valor::jsonb)) from ex where nome = 'quadro' $$;

do $$
declare
  k text;
  x record;
begin
  assert (select public.extras_carro_ok(j) from ex where nome = 'carro'), 'o exemplo do contrato (carro)';
  assert (select public.sessao_concorrentes_ok(j) from ex where nome = 'quadro'), 'o exemplo do contrato (quadro)';
  assert public.extras_carro_ok('{"v":1,"boxes":false,"rpm_max":12480}'), 'o do pedido de envio';
  assert public.sessao_concorrentes_ok('{"v":1,"final":true,"carros":[{"carro":0,"ia":false,"eu":true}]}'), 'o do pedido de envio';

  -- Nunca dá erro, só falso.
  foreach k in array array['null', '1', '"x"', 'true', '[]', '{}', '[[1]]', '{"v":1}', '{"v":null,"boxes":null}',
                           '{"v":1,"boxes":false,"ini":null}', '{"v":1,"final":true,"carros":{}}', '{"v":1,"final":true,"carros":[]}',
                           '{"v":1,"final":true,"carros":[1]}', '{"v":1,"final":true,"carros":[null]}', '{"v":1,"final":true,"carros":[[{}]]}'] loop
    assert public.extras_carro_ok(k::jsonb) is false and public.sessao_concorrentes_ok(k::jsonb) is false, k;
  end loop;
  assert public.extras_carro_ok(null) is false and public.sessao_concorrentes_ok(null) is false, 'nulo';

  -- A linha do carro: [onde, valor, passa?].
  for x in select * from (values
      ('{v}', '2', false), ('{v}', '"1"', false), ('{boxes}', '1', false), ('{boxes}', 'true', true),
      ('{nome}', '"Fulano"', false), ('{ini,nome}', '1', false), ('{fim}', '[]', false), ('{fim}', '{}', true),
      ('{rpm_max}', '0', false), ('{rpm_max}', '1', true), ('{rpm_max}', '25000', true), ('{rpm_max}', '25001', false),
      ('{rpm_max}', '1200.5', false), ('{rpm_max}', '1e3', true), ('{rpm_max}', 'null', false), ('{rpm_max}', '"9000"', false),
      ('{motor_max_c}', '250', true), ('{motor_max_c}', '251', false),
      ('{pneu_max_c}', '[200, null, 1, 50]', true), ('{pneu_max_c}', '[201, 1, 1, 1]', false), ('{pneu_max_c}', '[0, 1, 1, 1]', false),
      ('{pneu_max_c}', '[1, 1, 1]', false), ('{pneu_max_c}', '[1, 1, 1, 1, 1]', false), ('{pneu_max_c}', '[1, [1], 1, 1]', false),
      ('{pneu_max_c}', '[1, "1", 1, 1]', false), ('{pneu_max_c}', '[1, true, 1, 1]', false), ('{pneu_max_c}', '100', false),
      ('{travao_max_c}', '[2000, 1, 1, 1]', true), ('{travao_max_c}', '[2001, 1, 1, 1]', false),
      ('{ers_mguh_mj}', '40', true), ('{ers_mguh_mj}', '40.01', false), ('{ers_mguh_mj}', '-0.01', false),
      ('{ini,comb_kg}', '500', true), ('{ini,comb_kg}', '500.1', false), ('{ini,ers_mj}', '10', true), ('{ini,ers_mj}', '10.1', false),
      ('{ini,desg}', '[0, 100, 33.333, null]', true), ('{ini,desg}', '[0, 100.1, 3, 3]', false), ('{ini,trav}', '[0.5, 0, 0, 0]', false),
      ('{fim,comp}', '0', false), ('{fim,comp}', '255', true), ('{fim,comp}', '256', false), ('{fim,idade}', '201', false),
      ('{fim,asa_fe}', '101', false), ('{fim,tc}', '100', true), ('{fim,avarias}', '15', true), ('{fim,avarias}', '16', false),
      ('{ini,ini}', '{}', false)
    ) t (onde, valor, passa) loop
    assert pg_temp.carro(x.onde, x.valor) is not distinct from x.passa, format('carro %s = %s', x.onde, x.valor);
  end loop;
  assert (select not public.extras_carro_ok(j - 'v') and not public.extras_carro_ok(j - 'boxes') and public.extras_carro_ok(j - 'ini' - 'fim')
          from ex where nome = 'carro'), 'obrigatórias';

  -- O quadro.
  for x in select * from (values
      ('{v}', '2', false), ('{final}', '1', false), ('{final}', 'true', true), ('{sessao}', '1', false),
      ('{carros,0,carro}', '23', true), ('{carros,0,carro}', '24', false), ('{carros,0,carro}', '-1', false), ('{carros,0,carro}', '6', false),
      ('{carros,0,carro}', '6.0', false), ('{carros,0,ia}', '0', false), ('{carros,0,eu}', 'false', false), ('{carros,1,eu}', 'true', false),
      ('{carros,0,nome}', '"Fulano"', false), ('{carros,0,voltas,nome}', '["Fulano"]', false),
      -- Pessoas: sem número de corrida nem identificação de piloto.
      ('{carros,0,numero}', '44', false), ('{carros,1,piloto}', '9', false), ('{carros,2,numero}', '255', true), ('{carros,2,numero}', '256', false),
      ('{carros,2,ia}', 'false', false), ('{carros,2,piloto}', '1000', false),
      ('{carros,0,equipa}', '999', true), ('{carros,0,equipa}', '1000', false), ('{carros,0,pos}', '0', false), ('{carros,0,pos}', '25', false),
      ('{carros,0,grelha}', '25', false), ('{carros,0,estado}', '1', false), ('{carros,0,estado}', '8', false), ('{carros,0,paragens}', '100', false),
      ('{carros,0,pen_s}', '256', false), ('{carros,0,avisos}', '256', false), ('{carros,0,pos}', 'null', false),
      ('{carros,0,voltas}', '[]', false), ('{carros,0,voltas}', '{}', true),
      ('{carros,0,voltas,t}', '[]', false), ('{carros,0,voltas,t}', '[null, 1, 3600000]', true), ('{carros,0,voltas,t}', '[0]', false),
      ('{carros,0,voltas,t}', '[3600001]', false), ('{carros,0,voltas,t}', '[90000.5]', false), ('{carros,0,voltas,t}', '["90000"]', false),
      ('{carros,0,voltas,t}', '[90000, [90000]]', false), ('{carros,0,voltas,t}', '[{}]', false), ('{carros,0,voltas,t}', '90000', false),
      ('{carros,0,voltas,ok}', '[2]', false), ('{carros,0,voltas,ok}', '[true]', false), ('{carros,0,voltas,meta}', '[86400000]', true),
      ('{carros,0,voltas,meta}', '[86400001]', false), ('{carros,0,voltas,pos}', '[25]', false), ('{carros,0,voltas,comp}', '[0]', false),
      ('{carros,0,voltas,idade}', '[201]', false), ('{carros,0,voltas,box}', '[100]', false), ('{carros,0,voltas,pen}', '[256]', false)
    ) t (onde, valor, passa) loop
    assert pg_temp.quadro(x.onde, x.valor) is not distinct from x.passa, format('quadro %s = %s', x.onde, x.valor);
  end loop;
  assert pg_temp.quadro('{carros,0,voltas,t}', (select jsonb_agg(90000) from generate_series(1, 100))::text), '100 voltas';
  assert not pg_temp.quadro('{carros,0,voltas,t}', (select jsonb_agg(90000) from generate_series(1, 101))::text), '101 voltas';
end $$;

-- O maior quadro possível a sério (24 carros, 100 voltas) cabe; 25 carros não. Números escritos
-- para ficarem enormes em texto ("0e-16383" são 16 KB) recusam-se sem se montar o texto todo.
create function pg_temp.cheio(carros int, voltas int, valor text default null) returns jsonb language sql as $$
  select jsonb_build_object('v', 1, 'final', true, 'carros', jsonb_agg(jsonb_build_object('carro', c, 'ia', true, 'equipa', 484, 'voltas',
    (select jsonb_object_agg(k.k, to_jsonb(array_fill(coalesce(valor, k.v)::numeric, array[voltas])))
     from (values ('t', '103120'), ('s1', '31200'), ('s2', '34020'), ('s3', '37900'), ('ok', '1'), ('meta', '10312000'), ('pos', '22'),
                  ('comp', '17'), ('idade', '30'), ('box', '1'), ('pen', '10')) k (k, v)))))
  from generate_series(0, carros - 1) c
$$;
do $$
declare
  t timestamptz;
  q jsonb := pg_temp.cheio(24, 100);
begin
  assert length(q::text) < 262144 and public.sessao_concorrentes_ok(q), 'o maior quadro: ' || length(q::text);
  assert not public.sessao_concorrentes_ok(pg_temp.cheio(25, 1)), '25 carros';
  t := clock_timestamp();
  -- Os zeros servem em meta, idade, box, pen e ok; nas outras listas ficam 1.
  assert public.sessao_concorrentes_ok(jsonb_set(pg_temp.cheio(24, 100, '1'), '{carros,0,voltas,meta}', '[0e-16383]')), 'um só passa';
  assert not public.sessao_concorrentes_ok(jsonb_set(pg_temp.cheio(24, 100, '1'), '{carros,0,voltas,meta}',
    (select jsonb_agg('0e-16383'::numeric) from generate_series(1, 100)))), 'texto grande demais';
  assert not public.sessao_concorrentes_ok(pg_temp.cheio(24, 100, '1e130000')), 'números enormes';
  assert not public.extras_carro_ok('{"v":1,"boxes":false,"ers_gasto_mj":0e-16383}'), 'texto grande demais (carro)';
  assert not public.extras_carro_ok(jsonb_build_object('v', 1, 'boxes', false, 'x', repeat('x', 100000)));
  assert clock_timestamp() - t < interval '10 seconds', 'a conferência é lenta: ' || (clock_timestamp() - t);
end $$;

-- ---------------------------------------------------------------------------------------
-- 2. Permissões e bucket.
do $$
declare f text;
begin
  assert (select (public, file_size_limit, allowed_mime_types) = (false, 524288::bigint, array['application/zstd', 'application/octet-stream'])
          from storage.buckets where id = 'telemetria'), 'o bucket';
  foreach f in array array['public.pode_enviar_telemetria(text, text)', 'public.telemetria_teto_global()', 'public.extras_campos_ok(jsonb, jsonb)',
      'public.extras_carro_ok(jsonb)', 'public.sessao_concorrentes_ok(jsonb)', 'public.ficheiros_da_conta(uuid, int)', 'public.exportar_resumo()',
      'public.exportar_meus_dados(text, int)', 'public.custos_por_piloto(date, date)', 'public.admin_metricas()',
      'public.extras_concorrentes()', 'public.definir_extras_concorrentes(boolean)', 'public.admin_extras()'] loop
    assert not has_function_privilege('anon', f, 'execute'), 'anon executa ' || f;
  end loop;
  -- O interruptor: ninguém lhe toca diretamente, e nasce desligado.
  assert not has_table_privilege('anon', 'public.extras_config', 'select, insert, update, delete, truncate')
     and not has_table_privilege('authenticated', 'public.extras_config', 'select, insert, update, delete, truncate')
     and not has_any_column_privilege('authenticated', 'public.extras_config', 'select, insert, update'), 'extras_config aberta';
  assert (select relrowsecurity from pg_class where oid = 'public.extras_config'::regclass), 'RLS em extras_config';
  assert (select count(*) from public.extras_config) = 1 and not public.extras_concorrentes(), 'os concorrentes nascem desligados';
  assert not has_function_privilege('authenticated', 'public.telemetria_teto_global()', 'execute');
  assert not has_function_privilege('authenticated', 'public.ficheiros_da_conta(uuid, int)', 'execute');
  assert has_function_privilege('service_role', 'public.ficheiros_da_conta(uuid, int)', 'execute');
  assert public.telemetria_teto_global() = 300 * 1024 * 1024;
  -- A versão mínima e quem a aceitou: só por dentro (diriam a um piloto o que outro aceitou).
  foreach f in array array['public.extras_versao_minima()', 'public.extras_aceites(uuid)', 'public.extras_exigir_aceitacao()'] loop
    assert not has_function_privilege('anon', f, 'execute') and not has_function_privilege('authenticated', f, 'execute'), 'aberta: ' || f;
  end loop;
  assert public.extras_versao_minima() ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' and to_char(public.extras_versao_minima()::date, 'YYYY-MM-DD') = public.extras_versao_minima(), 'a versão mínima tem de ser uma data';
  -- O piloto não escreve o dono nem a data, e não muda uma linha de extras.
  foreach f in array array['lap_extras', 'sessao_concorrentes'] loop
    assert not has_table_privilege('anon', 'public.' || f, 'select, insert, update, delete, truncate'), 'anon em ' || f;
    assert not has_any_column_privilege('anon', 'public.' || f, 'select, insert, update'), 'anon em ' || f;
    assert not has_table_privilege('authenticated', 'public.' || f, 'truncate, trigger, references');
    assert not has_column_privilege('authenticated', 'public.' || f, 'user_id', 'insert, update');
    assert not has_column_privilege('authenticated', 'public.' || f, 'criado_em', 'insert, update');
    assert (select relrowsecurity from pg_class where oid = ('public.' || f)::regclass), 'RLS em ' || f;
  end loop;
  assert not has_any_column_privilege('authenticated', 'public.lap_extras', 'update');
end $$;

-- ---------------------------------------------------------------------------------------
-- 3. Quem vê e quem escreve. O Bruno é o dono dos dados; a Ana é a dona da equipa dele (a
--    "treinadora": não há outro papel) e partilham o duelo; o Duarte é de fora; a Eva é Super Admin.
begin;
insert into auth.users (id, email) values
  ('00000000-0000-4000-8000-0000000630a0', 'ana.extras@exemplo.pt'), ('00000000-0000-4000-8000-0000000630b0', 'bruno.extras@exemplo.pt'),
  ('00000000-0000-4000-8000-0000000630d0', 'duarte.extras@exemplo.pt'), ('00000000-0000-4000-8000-0000000630e0', 'eva.extras@exemplo.pt');
insert into auth.sessions (id, user_id) select id, id from auth.users where email like '%.extras@exemplo.pt';
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-4000-8000-0000000630a0', 'Ana', 'X', '1990-01-01', 'ana_extras'),
  ('00000000-0000-4000-8000-0000000630b0', 'Bruno', 'X', '1990-01-01', 'bruno_extras'),
  ('00000000-0000-4000-8000-0000000630d0', 'Duarte', 'X', '1990-01-01', 'duarte_extras'),
  ('00000000-0000-4000-8000-0000000630e0', 'Eva', 'X', '1990-01-01', 'eva_extras');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico like '%\_extras';
insert into public.super_admins (user_id) values ('00000000-0000-4000-8000-0000000630e0');
insert into public.teams (id, nome, owner_id) values ('00000000-0000-4000-8000-0000000630f0', 'Equipa X', '00000000-0000-4000-8000-0000000630a0');
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-4000-8000-0000000630f0', '00000000-0000-4000-8000-0000000630a0', 'dono', now() - interval '1 hour'),
  ('00000000-0000-4000-8000-0000000630f0', '00000000-0000-4000-8000-0000000630b0', 'membro', now() - interval '1 hour');
insert into public.duelo_partilha (team_id, user_id) values
  ('00000000-0000-4000-8000-0000000630f0', '00000000-0000-4000-8000-0000000630a0'),
  ('00000000-0000-4000-8000-0000000630f0', '00000000-0000-4000-8000-0000000630b0');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
  ('00000000-0000-4000-8000-0000000630a1', '00000000-0000-4000-8000-0000000630a0', 'f1-25', 2026, 'pista:3', 'f1', 'corrida', '{"inicio":"seco"}'),
  ('00000000-0000-4000-8000-0000000630b1', '00000000-0000-4000-8000-0000000630b0', 'f1-25', 2026, 'pista:3', 'f1', 'corrida', '{"inicio":"seco"}'),
  ('00000000-0000-4000-8000-0000000630b2', '00000000-0000-4000-8000-0000000630b0', 'f1-25', 2026, 'pista:3', 'f1', 'treino', '{"inicio":"seco"}');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-4000-8000-0000000630a1', '00000000-0000-4000-8000-0000000630a0', 1, 91000, true),
  ('00000000-0000-4000-8000-0000000630b1', '00000000-0000-4000-8000-0000000630b0', 0, null, false),
  ('00000000-0000-4000-8000-0000000630b1', '00000000-0000-4000-8000-0000000630b0', 1, 90000, true),
  ('00000000-0000-4000-8000-0000000630b1', '00000000-0000-4000-8000-0000000630b0', 2, 90500, true),
  ('00000000-0000-4000-8000-0000000630b1', '00000000-0000-4000-8000-0000000630b0', 3, 90600, true),
  ('00000000-0000-4000-8000-0000000630b2', '00000000-0000-4000-8000-0000000630b0', 1, 92000, true);

-- Sem a Política de Privacidade que fala dos extras (nunca aceitou nenhuma, ou só uma antiga): o
-- ficheiro, a linha e o quadro levam 'limite_envio' (PT429: a app guarda e volta a tentar), nunca uma
-- recusa definitiva, e nem o interruptor desligado a dá. As voltas normais entram na mesma.
create function pg_temp.extras_do_bruno() returns text[] language plpgsql as $$
declare
  p text := '00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/';
begin
  return array[pg_temp.envia(p || '1.zst'),
    pg_temp.codigo($q$do $x$ begin insert into public.lap_extras (session_id, numero, carro) values ('00000000-0000-4000-8000-0000000630b1', 1, '{"v":1,"boxes":false}')
      on conflict (session_id, numero) do nothing; raise exception 'entrou'; end $x$ $q$),
    pg_temp.codigo($q$do $x$ begin insert into public.sessao_concorrentes (session_id, dados) values ('00000000-0000-4000-8000-0000000630b1', '{"v":1,"final":false,"carros":[{"carro":0,"ia":false}]}')
      on conflict (session_id) do update set session_id = excluded.session_id, dados = excluded.dados; raise exception 'entrou'; end $x$ $q$)];
end $$;
grant execute on function pg_temp.extras_do_bruno() to public;
do $$
declare
  v text;
  mais_tarde text[] := array['PT429 limite_envio', 'PT429 limite_envio', 'PT429 limite_envio'];
  bruno uuid := '00000000-0000-4000-8000-0000000630b0';
begin
  -- A última não existe no calendário, mas passa na coluna: também tem de dar "mais tarde", nunca outro erro.
  foreach v in array array[null, '2026-12-22', to_char(public.extras_versao_minima()::date - 1, 'YYYY-MM-DD'), '2026-11-99'] loop
    update public.profiles set termos_versao = v where id = bruno;
    perform pg_temp.como(bruno);
    assert pg_temp.extras_do_bruno() = mais_tarde, format('com a versão %s: %s', v, pg_temp.extras_do_bruno());
    -- Um ficheiro que nunca vai poder entrar continua a ser recusado de vez.
    assert pg_temp.envia('00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/9.zst') like '42501%', 'volta que não existe';
    assert pg_temp.codigo($q$do $x$ begin insert into public.laps (session_id, numero, tempo_ms) values ('00000000-0000-4000-8000-0000000630b1', 7, 90000);
      insert into storage.objects (bucket_id, name, metadata) values ('laps', '00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/7.zst', '{"size": 50000}');
      raise exception 'entrou'; end $x$ $q$) = 'P0001 entrou', 'as voltas normais não dependem disto';
    reset role;
  end loop;
  -- O que o piloto não consegue enviar não gasta os limites do dia.
  assert not exists (select 1 from public.limites_pedidos where chave like any (array['extras:%0630b0', 'concorrentes:%0630b0', 'concorrentes-mudar:%0630b0'])), 'gastou o limite do dia';
  -- Aceita no site, com a app aberta: o pedido seguinte já entra (o quadro continua desligado: 403).
  perform pg_temp.como(bruno);
  perform public.aceitar_termos('2026-12-26');
  assert (pg_temp.extras_do_bruno())[1:2] = array['ok', 'P0001 entrou'] and (pg_temp.extras_do_bruno())[3] like '42501%', 'depois de aceitar: ' || pg_temp.extras_do_bruno()::text;
  reset role;
  -- O que a Ana aceita não vale para o Bruno; uma versão mais nova também serve.
  update public.profiles set termos_versao = case when id = bruno then null else public.extras_versao_minima() end where nome_publico like '%\_extras';
  perform pg_temp.como(bruno);
  assert pg_temp.extras_do_bruno() = mais_tarde, 'aceitou a Ana, entrou o Bruno';
  reset role;
  update public.profiles set termos_versao = '2099-01-01' where id = bruno;
  perform pg_temp.como(bruno);
  assert (pg_temp.extras_do_bruno())[1:2] = array['ok', 'P0001 entrou'], 'com uma versão mais nova';
  reset role;
  update public.profiles set termos_versao = public.extras_versao_minima() where nome_publico like '%\_extras';
end $$;

-- Desligado (como nasce): o quadro é recusado (403 para a app, que o deita fora); a linha do carro e o
-- ficheiro entram. Só o Super Admin com 2FA muda o interruptor, e fica na auditoria.
create function pg_temp.quadro_novo() returns text language sql as $$
  select pg_temp.codigo($q$insert into public.sessao_concorrentes (session_id, dados) values ('00000000-0000-4000-8000-0000000630b1', '{"v":1,"final":false,"carros":[{"carro":0,"ia":false,"eu":true}]}')
    on conflict (session_id) do update set dados = excluded.dados$q$) $$;
grant execute on function pg_temp.quadro_novo() to public;
do $$
declare
  u record;
begin
  for u in select * from (values ('00000000-0000-4000-8000-0000000630b0'::uuid, 'aal1'), ('00000000-0000-4000-8000-0000000630b0', 'aal2'),
                                 ('00000000-0000-4000-8000-0000000630e0', 'aal1')) t (id, aal) loop
    perform pg_temp.como(u.id, u.aal);
    assert public.extras_concorrentes() is false, 'a app tem de receber false';
    assert pg_temp.codigo('select public.definir_extras_concorrentes(true)') like '42501%', 'mudou sem ser Super Admin com 2FA';
    assert pg_temp.codigo('select public.admin_extras()') like '42501%', 'leu o espaço de todos';
    assert pg_temp.codigo('select 1 from public.extras_config') like '42501%' and pg_temp.codigo('update public.extras_config set concorrentes = true') like '42501%';
    reset role;
  end loop;
  perform pg_temp.como(null);
  assert pg_temp.codigo('select public.extras_concorrentes()') like '42501%', 'anónimo pergunta';
  reset role;
  perform pg_temp.como('00000000-0000-4000-8000-0000000630b0');
  assert pg_temp.quadro_novo() like '42501%', 'o quadro entrou com a parte desligada: ' || pg_temp.quadro_novo();
  assert pg_temp.envia('00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/1.zst') = 'ok', 'o ficheiro não depende do interruptor';
  assert pg_temp.codigo($q$do $x$ begin insert into public.lap_extras (session_id, numero, carro) values ('00000000-0000-4000-8000-0000000630b1', 1, '{"v":1,"boxes":false}');
    delete from public.lap_extras; end $x$ $q$) = 'ok', 'a linha do carro não depende do interruptor';
  reset role;

  perform pg_temp.como('00000000-0000-4000-8000-0000000630e0', 'aal2');
  assert public.admin_extras() = '{"bytes": 0, "teto": 314572800, "ficheiros": 0, "quadros": 0, "concorrentes": false}'::jsonb, public.admin_extras()::text;
  assert pg_temp.codigo('select public.definir_extras_concorrentes(null)') like '22023%';
  perform public.definir_extras_concorrentes(false);
  perform public.definir_extras_concorrentes(true);
  perform public.definir_extras_concorrentes(true);
  assert public.extras_concorrentes() and (public.admin_extras() ->> 'concorrentes')::boolean, 'não ligou';
  assert (select count(*) from public.admin_auditoria_lista(p_area => 'extras')) = 1, 'uma mudança, uma linha na auditoria';
  assert (select (antes, depois) = ('{"concorrentes": false}'::jsonb, '{"concorrentes": true}'::jsonb) from public.admin_auditoria_lista(p_area => 'extras'));
  reset role;
  -- Sem a linha conta como desligado; ligar volta a criá-la.
  delete from public.extras_config;
  assert public.extras_concorrentes() is false, 'sem linha';
  perform pg_temp.como('00000000-0000-4000-8000-0000000630e0', 'aal2');
  perform public.definir_extras_concorrentes(true);
  assert public.extras_concorrentes();
  reset role;
end $$;

-- Daqui para a frente, ligado.
-- O Bruno, como a app: linhas, ficheiros e quadro. Enviar a linha outra vez não faz nada (não é
-- erro); o quadro substitui-se.
select pg_temp.como('00000000-0000-4000-8000-0000000630b0');
do $$
declare
  linha text := $q$insert into public.lap_extras (session_id, numero, carro) values ('00000000-0000-4000-8000-0000000630b1', %s, %L) on conflict (session_id, numero) do nothing$q$;
  quadro text := $q$insert into public.sessao_concorrentes (session_id, dados) values ('00000000-0000-4000-8000-0000000630b1', %L)
    on conflict (session_id) do update set session_id = excluded.session_id, dados = excluded.dados$q$;
  pasta text := '00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/';
begin
  assert pg_temp.linhas(format(linha, 1, '{"v":1,"boxes":false,"rpm_max":12480}')) = 1;
  assert pg_temp.linhas(format(linha, 1, '{"v":1,"boxes":true}')) = 0, 'a segunda vez não faz nada';
  assert (select carro ->> 'rpm_max' from public.lap_extras) = '12480' and (select user_id from public.lap_extras) = auth.uid();
  assert pg_temp.linhas(format(linha, 2, '{"v":1,"boxes":false}')) = 1;
  assert pg_temp.codigo(format(linha, 3, '{"v":1,"boxes":false,"nome":"x"}')) like '23514%', 'JSON recusado: ' || pg_temp.codigo(format(linha, 3, '{"v":1,"boxes":false,"nome":"x"}'));
  assert pg_temp.codigo(format(linha, 9, '{"v":1,"boxes":false}')) like '42501%', 'volta que não existe';
  assert pg_temp.codigo($q$insert into public.lap_extras (session_id, numero, carro) values ('00000000-0000-4000-8000-0000000630a1', 1, '{"v":1,"boxes":false}')$q$) like '42501%', 'volta da Ana';
  assert pg_temp.codigo($q$insert into public.lap_extras (session_id, numero, user_id, carro) values ('00000000-0000-4000-8000-0000000630b1', 3, '00000000-0000-4000-8000-0000000630a0', '{"v":1,"boxes":false}')$q$) like '42501%', 'em nome de outro';
  assert pg_temp.codigo($q$update public.lap_extras set carro = '{"v":1,"boxes":true}'$q$) like '42501%', 'mudar a linha';

  assert pg_temp.linhas(format(quadro, '{"v":1,"final":false,"carros":[{"carro":0,"ia":false,"eu":true}]}')) = 1;
  assert pg_temp.linhas(format(quadro, '{"v":1,"final":true,"carros":[{"carro":0,"ia":false,"eu":true}]}')) = 1;
  assert (select dados ->> 'final' from public.sessao_concorrentes) = 'true', 'fica o mais recente';
  assert pg_temp.codigo(format(quadro, '{"v":1,"final":true,"carros":[{"carro":0,"ia":false,"numero":44}]}')) like '23514%', 'número de uma pessoa';
  assert pg_temp.codigo($q$insert into public.sessao_concorrentes (session_id, dados) values ('00000000-0000-4000-8000-0000000630a1', '{"v":1,"final":true,"carros":[{"carro":0,"ia":false}]}')$q$) like '42501%', 'sessão da Ana';
  assert pg_temp.codigo($q$update public.sessao_concorrentes set session_id = '00000000-0000-4000-8000-0000000630a1'$q$) like '42501%', 'mudar para a sessão da Ana';
  assert pg_temp.codigo($q$update public.sessao_concorrentes set user_id = '00000000-0000-4000-8000-0000000630a0'$q$) like '42501%', 'mudar o dono';

  -- Ficheiros: só o caminho exato de uma volta sua que existe.
  assert pg_temp.envia(pasta || '0.zst', true) = 'ok', pg_temp.envia(pasta || '0.zst');
  assert pg_temp.envia(pasta || '1.zst', true) = 'ok', 'o seu ficheiro';
  assert pg_temp.envia(pasta || '1.zst') like '23505%', 'o mesmo outra vez: ' || pg_temp.envia(pasta || '1.zst');
  assert pg_temp.codigo(format($q$insert into storage.objects (bucket_id, name) values ('telemetria', %L) on conflict (bucket_id, name) do update set metadata = '{}'$q$, pasta || '1.zst')) like '42501%', 'x-upsert reescreveu';
  assert pg_temp.linhas($q$update storage.objects set metadata = '{}' where bucket_id = 'telemetria'$q$) = 0, 'mudou um ficheiro';
  assert pg_temp.envia(pasta || '9.zst') like '42501%', 'volta que não existe';
  assert pg_temp.envia('00000000-0000-4000-8000-0000000630a0/00000000-0000-4000-8000-0000000630a1/1.zst') like '42501%', 'pasta da Ana';
  assert pg_temp.envia('00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630a1/1.zst') like '42501%', 'sessão da Ana na pasta dele';
end $$;
-- Desligar depois de haver quadros: não se escreve mais nenhum, e o piloto continua a ler (para
-- exportar) e a poder apagar o seu.
reset role;
update public.extras_config set concorrentes = false;
select pg_temp.como('00000000-0000-4000-8000-0000000630b0');
do $$ begin
  assert pg_temp.quadro_novo() like '42501%', 'mudou o quadro com a parte desligada';
  assert (select dados ->> 'final' from public.sessao_concorrentes) = 'true';
  assert pg_temp.codigo($q$do $x$ begin delete from public.sessao_concorrentes; if found then raise exception 'apagou'; end if; end $x$ $q$) like '%apagou', 'não consegue apagar o seu';
end $$;
reset role;
update public.extras_config set concorrentes = true;
select pg_temp.como('00000000-0000-4000-8000-0000000630b0');
-- Quando o texto muda e o piloto ainda não aceitou o novo (aqui: volta ao antigo), o que já lá está
-- continua a ser dele: lê, exporta e apaga. Só não escreve, nem por um PATCH.
reset role;
update public.profiles set termos_versao = '2026-12-22' where id = '00000000-0000-4000-8000-0000000630b0';
select pg_temp.como('00000000-0000-4000-8000-0000000630b0');
do $$
declare j jsonb;
begin
  assert pg_temp.extras_do_bruno() = array['PT429 limite_envio', 'PT429 limite_envio', 'PT429 limite_envio'], pg_temp.extras_do_bruno()::text;
  assert pg_temp.codigo($q$update public.sessao_concorrentes set dados = '{"v":1,"final":false,"carros":[{"carro":0,"ia":false}]}'$q$) = 'PT429 limite_envio', 'mudou o quadro por PATCH';
  assert (select count(*) from storage.objects where bucket_id = 'telemetria') = 2 and (select count(*) from public.lap_extras) = 2
     and (select count(*) from public.sessao_concorrentes) = 1, 'deixou de ler o seu';
  j := public.exportar_meus_dados('voltas', 0);
  assert jsonb_array_length(j -> 'lap_extras') = 2, 'deixou de exportar o seu: ' || left(j::text, 200);
  assert pg_temp.codigo($q$do $x$ declare l int; c int; f int; begin
    delete from public.lap_extras; get diagnostics l = row_count;
    delete from public.sessao_concorrentes; get diagnostics c = row_count;
    delete from storage.objects where bucket_id = 'telemetria'; get diagnostics f = row_count;
    raise exception 'apagou % % %', l, c, f; end $x$ $q$) = 'P0001 apagou 2 1 2', 'deixou de poder apagar o seu';
end $$;
reset role;
update public.profiles set termos_versao = public.extras_versao_minima() where id = '00000000-0000-4000-8000-0000000630b0';
select pg_temp.como('00000000-0000-4000-8000-0000000630b0');

-- Nomes estranhos: recusados (42501), nunca outro erro.
do $$
declare
  p text := '00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/';
  x text;
begin
  foreach x in array array[p || '01.zst', p || '2.ZST', p || '2.zst.zst', p || '2', p || '2.zst ', p || E'2.zst\n', p || '1000.zst', p || '-1.zst', p || '2.0.zst',
      p || '../2.zst', p || 'a/2.zst', p || '2.zst/2.zst', p || '٢.zst', upper(p) || '2.zst', '/' || p || '2.zst', p, 'x', '',
      '00000000-0000-4000-8000-0000000630b0/2.zst', '00000000-0000-4000-8000-0000000630b0//2.zst', '00000000-0000-4000-8000-0000000630b0/nao-e-uuid/2.zst',
      '00000000-0000-4000-8000-0000000630b0/000000000000-4000-8000-00000000630b1/2.zst', p || repeat('2', 5000) || '.zst'] loop
    assert pg_temp.envia(x) like '42501%', format('aceitou %L: %s', left(x, 120), pg_temp.envia(x));
    assert public.pode_enviar_telemetria('telemetria', x) is false, x;
  end loop;
  assert public.pode_enviar_telemetria('telemetria', null) is false and public.pode_enviar_telemetria(null, p || '2.zst') is false;
  assert public.pode_enviar_telemetria('laps', p || '2.zst') is false, 'só para este bucket';
  assert public.pode_enviar_telemetria('telemetria', p || '2.zst');
  -- Só o envio direto.
  foreach x in array array['storage.object.sign_upload_url', 'storage.object.copy', 'storage.s3.object.put', 'storage.object.move'] loop
    perform set_config('storage.operation', x, true);
    assert pg_temp.envia(p || '2.zst') like '42501%', x;
  end loop;
  perform set_config('storage.operation', 'object.upload', true);
  assert pg_temp.envia(p || '2.zst') = 'ok';
  perform set_config('storage.operation', '', true);
  assert (select count(*) from storage.objects where bucket_id = 'telemetria') = 2 and (select count(*) from public.lap_extras) = 2
     and (select count(*) from public.sessao_concorrentes) = 1, 'o dono lê o seu';
end $$;
reset role;

-- A volta 1 aberta a todos e enviada para o bucket `laps` (como a app 0.2.2, que não muda).
insert into storage.objects (bucket_id, name, metadata) values
  ('laps', '00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/1.zst', '{"size": 50000}');
update public.laps set ficheiro_storage = 'laps/00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/1.zst'
  where session_id = '00000000-0000-4000-8000-0000000630b1' and numero = 1;
update public.laps set partilhada = true where session_id = '00000000-0000-4000-8000-0000000630b1' and numero = 1;

-- Ninguém mais vê, muda ou apaga: colega e dona da equipa, piloto de fora, Super Admin com 2FA.
do $$
declare q record;
begin
  for q in select * from (values ('00000000-0000-4000-8000-0000000630a0'::uuid, 'aal1', 1), ('00000000-0000-4000-8000-0000000630d0', 'aal1', 0),
                                 ('00000000-0000-4000-8000-0000000630e0', 'aal2', 0)) t (u, aal, volta) loop
    perform pg_temp.como(q.u, q.aal);
    if q.aal = 'aal2' then assert public.is_super_admin(), 'a Eva é Super Admin'; end if;
    assert (select count(*) from public.laps where session_id = '00000000-0000-4000-8000-0000000630b1' and numero = 1) = q.volta, 'a volta normal: só a colega';
    assert (select count(*) from storage.objects where bucket_id = 'laps') = q.volta;
    assert (select count(*) from public.lap_extras) = 0, 'vê os extras';
    assert (select count(*) from public.sessao_concorrentes) = 0, 'vê os concorrentes';
    assert (select count(*) from storage.objects where bucket_id = 'telemetria') = 0, 'vê o ficheiro';
    assert pg_temp.linhas('delete from public.lap_extras') = 0 and pg_temp.linhas('delete from public.sessao_concorrentes') = 0
       and pg_temp.linhas($q$delete from storage.objects where bucket_id = 'telemetria'$q$) = 0
       and pg_temp.linhas($q$update public.sessao_concorrentes set dados = '{"v":1,"final":false,"carros":[{"carro":1,"ia":true}]}'$q$) = 0, 'mexeu no que não é seu';
    assert pg_temp.codigo($q$insert into public.lap_extras (session_id, numero, carro) values ('00000000-0000-4000-8000-0000000630b1', 3, '{"v":1,"boxes":false}')$q$) like '42501%', 'escreveu na volta do Bruno';
    -- Já existe um quadro nessa sessão: nem assim se percebe (nem se muda).
    assert pg_temp.codigo($q$insert into public.sessao_concorrentes (session_id, dados) values ('00000000-0000-4000-8000-0000000630b1', '{"v":1,"final":false,"carros":[{"carro":1,"ia":true}]}')
      on conflict (session_id) do update set dados = excluded.dados$q$) like '42501%', 'escreveu na sessão do Bruno';
    assert pg_temp.envia('00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/2.zst') like '42501%', 'enviou para a pasta do Bruno';
    reset role;
  end loop;
  -- Anónimo.
  perform pg_temp.como(null);
  assert pg_temp.codigo('select 1 from public.lap_extras') like '42501%' and pg_temp.codigo('select 1 from public.sessao_concorrentes') like '42501%', 'anónimo lê';
  assert (select count(*) from storage.objects) = 0, 'anónimo vê ficheiros';
  assert pg_temp.codigo($q$insert into public.lap_extras (session_id, numero, carro) values ('00000000-0000-4000-8000-0000000630b1', 3, '{"v":1,"boxes":false}')$q$) like '42501%';
  assert pg_temp.envia('00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/2.zst') like '42501%', 'anónimo envia';
  reset role;
  assert (select count(*) from public.lap_extras) = 2 and (select count(*) from public.sessao_concorrentes) = 1
     and (select dados ->> 'final' from public.sessao_concorrentes) = 'true' and (select count(*) from storage.objects where bucket_id = 'telemetria') = 2;
end $$;

-- ---------------------------------------------------------------------------------------
-- 4. Tetos. Um ficheiro "de outra altura" do Bruno (da volta 0) faz de peso.
create function pg_temp.peso(p_meta text, p_quando timestamptz default now(), p_dono text default 'b0') returns void language sql as $$
  update storage.objects set metadata = p_meta::jsonb, created_at = p_quando,
    name = '00000000-0000-4000-8000-0000000630' || p_dono || '/00000000-0000-4000-8000-0000000630b1/0.zst'
  where bucket_id = 'telemetria' and name like '%/0.zst'
$$;
create function pg_temp.manda(p_bucket text default 'telemetria') returns text language plpgsql as $$
declare r text;
begin
  perform pg_temp.como('00000000-0000-4000-8000-0000000630b0');
  if p_bucket = 'telemetria' then
    r := pg_temp.envia('00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/2.zst');
  else
    r := pg_temp.codigo($q$insert into storage.objects (bucket_id, name, metadata) values ('laps', '00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/2.zst', '{"size": 60000}')$q$);
  end if;
  reset role;
  return r;
end $$;
do $$
declare
  mb constant bigint := 1024 * 1024;
  ontem constant timestamptz := now() - interval '2 days';
begin
  assert pg_temp.manda() = 'ok', pg_temp.manda();
  -- Um piloto: um décimo do teto de todos, 30 MB (menos os 20 000 bytes da volta 1).
  perform pg_temp.peso(format('{"size": %s}', 30 * mb - 20001), ontem);
  assert pg_temp.manda() = 'ok', 'por baixo do de um piloto: ' || pg_temp.manda();
  perform pg_temp.peso(format('{"size": %s}', 30 * mb - 20000), ontem);
  assert pg_temp.manda() = 'PT429 limite_envio', 'o de um piloto: ' || pg_temp.manda();
  -- Quem encheu o seu lugar não tira o dos outros.
  perform pg_temp.peso(format('{"size": %s}', 30 * mb), ontem, 'a0');
  assert pg_temp.manda() = 'ok', 'um piloto no máximo parou os outros: ' || pg_temp.manda();
  -- 300 MB de todos: a conta é de todos, não só do próprio.
  perform pg_temp.peso(format('{"size": %s}', 300 * mb - 20001), ontem, 'a0');
  assert pg_temp.manda() = 'ok', 'por baixo de todos: ' || pg_temp.manda();
  perform pg_temp.peso(format('{"size": %s}', 300 * mb - 20000), ontem, 'a0');
  assert pg_temp.manda() = 'PT429 limite_envio', 'de todos: ' || pg_temp.manda();
  -- Cheio, as voltas normais continuam a entrar (0.2.1, 0.2.2 e 0.2.3).
  assert pg_temp.manda('laps') = 'ok', 'a volta normal ficou presa';
  -- Quem já não podia enviar continua a ter "não" e não "mais tarde".
  perform pg_temp.como('00000000-0000-4000-8000-0000000630b0');
  assert pg_temp.envia('00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/9.zst') like '42501%', 'volta que não existe, com tudo cheio';
  reset role;
end $$;
-- Com o teto de todos alto (plano pago): 2 GB por piloto; 60 MB e 3000 ficheiros por dia; sem
-- tamanho conta 512 KB.
create or replace function public.telemetria_teto_global() returns bigint
language sql immutable set search_path = '' as $$ select 100::bigint * 1024 * 1024 * 1024 $$;
do $$
declare
  mb constant bigint := 1024 * 1024;
  ontem constant timestamptz := now() - interval '2 days';
begin
  perform pg_temp.peso(format('{"size": %s}', 60 * mb - 20001));
  assert pg_temp.manda() = 'ok', 'por baixo do dia: ' || pg_temp.manda();
  perform pg_temp.peso(format('{"size": %s}', 60 * mb - 20000));
  assert pg_temp.manda() = 'PT429 limite_envio', 'o dia: ' || pg_temp.manda();
  perform pg_temp.peso(format('{"size": %s}', 60 * mb), ontem);
  assert pg_temp.manda() = 'ok', 'no dia seguinte: ' || pg_temp.manda();
  perform pg_temp.peso('{"size": 2147463647}', ontem);
  assert pg_temp.manda() = 'ok', 'por baixo do total: ' || pg_temp.manda();
  perform pg_temp.peso('{"size": 2147463648}', ontem);
  assert pg_temp.manda() = 'PT429 limite_envio', 'total: ' || pg_temp.manda();
  perform pg_temp.peso('{"size": 2147463648}', ontem, 'a0');
  assert pg_temp.manda() = 'ok', 'o total de outro não conta';
  -- 119 sem tamanho = 59,5 MB; mais dois passam dos 60 MB.
  insert into storage.objects (bucket_id, name, metadata)
  select 'telemetria', '00000000-0000-4000-8000-0000000630b0/x/' || i, case when i % 2 = 0 then '{"size": "muito"}'::jsonb end from generate_series(1, 119) i;
  assert pg_temp.manda() = 'ok', 'sem tamanho (119): ' || pg_temp.manda();
  insert into storage.objects (bucket_id, name) values ('telemetria', '00000000-0000-4000-8000-0000000630b0/x/120');
  assert pg_temp.manda() = 'PT429 limite_envio', 'sem tamanho (120): ' || pg_temp.manda();
  delete from storage.objects where bucket_id = 'telemetria' and name like '%/x/%';
  insert into storage.objects (bucket_id, name, metadata)
  select 'telemetria', '00000000-0000-4000-8000-0000000630b0/x/' || i, '{"size": 1}' from generate_series(1, 2998) i;
  assert pg_temp.manda() = 'ok', '2999 ficheiros: ' || pg_temp.manda();
  insert into storage.objects (bucket_id, name, metadata) values ('telemetria', '00000000-0000-4000-8000-0000000630b0/x/2999', '{"size": 1}');
  assert pg_temp.manda() = 'PT429 limite_envio', '3000 ficheiros: ' || pg_temp.manda();
  delete from storage.objects where bucket_id = 'telemetria' and name like '%/x/%';
end $$;
create or replace function public.telemetria_teto_global() returns bigint
language sql immutable set search_path = '' as $$ select 300::bigint * 1024 * 1024 $$;
select pg_temp.peso('{"size": 30000}');

-- Por dia e por piloto: 3000 linhas e 400 quadros; mudar o quadro conta à parte; as voltas não são
-- afetadas.
create function pg_temp.cabe(q text) returns text language plpgsql as $$
begin
  execute q;
  raise exception 'desfazer' using errcode = 'UNDO0';
exception
  when sqlstate 'UNDO0' then return 'ok';
  when others then return sqlstate || ' ' || sqlerrm;
end $$;
grant execute on function pg_temp.cabe(text) to public;
update public.limites_pedidos set n = 399 where chave like any (array['concorrentes:%0630b0', 'concorrentes-mudar:%0630b0']);
select pg_temp.como('00000000-0000-4000-8000-0000000630b0');
do $$ begin
  assert pg_temp.cabe($q$insert into public.sessao_concorrentes (session_id, dados) values ('00000000-0000-4000-8000-0000000630b2', '{"v":1,"final":true,"carros":[{"carro":0,"ia":false}]}')$q$) = 'ok', 'o quadro 400 do dia';
  assert pg_temp.cabe($q$update public.sessao_concorrentes set dados = '{"v":1,"final":false,"carros":[{"carro":0,"ia":false}]}'$q$) = 'ok', 'a mudança 400 do dia';
end $$;
reset role;
update public.limites_pedidos set n = case when chave like 'extras:%' then 3000 else 400 end
  where chave like any (array['extras:%0630b0', 'concorrentes:%0630b0', 'concorrentes-mudar:%0630b0']);
select pg_temp.como('00000000-0000-4000-8000-0000000630b0');
do $$ begin
  assert pg_temp.codigo($q$insert into public.lap_extras (session_id, numero, carro) values ('00000000-0000-4000-8000-0000000630b1', 3, '{"v":1,"boxes":false}')$q$) = 'PT429 limite diário';
  assert pg_temp.codigo($q$insert into public.sessao_concorrentes (session_id, dados) values ('00000000-0000-4000-8000-0000000630b2', '{"v":1,"final":true,"carros":[{"carro":0,"ia":false}]}')$q$) = 'PT429 limite diário';
  assert pg_temp.codigo($q$update public.sessao_concorrentes set dados = '{"v":1,"final":false,"carros":[{"carro":0,"ia":false}]}'$q$) = 'PT429 limite diário';
  assert pg_temp.codigo($q$insert into public.laps (session_id, numero, tempo_ms) values ('00000000-0000-4000-8000-0000000630b1', 4, 90000)$q$) = 'ok', 'os extras gastaram o limite das voltas';
end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000000630a0');
do $$ begin
  assert pg_temp.codigo($q$insert into public.lap_extras (session_id, numero, carro) values ('00000000-0000-4000-8000-0000000630a1', 1, '{"v":1,"boxes":false}')$q$) = 'ok', 'o limite de um afetou outro';
end $$;
reset role;

-- ---------------------------------------------------------------------------------------
-- 5. Exportar: o que é dele e só dele (a Ana já tem uma linha; aqui ganha o resto), incluindo o
--    ficheiro que ficou de uma volta apagada.
insert into storage.objects (bucket_id, name, metadata) values
  ('telemetria', '00000000-0000-4000-8000-0000000630a0/00000000-0000-4000-8000-0000000630a1/1.zst', '{"size": 20000}');
insert into public.sessao_concorrentes (session_id, user_id, dados) values
  ('00000000-0000-4000-8000-0000000630a1', '00000000-0000-4000-8000-0000000630a0', '{"v":1,"final":true,"carros":[{"carro":3,"ia":false}]}');
select pg_temp.como('00000000-0000-4000-8000-0000000630b0');
do $$
declare
  v jsonb := public.exportar_meus_dados('voltas', 0);
  c jsonb := public.exportar_meus_dados('conversas', 0);
  f jsonb := public.exportar_meus_dados('ficheiros', 0);
begin
  assert jsonb_array_length(v -> 'lap_extras') = 2 and v -> 'lap_extras' -> 0 -> 'carro' ->> 'rpm_max' = '12480', v::text;
  assert v ? 'lap_consumo' and v ? 'laps' and v ? 'corner_metrics' and v ? 'lap_setups' and v ? 'sessions', 'o resto continua lá';
  assert jsonb_array_length(c -> 'sessao_concorrentes') = 1 and c -> 'sessao_concorrentes' -> 0 -> 'dados' ->> 'final' = 'true', c::text;
  assert c ? 'radio_messages' and c ? 'debrief_mensagens';
  assert f -> 'telemetria' = '["telemetria/00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/0.zst", "telemetria/00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/1.zst"]'::jsonb, f::text;
  assert jsonb_array_length(f -> 'laps') = 1 and f ? 'clips';
  assert public.exportar_meus_dados('ficheiros', 1) -> 'telemetria' = '[]'::jsonb, 'a página a seguir';
  assert (v::text || c::text || f::text) not like '%0630a0%', 'há coisas da Ana';
  assert public.exportar_meus_dados('conta', 0) ? 'lugares_compras', 'as mudanças de antes continuam';
  assert public.exportar_resumo() = '{"voltas": 1, "conversas": 1, "ficheiros": 1}'::jsonb, public.exportar_resumo()::text;
end $$;
reset role;
-- Mais de 1000 ficheiros: outra página.
insert into storage.objects (bucket_id, name) select 'telemetria', '00000000-0000-4000-8000-0000000630b0/x/' || i from generate_series(1, 1000) i;
select pg_temp.como('00000000-0000-4000-8000-0000000630b0');
do $$ begin
  assert public.exportar_resumo() ->> 'ficheiros' = '2';
  assert jsonb_array_length(public.exportar_meus_dados('ficheiros', 0) -> 'telemetria') = 1000
     and jsonb_array_length(public.exportar_meus_dados('ficheiros', 1) -> 'telemetria') = 2;
end $$;
reset role;
delete from storage.objects where bucket_id = 'telemetria' and name like '%/x/%';

-- 6. Custos e métricas somam os dois buckets (50 000 + 60 000 das voltas, 20 000 + 30 000 dos extras). A conta
-- do espaço dos extras é a do teto: um ficheiro sem tamanho pesa o máximo.
select pg_temp.como('00000000-0000-4000-8000-0000000630e0', 'aal2');
do $$
declare antes bigint;
begin
  assert (select bytes from public.custos_por_piloto(current_date - 1, current_date) where user_id = '00000000-0000-4000-8000-0000000630b0') = 160000,
    (select bytes from public.custos_por_piloto(current_date - 1, current_date) where user_id = '00000000-0000-4000-8000-0000000630b0')::text;
  antes := (public.admin_metricas() -> 'custos_30_dias' ->> 'bytes_voltas')::bigint;
  assert (select (x ->> 'bytes')::bigint = 70000 and (x ->> 'ficheiros')::int = 3 and (x ->> 'quadros')::int = 2 from public.admin_extras() x), public.admin_extras()::text;
  reset role;
  perform pg_temp.peso('{"size": 1030000}');
  perform pg_temp.como('00000000-0000-4000-8000-0000000630e0', 'aal2');
  assert (public.admin_metricas() -> 'custos_30_dias' ->> 'bytes_voltas')::bigint = antes + 1000000, 'as métricas não contam a telemetria';
  reset role;
  perform pg_temp.peso(null);
  perform pg_temp.como('00000000-0000-4000-8000-0000000630e0', 'aal2');
  assert (public.admin_extras() ->> 'bytes')::bigint = 40000 + 512 * 1024, 'sem tamanho: ' || public.admin_extras()::text;
end $$;
reset role;

-- ---------------------------------------------------------------------------------------
-- 7. Apagar. A volta leva a linha dela (e só essa); volta a entrar com o mesmo número, e a linha e
--    o ficheiro novos também. O ficheiro sai pela API do Storage: o dono apaga o seu.
select pg_temp.como('00000000-0000-4000-8000-0000000630b0');
do $$
declare p text := '00000000-0000-4000-8000-0000000630b0/00000000-0000-4000-8000-0000000630b1/';
begin
  assert pg_temp.linhas($q$delete from public.laps where session_id = '00000000-0000-4000-8000-0000000630b1' and numero = 1$q$) = 1;
  assert (select array_agg(numero) from public.lap_extras) = '{2}', 'a linha da volta apagada ficou';
  assert pg_temp.linhas(format($q$delete from storage.objects where bucket_id = 'telemetria' and name = %L$q$, p || '1.zst')) = 1, 'o dono não apaga o ficheiro';
  insert into public.laps (session_id, numero, tempo_ms) values ('00000000-0000-4000-8000-0000000630b1', 1, 90100);
  assert pg_temp.envia(p || '1.zst', true) = 'ok', 'o ficheiro da volta nova: ' || pg_temp.envia(p || '1.zst');
  assert pg_temp.linhas('delete from public.lap_extras where numero = 2') = 1, 'apagar só a linha dos extras';
  assert (select count(*) from public.laps where numero = 2) = 1, 'a volta fica';
end $$;
reset role;
update public.limites_pedidos set n = 0 where chave like any (array['extras:%0630b0', 'concorrentes:%0630b0']);
insert into public.lap_extras (session_id, numero, user_id, carro) values ('00000000-0000-4000-8000-0000000630b1', 2, '00000000-0000-4000-8000-0000000630b0', '{"v":1,"boxes":false}');
-- A sessão leva as linhas e o quadro.
select pg_temp.como('00000000-0000-4000-8000-0000000630b0');
do $$ begin
  assert pg_temp.linhas($q$delete from public.sessions where id = '00000000-0000-4000-8000-0000000630b1'$q$) = 1;
  assert (select count(*) from public.lap_extras) = 0 and (select count(*) from public.sessao_concorrentes) = 0, 'ficou da sessão apagada';
end $$;
reset role;
-- A conta: a função apagar-conta pede os ficheiros (também os que ficaram sem volta) e o resto sai em cascata.
insert into public.lap_extras (session_id, numero, user_id, carro) values ('00000000-0000-4000-8000-0000000630b2', 1, '00000000-0000-4000-8000-0000000630b0', '{"v":1,"boxes":false}');
insert into public.sessao_concorrentes (session_id, user_id, dados) values ('00000000-0000-4000-8000-0000000630b2', '00000000-0000-4000-8000-0000000630b0', '{"v":1,"final":true,"carros":[{"carro":0,"ia":false}]}');
do $$ begin
  assert (select array_agg(bucket || ':' || right(nome, 5) order by bucket, nome) from public.ficheiros_da_conta('00000000-0000-4000-8000-0000000630b0', 100))
    = '{laps:1.zst,laps:2.zst,telemetria:0.zst,telemetria:1.zst}', (select array_agg(bucket || ':' || nome) from public.ficheiros_da_conta('00000000-0000-4000-8000-0000000630b0', 100))::text;
  assert (select array_agg(nome) from public.ficheiros_da_conta('00000000-0000-4000-8000-0000000630a0', 100))
    = '{00000000-0000-4000-8000-0000000630a0/00000000-0000-4000-8000-0000000630a1/1.zst}', 'ficheiros de outro';
end $$;
delete from auth.users where id = '00000000-0000-4000-8000-0000000630b0';
do $$ begin
  assert not exists (select 1 from public.lap_extras where user_id = '00000000-0000-4000-8000-0000000630b0')
     and not exists (select 1 from public.sessao_concorrentes where user_id = '00000000-0000-4000-8000-0000000630b0'), 'ficou da conta apagada';
  assert (select count(*) from public.lap_extras) = 1 and (select count(*) from public.sessao_concorrentes) = 1, 'o da Ana fica';
end $$;
rollback;

select 'Extras da volta e concorrentes: todos os testes passaram' as resultado;
