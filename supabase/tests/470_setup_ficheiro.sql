-- Setups em ficheiro .json (2.8): o servidor confere tudo o que vem num ficheiro e partilhar
-- um ficheiro passa pelas mesmas regras de qualquer partilha.
\set ON_ERROR_STOP on

create function pg_temp.codigo(q text) returns text language plpgsql as $$
begin
  execute q;
  return 'ok';
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.codigo(text) to public;

-- Lê um ficheiro (texto JSON) e devolve o código do erro ou 'ok'.
create function pg_temp.ler(f text) returns text language plpgsql as $$
begin
  perform * from public.setup_ficheiro_ler(f::jsonb);
  return 'ok';
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.ler(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000047a1'), ('00000000-0000-0000-0000-0000000047a2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000047a1', 'Rita', 'R', '1990-01-01', 'rita_47'),
  ('00000000-0000-0000-0000-0000000047a2', 'Tiago', 'T', '1990-01-01', 'tiago_47');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico like '%\_47';
commit;

-- Sem sessão: nem ler nem partilhar.
begin;
set local role anon;
do $$ begin
  assert pg_temp.codigo($q$select * from public.setup_ficheiro_ler('{}')$q$) = '42501', 'anon não lê';
  assert pg_temp.codigo($q$select public.partilhar_setup_ficheiro('{}')$q$) = '42501', 'anon não partilha';
end $$;
rollback;

-- Ler: o que serve e o que se recusa.
begin;
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000047a1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000047a1"}', true);
end $$;
set local role authenticated;
do $$
declare
  bom constant jsonb := '{"formato": "lapsmate-setup", "versao": 1, "jogo": "f1-25", "carro": "f1",
    "pista": "pista:9", "condicao": "seco", "tipo": "corrida", "temperatura_pista": 38,
    "valores": {"asa_frente": 30, "asa_tras": 28, "pneus_psi": {"fe": 22.5, "fd": 22.5, "te": 21, "td": 21}}}';
  r record;
begin
  -- Um ficheiro bom: tudo de volta, normalizado, e a marca das regras (limites por medir).
  select * into strict r from public.setup_ficheiro_ler(bom);
  assert r.jogo = 'f1-25' and r.carro = 'f1' and r.pista = 'pista:9' and r.condicao = 'seco', format('%s', r);
  assert r.tipo = 'corrida' and r.temperatura_pista = 38, format('%s', r);
  assert r.valores = bom -> 'valores', 'valores iguais';
  assert r.verificacao = 'sem_limites', r.verificacao;
  -- Opcionais em falta ou a null.
  select * into strict r from public.setup_ficheiro_ler(bom - 'tipo' - 'temperatura_pista');
  assert r.tipo is null and r.temperatura_pista is null;
  select * into strict r from public.setup_ficheiro_ler(bom || '{"tipo": null, "temperatura_pista": null}');
  assert r.tipo is null and r.temperatura_pista is null;
  -- Versão 1.0 é a mesma (número JSON).
  assert pg_temp.ler((bom || '{"versao": 1.0}')::text) = 'ok', 'versão 1.0';
  -- Temperaturas nos limites.
  assert pg_temp.ler((bom || '{"temperatura_pista": -10}')::text) = 'ok';
  assert pg_temp.ler((bom || '{"temperatura_pista": 70}')::text) = 'ok';
  assert pg_temp.ler((bom || '{"pista": "pista:0"}')::text) = 'ok';
  assert pg_temp.ler((bom || '{"condicao": "chuva-forte", "tipo": "qualificacao"}')::text) = 'ok';

  -- Não é um objeto.
  assert pg_temp.ler('[]') = 'SF001', 'lista';
  assert pg_temp.ler('"texto"') = 'SF001', 'texto';
  assert pg_temp.ler('1') = 'SF001', 'número';
  assert pg_temp.ler('null') = 'SF001', 'null';
  -- Chaves que o formato não tem e obrigatórias em falta.
  assert pg_temp.ler((bom || '{"tempo_ms": 80000}')::text) = 'SF001', 'tempo num ficheiro';
  assert pg_temp.ler((bom || '{"autor": "x"}')::text) = 'SF001', 'autor';
  assert pg_temp.ler((bom || '{"lap_id": "00000000-0000-0000-0000-000000000000"}')::text) = 'SF001', 'lap_id';
  assert pg_temp.ler((bom || '{"user_id": "00000000-0000-0000-0000-0000000047a2"}')::text) = 'SF001', 'user_id';
  assert pg_temp.ler((bom || '{"verificacao": "regras"}')::text) = 'SF001', 'verificação escrita';
  assert pg_temp.ler((bom || '{"Formato": "x"}')::text) = 'SF001', 'maiúsculas';
  assert pg_temp.ler((bom - 'formato')::text) = 'SF001', 'sem formato';
  assert pg_temp.ler((bom - 'versao')::text) = 'SF001', 'sem versão';
  assert pg_temp.ler((bom - 'jogo')::text) = 'SF001', 'sem jogo';
  assert pg_temp.ler((bom - 'carro')::text) = 'SF001', 'sem carro';
  assert pg_temp.ler((bom - 'pista')::text) = 'SF001', 'sem pista';
  assert pg_temp.ler((bom - 'condicao')::text) = 'SF001', 'sem condição';
  assert pg_temp.ler((bom - 'valores')::text) = 'SF001', 'sem valores';
  -- Formato e versão.
  assert pg_temp.ler((bom || '{"formato": "outro"}')::text) = 'SF001', 'formato';
  assert pg_temp.ler((bom || '{"formato": null}')::text) = 'SF001', 'formato null';
  assert pg_temp.ler((bom || '{"versao": 2}')::text) = 'SF001', 'versão 2';
  assert pg_temp.ler((bom || '{"versao": "1"}')::text) = 'SF001', 'versão em texto';
  assert pg_temp.ler((bom || '{"versao": 0}')::text) = 'SF001', 'versão 0';
  -- Jogo.
  assert pg_temp.ler((bom || '{"jogo": "gt7"}')::text) = 'SF001', 'jogo desconhecido';
  assert pg_temp.ler((bom || '{"jogo": 25}')::text) = 'SF001', 'jogo número';
  assert pg_temp.ler((bom || '{"jogo": "F1-25"}')::text) = 'SF001', 'jogo maiúsculas';
  assert pg_temp.ler((bom || '{"jogo": "iracing"}')::text) = 'SF002', 'iRacing sem regras';
  assert pg_temp.ler((bom || '{"jogo": "acc"}')::text) = 'SF002', 'ACC sem regras';
  -- Carro.
  assert pg_temp.ler((bom || '{"carro": ""}')::text) = 'SF001', 'carro vazio';
  assert pg_temp.ler((bom || '{"carro": "<script>"}')::text) = 'SF001', 'carro com <>';
  assert pg_temp.ler((bom || jsonb_build_object('carro', repeat('a', 61)))::text) = 'SF001', 'carro longo';
  assert pg_temp.ler((bom || '{"carro": 1}')::text) = 'SF001', 'carro número';
  assert pg_temp.ler((bom || '{"carro": "a\nb"}')::text) = 'SF001', 'carro com nova linha';
  assert pg_temp.ler((bom || jsonb_build_object('carro', repeat('a', 60)))::text) = 'SF001', 'F1 25: carro só f1';
  assert pg_temp.ler((bom || '{"carro": "x.com"}')::text) = 'SF001', 'F1 25: carro com texto livre';
  assert pg_temp.ler((bom || '{"carro": "F1"}')::text) = 'SF001', 'F1 25: carro em maiúsculas';
  -- Pista.
  assert pg_temp.ler((bom || '{"pista": "Spa"}')::text) = 'SF001', 'pista F1 25 sem id';
  assert pg_temp.ler((bom || '{"pista": "pista:09"}')::text) = 'SF001', 'pista com zero à esquerda';
  assert pg_temp.ler((bom || '{"pista": "pista:1000"}')::text) = 'SF001', 'pista 1000';
  assert pg_temp.ler((bom || '{"pista": "pista:-1"}')::text) = 'SF001', 'pista negativa';
  assert pg_temp.ler((bom || '{"pista": "pista:9 "}')::text) = 'SF001', 'pista com espaço';
  assert pg_temp.ler((bom || '{"pista": null}')::text) = 'SF001', 'pista null';
  assert pg_temp.ler((bom || '{"pista": ["pista:9"]}')::text) = 'SF001', 'pista lista';
  -- Condição e tipo.
  assert pg_temp.ler((bom || '{"condicao": "neve"}')::text) = 'SF001', 'condição';
  assert pg_temp.ler((bom || '{"condicao": "seco-quente"}')::text) = 'SF001', 'condição da sessão';
  assert pg_temp.ler((bom || '{"condicao": null}')::text) = 'SF001', 'condição null';
  assert pg_temp.ler((bom || '{"tipo": "treino"}')::text) = 'SF001', 'tipo treino';
  assert pg_temp.ler((bom || '{"tipo": 1}')::text) = 'SF001', 'tipo número';
  assert pg_temp.ler((bom || '{"tipo": ""}')::text) = 'SF001', 'tipo vazio';
  -- Temperatura.
  assert pg_temp.ler((bom || '{"temperatura_pista": 71}')::text) = 'SF001', '71 °C';
  assert pg_temp.ler((bom || '{"temperatura_pista": -11}')::text) = 'SF001', '-11 °C';
  assert pg_temp.ler((bom || '{"temperatura_pista": 30.5}')::text) = 'SF001', 'décimas';
  assert pg_temp.ler((bom || '{"temperatura_pista": "30"}')::text) = 'SF001', 'texto';
  assert pg_temp.ler((bom || '{"temperatura_pista": 1e30}')::text) = 'SF001', 'enorme';
  -- Valores: as regras de lap_setups e depois as do jogo (rules/).
  assert pg_temp.ler((bom || '{"valores": []}')::text) = 'SF001', 'valores lista';
  assert pg_temp.ler((bom || '{"valores": "x"}')::text) = 'SF001', 'valores texto';
  assert pg_temp.ler((bom || '{"valores": null}')::text) = 'SF001', 'valores null';
  assert pg_temp.ler((bom || '{"valores": {"asa_frente": "30"}}')::text) = 'SF001', 'valor em texto';
  assert pg_temp.ler((bom || '{"valores": {"Asa": 30}}')::text) = 'SF001', 'chave com maiúscula';
  assert pg_temp.ler((bom || '{"valores": {"a": {"b": {"c": 1}}}}')::text) = 'SF001', '3 níveis';
  assert pg_temp.ler((bom || '{"valores": {"asa_frente": null}}')::text) = 'SF001', 'valor null';
  assert pg_temp.ler((bom || '{"valores": {}}')::text) = 'SR001', 'setup vazio';
  assert pg_temp.ler((bom || '{"valores": {"turbo": 1}}')::text) = 'SR001', 'parâmetro que o jogo não tem';
  assert pg_temp.ler((bom || '{"valores": {"asa_frente": true}}')::text) = 'SR001', 'sim/não';
  assert pg_temp.ler((bom || '{"valores": {"asa_frente": 1000000}}')::text) = 'SR001', 'absurdo';
  assert pg_temp.ler((bom || '{"valores": {"pneus_psi": {"xx": 22}}}')::text) = 'SR001', 'roda desconhecida';
  assert pg_temp.ler((bom || '{"valores": {"pressao_pneu_frente_esq": 22, "pneus_psi": {"fe": 22}}}')::text) = 'SR001', 'repetido';
  -- Grande demais (texto com mais de 16 KB).
  assert pg_temp.ler((bom || jsonb_build_object('carro', repeat('a', 17000)))::text) = 'SF001', 'grande';
end $$;
rollback;

-- Com limites medidos: fora do passo ou dos limites recusa-se; dentro fica 'regras'.
begin;
update public.regras_parametros set minimo = 0, maximo = 50, passo = 1 where jogo = 'f1-25';
update public.regras_parametros set minimo = 20, maximo = 26, passo = 0.1
 where jogo = 'f1-25' and parametro like 'pressao_pneu_%';
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000047a1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000047a1"}', true);
end $$;
set local role authenticated;
do $$
declare
  base constant jsonb := '{"formato": "lapsmate-setup", "versao": 1, "jogo": "f1-25", "carro": "f1",
    "pista": "pista:9", "condicao": "seco"}';
begin
  assert (select verificacao from public.setup_ficheiro_ler(base || '{"valores": {"asa_frente": 30, "pneus_psi": {"fe": 22.5}}}')) = 'regras';
  assert pg_temp.ler((base || '{"valores": {"asa_frente": 51}}')::text) = 'SR001', 'acima do máximo';
  assert pg_temp.ler((base || '{"valores": {"asa_frente": -1}}')::text) = 'SR001', 'abaixo do mínimo';
  assert pg_temp.ler((base || '{"valores": {"asa_frente": 30.5}}')::text) = 'SR001', 'fora do passo';
  assert pg_temp.ler((base || '{"valores": {"pneus_psi": {"fe": 19.9}}}')::text) = 'SR001', 'pressão baixa';
end $$;
rollback;

-- Partilhar: as mesmas regras de qualquer partilha.
begin;
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000047a1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000047a1"}', true);
end $$;
set local role authenticated;
do $$
declare
  bom constant jsonb := '{"formato": "lapsmate-setup", "versao": 1, "jogo": "f1-25", "carro": "f1",
    "pista": "pista:9", "condicao": "chuva-fraca", "temperatura_pista": 22,
    "valores": {"asa_frente": 40, "pneus_psi": {"fe": 22.5}}}';
  id uuid;
  r record;
  i int;
begin
  -- Sem tipo no ficheiro nem no pedido: recusa-se; com o tipo do pedido, fica.
  assert pg_temp.codigo(format('select public.partilhar_setup_ficheiro(%L)', bom)) = 'SF001', 'sem tipo';
  assert pg_temp.codigo(format('select public.partilhar_setup_ficheiro(%L, %L)', bom, 'treino')) = 'SF001', 'tipo inválido';
  id := public.partilhar_setup_ficheiro(bom, 'corrida');
  select * into strict r from public.setup_publico(id);
  assert r.autor = 'rita_47' and r.meu and r.jogo = 'f1-25' and r.pista = 'pista:9' and r.condicao = 'chuva-fraca', format('%s', r);
  assert r.tipo = 'corrida' and r.valores = bom -> 'valores', format('%s', r);
  -- Sem volta: sem tempo; a temperatura conta como indicada pelo piloto.
  assert r.tempo_ms is null, 'sem tempo';
  assert r.temperatura_pista = 22 and r.temperatura_origem = 'piloto', format('%s', r);
  assert public.estado_regras_setup(id) = 'sem_limites';
  -- O tipo do ficheiro ganha ao do pedido.
  id := public.partilhar_setup_ficheiro(bom || '{"tipo": "qualificacao"}', 'corrida');
  assert (select tipo from public.setup_publico(id)) = 'qualificacao';
  -- Valores fora das regras e ficheiros inválidos: nada entra.
  assert pg_temp.codigo(format('select public.partilhar_setup_ficheiro(%L, %L)',
    bom || '{"valores": {"turbo": 1}}', 'corrida')) = 'SR001', 'regras';
  assert pg_temp.codigo(format('select public.partilhar_setup_ficheiro(%L, %L)',
    bom || '{"tempo_ms": 1}', 'corrida')) = 'SF001', 'tempo no ficheiro';
  assert pg_temp.codigo(format('select public.partilhar_setup_ficheiro(%L, %L)',
    bom || '{"jogo": "iracing"}', 'corrida')) = 'SF002', 'jogo sem regras';
  assert (select count(*) from public.public_setups where pista = 'pista:9' and condicao = 'chuva-fraca') = 2, 'só 2';
  -- Limite de 10 setups novos em 24 h (SL001), como nas partilhas de voltas.
  for i in 1 .. 8 loop
    perform public.partilhar_setup_ficheiro(bom, 'corrida');
  end loop;
  assert pg_temp.codigo(format('select public.partilhar_setup_ficheiro(%L, %L)', bom, 'corrida')) = 'SL001', 'limite';
  assert (select count(*) from public.public_setups where pista = 'pista:9' and condicao = 'chuva-fraca') = 10;
end $$;
-- O autor fica sempre quem chama (a RLS): os 10 são da Rita.
reset role;
do $$ begin
  assert (select count(*) from public.public_setups where user_id = '00000000-0000-0000-0000-0000000047a1') = 10;
  assert (select count(*) from public.public_setups where user_id <> '00000000-0000-0000-0000-0000000047a1') = 0;
  assert (select count(*) from public.public_setups where lap_id is not null or tempo_ms is not null) = 0;
end $$;
rollback;

-- Permissões: anon não executa; as funções internas continuam fechadas.
do $$ begin
  assert not has_function_privilege('anon', 'public.setup_ficheiro_ler(jsonb)', 'execute');
  assert not has_function_privilege('anon', 'public.partilhar_setup_ficheiro(jsonb, text)', 'execute');
  assert has_function_privilege('authenticated', 'public.setup_ficheiro_ler(jsonb)', 'execute');
  assert has_function_privilege('authenticated', 'public.partilhar_setup_ficheiro(jsonb, text)', 'execute');
  assert not has_function_privilege('authenticated', 'public.setup_conferir(text, jsonb)', 'execute');
  -- A partilha corre com os direitos de quem chama (RLS e gatilhos), não como dono.
  assert not (select prosecdef from pg_proc where oid = 'public.partilhar_setup_ficheiro(jsonb, text)'::regprocedure);
  assert (select prosecdef from pg_proc where oid = 'public.setup_ficheiro_ler(jsonb)'::regprocedure);
end $$;

select 'ok 470_setup_ficheiro';
