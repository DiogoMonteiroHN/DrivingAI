-- Conversa por voz no debrief (20261220059000, contrato em docs/CHAMADA.md, secção 1): nasce
-- desligada; cada motivo de recusa; reserva e acerto em qualquer ordem; turnos repetidos, atrasados
-- e interrompidos; retomar com o tempo que resta; o aviso final que nunca chega; apagar a sessão e
-- a conta; quem lê o quê; e, no fim, pedidos ao mesmo tempo com várias ligações a sério (dblink).
--
-- Tudo aqui é SINTÉTICO: tempos, frases, ids e segredos inventados.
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
  return sqlstate;
end $$;
grant execute on function pg_temp.como(uuid, text), pg_temp.codigo(text) to public;

-- Atalhos do servidor (as funções a testar, com o que não interessa já preenchido).
create function pg_temp.valores() returns jsonb language sql as $$
  select '[{"ref": "volta_7", "texto": "volta 7: 1:31,400", "especialista": null},
           {"ref": "desgaste_medios", "texto": "médios: 2,1% por volta", "especialista": "pneus"}]'::jsonb $$;
create function pg_temp.pede(u uuid, s uuid, l text default 'pt-PT') returns jsonb language sql as $$
  select public.pedir_chamada(u, s, l, pg_temp.valores(), 'Pista seca.', '["pneus", "estratega"]',
    'Olá. A tua melhor foi a [[volta_7]].', '2026-12-24') $$;
create function pg_temp.turno(conversa text, posicao int, fala text default null, ouvido text default null) returns jsonb language sql as $$
  select public.turno_chamada(conversa, posicao, encode(sha256(convert_to(coalesce(fala, ''), 'UTF8')), 'hex'), fala, ouvido) $$;
create function pg_temp.frase(t text, quem text default null) returns jsonb language sql as $$
  select jsonb_build_object('fonte', t, 'texto', t, 'falado', t, 'especialista', quem) $$;
create function pg_temp.diz(turno jsonb, frases jsonb, fim text default null, decisoes jsonb default '[]', tipo text default null, ouvidas int default null) returns jsonb language sql as $$
  select public.guardar_turno((turno ->> 'turno')::bigint,
    coalesce(tipo, case turno ->> 'acao' when 'responder' then 'resposta' when 'despedir' then 'fim' else turno ->> 'acao' end),
    frases, decisoes, '{"entrada": 1000, "escrita": 2000, "leitura": 3000, "saida": 400}', fim, ouvidas) $$;
-- Uma chamada já aberta, com a abertura dita, na conversa `conversa`.
create function pg_temp.abre(u uuid, s uuid, conversa text) returns uuid language plpgsql as $$
declare r jsonb := pg_temp.pede(u, s);
begin
  assert (r ->> 'ok')::boolean, 'abre: ' || r::text;
  assert public.ligar_conversa((r ->> 'chamada')::uuid, conversa) = '{"ok": true}';
  assert pg_temp.diz(pg_temp.turno(conversa, 0), jsonb_build_array(pg_temp.frase('Olá.'), pg_temp.frase('Começamos pelos pneus?'))) = '{"guardado": true}';
  return (r ->> 'chamada')::uuid;
end $$;
-- Passa tempo por uma chamada (numa transação o now() não anda).
create function pg_temp.passa(p uuid, i interval) returns void language sql as $$
  update public.debrief_chamadas set criada_em = criada_em - i, prazo = prazo - i, aberta_em = aberta_em - i, fim = fim - i where id = p;
  update public.chamada_conversas set criada_em = criada_em - i, primeira_em = primeira_em - i, ultima_em = ultima_em - i, lida_em = lida_em - i where chamada_id = p;
  update public.chamada_turnos set pedido_em = pedido_em - i, feito_em = feito_em - i where chamada_id = p;
$$;
create function pg_temp.c(p uuid) returns public.debrief_chamadas language sql as $$ select * from public.debrief_chamadas where id = p $$;
-- "segundos euros" do piloto e de todos, este mês.
create function pg_temp.uso(u uuid) returns text language sql as $$
  select coalesce((select segundos || ' ' || eur from public.uso_chamada where user_id = u), '-') || ' | '
      || coalesce((select segundos || ' ' || eur from public.uso_chamada_total), '-') $$;
create function pg_temp.mensagens(p uuid) returns jsonb language sql as $$
  select coalesce(jsonb_agg(jsonb_build_array(papel, especialista, texto) order by id), '[]') from public.debrief_mensagens where chamada_id = p $$;

begin;
insert into auth.users (id, email)
select ('00000000-0000-4000-8000-0000006400' || x)::uuid, 'chamada' || x || '@exemplo.pt' from unnest(array['a0', 'b0', 'c0', 'd0', 'e0', 'f0']) x;
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-4000-8000-0000006400a0', 'Ana', 'Admin', '1990-01-01', 'chamada_admin'),
  ('00000000-0000-4000-8000-0000006400b0', 'Bruno', 'Paga', '1990-01-01', 'chamada_paga'),
  ('00000000-0000-4000-8000-0000006400c0', 'Carla', 'Beta', '1990-01-01', 'chamada_beta'),
  ('00000000-0000-4000-8000-0000006400d0', 'Duarte', 'Livre', '1990-01-01', 'chamada_gratis'),
  ('00000000-0000-4000-8000-0000006400e0', 'Eva', 'Jovem', current_date - interval '17 years', 'chamada_menor'),
  ('00000000-0000-4000-8000-0000006400f0', 'Fred', 'Outro', '1990-01-01', 'chamada_outro');
insert into public.super_admins (user_id) values ('00000000-0000-4000-8000-0000006400a0');
insert into public.subscriptions (user_id, fornecedor, estado, plano)
select id, 'stripe', 'ativa', 'pro' from public.profiles
 where nome_publico in ('chamada_admin', 'chamada_paga', 'chamada_menor', 'chamada_outro');
insert into public.beta_inscricoes (user_id, jogos, motivo, estado, acesso_ate, consentimento_em)
values ('00000000-0000-4000-8000-0000006400c0', '{f1-25}', 'teste', 'ativo', now() + interval '10 days', now());
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao)
select ('00000000-0000-4000-8000-0000006401' || right(id::text, 2))::uuid, id, 'f1-25', 2026, 'pista:5', 'f1', 'treino'
  from public.profiles where nome_publico like 'chamada\_%';

-- ---------------------------------------------------------------------------------------
-- 1. Nada nasce aberto.
do $$
declare
  f record;
  tabela text;
  papel text;
  cfg public.chamada_config;
begin
  select * into strict cfg from public.chamada_config;
  assert not cfg.ligada and cfg.so_admin and cfg.linguas = '{pt-PT}' and cfg.treino_excluido_em is null, 'devia nascer desligada';
  assert (cfg.minutos_piloto_mes, cfg.minutos_beta_mes, cfg.max_segundos, cfg.max_respostas, cfg.teto_minutos_mes, cfg.teto_eur_mes, cfg.teto_eur_piloto, cfg.creditos_reserva)
       = (30, 10, 600, 30, 15, 25.00, 4.00, 6000), cfg::text;

  -- Só o servidor.
  foreach tabela in array array['pedir_chamada(uuid,uuid,text,jsonb,text,jsonb,text,text)', 'retomar_chamada(uuid,uuid)',
    'ligar_conversa(uuid,text)', 'turno_chamada(text,int,text,text,text)', 'guardar_turno(bigint,text,jsonb,jsonb,jsonb,text,int)',
    'terminar_chamada(uuid,uuid,text)', 'liquidar_conversa(text,int,numeric,text,text,text)', 'conversa_apagada(text)', 'chamadas_por_acertar()',
    'config_chamada_servidor()', 'guardar_endereco_chamada(text)', 'rever_chamadas()'] loop
    assert has_function_privilege('service_role', 'public.' || tabela, 'execute'), tabela;
    assert not has_function_privilege('authenticated', 'public.' || tabela, 'execute'), 'authenticated chama ' || tabela;
    assert not has_function_privilege('anon', 'public.' || tabela, 'execute'), 'anon chama ' || tabela;
  end loop;
  -- Ninguém.
  foreach tabela in array array['chamada_falta()', 'chamada_disponivel(uuid,text)', 'frases_ouvidas(jsonb,text)', 'palavras_chamada(text)', 'chamada_falas(jsonb,int)',
    'chamada_apagada(uuid)', 'chamada_resposta_no_debrief(debrief_chamadas,chamada_turnos)', 'chamada_decisoes_no_debrief(debrief_chamadas,jsonb)',
    'fechar_chamada(uuid,text)', 'acertar_chamada(uuid)', 'chamadas_a_fechar()', 'conversas_a_ver()',
    'fim_da_conversa(debrief_chamadas,text,text,text,text)'] loop
    foreach papel in array array['anon', 'authenticated', 'service_role'] loop
      assert not has_function_privilege(papel, 'public.' || tabela, 'execute'), papel || ' chama ' || tabela;
    end loop;
  end loop;
  -- O piloto e o Super Admin, mas nunca o anónimo.
  foreach tabela in array array['estado_chamada(uuid,text)', 'definir_chamada_config(jsonb)', 'guardar_segredo_chamada(text,text)', 'admin_chamada()',
    'custos_por_piloto(date,date)', 'admin_metricas()', 'pedir_debrief(uuid)', 'guardar_debrief(uuid,text,text,jsonb)', 'exportar_meus_dados(text,int)'] loop
    assert has_function_privilege('authenticated', 'public.' || tabela, 'execute'), tabela;
    assert not has_function_privilege('anon', 'public.' || tabela, 'execute'), 'anon chama ' || tabela;
  end loop;
  -- search_path fixo em todas; e nenhum update ou delete sem where (o Supabase recusa-os pela API).
  for f in select p.oid::regprocedure as nome, p.prosrc, p.proconfig from pg_proc p
            where p.pronamespace = 'public'::regnamespace and p.proname ~ '(chamada|ligar_conversa|liquidar_conversa|fim_da_conversa|conversa_apagada|conversas_a_ver|guardar_turno|frases_ouvidas)' loop
    assert f.proconfig = array['search_path=""'], f.nome || ' sem search_path fixo';
    assert not exists (select 1 from regexp_split_to_table(f.prosrc, ';') s
                       where s ~* '\m(update|delete from)\s+public\.' and s !~* '\mwhere\M'), f.nome || ' tem um update sem where';
  end loop;

  foreach tabela in array array['chamada_config', 'debrief_chamadas', 'chamada_conversas', 'chamada_turnos', 'uso_chamada', 'uso_chamada_total'] loop
    assert (select relrowsecurity from pg_class where oid = ('public.' || tabela)::regclass), 'sem RLS: ' || tabela;
    foreach papel in array array['anon', 'authenticated'] loop
      assert not has_table_privilege(papel, 'public.' || tabela, 'insert,update,delete,truncate'), papel || ' escreve em ' || tabela;
      assert not has_any_column_privilege(papel, 'public.' || tabela, 'insert,update'), papel || ' escreve em colunas de ' || tabela;
    end loop;
    assert not has_any_column_privilege('anon', 'public.' || tabela, 'select'), 'anon lê ' || tabela;
  end loop;
  foreach tabela in array array['chamada_conversas', 'chamada_turnos', 'uso_chamada'] loop
    assert not has_any_column_privilege('authenticated', 'public.' || tabela, 'select'), 'authenticated lê ' || tabela;
  end loop;
  assert (select string_agg(a.attname, ',' order by a.attnum) from pg_attribute a
          where a.attrelid = 'public.debrief_chamadas'::regclass and a.attnum > 0
            and has_column_privilege('authenticated', a.attrelid, a.attnum, 'select'))
       = 'id,session_id,lingua,estado,criada_em,aberta_em,fim,segundos,motivo_fim', 'colunas que o piloto lê';
  assert not has_table_privilege('service_role', 'public.chamada_config', 'truncate'), 'a configuração é auditada: ninguém a trunca';
end $$;

-- ---------------------------------------------------------------------------------------
-- 2. Super Admin: configuração e segredos.
select pg_temp.como('00000000-0000-4000-8000-0000006400b0');
do $$ begin
  assert pg_temp.codigo($q$select public.definir_chamada_config('{"so_admin": false}')$q$) = '42501', 'piloto muda a configuração';
  assert pg_temp.codigo($q$select public.guardar_segredo_chamada('elevenlabs', 'chave_sintetica_000000000')$q$) = '42501', 'piloto guarda segredos';
  assert pg_temp.codigo('select public.admin_chamada()') = '42501', 'piloto lê o painel';
  assert (select count(*) from public.chamada_config) = 0 and (select count(*) from public.uso_chamada_total) = 0, 'piloto lê a configuração';
end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000006400a0', 'aal1');
do $$ begin
  assert pg_temp.codigo($q$select public.definir_chamada_config('{"so_admin": false}')$q$) = '42501', 'sem 2FA';
  assert pg_temp.codigo('select public.admin_chamada()') = '42501' and (select count(*) from public.chamada_config) = 0, 'sem 2FA lê';
end $$;
reset role;

select pg_temp.como('00000000-0000-4000-8000-0000006400a0', 'aal2');
do $$
declare
  mau text;
  r jsonb := public.admin_chamada();
begin
  assert r -> 'segredos' = '{"elevenlabs": false, "modelo": false, "webhook": false}' and r -> 'config' ->> 'ligada' = 'false'
     and r -> 'falta' = '["treino", "segredos", "agentes", "vozes", "ronda"]'
     and r -> 'mes' = '{"segundos": 0, "eur": 0, "chamadas": 0, "pct": 0}', r::text;
  foreach mau in array array['null', '[]', '"x"', '{"ligadaa": true}', '{"id": false}', '{"endereco": "https://x.pt/functions/v1/chamada"}',
    '{"ronda_em": "2026-12-24"}', '{"ligada": null}', '{"ligada": "talvez"}', '{"linguas": []}', '{"linguas": ["pt-PT", "fr-FR"]}', '{"linguas": [null]}',
    '{"minutos_piloto_mes": 601}', '{"minutos_beta_mes": -1}', '{"max_segundos": 59}', '{"max_segundos": 601}', '{"max_segundos": 90.5}', '{"max_respostas": 0}',
    '{"teto_minutos_mes": -1}', '{"teto_eur_mes": 10001}', '{"teto_eur_piloto": -1}', '{"usd_por_eur": 0}', '{"usd_por_eur": "NaN"}',
    '{"precos_modelo": {"entrada": 2}}', '{"precos_modelo": {"entrada": 2, "escrita": 2, "leitura": 1, "saida": "10"}}',
    '{"precos_modelo": {"entrada": 2, "escrita": 2, "leitura": 1, "saida": 10, "outro": 1}}', '{"treino_excluido_em": "ontem à tarde"}',
    '{"modelo": "outro-modelo"}', '{"modelo_voz": "v4"}', '{"agentes": {"pt-PT": "curto"}}', '{"agentes": {"fr-FR": "agent_sintetico01"}}',
    '{"agentes": {"pt-PT": 12345678}}', '{"agentes": {"pt-PT": ["agent_sintetico01"]}}', '{"agentes": []}', '{"vozes": []}', '{"vozes": {"pt-PT": "vozSintetica00"}}',
    '{"vozes": {"pt-PT": {"engenheiro": "vozSintetica00", "voz1": "vozSintetica01", "voz2": "vozSintetica02"}}}',
    '{"vozes": {"pt-PT": {"engenheiro": "vozSintetica00", "voz1": "vozSintetica01", "voz2": "vozSintetica02", "voz4": "vozSintetica03"}}}',
    '{"vozes": {"pt-PT": {"engenheiro": "vozSintetica00", "voz1": "vozSintetica01", "voz2": "vozSintetica02", "voz3": 1234567890}}}',
    '{"webhook_id": "a b c d"}', '{"eur_por_minuto_chamada": 11}', '{"eur_por_minuto_chamada": null}'] loop
    assert pg_temp.codigo(format('select public.definir_chamada_config(%L)', mau)) = '22023',
      mau || ': ' || pg_temp.codigo(format('select public.definir_chamada_config(%L)', mau));
  end loop;
  foreach mau in array array['elevenlabs, curta', 'elevenlabs,chave sintetica com espacos 000', 'modelo,chave_sintetica_000000000', 'webhook,curto', 'outro,chave_sintetica_000000000'] loop
    assert pg_temp.codigo(format('select public.guardar_segredo_chamada(%L, %L)', split_part(mau, ',', 1), split_part(mau, ',', 2))) = '22023', mau;
  end loop;
  assert pg_temp.codigo('select public.guardar_segredo_chamada(null, null)') = '22023';

  perform public.definir_chamada_config('{"segredo_modelo_id": "secret_sintetico01"}');
  perform public.guardar_segredo_chamada('elevenlabs', 'chave_sintetica_000000000');
  assert (select segredo_modelo_id from public.chamada_config) = 'secret_sintetico01';
  perform public.guardar_segredo_chamada('modelo', repeat('m', 43));
  assert (select segredo_modelo_id is null from public.chamada_config), 'um segredo novo do modelo não fica com o registo do antigo';
  perform public.guardar_segredo_chamada('webhook', 'whsec_sintetico_0001');
  perform public.definir_chamada_config('{"max_segundos": 300, "eur_por_minuto_chamada": 0.2}');
  perform public.definir_chamada_config('{"max_segundos": 600, "eur_por_minuto_chamada": 0.11, "agentes": {"pt-PT": "agent_sintetico01"},
    "vozes": {"pt-PT": {"engenheiro": "vozSintetica00", "voz1": "vozSintetica01", "voz2": "vozSintetica02", "voz3": "vozSintetica03"}}}');
  -- Sem a data da exclusão do treino e sem a ronda a correr, não liga (e nada muda).
  assert pg_temp.codigo($q$select public.definir_chamada_config('{"ligada": true, "max_respostas": 7}')$q$) = 'P0001', 'liga com coisas por fazer';
  assert pg_temp.codigo($q$select public.definir_chamada_config('{"ligada": "true"}')$q$) = 'P0001', 'com "true" entre aspas também não';
  r := public.admin_chamada();
  assert r -> 'falta' = '["treino", "ronda"]' and r #>> '{config,max_respostas}' = '30' and r #>> '{config,ligada}' = 'false', r::text;
  assert r -> 'segredos' = '{"elevenlabs": true, "modelo": true, "webhook": true}' and (r #> '{config,segredos_em}') ?& array['elevenlabs', 'modelo', 'webhook'];
  assert position('sintetica_0' in r::text) = 0 and position('mmmm' in r::text) = 0 and position('whsec' in r::text) = 0, 'um segredo saiu';
  assert (select max_segundos from public.chamada_config) = 600, 'o Super Admin lê a configuração';
end $$;
reset role;
do $$ begin
  assert (select count(*) from public.admin_auditoria where area = 'chamada' and feito_por = '00000000-0000-4000-8000-0000006400a0') = 6, 'alterações por registar';
  assert not exists (select 1 from public.admin_auditoria where area = 'chamada' and (antes::text || depois::text) ~ '(sintetica_0|mmmm|whsec)'), 'segredo na auditoria';
end $$;

-- A ronda (um pg_net a fingir): sem endereço não faz nada; com ele, marca a passagem e só chama se houver trabalho.
create schema if not exists net;
create temp table pedidos_http (url text);
create function net.http_post(url text, body jsonb, timeout_milliseconds integer) returns bigint language sql as $$
  insert into pg_temp.pedidos_http values (url); select 1::bigint $$;
do $$ begin
  assert not public.rever_chamadas() and (select ronda_em is null from public.chamada_config), 'sem endereço';
  assert pg_temp.codigo($q$select public.guardar_endereco_chamada('http://x.supabase.co/functions/v1/chamada')$q$) = '22023'
     and pg_temp.codigo($q$select public.guardar_endereco_chamada('https://x.supabase.co/functions/v1/chamada/ronda')$q$) = '22023'
     and pg_temp.codigo('select public.guardar_endereco_chamada(null)') = '22023';
  perform public.guardar_endereco_chamada('https://x.supabase.co/functions/v1/chamada');
  assert not public.rever_chamadas(), 'nada a rever';
  assert (select ronda_em = now() from public.chamada_config) and not exists (select 1 from pedidos_http);
end $$;
select pg_temp.como('00000000-0000-4000-8000-0000006400a0', 'aal2');
do $$ begin
  assert pg_temp.codigo($q$select public.definir_chamada_config('{"ligada": true}')$q$) = 'P0001', 'liga sem a exclusão do treino';
  perform public.definir_chamada_config('{"ligada": true, "treino_excluido_em": "2026-01-01T00:00:00Z"}');
  assert (public.admin_chamada() ->> 'falta') = '[]';
end $$;
reset role;
set local role service_role;
do $$
declare r jsonb := public.config_chamada_servidor();
begin
  assert r ->> 'chave_elevenlabs' = 'chave_sintetica_000000000' and r ->> 'segredo_modelo' = repeat('m', 43)
     and r ->> 'segredo_webhook' = 'whsec_sintetico_0001' and r -> 'ligada' = 'true' and r #>> '{agentes,pt-PT}' = 'agent_sintetico01', r::text;
  assert (select string_agg(k, ',' order by k) from jsonb_object_keys(r) k)
    = 'agentes,chave_elevenlabs,creditos_reserva,ligada,max_segundos,modelo,modelo_voz,segredo_modelo,segredo_modelo_id,segredo_webhook,vozes,webhook_id';
end $$;
reset role;

-- ---------------------------------------------------------------------------------------
-- 3. Cada motivo de recusa, pela ordem do contrato. O teto de todos fica largo, salvo onde se testa.
update public.chamada_config set teto_minutos_mes = 1000, teto_eur_mes = 1000 where id;
savepoint recusas;
do $$
declare
  a constant uuid := '00000000-0000-4000-8000-0000006400a0';
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  c constant uuid := '00000000-0000-4000-8000-0000006400c0';
  d constant uuid := '00000000-0000-4000-8000-0000006400d0';
  e constant uuid := '00000000-0000-4000-8000-0000006400e0';
  sa constant uuid := '00000000-0000-4000-8000-0000006401a0';
  sb constant uuid := '00000000-0000-4000-8000-0000006401b0';
  sc constant uuid := '00000000-0000-4000-8000-0000006401c0';
  sd constant uuid := '00000000-0000-4000-8000-0000006401d0';
  se constant uuid := '00000000-0000-4000-8000-0000006401e0';
  ficha constant text := '[{"ref": "volta_7", "texto": "volta 7: 1:31,400", "especialista": null}]';
  r jsonb;
  m text;
begin
  -- Só Super Admin (de origem): o piloto não, o Super Admin sim.
  assert pg_temp.pede(b, sb) = '{"ok": false, "erro": "desligada"}', 'so_admin';
  assert (pg_temp.pede(a, sa) ->> 'ok')::boolean, 'o Super Admin devia poder';
  update public.chamada_config set so_admin = false where id;
  -- desligada: interruptor, treino, língua, agente e vozes.
  foreach m in array array['ligada = false', 'treino_excluido_em = null', 'linguas = ''{en-GB}''', 'agentes = ''{}''', 'vozes = ''{}'''] loop
    begin
      execute 'update public.chamada_config set ' || m || ' where id';
      assert pg_temp.pede(b, sb) = '{"ok": false, "erro": "desligada"}', m;
      raise exception 'desfazer' using errcode = 'UNDO0';
    exception when sqlstate 'UNDO0' then null;
    end;
  end loop;
  assert pg_temp.pede(b, sb, 'en-GB') = '{"ok": false, "erro": "desligada"}', 'língua por abrir';
  assert pg_temp.pede(d, sd) = '{"ok": false, "erro": "plano"}', 'plano grátis';
  assert pg_temp.pede(e, se) = '{"ok": false, "erro": "idade"}', '17 anos';
  update public.profiles set data_nascimento = current_date - interval '18 years' where id = e;
  assert (pg_temp.pede(e, se) ->> 'ok')::boolean, '18 anos feitos hoje';
  assert public.pedir_chamada(b, sb, 'pt-PT', '[]', '', '[]', 'Olá.', '1') = '{"ok": false, "erro": "sem_dados"}', 'sem valores';

  -- Pedidos mal formados e sessão de outro.
  assert pg_temp.codigo(format('select pg_temp.pede(%L, %L)', b, sa)) = '42501', 'sessão de outro piloto';
  assert pg_temp.codigo(format('select pg_temp.pede(%L, %L)', b, gen_random_uuid())) = '42501', 'sessão que não existe';
  foreach m in array array[
    $q$'fr-FR', '$F', '', '[]', 'Olá.', '1'$q$, $q$null, '$F', '', '[]', 'Olá.', '1'$q$, $q$'pt-PT', '{}', '', '[]', 'Olá.', '1'$q$, $q$'pt-PT', null, '', '[]', 'Olá.', '1'$q$,
    $q$'pt-PT', '[{"ref": "Volta 7", "texto": "x"}]', '', '[]', 'Olá.', '1'$q$, $q$'pt-PT', '[{"ref": "a", "texto": ""}]', '', '[]', 'Olá.', '1'$q$,
    $q$'pt-PT', '[{"ref": "a"}]', '', '[]', 'Olá.', '1'$q$, $q$'pt-PT', '[{"ref": 7, "texto": "x"}]', '', '[]', 'Olá.', '1'$q$, $q$'pt-PT', '["a"]', '', '[]', 'Olá.', '1'$q$,
    $q$'pt-PT', '[{"ref": "a", "texto": "x"}, {"ref": "a", "texto": "y"}]', '', '[]', 'Olá.', '1'$q$,
    $q$'pt-PT', '[{"ref": "a", "texto": "x", "especialista": "mecanico"}]', '', '[]', 'Olá.', '1'$q$,
    $q$'pt-PT', jsonb_build_array(jsonb_build_object('ref', 'a', 'texto', repeat('x', 161))), '', '[]', 'Olá.', '1'$q$,
    $q$'pt-PT', (select jsonb_agg(jsonb_build_object('ref', 'v' || i, 'texto', 'x')) from generate_series(1, 251) i), '', '[]', 'Olá.', '1'$q$,
    $q$'pt-PT', '$F', repeat('n', 12001), '[]', 'Olá.', '1'$q$,
    $q$'pt-PT', '$F', '', '["pneus", "pneus"]', 'Olá.', '1'$q$, $q$'pt-PT', '$F', '', '["mecanico"]', 'Olá.', '1'$q$, $q$'pt-PT', '$F', '', '{}', 'Olá.', '1'$q$,
    $q$'pt-PT', '$F', '', '[null]', 'Olá.', '1'$q$, $q$'pt-PT', '$F', '', '["pneus", "energia", "setup", "spotter"]', 'Olá.', '1'$q$,
    $q$'pt-PT', '$F', '', '[]', '', '1'$q$, $q$'pt-PT', '$F', '', '[]', null, '1'$q$, $q$'pt-PT', '$F', '', '[]', repeat('a', 601), '1'$q$,
    $q$'pt-PT', '$F', '', '[]', 'Olá.', 'versão 1'$q$, $q$'pt-PT', '$F', '', '[]', 'Olá.', null$q$] loop
    m := format('select public.pedir_chamada(%L, %L, %s)', b, sb, replace(m, '$F', ficha));
    assert pg_temp.codigo(m) = '22023', pg_temp.codigo(m) || ': ' || m;
  end loop;
  assert not exists (select 1 from public.uso_chamada where user_id = b), 'uma recusa não gasta nada';

  -- Aceite: reserva o tempo e o custo, conta a tentativa e devolve o contrato.
  r := pg_temp.pede(b, sb);
  assert r - 'chamada' = '{"ok": true, "lingua": "pt-PT", "max_s": 600, "agente": "agent_sintetico01", "participantes": ["pneus", "estratega"],
    "vozes": {"engenheiro": "vozSintetica00", "voz1": "vozSintetica01", "voz2": "vozSintetica02", "voz3": "vozSintetica03"}}', r::text;
  assert (select (segundos, eur, tentativas) = (600, 1.1, 1) from public.uso_chamada where user_id = b), pg_temp.uso(b);
  assert (select estado = 'a_tocar' and prazo = now() + interval '2 minutes' and aviso_em = now() and aviso_versao = '2026-12-24'
                 and valores = pg_temp.valores() and mes = date_trunc('month', now() at time zone 'utc')::date
          from public.debrief_chamadas where id = (r ->> 'chamada')::uuid);
  -- em_curso, com a que está por terminar.
  assert pg_temp.pede(b, sb) = jsonb_build_object('ok', false, 'erro', 'em_curso', 'chamada', r ->> 'chamada'), 'em curso';
  -- Canceladas contam: a 4.ª na mesma hora não passa, e a 7.ª em 24 h também não.
  assert public.terminar_chamada(b, (r ->> 'chamada')::uuid, 'piloto') = '{"estado": "sem_efeito"}';
  for i in 2..3 loop
    r := pg_temp.pede(b, sb);
    assert public.terminar_chamada(b, (r ->> 'chamada')::uuid, 'piloto') = '{"estado": "sem_efeito"}', 'tentativa ' || i;
  end loop;
  assert pg_temp.pede(b, sb) = '{"ok": false, "erro": "tentativas"}', 'a 4.ª na mesma hora';
  assert (select (segundos, eur, tentativas) = (0, 0, 3) from public.uso_chamada where user_id = b), 'a reserva voltou e as tentativas ficaram: ' || pg_temp.uso(b);
  perform pg_temp.passa(x.id, interval '2 hours') from public.debrief_chamadas x where x.user_id = b;
  for i in 4..6 loop
    r := pg_temp.pede(b, sb);
    assert public.terminar_chamada(b, (r ->> 'chamada')::uuid, 'piloto') = '{"estado": "sem_efeito"}', 'tentativa ' || i || ': ' || r::text;
    perform pg_temp.passa((r ->> 'chamada')::uuid, interval '2 hours');
  end loop;
  assert pg_temp.pede(b, sb) = '{"ok": false, "erro": "tentativas"}', 'a 7.ª em 24 h';
  perform pg_temp.passa(x.id, interval '24 hours') from public.debrief_chamadas x where x.user_id = b;
  -- As que falham por nossa causa não contam para esses, mas têm um limite folgado: 10 por hora e 30 em 24 h.
  for h in 1..3 loop
    for i in 1..10 loop
      r := pg_temp.pede(b, sb);
      assert public.terminar_chamada(b, (r ->> 'chamada')::uuid, case when i % 2 = 0 then 'falhou' else 'sem_creditos' end) = '{"estado": "sem_efeito"}', i || ': ' || r::text;
    end loop;
    if h < 3 then
      assert pg_temp.pede(b, sb) = '{"ok": false, "erro": "tentativas"}', 'a 11.ª falhada na mesma hora';
    end if;
    perform pg_temp.passa(x.id, interval '2 hours') from public.debrief_chamadas x where x.user_id = b;
  end loop;
  assert pg_temp.pede(b, sb) = '{"ok": false, "erro": "tentativas"}', 'a 31.ª falhada em 24 h';
  perform pg_temp.passa(x.id, interval '24 hours') from public.debrief_chamadas x where x.user_id = b;
  -- Uma por acabar com o prazo passado fecha-se sozinha e não impede a seguinte.
  r := pg_temp.pede(b, sb);
  perform pg_temp.passa((r ->> 'chamada')::uuid, interval '2 minutes');
  assert (pg_temp.pede(b, sb) ->> 'ok')::boolean, 'a anterior já tinha acabado';
  assert (pg_temp.c((r ->> 'chamada')::uuid)).estado = 'sem_efeito' and (pg_temp.c((r ->> 'chamada')::uuid)).motivo_fim = 'sem_resposta';
end $$;
rollback to savepoint recusas;

-- Minutos e euros, do piloto e de todos. `max_s` é o menor dos cinco limites.
update public.chamada_config set so_admin = false where id;
savepoint limites;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  c constant uuid := '00000000-0000-4000-8000-0000006400c0';
  sb constant uuid := '00000000-0000-4000-8000-0000006401b0';
  sc constant uuid := '00000000-0000-4000-8000-0000006401c0';
  mes constant date := date_trunc('month', now() at time zone 'utc')::date;
  t record;
  r jsonb;
begin
  for t in select * from (values
    -- piloto, já gasto por ele (s, €), já gasto por todos (s, €), o que se espera
    (b, 0, 0.0, 0, 0.0, '600'),
    (b, 1500, 0.0, 1500, 0.0, '300'),              -- faltam 5 dos 30 minutos
    (b, 1740, 0.0, 1740, 0.0, '60'),               -- falta 1 minuto certo
    (b, 1741, 0.0, 1741, 0.0, 'limite_piloto'),    -- faltam 59 s
    (c, 0, 0.0, 0, 0.0, '600'),                    -- beta: 10 minutos
    (c, 541, 0.0, 541, 0.0, 'limite_piloto'),
    (b, 600, 3.78, 600, 3.78, '120'),              -- faltam 0,22 € dos 4 €: 120 s a 0,11 €/min
    (b, 600, 3.9, 600, 3.9, 'limite_piloto'),
    (b, 0, 0.0, 59700, 0.0, '300'),                -- de todos: faltam 5 dos 1000 minutos
    (b, 0, 0.0, 59941, 0.0, 'teto'),
    (b, 0, 0.0, 600, 999.67, '180'),               -- de todos: faltam 0,33 €
    (b, 0, 0.0, 600, 999.9, 'teto')
  ) v (quem, s, eur, ts, teur, espero) loop
    begin
      insert into public.uso_chamada (user_id, mes, segundos, eur) values (t.quem, mes, t.s, t.eur);
      insert into public.uso_chamada_total (mes, segundos, eur) values (mes, t.ts, t.teur);
      -- O que se gastou noutro mês não conta.
      insert into public.uso_chamada (user_id, mes, segundos, eur) values (t.quem, mes - interval '1 month', 99999, 999);
      insert into public.uso_chamada_total (mes, segundos, eur) values (mes - interval '1 month', 9999999, 99999);
      r := pg_temp.pede(t.quem, case t.quem when b then sb else sc end);
      assert coalesce(r ->> 'max_s', r ->> 'erro') = t.espero, t::text || ' deu ' || r::text;
      assert (select sum(segundos) from public.uso_chamada_total where uso_chamada_total.mes = date_trunc('month', now() at time zone 'utc')::date) <= 60000;
      raise exception 'desfazer' using errcode = 'UNDO0';
    exception when sqlstate 'UNDO0' then null;
    end;
  end loop;
  -- Sem preço por minuto, só contam os minutos.
  update public.custos_precos set eur_por_minuto_chamada = 0 where id;
  assert pg_temp.pede(b, sb) ->> 'max_s' = '600', 'preço a zero';
end $$;
rollback to savepoint limites;

-- ---------------------------------------------------------------------------------------
-- 4. A mesma chamada vista pelo piloto (estado_chamada): só a dele, com os motivos.
savepoint estado;
do $$ begin perform pg_temp.pede('00000000-0000-4000-8000-0000006400f0', '00000000-0000-4000-8000-0000006401f0'); end $$;
select pg_temp.como('00000000-0000-4000-8000-0000006400b0');
do $$ begin
  assert public.estado_chamada() = '{"disponivel": true, "minutos_restantes": 30, "max_s": 600}', public.estado_chamada()::text;
  assert public.estado_chamada(null, 'en-GB') = '{"disponivel": false, "motivo": "desligada", "minutos_restantes": 0, "max_s": 0}';
  assert pg_temp.codigo($q$select public.estado_chamada(null, 'xx')$q$) = '22023';
  assert public.estado_chamada(gen_random_uuid()) is null, 'chamada que não existe';
end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000006400d0');
do $$ begin assert public.estado_chamada() ->> 'motivo' = 'plano'; end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000006400e0');
do $$ begin assert public.estado_chamada() ->> 'motivo' = 'idade'; end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000006400f0');
do $$
declare r jsonb := public.estado_chamada();
begin
  assert r - 'chamada_por_terminar' = '{"disponivel": false, "motivo": "em_curso", "minutos_restantes": 20, "max_s": 0}', r::text;
  assert public.estado_chamada((r ->> 'chamada_por_terminar')::uuid) = '{"estado": "a_tocar", "resta_s": 600, "falas": [], "decisoes": []}';
end $$;
reset role;
select pg_temp.como(null);
do $$ begin assert pg_temp.codigo('select public.estado_chamada()') = '42501', 'anónimo'; end $$;
reset role;
insert into public.uso_chamada (user_id, mes, segundos) values ('00000000-0000-4000-8000-0000006400b0', date_trunc('month', now() at time zone 'utc')::date, 1800);
select pg_temp.como('00000000-0000-4000-8000-0000006400b0');
do $$ begin assert public.estado_chamada() = '{"disponivel": false, "motivo": "limite_piloto", "minutos_restantes": 0, "max_s": 0}'; end $$;
reset role;
rollback to savepoint estado;

-- ---------------------------------------------------------------------------------------
-- 5. Quantas frases se ouviram, e as falas juntas por quem fala.
do $$
declare
  f constant jsonb := jsonb_build_array(pg_temp.frase('Perdeste tempo na sétima volta.'), pg_temp.frase('<Pneus>Os médios gastaram-se.</Pneus>', 'pneus'),
                                        pg_temp.frase('Ouve isto.', 'pneus'), pg_temp.frase('Como sentiste?'));
begin
  assert public.frases_ouvidas(f, 'Perdeste tempo na sétima volta. Os médios gastaram-se. Ouve isto. Como sentiste?') = 4, 'todas';
  assert public.frases_ouvidas(f, 'PERDESTE tempo, na sétima volta… <Pneus>Os médios') = 1, 'a segunda ficou a meio';
  assert public.frases_ouvidas(f, 'perdeste tem') = 0 and public.frases_ouvidas(f, '…') = 0, 'nenhuma inteira';
  assert public.frases_ouvidas(f, 'Outra coisa qualquer.') is null, 'não é o início do que se disse';
  assert public.frases_ouvidas(f, 'Perdeste tempo na sétima volta. Os médios gastaram-se. Ouve isto. Como sentiste? E mais.') is null, 'mais do que se disse';
  assert (select array_agg(coalesce(especialista, '-') || ':' || texto || ':' || de || '-' || ate) from public.chamada_falas(f, null))
    = array['-:Perdeste tempo na sétima volta.:1-1', 'pneus:<Pneus>Os médios gastaram-se.</Pneus> Ouve isto.:2-3', '-:Como sentiste?:4-4'];
  assert (select count(*) from public.chamada_falas(f, 2)) = 2 and (select count(*) from public.chamada_falas(f, 0)) = 0;
end $$;

-- ---------------------------------------------------------------------------------------
-- 6. Uma conversa inteira: abertura, resposta, piloto que continua a falar, pedidos repetidos e
--    atrasados, silêncios, fim, cópia para o debrief e acerto.
savepoint conversa;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  sb constant uuid := '00000000-0000-4000-8000-0000006401b0';
  k constant text := 'conv_sintetica0001';
  p jsonb := pg_temp.pede(b, sb);
  ch uuid := (p ->> 'chamada')::uuid;
  r jsonb;
  velho jsonb;
  n bigint;
begin
  assert pg_temp.turno(k, 0) = '{"acao": "fim", "motivo": "desconhecida"}', 'antes de ligar';
  assert public.ligar_conversa(ch, k) = '{"ok": true}' and public.ligar_conversa(ch, k) = '{"ok": true}', 'repetir não faz nada';
  assert pg_temp.codigo($q$select public.ligar_conversa(null, 'a b')$q$) = '22023';
  assert public.ligar_conversa(gen_random_uuid(), 'conv_sintetica0002') = '{"ok": false, "motivo": "desconhecida"}';

  -- Abertura: abre a chamada e o prazo começa a contar.
  r := pg_temp.turno(k, 0);
  assert r - array['turno', 'valores'] = '{"acao": "abertura", "ordem": 1, "motivo": null, "lingua": "pt-PT", "resta_s": 600, "avisar_fim": false, "falhas": 0,
    "silencios": 1, "participantes": ["pneus", "estratega"], "notas": "Pista seca.", "abertura": "Olá. A tua melhor foi a [[volta_7]].", "historico": []}', r::text;
  assert r -> 'valores' = pg_temp.valores();
  assert (select (estado, aberta_em, prazo, respostas) = ('aberta', now(), now() + interval '600 seconds', 0) from public.debrief_chamadas x where x.id = ch);
  assert pg_temp.turno(k, 0) = '{"acao": "esperar"}', 'ainda a ser feita';
  assert pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Olá.'), pg_temp.frase('Começamos pelos pneus?'))) = '{"guardado": true}';
  assert pg_temp.turno(k, 0) -> 'fim' = 'null' and jsonb_array_length(pg_temp.turno(k, 0) -> 'frases') = 2, 'repetir a mesma resposta';

  -- O piloto interrompeu a abertura e respondeu; depois continuou a falar (a mesma posição).
  velho := pg_temp.turno(k, 2, 'Sim, acho que', 'Olá. Come');
  assert velho ->> 'acao' = 'responder' and velho #>> '{historico,0,frases}' like '%Olá.%' and jsonb_array_length(velho #> '{historico,0,frases}') = 1, 'só o que ele ouviu: ' || velho::text;
  r := pg_temp.turno(k, 2, 'Sim, acho que perdi aderência no fim.', 'Olá. Come');
  assert r ->> 'acao' = 'responder' and r ->> 'ordem' = '3' and jsonb_array_length(r -> 'historico') = 1;
  assert (pg_temp.c(ch)).respostas = 2, 'cada pedido ao modelo conta';
  assert pg_temp.diz(velho, jsonb_build_array(pg_temp.frase('Não chegou a ser dita.'))) = '{"guardado": false, "motivo": "substituido"}';
  assert pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Isso bate certo.'), pg_temp.frase('Vi o desgaste, médios: 2,1% por volta.', 'pneus'), pg_temp.frase('Passamos a gerir.')),
    null, '[{"tipo": "treino", "texto": "Gerir os pneus na entrada."}]') = '{"guardado": true}';
  assert pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Outra vez.'))) = '{"guardado": false, "motivo": "repetido"}';
  assert (pg_temp.c(ch)).tokens = '{"entrada": 4000, "escrita": 8000, "leitura": 12000, "saida": 1600}', 'os tokens contam sempre: ' || (pg_temp.c(ch)).tokens::text;

  -- Calado: duas vezes fala-se, à terceira despede-se. Uma resposta pelo meio recomeça a conta.
  r := pg_temp.turno(k, 4);
  assert r ->> 'acao' = 'silencio' and r ->> 'silencios' = '1' and r -> 'historico' -> 1 -> 'decisoes' = '[{"tipo": "treino", "texto": "Gerir os pneus na entrada."}]', r::text;
  perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Estou aqui, quando quiseres.')));
  assert pg_temp.turno(k, 2, 'Sim, acho que') #>> '{frases,0,texto}' = 'Estou aqui, quando quiseres.', 'um pedido atrasado repete a última resposta';
  r := pg_temp.turno(k, 6, 'Diz lá.');
  assert r ->> 'silencios' = '0' and r ->> 'falhas' = '0';
  perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Perdi a ligação aos dados, repete.')), null, 'null', 'falha');
  for i in 1..2 loop
    r := pg_temp.turno(k, 6 + i);
    assert r ->> 'acao' = 'silencio' and r ->> 'silencios' = i::text and r ->> 'falhas' = '1', r::text;
    perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Continuo aqui.')));
  end loop;
  r := pg_temp.turno(k, 9);
  assert r ->> 'acao' = 'despedir' and r ->> 'motivo' = 'silencio' and r ->> 'silencios' = '3', r::text;

  -- O que o piloto vê a meio: a fala dele aparece logo, mesmo com a resposta por fazer.
  velho := pg_temp.turno(k, 10, 'Desculpa, estava ao telefone.');
  perform set_config('request.jwt.claim.sub', b::text, true);
  r := public.estado_chamada(ch);
  assert r ->> 'estado' = 'aberta' and r ->> 'resta_s' = '600' and r -> 'decisoes' = '[{"tipo": "treino", "texto": "Gerir os pneus na entrada."}]', r::text;
  assert r -> 'falas' -> 0 = '{"papel": "engenheiro", "especialista": null, "texto": "Olá."}', r::text;
  assert r -> 'falas' -> 3 = '{"papel": "engenheiro", "especialista": "pneus", "texto": "Vi o desgaste, médios: 2,1% por volta."}', r::text;
  assert r -> 'falas' -> -1 = '{"papel": "piloto", "especialista": null, "texto": "Desculpa, estava ao telefone."}', r::text;
  assert not exists (select 1 from public.debrief_mensagens x where x.session_id = sb), 'só se copia quando acaba';

  -- Uma resposta que ninguém acabou caduca em 20 s; a repetição faz-se de novo.
  update public.chamada_turnos set pedido_em = now() - interval '21 seconds' where chamada_turnos.id = (velho ->> 'turno')::bigint;
  r := pg_temp.turno(k, 10, 'Desculpa, estava ao telefone.');
  assert r ->> 'acao' = 'responder' and r ->> 'turno' <> velho ->> 'turno', r::text;
  -- O fim fecha a chamada na mesma transação, com a cópia para o debrief.
  assert pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Bom trabalho.'), pg_temp.frase('Até à próxima.')), 'despedida',
    '[{"tipo": "alvo", "texto": "Mais constância."}, {"tipo": "nota", "texto": "Nota."}]') = '{"guardado": true}';
  assert (pg_temp.c(ch)).estado = 'terminada' and (pg_temp.c(ch)).motivo_fim = 'despedida' and (pg_temp.c(ch)).fim = now();
  assert pg_temp.mensagens(ch) = '[["engenheiro", null, "Olá."], ["piloto", null, "Sim, acho que perdi aderência no fim."], ["engenheiro", null, "Isso bate certo."],
    ["engenheiro", "pneus", "Vi o desgaste, médios: 2,1% por volta."], ["engenheiro", null, "Passamos a gerir."], ["engenheiro", null, "Estou aqui, quando quiseres."],
    ["piloto", null, "Diz lá."], ["engenheiro", null, "Perdi a ligação aos dados, repete."], ["engenheiro", null, "Continuo aqui."], ["engenheiro", null, "Continuo aqui."],
    ["piloto", null, "Desculpa, estava ao telefone."], ["engenheiro", null, "Bom trabalho. Até à próxima."]]', pg_temp.mensagens(ch)::text;
  assert (select bool_and(origem = 'voz' and user_id = b) from public.debrief_mensagens where session_id = sb);
  assert (select string_agg(tipo, ',' order by debrief_decisoes.id) from public.debrief_decisoes where session_id = sb) = 'treino,alvo,nota';
  -- Depois de acabar: a mesma resposta repete-se (com o fim e sem ids internos); outra coisa é o fim.
  r := pg_temp.turno(k, 10, 'Desculpa, estava ao telefone.');
  assert r ->> 'acao' = 'repetir' and r ->> 'fim' = 'despedida' and r #> '{frases,1}' = pg_temp.frase('Até à próxima.'), r::text;
  assert pg_temp.turno(k, 12, 'Olá?') = '{"acao": "fim", "motivo": "terminada"}';
  assert public.ligar_conversa(ch, 'conv_sintetica0003') = '{"ok": false, "motivo": "terminada"}' and public.ligar_conversa(ch, k) = '{"ok": true}';
  assert public.retomar_chamada(b, ch) = '{"ok": false, "erro": "terminada"}';
  assert public.terminar_chamada(b, ch, 'piloto') = '{"estado": "terminada"}' and (pg_temp.c(ch)).motivo_fim = 'despedida', 'terminar outra vez não muda nada';
  assert pg_temp.uso(b) = '600 1.1000 | 600 1.1000', 'até ao acerto fica a reserva';

  -- O aviso final: a última fala foi interrompida e o debrief corrige-se. (A despedida que ninguém acabou, lá atrás, já
  -- passou de 1 minuto: não se espera por ela.)
  update public.chamada_turnos x set pedido_em = now() - interval '61 seconds' where x.chamada_id = ch and x.lugares is not null;
  assert public.liquidar_conversa(k, 312, 0.416, 'Bom trabalho. Até à') = '{"ok": true, "repetida": false, "estado": "liquidada"}';
  assert pg_temp.mensagens(ch) -> -1 = '["engenheiro", null, "Bom trabalho."]', pg_temp.mensagens(ch)::text;
  -- 0,416 USD de voz + os tokens dos 9 pedidos ao modelo (0,0113 USD cada), a 1,0695 USD por euro.
  assert (pg_temp.c(ch)).tokens ->> 'entrada' = '9000';
  assert (select (estado, segundos, custo_eur, estimado) = ('liquidada', 312, round((0.416 + 9 * 0.0113) / 1.0695, 4), false)
                 and valores is null and notas is null and abertura is null from public.debrief_chamadas x where x.id = ch), pg_temp.c(ch)::text;
  assert pg_temp.uso(b) = format('312 %s | 312 %s', (pg_temp.c(ch)).custo_eur, (pg_temp.c(ch)).custo_eur), pg_temp.uso(b);
  assert not exists (select 1 from public.chamada_turnos where chamada_id = ch), 'os turnos apagam-se no acerto';
  -- Repetidos e fora de horas: sem efeito.
  assert public.liquidar_conversa(k, 999, 9, null) = '{"ok": true, "repetida": true, "estado": "liquidada"}';
  assert public.terminar_chamada(b, ch, 'piloto') = '{"estado": "liquidada"}' and (pg_temp.c(ch)).segundos = 312;
  assert pg_temp.turno(k, 12, 'Olá?') = '{"acao": "fim", "motivo": "terminada"}';
  assert public.guardar_turno((velho ->> 'turno')::bigint, 'resposta', jsonb_build_array(pg_temp.frase('x')), '[]',
    '{"entrada": 1, "escrita": 0, "leitura": 0, "saida": 0}', null) = '{"guardado": false, "motivo": "desconhecido"}';
  r := public.estado_chamada(ch);
  assert r ->> 'estado' = 'liquidada' and r ->> 'resta_s' = '0' and jsonb_array_length(r -> 'falas') = 12 and r -> 'decisoes' = '[]', r::text;
  perform public.conversa_apagada(k);
  assert (select apagada_em = now() from public.chamada_conversas where conversa_id = k);
  assert public.liquidar_conversa('conv_de_outro_sitio', 10, 0.1, null) = '{"ok": false, "motivo": "desconhecida"}';

  -- O limite de 10 decisões por sessão é o mesmo do debrief escrito.
  ch := pg_temp.abre(b, sb, 'conv_sintetica0004');
  for i in 1..3 loop
    perform pg_temp.diz(pg_temp.turno('conv_sintetica0004', i * 2, 'Fala ' || i), jsonb_build_array(pg_temp.frase('Fica registado.')), null,
      (select jsonb_agg(jsonb_build_object('tipo', 'nota', 'texto', 'Decisão ' || i || '.' || j)) from generate_series(1, 3) j));
  end loop;
  assert public.terminar_chamada(b, ch, 'piloto') = '{"estado": "terminada"}';
  assert (select count(*) from public.debrief_decisoes where session_id = sb) = 10;
end $$;
rollback to savepoint conversa;

-- A ligação caiu a meio de uma resposta: guarda-se inteira, com quantas frases saíram. Repetida, o
-- piloto ouve-a toda; se seguir em frente, vale só o que ouviu. Uma despedida por ouvir não acaba nada.
savepoint cortada;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  k constant text := 'conv_sintetica0008';
  ch uuid := pg_temp.abre(b, '00000000-0000-4000-8000-0000006401b0', k);
  duas constant jsonb := jsonb_build_array(pg_temp.frase('Uma.'), pg_temp.frase('Duas.'));
  r jsonb;
  ouviu record;
begin
  r := pg_temp.turno(k, 2, 'Fala um.');
  assert pg_temp.diz(r, duas, ouvidas => 1) = '{"guardado": true}';
  begin
    -- Seguiu em frente, com a resposta seguinte ainda por acabar: a fala dele não se perde, e o que
    -- ouviu agora não se confunde com a resposta anterior.
    perform pg_temp.turno(k, 4, 'Fala dois.', 'Não se reconhece');
    r := pg_temp.turno(k, 6, 'Fala três.', '');
    assert jsonb_array_length(r #> '{historico,1,frases}') = 1, 'só o que saiu antes de cair: ' || r::text;
    assert r #> '{historico,2}' = '{"tipo": "resposta", "piloto": "Fala dois.", "frases": [], "decisoes": []}', r::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;
  begin
    -- E uma resposta que nunca se acabou (a função caiu): 20 s depois, o que ele disse continua cá, e o
    -- vazio que ouviu também não é da que veio antes. Calado, é igual.
    perform pg_temp.turno(k, 4, 'Fala dois.', 'Uma.');
    perform pg_temp.passa(ch, interval '21 seconds');
    r := pg_temp.turno(k, 6, 'Fala três.', '');
    assert jsonb_array_length(r #> '{historico,1,frases}') = 1, 'apagou o que ele ouviu: ' || r::text;
    assert r #> '{historico,2}' = '{"tipo": "resposta", "piloto": "Fala dois.", "frases": [], "decisoes": []}', 'perdeu a fala: ' || r::text;
    perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Três.')));
    perform pg_temp.turno(k, 7, null, 'Três.');
    perform pg_temp.passa(ch, interval '21 seconds');
    r := pg_temp.turno(k, 9, 'Fala quatro.', '');
    assert r #>> '{historico,3,frases,0,texto}' = 'Três.' and jsonb_array_length(r -> 'historico') = 4, 'calado: ' || r::text;
    perform public.terminar_chamada(b, ch, 'piloto');
    assert (select string_agg(m ->> 2, ' ' order by i) from jsonb_array_elements(pg_temp.mensagens(ch)) with ordinality x (m, i))
      = 'Olá. Começamos pelos pneus? Fala um. Uma. Fala dois. Fala três. Três. Fala quatro.', pg_temp.mensagens(ch)::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;
  begin
    -- O mesmo, e o pedido parado volta a chegar já com a conversa mais à frente: é um atrasado. Repete a última
    -- resposta e a fala dele fica. Também se a parada é a última e o atrasado é de antes.
    perform pg_temp.turno(k, 4, 'Fala dois.');
    perform pg_temp.passa(ch, interval '21 seconds');
    perform pg_temp.diz(pg_temp.turno(k, 6, 'Fala três.'), jsonb_build_array(pg_temp.frase('Três.')));
    r := pg_temp.turno(k, 4, 'Fala dois.');
    assert r ->> 'acao' = 'repetir' and r #>> '{frases,0,texto}' = 'Três.', r::text;
    perform pg_temp.turno(k, 8, 'Fala quatro.');
    perform pg_temp.passa(ch, interval '21 seconds');
    assert pg_temp.turno(k, 6, 'Fala três.') ->> 'acao' = 'repetir';
    begin
      -- A parada, pedida outra vez, faz-se de novo.
      r := pg_temp.turno(k, 8, 'Fala quatro.');
      assert r ->> 'acao' = 'responder' and jsonb_array_length(r -> 'historico') = 4, r::text;
      raise exception 'desfazer' using errcode = 'UNDO0';
    exception when sqlstate 'UNDO0' then null;
    end;
    perform public.terminar_chamada(b, ch, 'piloto');
    assert (select string_agg(m ->> 2, ' ' order by i) from jsonb_array_elements(pg_temp.mensagens(ch)) with ordinality x (m, i))
      = 'Olá. Começamos pelos pneus? Fala um. Uma. Fala dois. Fala três. Três. Fala quatro.', 'perdeu uma fala: ' || pg_temp.mensagens(ch)::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;
  for ouviu in select * from (values (null, null, 2), ('U', null, 0), ('Uma. Du', null, 1), ('Uma. Duas.', 0, 2), ('Não se reconhece', 1, 1)) x (dito, sairam, n) loop
    begin
      -- A ElevenLabs não fecha o pedido antigo e diz no seguinte o que se ouviu, com a resposta ainda a ser feita:
      -- vale quando ela chega (n = quantas frases). A despedida que ele não ouviu toda não acaba a conversa.
      r := pg_temp.turno(k, 4, 'Fala dois.');
      perform pg_temp.turno(k, 6, 'Espera.', ouviu.dito);
      assert pg_temp.diz(r, duas, case when ouviu.dito is not null then 'despedida' end, ouvidas => ouviu.sairam) = '{"guardado": true}'
         and (pg_temp.c(ch)).estado = 'aberta', 'acabou a meio da fala do piloto: ' || ouviu::text;
      perform public.terminar_chamada(b, ch, 'piloto');
      assert (select string_agg(m ->> 2, ' ' order by i) from jsonb_array_elements(pg_temp.mensagens(ch)) with ordinality x (m, i))
        = 'Olá. Começamos pelos pneus? Fala um. Uma. Fala dois. ' || (array['', 'Uma. ', 'Uma. Duas. '])[ouviu.n + 1] || 'Espera.', ouviu::text || pg_temp.mensagens(ch)::text;
      raise exception 'desfazer' using errcode = 'UNDO0';
    exception when sqlstate 'UNDO0' then null;
    end;
  end loop;
  assert jsonb_array_length(pg_temp.turno(k, 2, 'Fala um.') -> 'frases') = 2, 'a repetida vem inteira';
  assert jsonb_array_length(pg_temp.turno(k, 4, 'Fala dois.') #> '{historico,1,frases}') = 2, 'e o piloto ouviu-a toda';

  -- Uma falha que não chegou a ouvir não conta para as duas que acabam a conversa.
  r := pg_temp.turno(k, 4, 'Fala dois, outra vez.');
  perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Perdi a ligação aos dados, repete.')), tipo => 'falha', ouvidas => 0);
  r := pg_temp.turno(k, 6, 'Fala três.');
  assert r ->> 'falhas' = '0', r::text;

  -- A despedida que caiu: a conversa segue, e uma despedida antiga já não a acaba.
  assert pg_temp.diz(r, duas, 'despedida', ouvidas => 0) = '{"guardado": true}' and (pg_temp.c(ch)).estado = 'aberta', 'acabou sem o piloto ouvir';
  begin
    r := pg_temp.turno(k, 6, 'Fala três.');
    assert r ->> 'fim' = 'despedida' and (pg_temp.c(ch)).estado = 'terminada' and (pg_temp.c(ch)).motivo_fim = 'despedida', 'repetida, acaba';
    assert pg_temp.mensagens(ch) -> -1 = '["engenheiro", null, "Uma. Duas."]', pg_temp.mensagens(ch)::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;
  assert pg_temp.turno(k, 8, 'Espera, mais uma coisa.') ->> 'acao' = 'responder';
  assert pg_temp.turno(k, 6, 'Fala três.') ->> 'acao' = 'repetir' and (pg_temp.c(ch)).estado = 'aberta';
end $$;
rollback to savepoint cortada;

-- Dois pedidos para a mesma fala, o segundo com as palavras corrigidas, e a ElevenLabs diz a resposta do primeiro
-- (20261220062000): fica essa, com as decisões dela, seja qual for a ordem em que tudo chega.
savepoint resposta_ouvida;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  sb constant uuid := '00000000-0000-4000-8000-0000006401b0';
  k constant text := 'conv_sintetica0030';
  abre constant text := 'Olá. Começamos pelos pneus?';
  dita constant jsonb := jsonb_build_array(pg_temp.frase('Os médios aguentaram bem.', 'pneus'), pg_temp.frase('Notaste isso?'));
  calada constant jsonb := jsonb_build_array(pg_temp.frase('Fica registado.'));
  d_dita constant jsonb := '[{"tipo": "treino", "texto": "Poupar os médios."}]';
  d_calada constant jsonb := '[{"tipo": "nota", "texto": "Rever a asa."}]';
  ate constant text := '[["engenheiro", null, "Olá. Começamos pelos pneus?"], ["piloto", null, "Os médios aguentaram?"]';
  inteira constant text := ', ["engenheiro", "pneus", "Os médios aguentaram bem."], ["engenheiro", null, "Notaste isso?"]';
  meia constant text := ', ["engenheiro", "pneus", "Os médios aguentaram bem."]';
  caso record;
  passo text;
  ch uuid;
  velho jsonb;
  novo jsonb;
  r jsonb;
  ficou jsonb;
  decidiu text;
begin
  -- Já lá estava, de um debrief escrito: não é desta conversa, e não sai.
  insert into public.debrief_decisoes (session_id, user_id, tipo, texto, created_at) values (sb, b, 'nota', 'Rever a asa.', now() - interval '1 day');
  for caso in select * from (values
    -- O que se passa depois dos dois pedidos; o que a ElevenLabs diz que ele ouviu; o que fica depois da pergunta; as decisões.
    ('velho novo ouviu terminar', 'Os médios aguentaram bem. Notaste isso?', inteira || ', ["piloto", null, "Sim."]', 'Poupar os médios.'),
    ('novo velho ouviu terminar', 'Os médios aguentaram bem. Notaste isso?', inteira || ', ["piloto", null, "Sim."]', 'Poupar os médios.'),
    ('velho novo ouviu terminar', 'Os médios aguentaram bem. Not', meia || ', ["piloto", null, "Sim."]', 'Poupar os médios.'),
    ('velho novo ouviu terminar', 'Os méd', ', ["piloto", null, "Sim."]', 'Poupar os médios.'),
    ('velho ouviu novo terminar', 'Os médios aguentaram bem. Notaste isso?', inteira || ', ["piloto", null, "Sim."]', 'Poupar os médios.'),
    ('novo ouviu velho terminar', 'Os médios aguentaram bem.', meia || ', ["piloto", null, "Sim."]', 'Poupar os médios.'),
    ('ouviu velho novo terminar', 'Os médios aguentaram bem.', meia || ', ["piloto", null, "Sim."]', 'Poupar os médios.'),
    ('novo ouviu terminar velho', 'Os médios aguentaram bem.', meia || ', ["piloto", null, "Sim."]', 'Poupar os médios.'),
    -- A última da conversa: só a transcrição diz o que ele ouviu.
    ('velho novo terminar liquidar', 'Os médios aguentaram bem. Notaste isso?', inteira, 'Poupar os médios.'),
    ('velho novo liquidar terminar', 'Os médios aguentaram bem. Notaste isso?', inteira, 'Poupar os médios.'),
    ('velho novo terminar cortada', 'Os médios aguentaram bem. Not', meia, 'Poupar os médios.'),
    ('velho novo cortada terminar', 'Os médios aguentaram bem. Not', meia, 'Poupar os médios.'),
    ('velho novo terminar cortada', 'Os méd', '', 'Poupar os médios.'),
    ('velho terminar liquidar novo', 'Os médios aguentaram bem. Notaste isso?', inteira, 'Poupar os médios.'),
    ('velho terminar novo liquidar', 'Os médios aguentaram bem. Notaste isso?', inteira, 'Poupar os médios.'),
    ('novo terminar velho liquidar', 'Os médios aguentaram bem. Notaste isso?', inteira, 'Poupar os médios.'),
    ('terminar liquidar velho novo', 'Os médios aguentaram bem. Notaste isso?', inteira, 'Poupar os médios.'),
    -- E a seguir diz outra coisa, que começa pelas mesmas palavras da pergunta, ou é só essas.
    ('velho novo terminar continuou', 'Os médios aguentaram bem. Notaste isso?', inteira || ', ["piloto", null, "Os médios aguentaram? No fim, não."]', 'Poupar os médios.'),
    ('velho novo continuou terminar', 'Os médios aguentaram bem. Notaste isso?', inteira || ', ["piloto", null, "Os médios aguentaram? No fim, não."]', 'Poupar os médios.'),
    ('velho novo terminar repetiu', 'Os médios aguentaram bem. Notaste isso?', inteira || ', ["piloto", null, "Os médios aguentaram?"]', 'Poupar os médios.'),
    -- Disse a do segundo, ou não se reconhece: fica como estava.
    ('velho novo ouviu terminar', 'Fica registado.', ', ["engenheiro", null, "Fica registado."], ["piloto", null, "Sim."]', 'Rever a asa.'),
    ('velho novo ouviu terminar', 'Outra coisa.', ', ["engenheiro", null, "Fica registado."], ["piloto", null, "Sim."]', 'Rever a asa.'),
    ('velho novo ouviu terminar', '', ', ["piloto", null, "Sim."]', 'Rever a asa.'),
    ('velho novo terminar liquidar', 'Fica registado.', ', ["engenheiro", null, "Fica registado."]', 'Rever a asa.'),
    -- O piloto apagou a conversa do debrief antes de chegar a transcrição.
    ('velho novo terminar apagar liquidar', 'Os médios aguentaram bem. Notaste isso?', null, 'Rever a asa.')
  ) x (passos, ouviu, fica, decisao) loop
    begin
      ch := pg_temp.abre(b, sb, k);
      velho := pg_temp.turno(k, 2, 'Os remédios aguentaram?', abre);
      novo := pg_temp.turno(k, 2, 'Os médios aguentaram?', abre);
      foreach passo in array string_to_array(caso.passos, ' ') loop
        case passo
          when 'velho' then
            r := pg_temp.diz(velho, dita, null, d_dita);
            assert r ->> 'guardado' = 'false' and r ->> 'motivo' in ('substituido', 'terminada'), caso.passos || ': ' || r::text;
          when 'novo' then perform pg_temp.diz(novo, calada, null, d_calada);
          when 'ouviu' then
            r := pg_temp.turno(k, 4, 'Sim.', caso.ouviu);
            assert r ->> 'acao' = 'responder' and r #>> '{historico,-1,piloto}' = 'Os médios aguentaram?', r::text;
            -- À IA também só vai o que ele ouviu: com as duas respostas guardadas, não falta nada.
            if caso.passos like 'velho novo%' or caso.passos like 'novo velho%' or caso.passos like 'velho ouviu%' then
              assert (select coalesce(jsonb_agg(f -> 'texto'), '[]') from jsonb_array_elements(r #> '{historico,-1,frases}') f)
                   = (select coalesce(jsonb_agg(p), '[]') from (select f -> 'texto' p from jsonb_array_elements(case when caso.decisao like 'Poupar%' then dita else calada end)
                        with ordinality x (f, i) where i <= coalesce(public.frases_ouvidas(case when caso.decisao like 'Poupar%' then dita else calada end, caso.ouviu), 1)) y)
                and r #>> '{historico,-1,decisoes,0,texto}' = caso.decisao, caso.passos || ' / ' || caso.ouviu || ': ' || r::text;
            end if;
          when 'terminar' then
            perform public.terminar_chamada(b, ch, 'piloto');
            -- Entretanto escreveu no debrief: o que entrar depois fica antes disto.
            insert into public.debrief_mensagens (session_id, user_id, papel, texto) values (sb, b, 'piloto', 'Agora por escrito.');
          when 'liquidar' then perform public.liquidar_conversa(k, 60, 0.08, null, null, caso.ouviu);
          when 'continuou' then perform public.liquidar_conversa(k, 60, 0.08, null, 'Os médios aguentaram? No fim, não.', caso.ouviu);
          when 'repetiu' then perform public.liquidar_conversa(k, 60, 0.08, null, 'Os médios aguentaram?', caso.ouviu);
          when 'cortada' then perform public.liquidar_conversa(k, 60, 0.08, caso.ouviu, null, caso.ouviu);
          when 'apagar' then
            delete from public.debrief_mensagens m where m.session_id = sb;
            delete from public.debrief_decisoes d where d.session_id = sb and d.created_at >= now();
        end case;
      end loop;
      ficou := pg_temp.mensagens(ch);
      if caso.passos like '%apagar%' then
        assert ficou = '[]' and not exists (select 1 from public.debrief_decisoes d where d.session_id = sb and d.created_at >= now()), 'voltou ao debrief: ' || ficou::text;
      else
        assert ficou = (ate || caso.fica || ']')::jsonb, caso.passos || ' / ' || caso.ouviu || ': ' || ficou::text;
        assert (select (array_agg(m.texto order by m.id desc))[1] from public.debrief_mensagens m where m.session_id = sb) = 'Agora por escrito.', caso.passos || ': mudou a ordem';
        select string_agg(d.texto, ' | ' order by d.id) into decidiu from public.debrief_decisoes d where d.session_id = sb and d.created_at >= now();
        assert decidiu = caso.decisao, caso.passos || ' / ' || caso.ouviu || ': ' || coalesce(decidiu, '-');
      end if;
      -- Nada fica à espera da ronda.
      assert (pg_temp.c(ch)).estado = case when caso.passos ~ 'ouviu' then 'terminada' else 'liquidada' end, caso.passos || ': ' || (pg_temp.c(ch)).estado;
      assert (select count(*) from public.debrief_decisoes d where d.session_id = sb and d.created_at < now()) = 1, caso.passos || ': tirou uma decisão de outro debrief';
      raise exception 'desfazer' using errcode = 'UNDO0';
    exception when sqlstate 'UNDO0' then null;
    end;
  end loop;

  -- As duas começam igual, e só se ouviu esse princípio: fica a última.
  begin
    ch := pg_temp.abre(b, sb, k);
    velho := pg_temp.turno(k, 2, 'Os remédios aguentaram?', abre);
    novo := pg_temp.turno(k, 2, 'Os médios aguentaram?', abre);
    perform pg_temp.diz(velho, dita, null, d_dita);
    perform pg_temp.diz(novo, jsonb_build_array(pg_temp.frase('Os médios aguentaram bem.'), pg_temp.frase('E os travões?')), null, d_calada);
    r := pg_temp.turno(k, 4, 'Sim.', 'Os médios aguentaram bem.');
    assert r #>> '{historico,-1,decisoes,0,texto}' = 'Rever a asa.', r::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;

  -- A despedida que ele ouviu era a do primeiro: a chamada fecha com a transcrição, sem esperar pela ronda.
  begin
    ch := pg_temp.abre(b, sb, k);
    velho := pg_temp.turno(k, 2, 'Até amanha', abre);
    novo := pg_temp.turno(k, 2, 'Até amanhã.', abre);
    perform pg_temp.diz(velho, jsonb_build_array(pg_temp.frase('Bom treino.')), 'despedida');
    perform pg_temp.diz(novo, calada);
    assert (pg_temp.c(ch)).estado = 'aberta';
    perform public.liquidar_conversa(k, 60, 0.08, null, null, 'Bom treino.');
    assert ((pg_temp.c(ch)).estado, (pg_temp.c(ch)).motivo_fim) = ('liquidada', 'despedida'), (pg_temp.c(ch))::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;
  -- Mas o aviso atrasado de uma conversa que já se retomou não fecha a nova.
  begin
    ch := pg_temp.abre(b, sb, k);
    velho := pg_temp.turno(k, 2, 'Até amanha', abre);
    novo := pg_temp.turno(k, 2, 'Até amanhã.', abre);
    perform pg_temp.diz(velho, jsonb_build_array(pg_temp.frase('Bom treino.')), 'despedida');
    perform pg_temp.diz(novo, calada);
    assert public.ligar_conversa(ch, 'conv_sintetica0031') = '{"ok": true}';
    perform public.liquidar_conversa(k, 60, 0.08, null, null, 'Bom treino.');
    assert (pg_temp.c(ch)).estado = 'aberta', 'fechou a conversa retomada';
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;

  -- O aviso do último minuto ia na segunda, e ele ouviu a primeira: vai na seguinte.
  begin
    ch := pg_temp.abre(b, sb, k);
    update public.debrief_chamadas x set prazo = now() + interval '63 seconds' where x.id = ch;
    velho := pg_temp.turno(k, 2, 'Os remédios aguentaram?', abre);
    update public.debrief_chamadas x set prazo = now() + interval '60 seconds' where x.id = ch;
    update public.chamada_turnos x set pedido_em = x.pedido_em - interval '3 seconds' where x.chamada_id = ch;
    novo := pg_temp.turno(k, 2, 'Os médios aguentaram?', abre);
    assert velho ->> 'avisar_fim' = 'false' and novo ->> 'avisar_fim' = 'true';
    perform pg_temp.diz(velho, dita);
    perform pg_temp.diz(novo, calada);
    assert pg_temp.turno(k, 4, 'Sim.', 'Os médios aguentaram bem. Notaste isso?') ->> 'avisar_fim' = 'true', 'o aviso perdeu-se';
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;

  -- A sessão já tinha 10 decisões: a desta conversa não entrou, e a que tem as mesmas palavras é a antiga.
  begin
    insert into public.debrief_decisoes (session_id, user_id, tipo, texto, created_at) select sb, b, 'nota', 'Antiga ' || i, now() - interval '1 day' from generate_series(1, 9) i;
    ch := pg_temp.abre(b, sb, k);
    velho := pg_temp.turno(k, 2, 'Os remédios aguentaram?', abre);
    novo := pg_temp.turno(k, 2, 'Os médios aguentaram?', abre);
    perform pg_temp.diz(velho, dita, null, d_dita);
    perform pg_temp.diz(novo, calada, null, d_calada);
    perform public.terminar_chamada(b, ch, 'piloto');
    perform public.liquidar_conversa(k, 60, 0.08, null, null, 'Os médios aguentaram bem. Notaste isso?');
    assert (select count(*) = 10 and bool_or(d.texto = 'Rever a asa.') and bool_and(d.created_at < now()) from public.debrief_decisoes d where d.session_id = sb), 'mexeu nas decisões antigas';
    assert pg_temp.mensagens(ch) = (ate || inteira || ']')::jsonb;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;

  assert pg_temp.codigo('select public.chamada_troca_resposta(null, null, null)') = 'ok';
  set local role service_role;
  assert pg_temp.codigo('select public.chamada_troca_resposta(null, null, null)') = '42501', 'é só das outras funções';
  reset role;
end $$;
rollback to savepoint resposta_ouvida;

-- A última fala do piloto, quando a conversa acaba sem lhe responderem: fica uma vez só, e no seu lugar.
savepoint fala_final;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  sb constant uuid := '00000000-0000-4000-8000-0000006401b0';
  k constant text := 'conv_sintetica0020';
  k2 constant text := 'conv_sintetica0021';
  abre constant text := 'Olá. Começamos pelos pneus?';
  ch uuid;
  t jsonb;
  r jsonb;
  cenario int;
  fim constant text := '["engenheiro", null, "Percebido."], ["piloto", null, "Pronto, vou jantar."]]';
  inicio constant text := '[["engenheiro", null, "Olá. Começamos pelos pneus?"], ["piloto", null, "Sim"], ';
  id_antes bigint;
begin
  perform set_config('request.jwt.claim.sub', b::text, true);
  for cenario in 1..21 loop
    begin
      ch := pg_temp.abre(b, sb, k);
      perform pg_temp.diz(pg_temp.turno(k, 2, 'Sim', abre), jsonb_build_array(pg_temp.frase('Percebido.')));
      case cenario
        when 1 then
          -- Terminou com a resposta a meio: a fala já cá estava. A transcrição não a repete.
          t := pg_temp.turno(k, 4, 'Pronto, vou jantar.', 'Percebido.');
          assert public.terminar_chamada(b, ch, 'piloto') = '{"estado": "terminada"}';
          assert pg_temp.mensagens(ch) = (inicio || fim)::jsonb, pg_temp.mensagens(ch)::text;
          assert public.estado_chamada(ch) #>> '{falas,-1,texto}' = 'Pronto, vou jantar.', 'o piloto vê-a logo';
          assert pg_temp.diz(t, jsonb_build_array(pg_temp.frase('Bom jantar.'))) = '{"guardado": false, "motivo": "terminada"}';
          assert public.liquidar_conversa(k, 60, 0.08, null, 'pronto vou jantar', 'Percebido.') ->> 'estado' = 'liquidada';
          assert pg_temp.mensagens(ch) = (inicio || fim)::jsonb, 'repetiu-se: ' || pg_temp.mensagens(ch)::text;
        when 2 then
          -- Só cá estava o princípio (continuou a falar e desligou): fica inteira, na mesma mensagem.
          perform pg_temp.turno(k, 4, 'Pronto', 'Percebido.');
          perform public.terminar_chamada(b, ch, 'piloto');
          id_antes := (select max(m.id) from public.debrief_mensagens m where m.chamada_id = ch);
          perform public.liquidar_conversa(k, 60, 0.08, null, 'Pronto, vou jantar.', 'Percebido.');
          assert pg_temp.mensagens(ch) = (inicio || fim)::jsonb and id_antes = (select max(m.id) from public.debrief_mensagens m where m.chamada_id = ch), pg_temp.mensagens(ch)::text;
        when 3 then
          -- Nem chegou a haver pedido. Entretanto o piloto já escreveu: a fala fica antes, por id e por hora.
          perform public.terminar_chamada(b, ch, 'piloto');
          perform pg_temp.passa(ch, interval '20 seconds');
          update public.debrief_mensagens m set created_at = m.created_at - interval '20 seconds' where m.chamada_id = ch;
          insert into public.debrief_mensagens (session_id, user_id, papel, texto) values (sb, b, 'piloto', 'Agora por escrito.');
          assert public.liquidar_conversa(k, 60, 0.08, null, 'Pronto, vou jantar.', 'Percebido.') = '{"ok": true, "repetida": false, "estado": "liquidada"}';
          assert pg_temp.mensagens(ch) = (inicio || fim)::jsonb, pg_temp.mensagens(ch)::text;
          assert (select (array_agg(m.texto order by m.id desc))[1:2] from public.debrief_mensagens m where m.session_id = sb) = '{Agora por escrito.,"Pronto, vou jantar."}'
             and (select (array_agg(m.texto order by m.created_at desc, m.id desc))[1:2] from public.debrief_mensagens m where m.session_id = sb) = '{Agora por escrito.,"Pronto, vou jantar."}', 'mudou a ordem';
          assert (select origem = 'voz' and user_id = b from public.debrief_mensagens m where m.texto = 'Pronto, vou jantar.');
          -- O mesmo aviso outra vez: nada.
          assert public.liquidar_conversa(k, 60, 0.08, null, 'Pronto, vou jantar.', 'Percebido.') ->> 'repetida' = 'true'
             and pg_temp.mensagens(ch) = (inicio || fim)::jsonb, 'o aviso repetido escreveu outra vez';
        when 4 then
          -- As mesmas palavras de antes, mas já depois de ouvir a resposta: é outra fala.
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, 'Percebido.', 'Sim.', '<Pneus>Percebido.</Pneus>');
          assert pg_temp.mensagens(ch) = (inicio || '["engenheiro", null, "Percebido."], ["piloto", null, "Sim."]]')::jsonb, pg_temp.mensagens(ch)::text;
        when 5 then
          -- E sem ter chegado a ouvir a resposta: é a mesma, e a resposta sai do debrief.
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, null, 'Sim.', abre);
          assert pg_temp.mensagens(ch) = (rtrim(inicio, ', ') || ']')::jsonb, pg_temp.mensagens(ch)::text;
        when 6 then
          -- Sem se reconhecer o que ouviu antes, contam as palavras.
          perform pg_temp.diz(pg_temp.turno(k, 4, 'Acho que sim, gostei', 'Percebido.'), jsonb_build_array(pg_temp.frase('Ainda bem.')));
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, null, 'Gostei.', 'Outra coisa');
          assert pg_temp.mensagens(ch) -> -2 ->> 2 = 'Acho que sim, gostei' and jsonb_array_length(pg_temp.mensagens(ch)) = 5, pg_temp.mensagens(ch)::text;
        when 7 then
          perform pg_temp.turno(k, 4, 'Acho que sim', 'Percebido.');
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, null, 'Vou jantar.', '');
          assert pg_temp.mensagens(ch) -> -2 ->> 2 = 'Acho que sim' and pg_temp.mensagens(ch) -> -1 ->> 2 = 'Vou jantar.', pg_temp.mensagens(ch)::text;
        when 8 then
          -- Duas respostas iguais, a última por ouvir: contam as palavras da fala, e fica só a que ouviu.
          perform pg_temp.diz(pg_temp.turno(k, 4, 'E agora?', 'Percebido.'), jsonb_build_array(pg_temp.frase('Percebido.')));
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, null, 'E agora?', 'Percebido.');
          assert pg_temp.mensagens(ch) = (inicio || '["engenheiro", null, "Percebido."], ["piloto", null, "E agora?"]]')::jsonb, pg_temp.mensagens(ch)::text;
        when 9 then
          -- Caiu com uma fala por responder e outra que nem chegou a pedido; voltou, e só depois veio a
          -- transcrição. Fica tudo pela ordem, também para o engenheiro e para quem está a ver.
          perform pg_temp.turno(k, 4, 'Então e o fim?', 'Percebido.');
          perform pg_temp.passa(ch, interval '30 seconds');
          perform public.ligar_conversa(ch, k2);
          r := pg_temp.turno(k2, 0);
          assert r ->> 'acao' = 'retomar' and r #> '{historico,2}' = '{"tipo": "resposta", "piloto": "Então e o fim?", "frases": [], "decisoes": []}', r::text;
          perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Estou de volta.')));
          assert public.liquidar_conversa(k, 60, 0.08, null, 'Então e o fim da corrida?', 'Percebido.') ->> 'estado' = 'aberta';
          assert public.estado_chamada(ch) #>> '{falas,3,texto}' = 'Então e o fim da corrida?', public.estado_chamada(ch)::text;
          perform public.terminar_chamada(b, ch, 'piloto');
          assert pg_temp.mensagens(ch) = (inicio || '["engenheiro", null, "Percebido."], ["piloto", null, "Então e o fim da corrida?"], ["engenheiro", null, "Estou de volta."]]')::jsonb, pg_temp.mensagens(ch)::text;
        when 10, 11 then
          -- O mesmo, sem ter havido pedido; a transcrição chega antes (10) ou depois (11) de acabar.
          perform public.ligar_conversa(ch, k2);
          if cenario = 10 then
            assert public.liquidar_conversa(k, 60, 0.08, null, 'Espera aí.', 'Percebido.') ->> 'estado' = 'aberta';
            assert public.estado_chamada(ch) #>> '{falas,3,texto}' = 'Espera aí.', public.estado_chamada(ch)::text;
          end if;
          r := pg_temp.turno(k2, 0);
          assert jsonb_array_length(r -> 'historico') = 13 - cenario, r::text;
          assert cenario = 11 or r #> '{historico,2}' = '{"tipo": "resposta", "piloto": "Espera aí.", "frases": [], "decisoes": []}', r::text;
          perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Estou de volta.')));
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, null, 'Espera aí.', 'Percebido.');
          assert public.liquidar_conversa(k2, 9, 0.01, null, 'Já está.', 'Estou de volta.') ->> 'estado' = 'liquidada';
          assert pg_temp.mensagens(ch) = (inicio || '["engenheiro", null, "Percebido."], ["piloto", null, "Espera aí."], ["engenheiro", null, "Estou de volta."],
            ["piloto", null, "Já está."]]')::jsonb, pg_temp.mensagens(ch)::text;
        when 12 then
          -- O piloto apagou o debrief antes de a transcrição chegar: não volta a aparecer nada.
          perform public.terminar_chamada(b, ch, 'piloto');
          delete from public.debrief_mensagens m where m.session_id = sb;
          assert public.liquidar_conversa(k, 60, 0.08, null, 'Pronto, vou jantar.', 'Percebido.') ->> 'estado' = 'liquidada';
          assert pg_temp.mensagens(ch) = '[]', pg_temp.mensagens(ch)::text;
        when 13 then
          -- E se apagou a sessão, também não.
          perform public.terminar_chamada(b, ch, 'piloto');
          delete from public.sessions s where s.id = sb;
          assert public.liquidar_conversa(k, 60, 0.08, null, 'Pronto, vou jantar.', 'Percebido.') ->> 'estado' = 'liquidada';
          assert not exists (select 1 from public.debrief_mensagens m where m.user_id = b);
        when 14, 15, 16 then
          -- Terminou com a resposta ainda a sair, e a transcrição traz essa, interrompida, vazia ou com uma
          -- letra só: não é a de antes, que ele ouviu.
          perform pg_temp.turno(k, 4, 'Pronto, vou jantar.', 'Percebido.');
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, (array['', '...', 'P'])[cenario - 13], null, null);
          assert pg_temp.mensagens(ch) = (inicio || fim)::jsonb, 'apagou o que ele ouviu: ' || pg_temp.mensagens(ch)::text;
        when 17 then
          -- O mesmo, e ainda disse mais uma frase por cima, que já não chegou a pedido: fica tudo.
          perform pg_temp.turno(k, 4, 'E o fim?', 'Percebido.');
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, 'P', 'Deixa, vou jantar.', 'P');
          assert pg_temp.mensagens(ch) = (inicio || '["engenheiro", null, "Percebido."], ["piloto", null, "E o fim?"], ["piloto", null, "Deixa, vou jantar."]]')::jsonb, pg_temp.mensagens(ch)::text;
        when 18 then
          -- Mas se o pedido em curso já é o da última fala, a interrompida é mesmo a de antes: ninguém a ouviu.
          perform pg_temp.turno(k, 4, 'Pronto', 'Percebido.');
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, 'Perce', 'Pronto, vou jantar.', 'Perce');
          assert pg_temp.mensagens(ch) = (inicio || '["piloto", null, "Pronto, vou jantar."]]')::jsonb, pg_temp.mensagens(ch)::text;
        when 19 then
          -- Um "Sim" no fim não é o "sim" da fala de antes, também quando a resposta foi igual a outra.
          perform pg_temp.diz(pg_temp.turno(k, 4, 'Acho que sim, na curva 4', 'Percebido.'), jsonb_build_array(pg_temp.frase('Percebido.')));
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, null, 'Sim', 'Percebido.');
          assert pg_temp.mensagens(ch) = (inicio || '["engenheiro", null, "Percebido."], ["piloto", null, "Acho que sim, na curva 4"], ["engenheiro", null, "Percebido."],
            ["piloto", null, "Sim"]]')::jsonb, 'perdeu-se o Sim: ' || pg_temp.mensagens(ch)::text;
        when 20 then
          -- Nem quando não se reconhece o que ele ouviu antes.
          perform pg_temp.diz(pg_temp.turno(k, 4, 'Não travei tarde', 'Percebido.'), jsonb_build_array(pg_temp.frase('Já vi.')));
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, null, 'Não', 'Deixa-me ver. Já vi.');
          assert pg_temp.mensagens(ch) -> -3 ->> 2 = 'Não travei tarde' and pg_temp.mensagens(ch) -> -1 ->> 2 = 'Não', pg_temp.mensagens(ch)::text;
        when 21 then
          -- E o "Sim" de antes não se troca por uma fala nova que também o tenha.
          perform public.terminar_chamada(b, ch, 'piloto');
          perform public.liquidar_conversa(k, 60, 0.08, null, 'Acho que sim, vou jantar.', 'Deixa-me ver. Percebido.');
          assert pg_temp.mensagens(ch) = (inicio || '["engenheiro", null, "Percebido."], ["piloto", null, "Acho que sim, vou jantar."]]')::jsonb, pg_temp.mensagens(ch)::text;
      end case;
      raise exception 'desfazer' using errcode = 'UNDO0';
    exception when sqlstate 'UNDO0' then null;
    end;
  end loop;

  -- Falou antes de o engenheiro abrir a boca, e desligou: só há a fala dele.
  ch := (pg_temp.pede(b, sb) ->> 'chamada')::uuid;
  perform public.ligar_conversa(ch, k);
  perform pg_temp.turno(k, 0);
  perform public.terminar_chamada(b, ch, 'piloto');
  assert pg_temp.mensagens(ch) = '[]';
  begin
    assert public.liquidar_conversa(k, 5, 0.01, null, '…', '') ->> 'ok' = 'true' and pg_temp.mensagens(ch) = '[]', 'só pontuação não é uma fala';
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;
  perform public.liquidar_conversa(k, 5, 0.01, null, 'Afinal agora não posso.', '');
  assert pg_temp.mensagens(ch) = '[["piloto", null, "Afinal agora não posso."]]', pg_temp.mensagens(ch)::text;
end $$;
rollback to savepoint fala_final;

-- Como a ElevenLabs pode contar o fim ([?19]): a resposta que não se ouviu vem vazia, cortada, ou não vem. O debrief
-- fica com o que o piloto disse e ouviu, e é o mesmo se o aviso chega antes ou depois de ele terminar.
savepoint formas_do_fim;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  k constant text := 'conv_sintetica0022';
  abre constant text := 'Olá. Começamos pelos pneus?';
  travoes constant text := 'Certo. Os travões aguentaram bem.';
  outra constant text := 'Certo. Na outra curva travaste tarde.';
  caso record;
  ordem text;
  passo text;
  q jsonb;
  r jsonb;
  ch uuid;
  ficou text;
begin
  for caso in select * from (values
    -- Cada turno: posição, fala do piloto, o que ouviu antes, e a resposta (null = não se chegou a acabar).
    ('interrompe a abertura antes de uma frase, diz uma coisa e termina',
      '[]', 'O', 'Afinal agora não posso.', 'O', 'P: Afinal agora não posso.'),
    ('o mesmo, sem a abertura na transcrição',
      '[]', null, 'Afinal agora não posso.', '', 'P: Afinal agora não posso.'),
    ('não ouve a abertura, e o pedido também não a traz',
      '[[1, "E os travões?", null, "Os travões aguentaram bem."]]', null, 'E os travões?', '', 'P: E os travões?'),
    ('o mesmo, com a abertura vazia no pedido',
      '[[2, "E os travões?", "", "Os travões aguentaram bem."]]', null, 'E os travões?', '', 'P: E os travões?'),
    ('duas respostas que começam igual: a segunda não vem na transcrição, e ele disse mais uma frase',
      format('[[2, "E os travões?", %s, %s], [4, "E a outra curva?", "Certo.", %s]]', to_json(abre), to_json(travoes), to_json(outra)),
      'Certo.', 'E a outra curva? E o motor?', 'Certo.', 'E: ' || abre || ' | P: E os travões? | E: Certo. | P: E a outra curva? E o motor?'),
    ('o mesmo, com menos de uma frase',
      format('[[2, "E os travões?", %s, %s], [4, "E a outra curva?", "Cer", %s]]', to_json(abre), to_json(travoes), to_json(outra)),
      'Cer', 'E a outra curva? E o motor?', 'Cer', 'E: ' || abre || ' | P: E os travões? | P: E a outra curva? E o motor?'),
    ('a última resposta não vem na transcrição',
      format('[[2, "E os travões?", %s, "Os travões aguentaram bem."], [4, "E a outra curva?", "Os travões aguentaram bem.", "Na outra curva travaste tarde."]]', to_json(abre)),
      null, 'E a outra curva?', 'Os travões aguentaram bem.', 'E: ' || abre || ' | P: E os travões? | E: Os travões aguentaram bem. | P: E a outra curva?'),
    ('nem a que se deu com ele calado',
      '[[1, null, null, "Estou aqui."]]', null, 'Vou jantar.', abre, 'E: ' || abre || ' | P: Vou jantar.'),
    ('calado, e a transcrição traz a que ouviu',
      '[[1, null, null, "Estou aqui."]]', null, 'Vou jantar.', 'Estou aqui.', 'E: ' || abre || ' | E: Estou aqui. | P: Vou jantar.'),
    ('fala por cima do "Estou aqui", e o pedido não o traz',
      '[[1, null, null, "Estou aqui."], [2, "E os travões?", "Olá. Começamos pelos pneus?", "Os travões aguentaram bem."]]', null, null, null,
      'E: ' || abre || ' | P: E os travões? | E: Os travões aguentaram bem.'),
    ('duas respostas vazias nos pedidos, que a transcrição não traz: as falas vêm juntas',
      format('[[2, "E os travões?", %s, "Os travões aguentaram bem."], [4, "E a outra curva?", "", "Na outra curva travaste tarde."]]', to_json(abre)),
      null, 'E os travões? E a outra curva? Vou jantar.', abre, 'E: ' || abre || ' | P: E os travões? | P: E a outra curva? Vou jantar.'),
    ('ouve o princípio da que está a ser feita, igual ao de outra, e diz mais uma coisa',
      format('[[2, "E os travões?", %s, %s], [4, "E a curva 4?", %s, null]]', to_json(abre), to_json(travoes), to_json(travoes)),
      'Certo.', 'Deixa, vou jantar.', 'Certo.', 'E: ' || abre || ' | P: E os travões? | E: ' || travoes || ' | P: E a curva 4? | P: Deixa, vou jantar.'),
    ('o mesmo, sem dizer mais nada',
      format('[[2, "E os travões?", %s, %s], [4, "E a curva 4?", %s, null]]', to_json(abre), to_json(travoes), to_json(travoes)),
      'Certo.', null, null, 'E: ' || abre || ' | P: E os travões? | E: ' || travoes || ' | P: E a curva 4?'),
    ('a mesma resposta duas vezes, mas a do meio foi outra: ouviu a última',
      format('[[2, "Não", %s, "Já vi."], [4, "E os travões?", "Já vi.", %s], [6, "Não", %s, "Já vi."]]', to_json(abre), to_json(travoes), to_json(travoes)),
      null, 'Não travei tarde', 'Já vi.', 'E: ' || abre || ' | P: Não | E: Já vi. | P: E os travões? | E: ' || travoes || ' | P: Não | E: Já vi. | P: Não travei tarde'),
    -- Calado no fim: a transcrição diz na mesma qual foi a última resposta que ele ouviu.
    ('abre e desliga logo, sem ouvir a abertura',
      '[]', null, null, '', null),
    ('nem a abertura nem o "Estou aqui"',
      '[[1, null, null, "Estou aqui."]]', null, null, '', null),
    ('desliga antes de ouvir o "Estou aqui"',
      '[[1, null, null, "Estou aqui."]]', null, null, abre, 'E: ' || abre),
    ('desliga antes de ouvir a resposta, e a transcrição não traz nem a pergunta',
      format('[[2, "E os travões?", %s, "Os travões aguentaram bem."]]', to_json(abre)), null, null, abre, 'E: ' || abre || ' | P: E os travões?'),
    ('ouve tudo até ao fim',
      format('[[2, "E os travões?", %s, "Os travões aguentaram bem."]]', to_json(abre)),
      null, null, 'Os travões aguentaram bem.', 'E: ' || abre || ' | P: E os travões? | E: Os travões aguentaram bem.'),
    ('não se reconhece o que a transcrição traz: fica tudo',
      format('[[2, "E os travões?", %s, "Os travões aguentaram bem."]]', to_json(abre)),
      null, null, 'Deixa-me ver. Os travões aguentaram bem.', 'E: ' || abre || ' | P: E os travões? | E: Os travões aguentaram bem.'),
    ('a transcrição vem vazia, mas um pedido já tinha dito que ele ouviu: não se acredita nela',
      format('[[2, "E os travões?", %s, "Os travões aguentaram bem."]]', to_json(abre)),
      null, null, '', 'E: ' || abre || ' | P: E os travões? | E: Os travões aguentaram bem.'),
    ('sem transcrição: fica tudo',
      '[[1, null, null, "Estou aqui."]]', null, null, null, 'E: ' || abre || ' | E: Estou aqui.')
  ) x (nome, turnos, ouvido, fala, antes, fica) loop
    foreach ordem in array array['terminar,liquidar', 'liquidar,terminar'] loop
      begin
        ch := pg_temp.abre(b, '00000000-0000-4000-8000-0000006401b0', k);
        for q in select * from jsonb_array_elements(caso.turnos::jsonb) loop
          r := pg_temp.turno(k, (q ->> 0)::int, q ->> 1, q ->> 2);
          if q ->> 3 is not null then
            perform pg_temp.diz(r, (select jsonb_agg(pg_temp.frase(f)) from regexp_split_to_table(q ->> 3, '(?<=\.) ') f));
          end if;
        end loop;
        foreach passo in array string_to_array(ordem, ',') loop
          if passo = 'terminar' then
            perform public.terminar_chamada(b, ch, 'piloto');
          else
            perform public.liquidar_conversa(k, 60, 0.08, caso.ouvido, caso.fala, caso.antes);
          end if;
        end loop;
        ficou := (select string_agg(upper(left(m ->> 0, 1)) || ': ' || (m ->> 2), ' | ' order by i) from jsonb_array_elements(pg_temp.mensagens(ch)) with ordinality x (m, i));
        -- Com uma resposta por acabar, o acerto espera por ela até 1 minuto.
        perform pg_temp.passa(ch, interval '61 seconds');
        perform public.chamadas_por_acertar();
        assert ficou is not distinct from caso.fica and (pg_temp.c(ch)).estado = 'liquidada', format('%s (%s): %s', caso.nome, ordem, ficou);
        raise exception 'desfazer' using errcode = 'UNDO0';
      exception when sqlstate 'UNDO0' then null;
      end;
    end loop;
  end loop;

  -- O aviso chega primeiro, com a resposta ainda a ser feita: fica o que ele ouviu dela, quando ela acabar.
  ch := pg_temp.abre(b, '00000000-0000-4000-8000-0000006401b0', k);
  r := pg_temp.turno(k, 2, 'E os travões?', abre);
  perform public.liquidar_conversa(k, 60, 0.08, 'Certo. Os trav', 'Deixa.', 'Certo. Os trav');
  assert pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Certo.'), pg_temp.frase('Os travões aguentaram bem.'))) = '{"guardado": true}';
  perform public.terminar_chamada(b, ch, 'piloto');
  assert (select string_agg(m ->> 2, ' | ' order by i) from jsonb_array_elements(pg_temp.mensagens(ch)) with ordinality x (m, i))
    = abre || ' | E os travões? | Certo. | Deixa.', pg_temp.mensagens(ch)::text;
end $$;
rollback to savepoint formas_do_fim;

-- O piloto termina com a resposta ainda a ser escrita: a resposta, o fim e o aviso podem chegar por qualquer ordem, e o
-- debrief fica igual: o que ele ouviu dela, no seu lugar, e a decisão uma só vez.
savepoint resposta_tarde;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  sb constant uuid := '00000000-0000-4000-8000-0000006401b0';
  k constant text := 'conv_sintetica0023';
  k2 constant text := 'conv_sintetica0024';
  abre constant text := 'Olá. Começamos pelos pneus?';
  ate_aqui constant text := 'E: Olá. Começamos pelos pneus? | P: Onde perco tempo?';
  resposta constant jsonb := jsonb_build_array(pg_temp.frase('Perdes na curva 4.'), pg_temp.frase('Travas cedo.', 'pneus'), pg_temp.frase('Trava mais tarde.'));
  decisao constant jsonb := '[{"tipo": "treino", "texto": "Travar mais tarde na curva 4."}]';
  caso record;
  ordem text;
  passo text;
  ch uuid;
  t jsonb;
  ficou text;
begin
  for caso in select * from (values
    ('ouve o princípio', 'Perdes na curva 4. Tra', null, 'Perdes na curva 4. Tra', ' | E: Perdes na curva 4.'),
    ('ouve tudo', null, null, 'Perdes na curva 4. <Pneus>Travas cedo.</Pneus> Trava mais tarde.', ' | E: Perdes na curva 4. | E(pneus): Travas cedo. | E: Trava mais tarde.'),
    ('ouve o princípio, sem a transcrição dizer que foi interrompida', null, null, 'Perdes na curva 4. Tra', ' | E: Perdes na curva 4.'),
    ('ouve o princípio e ainda diz outra coisa', 'Perdes na curva 4. Tra', 'Está bem, vou jantar.', 'Perdes na curva 4. Tra', ' | E: Perdes na curva 4. | P: Está bem, vou jantar.'),
    ('ouve tudo e volta a perguntar', null, 'Onde perco tempo? Diz outra vez.', 'Perdes na curva 4. <Pneus>Travas cedo.</Pneus> Trava mais tarde.',
      ' | E: Perdes na curva 4. | E(pneus): Travas cedo. | E: Trava mais tarde. | P: Onde perco tempo? Diz outra vez.'),
    ('não ouve nada, e a transcrição acaba na pergunta', null, 'Onde perco tempo?', abre, ''),
    ('não ouve nada, e vem vazia', '', null, '', ''),
    ('não ouve nada, e a transcrição não traz nem a pergunta', null, null, abre, '')
  ) x (nome, ouvido, fala, antes, fica) loop
    foreach ordem in array array['guardar,terminar,liquidar', 'guardar,liquidar,terminar', 'terminar,guardar,liquidar', 'terminar,liquidar,guardar',
      'liquidar,guardar,terminar', 'liquidar,terminar,guardar', 'terminar,guardar,guardar,liquidar'] loop
      begin
        ch := pg_temp.abre(b, sb, k);
        t := pg_temp.turno(k, 2, 'Onde perco tempo?', abre);
        foreach passo in array string_to_array(ordem, ',') loop
          case passo
            when 'guardar' then perform pg_temp.diz(t, resposta, decisoes => decisao);
            when 'terminar' then
              perform public.terminar_chamada(b, ch, 'piloto');
              insert into public.debrief_mensagens (session_id, user_id, papel, texto) values (sb, b, 'piloto', 'Agora por escrito.');
            when 'liquidar' then perform public.liquidar_conversa(k, 60, 0.08, caso.ouvido, caso.fala, caso.antes);
          end case;
        end loop;
        -- Sem ronda nenhuma: a última das três a chegar é que acerta.
        ficou := (select string_agg(case when m.papel = 'piloto' then 'P' else 'E' || coalesce('(' || m.especialista || ')', '') end || ': ' || m.texto, ' | ' order by m.id)
                    from public.debrief_mensagens m where m.session_id = sb);
        assert ficou = ate_aqui || caso.fica || ' | P: Agora por escrito.', format('%s (%s): %s', caso.nome, ordem, ficou);
        assert (select array_agg(d.texto) from public.debrief_decisoes d where d.session_id = sb) = '{Travar mais tarde na curva 4.}', format('a decisão: %s (%s)', caso.nome, ordem);
        assert (pg_temp.c(ch)).estado = 'liquidada' and (pg_temp.c(ch)).tokens ->> 'saida' = case when ordem like '%guardar,guardar%' then '1200' else '800' end,
          format('%s (%s): %s', caso.nome, ordem, pg_temp.c(ch));
        assert pg_temp.uso(b) like '60 % | 60 %', format('a reserva ficou presa: %s (%s): %s', caso.nome, ordem, pg_temp.uso(b));
        raise exception 'desfazer' using errcode = 'UNDO0';
      exception when sqlstate 'UNDO0' then null;
      end;
    end loop;
  end loop;

  -- Um pedido que veio depois já tinha dito o que ele ouviu dela: não espera pela transcrição.
  begin
    ch := pg_temp.abre(b, sb, k);
    t := pg_temp.turno(k, 2, 'Onde perco tempo?', abre);
    perform pg_temp.turno(k, 4, 'Espera.', 'Perdes na curva 4. Tra');
    perform public.terminar_chamada(b, ch, 'piloto');
    perform pg_temp.diz(t, resposta);
    assert pg_temp.mensagens(ch) = '[["engenheiro", null, "Olá. Começamos pelos pneus?"], ["piloto", null, "Onde perco tempo?"], ["engenheiro", null, "Perdes na curva 4."], ["piloto", null, "Espera."]]',
      pg_temp.mensagens(ch)::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;

  -- A resposta de antes ainda por escrever, e a transcrição conta-a com um espaço a mais: é a mesma, e a última ele não a ouviu.
  begin
    ch := pg_temp.abre(b, sb, k);
    t := pg_temp.turno(k, 2, 'Onde perco tempo?', abre);
    perform pg_temp.diz(pg_temp.turno(k, 4, 'E o fim?', 'Perdes na curva 4.'), jsonb_build_array(pg_temp.frase('Correu bem.')));
    perform public.terminar_chamada(b, ch, 'piloto');
    perform public.liquidar_conversa(k, 60, 0.08, 'Perdes na curva 4. ', 'E o fim?', 'Perdes na curva 4. ');
    perform pg_temp.diz(t, resposta);
    assert pg_temp.mensagens(ch) = '[["engenheiro", null, "Olá. Começamos pelos pneus?"], ["piloto", null, "Onde perco tempo?"], ["engenheiro", null, "Perdes na curva 4."], ["piloto", null, "E o fim?"]]',
      pg_temp.mensagens(ch)::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;

  -- Calado, e corta a resposta logo na primeira letra: não é a abertura, que ele ouviu toda, mesmo se começa igual.
  begin
    ch := pg_temp.abre(b, sb, k);
    perform pg_temp.turno(k, 1, null, abre);
    perform public.terminar_chamada(b, ch, 'piloto');
    perform public.liquidar_conversa(k, 60, 0.08, 'O', 'Adeus.', 'O');
    assert pg_temp.mensagens(ch) = '[["engenheiro", null, "Olá. Começamos pelos pneus?"], ["piloto", null, "Adeus."]]', pg_temp.mensagens(ch)::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;

  -- Calado, fala por cima da resposta que ainda se estava a escrever, e continua a falar: essa ele não a ouviu.
  begin
    ch := pg_temp.abre(b, sb, k);
    t := pg_temp.turno(k, 1, null, abre);
    perform pg_temp.turno(k, 2, 'Ainda', abre);
    perform pg_temp.turno(k, 2, 'Ainda cá estou.', abre);
    perform pg_temp.diz(t, jsonb_build_array(pg_temp.frase('Estou aqui.')));
    perform public.terminar_chamada(b, ch, 'piloto');
    assert pg_temp.mensagens(ch) = '[["engenheiro", null, "Olá. Começamos pelos pneus?"], ["piloto", null, "Ainda cá estou."]]', pg_temp.mensagens(ch)::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;

  -- A resposta que nunca chega (a função morreu): o acerto não espera por ela mais de 1 minuto.
  begin
    ch := pg_temp.abre(b, sb, k);
    t := pg_temp.turno(k, 2, 'Onde perco tempo?', abre);
    perform public.terminar_chamada(b, ch, 'piloto');
    assert public.liquidar_conversa(k, 60, 0.08, 'Perdes na', null, 'Perdes na') ->> 'estado' = 'terminada';
    assert pg_temp.uso(b) like '600 %', 'a reserva fica até ao acerto: ' || pg_temp.uso(b);
    perform public.chamadas_por_acertar();
    assert (pg_temp.c(ch)).estado = 'terminada';
    perform pg_temp.passa(ch, interval '61 seconds');
    perform public.chamadas_por_acertar();
    assert (pg_temp.c(ch)).estado = 'liquidada' and pg_temp.uso(b) like '60 %' and not exists (select 1 from public.chamada_turnos), pg_temp.c(ch)::text;
    assert pg_temp.diz(t, resposta) = '{"guardado": false, "motivo": "desconhecido"}';
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;

  -- O piloto apagou o debrief entretanto: não volta nada, nem a resposta nem a decisão. E, sem a sessão, também não.
  -- O acerto faz-se na mesma, com a última das duas que faltavam.
  for passo, ordem in select * from (values ('mensagens'), ('sessão')) x (o_que) cross join (values ('guardar,liquidar'), ('liquidar,guardar')) y (por_ordem) loop
    begin
      ch := pg_temp.abre(b, sb, k);
      t := pg_temp.turno(k, 2, 'Onde perco tempo?', abre);
      perform public.terminar_chamada(b, ch, 'piloto');
      if passo = 'mensagens' then
        delete from public.debrief_mensagens m where m.session_id = sb;
      else
        delete from public.sessions s where s.id = sb;
      end if;
      if ordem = 'guardar,liquidar' then
        assert pg_temp.diz(t, resposta, decisoes => decisao) = '{"guardado": false, "motivo": "terminada"}';
      end if;
      perform public.liquidar_conversa(k, 60, 0.08, 'Perdes na curva 4. Tra', 'Está bem.', 'Perdes na curva 4. Tra');
      if ordem = 'liquidar,guardar' then
        assert pg_temp.diz(t, resposta, decisoes => decisao) = '{"guardado": false, "motivo": "terminada"}';
      end if;
      assert not exists (select 1 from public.debrief_mensagens m where m.user_id = b) and not exists (select 1 from public.debrief_decisoes d where d.user_id = b),
        format('%s apagadas (%s), e voltou: %s', passo, ordem, pg_temp.mensagens(ch));
      assert (pg_temp.c(ch)).estado = 'liquidada' and pg_temp.uso(b) like '60 % | 60 %', format('%s apagadas (%s): %s', passo, ordem, pg_temp.uso(b));
      raise exception 'desfazer' using errcode = 'UNDO0';
    exception when sqlstate 'UNDO0' then null;
    end;
  end loop;

  -- O mesmo se o último turno não tinha nada no debrief (calado, e a resposta por escrever).
  begin
    ch := pg_temp.abre(b, sb, k);
    perform pg_temp.turno(k, 1);
    perform public.terminar_chamada(b, ch, 'piloto');
    delete from public.debrief_mensagens m where m.session_id = sb;
    perform public.liquidar_conversa(k, 60, 0.08, null, 'Queria perguntar uma coisa.', abre);
    assert pg_temp.mensagens(ch) = '[]', 'voltou: ' || pg_temp.mensagens(ch)::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;

  -- Também se o que ele apagou só lá chegou com a transcrição da primeira ligação (com a chamada aberta ou já fechada).
  foreach passo in array array['antes', 'depois'] loop
    begin
      ch := (pg_temp.pede(b, sb) ->> 'chamada')::uuid;
      perform public.ligar_conversa(ch, k);
      perform pg_temp.turno(k, 0);
      if passo = 'antes' then perform public.liquidar_conversa(k, 5, 0.01, null, 'Está aí alguém?', ''); end if;
      perform public.ligar_conversa(ch, k2);
      perform pg_temp.turno(k2, 0);
      perform public.terminar_chamada(b, ch, 'piloto');
      if passo = 'depois' then perform public.liquidar_conversa(k, 5, 0.01, null, 'Está aí alguém?', ''); end if;
      assert pg_temp.mensagens(ch) = '[["piloto", null, "Está aí alguém?"]]', pg_temp.mensagens(ch)::text;
      delete from public.debrief_mensagens m where m.session_id = sb;
      perform public.liquidar_conversa(k2, 5, 0.01, null, 'Então adeus.', '');
      assert pg_temp.mensagens(ch) = '[]', 'voltou: ' || pg_temp.mensagens(ch)::text;
      raise exception 'desfazer' using errcode = 'UNDO0';
    exception when sqlstate 'UNDO0' then null;
    end;
  end loop;

  -- Mas o que saiu por ele não o ter ouvido não conta como apagado: o que disse na ligação seguinte fica.
  begin
    ch := pg_temp.abre(b, sb, k);
    perform public.ligar_conversa(ch, k2);
    perform pg_temp.turno(k2, 0);
    perform public.terminar_chamada(b, ch, 'piloto');
    perform public.liquidar_conversa(k, 5, 0.01, null, null, '');
    assert pg_temp.mensagens(ch) = '[]', 'não ouviu a abertura: ' || pg_temp.mensagens(ch)::text;
    perform public.liquidar_conversa(k2, 5, 0.01, null, 'Afinal não posso.', '');
    assert pg_temp.mensagens(ch) = '[["piloto", null, "Afinal não posso."]]', 'perdeu-se: ' || pg_temp.mensagens(ch)::text;
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;
end $$;
rollback to savepoint resposta_tarde;

-- A abertura (ou o "retomar") disse-se mas não se guardou, e passaram mais de 20 s: o que o piloto disse a seguir fica
-- no debrief uma só vez e no seu lugar, e o engenheiro também o sabe na ligação seguinte.
savepoint por_guardar;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  sb constant uuid := '00000000-0000-4000-8000-0000006401b0';
  k0 constant text := 'conv_sintetica0025';
  k constant text := 'conv_sintetica0026';
  k2 constant text := 'conv_sintetica0027';
  abre constant text := 'Olá. Começamos pelos pneus?';
  qual text;
  ordem text;
  passo text;
  chegou boolean;
  ch uuid;
  t jsonb;
begin
  perform set_config('request.jwt.claim.sub', b::text, true);
  -- Falou no fim dessa ligação, que caiu antes de haver pedido, e voltou a ligar.
  for qual, ordem in select * from (values ('abertura'), ('retomar')) x (tipo) cross join
      (values ('liquidar,voltar,terminar'), ('voltar,liquidar,terminar'), ('voltar,terminar,liquidar')) y (por_ordem) loop
    begin
      if qual = 'abertura' then
        ch := (pg_temp.pede(b, sb) ->> 'chamada')::uuid;
      else
        ch := pg_temp.abre(b, sb, k0);
      end if;
      perform public.ligar_conversa(ch, k);
      assert pg_temp.turno(k, 0) ->> 'acao' = qual;
      perform pg_temp.passa(ch, interval '25 seconds');
      chegou := false;
      foreach passo in array string_to_array(ordem, ',') loop
        case passo
          when 'liquidar' then perform public.liquidar_conversa(k, 25, 0.03, null, 'O carro foge de traseira.', case qual when 'abertura' then abre else 'Voltámos.' end);
          when 'terminar' then perform public.terminar_chamada(b, ch, 'piloto');
          when 'voltar' then
            perform public.ligar_conversa(ch, k2);
            t := pg_temp.turno(k2, 0);
            -- A abertura só se repete enquanto não se souber que ele a ouviu.
            assert t ->> 'acao' = case when chegou then 'retomar' else qual end, format('%s (%s): %s', qual, ordem, t);
            -- Só o que se disse: a resposta que não se guardou não entra no histórico.
            assert jsonb_path_query_array(t, '$.historico[*].piloto') = case qual when 'abertura' then '[]' else '[null]' end::jsonb
              || case when chegou then '["O carro foge de traseira."]' else '[]' end::jsonb, format('%s (%s): %s', qual, ordem, t -> 'historico');
            perform pg_temp.diz(t, jsonb_build_array(pg_temp.frase('Estou de volta.')));
        end case;
        chegou := chegou or passo = 'liquidar';
        assert chegou = jsonb_path_exists(public.estado_chamada(ch), '$.falas[*].texto ? (@ == "O carro foge de traseira.")'), format('no ecrã: %s (%s, %s)', qual, ordem, passo);
      end loop;
      assert pg_temp.mensagens(ch) = (case qual when 'abertura' then '[' else '[["engenheiro", null, "Olá. Começamos pelos pneus?"], ' end
        || '["piloto", null, "O carro foge de traseira."], ["engenheiro", null, "Estou de volta."]]')::jsonb, format('%s (%s): %s', qual, ordem, pg_temp.mensagens(ch));
      raise exception 'desfazer' using errcode = 'UNDO0';
    exception when sqlstate 'UNDO0' then null;
    end;
  end loop;

  -- Falou na mesma ligação e terminou com a resposta a ser escrita: não é outra fala com as mesmas palavras.
  foreach ordem in array array['terminar,liquidar,guardar', 'terminar,guardar,liquidar', 'liquidar,terminar,guardar', 'liquidar,guardar,terminar', 'guardar,terminar,liquidar', 'guardar,liquidar,terminar'] loop
    begin
      ch := (pg_temp.pede(b, sb) ->> 'chamada')::uuid;
      perform public.ligar_conversa(ch, k);
      perform pg_temp.turno(k, 0);
      perform pg_temp.passa(ch, interval '25 seconds');
      t := pg_temp.turno(k, 2, 'Bom dia.', abre);
      assert t ->> 'acao' = 'responder', 'já ouviu a abertura, não se repete: ' || t::text;
      foreach passo in array string_to_array(ordem, ',') loop
        case passo
          when 'guardar' then perform pg_temp.diz(t, jsonb_build_array(pg_temp.frase('Bom dia para ti.')));
          when 'terminar' then perform public.terminar_chamada(b, ch, 'piloto');
          when 'liquidar' then perform public.liquidar_conversa(k, 27, 0.03, null, 'Bom dia.', abre);
        end case;
      end loop;
      assert pg_temp.mensagens(ch) = '[["piloto", null, "Bom dia."]]', format('%s: %s', ordem, pg_temp.mensagens(ch));
      assert (pg_temp.c(ch)).estado = 'liquidada', ordem;
      raise exception 'desfazer' using errcode = 'UNDO0';
    exception when sqlstate 'UNDO0' then null;
    end;
  end loop;
end $$;
rollback to savepoint por_guardar;

-- A ElevenLabs manda um histórico mais curto: uma fala nova é nova, venha na posição que vier.
savepoint curto;
do $$
declare
  k constant text := 'conv_sintetica0009';
  ch uuid := pg_temp.abre('00000000-0000-4000-8000-0000006400b0', '00000000-0000-4000-8000-0000006401b0', k);
  r jsonb;
begin
  for i in 1..2 loop
    perform pg_temp.diz(pg_temp.turno(k, 2 * i, 'Fala ' || i), jsonb_build_array(pg_temp.frase('Resposta ' || i)));
  end loop;
  r := pg_temp.turno(k, 2, 'Fala nova', 'Resposta 2');
  assert r ->> 'acao' = 'responder' and jsonb_array_length(r -> 'historico') = 3, 'uma fala nova recebeu a resposta antiga: ' || r::text;
  assert pg_temp.turno(k, 2, 'Fala nova') = '{"acao": "esperar"}', 'repetida, ainda a meio';
  perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Resposta nova')));
  assert pg_temp.turno(k, 2, 'Fala nova') #>> '{frases,0,texto}' = 'Resposta nova', 'repetida';
  assert pg_temp.turno(k, 2, 'Fala 1') #>> '{frases,0,texto}' = 'Resposta 1', 'as antigas continuam lá';
  r := pg_temp.turno(k, 4, 'Mais uma');
  assert r ->> 'acao' = 'responder' and jsonb_array_length(r -> 'historico') = 4, r::text;
  perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Resposta final')));
  -- Calado, e a resposta que se lhe estava a dar ficou por acabar há mais de 20 s: faz-se outra, não se espera por ela.
  assert pg_temp.turno(k, 7) ->> 'acao' = 'silencio';
  assert pg_temp.turno(k, 3) = '{"acao": "esperar"}';
  perform pg_temp.passa(ch, interval '21 seconds');
  r := pg_temp.turno(k, 3);
  assert r ->> 'acao' = 'silencio' and r ->> 'silencios' = '1', r::text;
end $$;
rollback to savepoint curto;

-- O que guardar_turno e turno_chamada recusam.
savepoint validar;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  ch uuid := pg_temp.abre(b, '00000000-0000-4000-8000-0000006401b0', 'conv_sintetica0010');
  t text := pg_temp.turno('conv_sintetica0010', 2, 'Olá') ->> 'turno';
  uso constant text := $q$'{"entrada": 0, "escrita": 0, "leitura": 0, "saida": 0}'$q$;
  uma constant text := $q$jsonb_build_array(pg_temp.frase('Uma.'))$q$;
  m text;
begin
  foreach m in array array[
    $q$'conversa', $1, '[]', $U, null$q$, $q$null, $1, '[]', $U, null$q$, $q$'resposta', '[]', '[]', $U, null$q$, $q$'resposta', null, '[]', $U, null$q$, $q$'resposta', '{}', '[]', $U, null$q$,
    $q$'resposta', (select jsonb_agg(pg_temp.frase('x')) from generate_series(1, 11)), '[]', $U, null$q$,
    $q$'resposta', jsonb_build_array(pg_temp.frase(repeat('x', 1201))), '[]', $U, null$q$,
    $q$'resposta', jsonb_build_array(pg_temp.frase(repeat('x', 1001)), pg_temp.frase(repeat('x', 1000))), '[]', $U, null$q$,
    $q$'resposta', '[{"fonte": "x", "texto": "x"}]', '[]', $U, null$q$, $q$'resposta', '["x"]', '[]', $U, null$q$, $q$'resposta', '[{"fonte": "x", "texto": 5, "falado": "x"}]', '[]', $U, null$q$,
    $q$'resposta', jsonb_build_array(pg_temp.frase('x', 'spotter')), '[]', $U, null$q$,
    $q$'resposta', $1, '{}', $U, null$q$, $q$'resposta', $1, '[{"tipo": "ordem", "texto": "x"}]', $U, null$q$, $q$'resposta', $1, '[{"tipo": "nota", "texto": ""}]', $U, null$q$,
    $q$'resposta', $1, '["x"]', $U, null$q$, $q$'resposta', $1, (select jsonb_agg('{"tipo": "nota", "texto": "x"}'::jsonb) from generate_series(1, 4)), $U, null$q$,
    $q$'resposta', $1, '[]', '{"entrada": 1}', null$q$, $q$'resposta', $1, '[]', null, null$q$,
    $q$'resposta', $1, '[]', '{"entrada": -1, "escrita": 0, "leitura": 0, "saida": 0}', null$q$, $q$'resposta', $1, '[]', '{"entrada": 1.5, "escrita": 0, "leitura": 0, "saida": 0}', null$q$,
    $q$'resposta', $1, '[]', $U, 'piloto'$q$] loop
    m := format('select public.guardar_turno(%s, %s)', t, replace(replace(m, '$1', uma), '$U', uso));
    assert pg_temp.codigo(m) = '22023', pg_temp.codigo(m) || ': ' || m;
  end loop;
  assert pg_temp.codigo(format('select public.guardar_turno(%s, ''resposta'', %s, ''[]'', %s, null, -1)', t, uma, uso)) = '22023', 'ouvidas negativas';
  foreach m in array array[$q$-1, '$K', 'x', null$q$, $q$null, '$K', 'x', null$q$, $q$4, 'abc', 'x', null$q$, $q$4, null, 'x', null$q$, $q$4, '$K', '', null$q$, $q$4, '$K', repeat('x', 1001), null$q$] loop
    m := format('select public.turno_chamada(''conv_sintetica0010'', %s)', replace(m, '$K', repeat('a', 64)));
    assert pg_temp.codigo(m) = '22023', pg_temp.codigo(m) || ': ' || m;
  end loop;
  foreach m in array array['-1, 0.1', '3601, 0.1', 'null, 0.1', '10, -0.1', '10, 51', $q$10, 'NaN'$q$] loop
    assert pg_temp.codigo(format('select public.liquidar_conversa(''conv_sintetica0010'', %s, null)', m)) = '22023', m;
  end loop;
  assert pg_temp.codigo($q$select public.liquidar_conversa('conv_sintetica0010', 10, 0.1, null, repeat('x', 1001), null)$q$) = '22023', 'fala comprida';
  assert pg_temp.codigo(format('select public.terminar_chamada(%L, %L, %L)', b, ch, 'despedida')) = '22023', 'motivo que não é daqui';
  assert (pg_temp.c(ch)).estado = 'aberta' and (select estado = 'em_curso' from public.chamada_turnos where chamada_turnos.id = t::bigint), 'nada mudou';
  -- Outro piloto não termina nem retoma.
  assert public.terminar_chamada('00000000-0000-4000-8000-0000006400f0', ch, 'piloto') = '{"estado": "desconhecida"}' and (pg_temp.c(ch)).estado = 'aberta';
  assert public.retomar_chamada('00000000-0000-4000-8000-0000006400f0', ch) = '{"ok": false, "erro": "terminada"}';
  -- Uma conversa que já é de outra chamada.
  assert pg_temp.codigo(format('select public.ligar_conversa(%L, %L)', pg_temp.pede('00000000-0000-4000-8000-0000006400f0', '00000000-0000-4000-8000-0000006401f0') ->> 'chamada',
    'conv_sintetica0010')) = '22023';
end $$;
rollback to savepoint validar;

-- ---------------------------------------------------------------------------------------
-- 7. O servidor é que acaba: prazo, interruptor, n.º de respostas; o aviso do minuto uma só vez.
savepoint fins;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  sb constant uuid := '00000000-0000-4000-8000-0000006401b0';
  ch uuid := pg_temp.abre(b, sb, 'conv_sintetica0020');
  r jsonb;
begin
  r := pg_temp.turno('conv_sintetica0020', 2, 'Fala um.');
  assert r -> 'avisar_fim' = 'false';
  perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Resposta.')));
  perform pg_temp.passa(ch, interval '545 seconds');
  r := pg_temp.turno('conv_sintetica0020', 4, 'Fala dois.');
  assert r ->> 'acao' = 'responder' and r ->> 'resta_s' = '55' and r -> 'avisar_fim' = 'true', r::text;
  r := pg_temp.turno('conv_sintetica0020', 4, 'Fala dois, e mais isto.');
  assert r -> 'avisar_fim' = 'true', 'a resposta que levava o aviso foi substituída: vai nesta';
  perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Falta um minuto.')));
  r := pg_temp.turno('conv_sintetica0020', 5);
  assert r ->> 'acao' = 'silencio' and r -> 'avisar_fim' = 'false', 'só se avisa uma vez';
  perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Estou aqui.')));
  -- Interruptor desligado a meio: a resposta seguinte despede-se e a chamada acaba.
  update public.chamada_config set ligada = false where chamada_config.id;
  begin
    r := pg_temp.turno('conv_sintetica0020', 8, 'Fala três.');
    assert r ->> 'acao' = 'despedir' and r ->> 'motivo' = 'interruptor', r::text;
    assert pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Ficamos por aqui.')), 'interruptor') = '{"guardado": true}';
    assert (pg_temp.c(ch)).estado = 'terminada' and (pg_temp.c(ch)).motivo_fim = 'interruptor' and (pg_temp.c(ch)).respostas = 3;
    assert public.retomar_chamada(b, ch) ->> 'ok' = 'false' and pg_temp.pede(b, sb) ->> 'erro' = 'desligada';
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;
  assert public.retomar_chamada(b, ch) = '{"ok": false, "erro": "desligada"}';
  update public.chamada_config set ligada = true, max_respostas = 4 where chamada_config.id;
  r := pg_temp.turno('conv_sintetica0020', 8, 'Fala três.');
  assert r ->> 'acao' = 'despedir' and r ->> 'motivo' = 'respostas', 'a 4.ª de 4 é a despedida: ' || r::text;
  update public.chamada_config set max_respostas = 30 where chamada_config.id;
  perform pg_temp.passa(ch, interval '55 seconds');
  r := pg_temp.turno('conv_sintetica0020', 10, 'Fala quatro.');
  assert r ->> 'acao' = 'despedir' and r ->> 'motivo' = 'prazo' and r ->> 'resta_s' = '0', r::text;
  perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('O nosso tempo acabou.')), 'prazo');
  assert (pg_temp.c(ch)).motivo_fim = 'prazo';
end $$;
rollback to savepoint fins;

-- ---------------------------------------------------------------------------------------
-- 8. Retomar: a mesma chamada, com o tempo que resta.
savepoint retomar;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  sb constant uuid := '00000000-0000-4000-8000-0000006401b0';
  ch uuid := pg_temp.abre(b, sb, 'conv_sintetica0030');
  r jsonb;
begin
  perform pg_temp.passa(ch, interval '4 minutes');
  -- A primeira conversa acaba e é acertada: a chamada, parada há mais de 2 minutos, fechava-se.
  begin
    assert public.liquidar_conversa('conv_sintetica0030', 30, 0.04, null) ->> 'estado' = 'liquidada' and (pg_temp.c(ch)).motivo_fim = 'caiu';
    raise exception 'desfazer' using errcode = 'UNDO0';
  exception when sqlstate 'UNDO0' then null;
  end;
  r := public.retomar_chamada(b, ch);
  assert r ->> 'max_s' = '360' and r ->> 'chamada' = ch::text and r ->> 'agente' = 'agent_sintetico01' and r -> 'participantes' = '["pneus", "estratega"]', r::text;
  assert public.ligar_conversa(ch, 'conv_sintetica0031') = '{"ok": true}';
  assert (select estado from public.chamada_conversas where conversa_id = 'conv_sintetica0030') = 'substituida';
  assert pg_temp.turno('conv_sintetica0030', 2, 'Estás aí?') = '{"acao": "fim", "motivo": "substituida"}';
  -- Agora o acerto da primeira chega com a segunda viva: a chamada continua aberta.
  assert public.liquidar_conversa('conv_sintetica0030', 30, 0.04, null) = '{"ok": true, "repetida": false, "estado": "aberta"}';
  r := pg_temp.turno('conv_sintetica0031', 0);
  assert r ->> 'acao' = 'retomar' and r ->> 'resta_s' = '360' and r ->> 'ordem' = '2' and jsonb_array_length(r -> 'historico') = 1, r::text;
  perform pg_temp.diz(r, jsonb_build_array(pg_temp.frase('Voltámos.')));
  assert pg_temp.uso(b) = '600 1.1000 | 600 1.1000', 'retomar não reserva outra vez';
  perform pg_temp.passa(ch, interval '346 seconds');
  assert public.retomar_chamada(b, ch) = '{"ok": false, "erro": "terminada"}', 'faltam 14 s';
  assert public.terminar_chamada(b, ch, 'piloto') = '{"estado": "terminada"}';
  assert public.liquidar_conversa('conv_sintetica0031', 340, 0.45, null) ->> 'estado' = 'liquidada';
  assert (pg_temp.c(ch)).segundos = 370, 'a soma das duas conversas';
  assert pg_temp.mensagens(ch) = '[["engenheiro", null, "Olá. Começamos pelos pneus?"], ["engenheiro", null, "Voltámos."]]';

  -- Antes de abrir: aceita e dá mais 2 minutos para ligar. No máximo 5 conversas por chamada.
  ch := (pg_temp.pede(b, sb) ->> 'chamada')::uuid;
  perform pg_temp.passa(ch, interval '100 seconds');
  assert public.retomar_chamada(b, ch) ->> 'max_s' = '600' and (pg_temp.c(ch)).prazo = now() + interval '2 minutes';
  for i in 1..5 loop
    assert public.retomar_chamada(b, ch) ->> 'ok' = 'true' and public.ligar_conversa(ch, 'conv_sintetica004' || i) = '{"ok": true}';
  end loop;
  assert public.retomar_chamada(b, ch) = '{"ok": false, "erro": "tentativas"}';
  -- Pedidos em paralelo passam todos em retomar_chamada: é aqui que param, e a que está viva fica.
  assert public.ligar_conversa(ch, 'conv_sintetica0048') = '{"ok": false, "motivo": "tentativas"}';
  assert (select string_agg(estado, ',' order by conversa_id) from public.chamada_conversas where chamada_id = ch) = 'substituida,substituida,substituida,substituida,a_tocar';

  -- Pedir outra vez não segura a reserva para sempre: 10 minutos depois do primeiro pedido, acaba.
  perform public.terminar_chamada(b, ch, 'piloto');
  ch := (pg_temp.pede(b, sb) ->> 'chamada')::uuid;
  for i in 1..5 loop
    perform pg_temp.passa(ch, interval '100 seconds');
    assert public.retomar_chamada(b, ch) ->> 'ok' = 'true', i::text;
  end loop;
  assert (pg_temp.c(ch)).prazo = now() + interval '100 seconds', 'o prazo esticou para lá dos 10 minutos';

  -- Caiu antes de se dizer alguma coisa: na conversa nova ainda é a abertura.
  ch := (pg_temp.pede('00000000-0000-4000-8000-0000006400f0', '00000000-0000-4000-8000-0000006401f0') ->> 'chamada')::uuid;
  perform public.ligar_conversa(ch, 'conv_sintetica0046');
  assert pg_temp.turno('conv_sintetica0046', 0) ->> 'acao' = 'abertura';
  perform pg_temp.passa(ch, interval '21 seconds');
  perform public.ligar_conversa(ch, 'conv_sintetica0047');
  r := pg_temp.turno('conv_sintetica0047', 0);
  assert r ->> 'acao' = 'abertura' and r ->> 'resta_s' = '579', r::text;
end $$;
rollback to savepoint retomar;

-- ---------------------------------------------------------------------------------------
-- 9. Terminar e liquidar em qualquer ordem, e repetidos, dão sempre o mesmo.
savepoint ordem;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  sb constant uuid := '00000000-0000-4000-8000-0000006401b0';
  ordem text[];
  passo text;
  ordens constant text[] := array['terminar,liquidar', 'liquidar,terminar', 'terminar,terminar,liquidar,liquidar', 'liquidar,liquidar,terminar,terminar',
    'fim,liquidar,terminar', 'fim,terminar,liquidar', 'liquidar,fim,ronda', 'liquidar,fim,terminar', 'terminar,liquidar,ronda,terminar,liquidar', 'liquidar,ronda,terminar,ronda'];
  o text;
  ch uuid;
  t jsonb;
  resultado text;
  primeiro text;
begin
  foreach o in array ordens loop
    begin
      ch := pg_temp.abre(b, sb, 'conv_sintetica0050');
      t := pg_temp.turno('conv_sintetica0050', 2, 'Vamos a isso.');
      if position('fim' in o) = 0 then
        perform pg_temp.diz(t, jsonb_build_array(pg_temp.frase('Combinado.'), pg_temp.frase('Isto já não ouviste.')));
      end if;
      foreach passo in array string_to_array(o, ',') loop
        case passo
          when 'terminar' then perform public.terminar_chamada(b, ch, 'piloto');
          when 'liquidar' then perform public.liquidar_conversa('conv_sintetica0050', 200, 0.27, case when position('fim' in o) = 0 or t is null then 'Combinado. Isto' end);
          when 'ronda' then perform public.chamadas_por_acertar();
          when 'fim' then
            perform pg_temp.diz(t, jsonb_build_array(pg_temp.frase('Combinado.')), 'despedida');
        end case;
      end loop;
      resultado := (select jsonb_build_array(estado, segundos, custo_eur, estimado) from public.debrief_chamadas x where x.id = ch)::text
        || pg_temp.mensagens(ch)::text || pg_temp.uso(b) || (select count(*) from public.chamada_turnos);
      raise exception 'desfazer' using errcode = 'UNDO0';
    exception when sqlstate 'UNDO0' then null;
    end;
    primeiro := coalesce(primeiro, resultado);
    assert resultado = primeiro, o || ': ' || resultado || ' em vez de ' || primeiro;
  end loop;
  assert primeiro like '["liquidada", 200, %false][["engenheiro", null, "Olá. Começamos pelos pneus?"], ["piloto", null, "Vamos a isso."], ["engenheiro", null, "Combinado."]]200 % | 200 %0', primeiro;
end $$;
rollback to savepoint ordem;

-- Sem custo da ElevenLabs: calcula-se e fica marcado. A última fala que ninguém ouviu sai do debrief.
savepoint sem_custo;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  ch uuid := pg_temp.abre(b, '00000000-0000-4000-8000-0000006401b0', 'conv_sintetica0060');
  t jsonb := pg_temp.turno('conv_sintetica0060', 2, 'E os pneus?');
begin
  perform public.guardar_turno((t ->> 'turno')::bigint, 'resposta', jsonb_build_array(pg_temp.frase('Já te digo.'), pg_temp.frase('Gastaram-se.', 'pneus')), '[]',
    '{"entrada": 0, "escrita": 0, "leitura": 0, "saida": 0}', null);
  update public.debrief_chamadas set tokens = '{"entrada": 0, "escrita": 0, "leitura": 0, "saida": 0}' where debrief_chamadas.id = ch;
  perform public.terminar_chamada(b, ch, 'piloto');
  assert jsonb_array_length(pg_temp.mensagens(ch)) = 4;
  assert public.liquidar_conversa('conv_sintetica0060', 120, null, 'Já te') ->> 'estado' = 'liquidada';
  assert pg_temp.mensagens(ch) = '[["engenheiro", null, "Olá. Começamos pelos pneus?"], ["piloto", null, "E os pneus?"]]', pg_temp.mensagens(ch)::text;
  assert (pg_temp.c(ch)).estimado and (pg_temp.c(ch)).custo_eur = 0.22 and pg_temp.uso(b) = '120 0.2200 | 120 0.2200', pg_temp.uso(b);
end $$;
rollback to savepoint sem_custo;

-- ---------------------------------------------------------------------------------------
-- 10. A ronda e o aviso final que nunca chega.
savepoint ronda;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  c constant uuid := '00000000-0000-4000-8000-0000006400c0';
  f constant uuid := '00000000-0000-4000-8000-0000006400f0';
  aberta uuid := pg_temp.abre(b, '00000000-0000-4000-8000-0000006401b0', 'conv_sintetica0070');
  nunca uuid := (pg_temp.pede(c, '00000000-0000-4000-8000-0000006401c0') ->> 'chamada')::uuid;
  caida uuid := pg_temp.abre(f, '00000000-0000-4000-8000-0000006401f0', 'conv_sintetica0072');
  ch uuid;
  antes text;
  t jsonb;
  r jsonb;
begin
  perform public.ligar_conversa(nunca, 'conv_sintetica0071');
  assert public.chamadas_por_acertar() = '[]' and not public.rever_chamadas(), 'nada a fazer com tudo vivo';
  -- 3 minutos entre a primeira e a última fala; depois ninguém diz mais nada.
  perform pg_temp.passa(aberta, interval '3 minutes');
  t := pg_temp.turno('conv_sintetica0070', 2, 'Até já.');
  perform pg_temp.diz(t, jsonb_build_array(pg_temp.frase('Até já.')));
  assert public.liquidar_conversa('conv_sintetica0072', 60, 0.08, null) ->> 'estado' = 'aberta', 'falou há pouco: pode retomar';
  perform pg_temp.passa(caida, interval '121 seconds');
  perform pg_temp.passa(nunca, interval '3 minutes');
  assert public.rever_chamadas(), 'há que rever';
  assert (select array_agg(url) from pedidos_http) = array['https://x.supabase.co/functions/v1/chamada/ronda'];
  r := public.chamadas_por_acertar();
  assert (pg_temp.c(aberta)).estado = 'aberta', 'ainda tem tempo';
  assert (pg_temp.c(caida)).estado = 'liquidada' and (pg_temp.c(caida)).motivo_fim = 'caiu' and (pg_temp.c(caida)).segundos = 60, 'sem conversa viva e parada há 2 minutos';
  assert (pg_temp.c(nunca)).estado = 'terminada' and (pg_temp.c(nunca)).motivo_fim = 'sem_resposta', 'nunca abriu';
  assert r = '[{"conversa": "conv_sintetica0071", "acao": "ler", "idade_s": 180, "com_falas": false}, {"conversa": "conv_sintetica0072", "acao": "apagar", "idade_s": 121, "com_falas": true}]', r::text;
  assert public.chamadas_por_acertar() = '[]', 'repetir logo a seguir não devolve nada';
  -- A ElevenLabs confirma que nunca houve conversa: volta a reserva toda.
  assert public.liquidar_conversa('conv_sintetica0071', 0, 0, null) ->> 'estado' = 'sem_efeito';
  assert (select (segundos, eur, tentativas) = (0, 0, 1) from public.uso_chamada where user_id = c) and (pg_temp.c(nunca)).valores is null;
  perform public.conversa_apagada('conv_sintetica0072');
  perform pg_temp.passa(caida, interval '3 minutes');
  perform pg_temp.passa(nunca, interval '3 days');
  assert public.chamadas_por_acertar() = '[]', 'apagada, e com mais de 3 dias, não se pede outra vez';

  -- Prazo passado há mais de 60 s: fecha. Continua a perguntar-se, no máximo 1 vez em 2 minutos.
  perform pg_temp.passa(aberta, interval '8 minutes 1 second');
  r := public.chamadas_por_acertar();
  assert (pg_temp.c(aberta)).estado = 'terminada' and (pg_temp.c(aberta)).motivo_fim = 'prazo' and r #>> '{0,acao}' = 'ler' and r #> '{0,com_falas}' = 'true', r::text;
  perform pg_temp.passa(aberta, interval '3 minutes');
  assert jsonb_array_length(public.chamadas_por_acertar()) = 1;
  assert (select segundos = 600 from public.uso_chamada where user_id = b), 'por enquanto, a reserva';

  -- Ao fim de 24 h sem resposta: ao piloto contam os 3 minutos falados, nunca os 10 reservados; no
  -- total de todos fica a reserva.
  perform pg_temp.passa(aberta, interval '24 hours');
  r := public.chamadas_por_acertar();
  assert (select (estado, segundos, estimado) = ('liquidada', 180, true) from public.debrief_chamadas where id = aberta), pg_temp.c(aberta)::text;
  assert (select segundos = 180 and eur = (pg_temp.c(aberta)).custo_eur and eur between 0.33 and 0.37 from public.uso_chamada where user_id = b), pg_temp.uso(b);
  assert (select segundos = 660 from public.uso_chamada_total), 'total: a reserva desta (600) e os 60 s da outra: ' || pg_temp.uso(b);
  assert r #>> '{0,acao}' = 'apagar', 'pede-se à mesma que a apaguem: ' || r::text;
  assert public.liquidar_conversa('conv_sintetica0070', 550, 0.7, null) ->> 'repetida' = 'true' and (pg_temp.c(aberta)).segundos = 180, 'o aviso atrasado já não muda nada';

  -- Falou mais do que o reservado e gastou muitos tokens: ao piloto, nunca mais do que a reserva.
  update public.debrief_chamadas set criada_em = criada_em - interval '2 days' where user_id = f;
  ch := pg_temp.abre(f, '00000000-0000-4000-8000-0000006401f0', 'conv_sintetica0074');
  update public.debrief_chamadas set tokens = '{"entrada": 9000000, "escrita": 0, "leitura": 0, "saida": 0}' where id = ch;
  perform pg_temp.passa(ch, interval '25 hours');
  update public.chamada_conversas set ultima_em = primeira_em + interval '11 minutes' where conversa_id = 'conv_sintetica0074';
  antes := pg_temp.uso(f);
  perform public.chamadas_por_acertar();
  assert (select (estado, segundos, custo_eur, estimado) = ('liquidada', 600, 1.1, true) from public.debrief_chamadas where id = ch), pg_temp.c(ch)::text;
  assert pg_temp.uso(f) = antes, 'fica a reserva inteira, nem mais nem menos: ' || antes || ' e depois ' || pg_temp.uso(f);

  -- Nunca abriu e a ElevenLabs nunca respondeu: ao piloto, zero; no total, a reserva.
  update public.debrief_chamadas set criada_em = criada_em - interval '2 days' where user_id = c;
  nunca := (pg_temp.pede(c, '00000000-0000-4000-8000-0000006401c0') ->> 'chamada')::uuid;
  perform public.ligar_conversa(nunca, 'conv_sintetica0073');
  perform pg_temp.passa(nunca, interval '25 hours');
  perform public.chamadas_por_acertar();
  assert (pg_temp.c(nunca)).estado = 'liquidada' and (select segundos = 0 and eur = 0 from public.uso_chamada where user_id = c) and (select segundos = 1860 from public.uso_chamada_total), pg_temp.uso(c);
end $$;
rollback to savepoint ronda;

-- No máximo 10 de cada vez, e as que já se viram não tapam as outras.
savepoint fila;
do $$
declare ch uuid := (pg_temp.pede('00000000-0000-4000-8000-0000006400b0', '00000000-0000-4000-8000-0000006401b0') ->> 'chamada')::uuid;
begin
  insert into public.chamada_conversas (conversa_id, chamada_id, estado, segundos, custo_usd, criada_em)
  select 'conv_fila_' || lpad(i::text, 2, '0'), ch, 'liquidada', 0, 0, now() - make_interval(mins => 120 - i) from generate_series(1, 12) i;
  assert (select string_agg(right(x ->> 'conversa', 2), ',') from jsonb_array_elements(public.chamadas_por_acertar()) x) = '01,02,03,04,05,06,07,08,09,10';
  perform pg_temp.passa(ch, interval '3 minutes');
  update public.debrief_chamadas set prazo = now() + interval '1 minute' where debrief_chamadas.id = ch;
  assert (select string_agg(right(x ->> 'conversa', 2), ',') from jsonb_array_elements(public.chamadas_por_acertar()) x) = '11,12,01,02,03,04,05,06,07,08';
end $$;
rollback to savepoint fila;

-- Ao passar 70% do teto, um aviso no sino do Super Admin, uma vez por mês.
savepoint aviso;
do $$
declare
  a constant uuid := '00000000-0000-4000-8000-0000006400a0';
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  f constant uuid := '00000000-0000-4000-8000-0000006400f0';
begin
  update public.chamada_config set teto_minutos_mes = 10 where chamada_config.id;
  perform public.terminar_chamada(b, pg_temp.abre(b, '00000000-0000-4000-8000-0000006401b0', 'conv_sintetica0080'), 'piloto');
  perform public.liquidar_conversa('conv_sintetica0080', 419, 0.5, null);
  assert not exists (select 1 from public.avisos where tipo = 'chamada_teto'), '419 de 600 s ainda não são 70%';
  perform public.terminar_chamada(f, pg_temp.abre(f, '00000000-0000-4000-8000-0000006401f0', 'conv_sintetica0081'), 'piloto');
  perform public.liquidar_conversa('conv_sintetica0081', 1, 0, null);
  perform public.terminar_chamada(f, pg_temp.abre(f, '00000000-0000-4000-8000-0000006401f0', 'conv_sintetica0082'), 'piloto');
  perform public.liquidar_conversa('conv_sintetica0082', 100, 0.1, null);
  assert (select array_agg(user_id || modulo || dados::text) from public.avisos where tipo = 'chamada_teto') = array[a || 'admin{"pct": 70}'];
end $$;
select pg_temp.como('00000000-0000-4000-8000-0000006400a0', 'aal2');
do $$
declare r jsonb := public.admin_chamada() -> 'mes';
begin
  assert r - 'eur' = '{"segundos": 520, "chamadas": 3, "pct": 87}' and (r ->> 'eur')::numeric between 0.55 and 0.65, r::text;
  assert (select segundos from public.uso_chamada_total) = 520, 'o Super Admin lê o total';
end $$;
reset role;
rollback to savepoint aviso;

-- ---------------------------------------------------------------------------------------
-- 11. Quem lê o quê. O piloto só as suas, só as colunas dele; não escreve nem apaga.
savepoint leitura;
do $$ begin
  perform public.terminar_chamada('00000000-0000-4000-8000-0000006400b0',
    pg_temp.abre('00000000-0000-4000-8000-0000006400b0', '00000000-0000-4000-8000-0000006401b0', 'conv_sintetica0090'), 'piloto');
end $$;
select pg_temp.como('00000000-0000-4000-8000-0000006400b0');
do $$ begin
  assert (select count(*) from public.debrief_chamadas) = 1 and (select estado from public.debrief_chamadas) = 'terminada', 'a sua';
  assert (select count(*) from public.debrief_mensagens where origem = 'voz') = 1;
  assert pg_temp.codigo('select valores from public.debrief_chamadas') = '42501' and pg_temp.codigo('select custo_eur from public.debrief_chamadas') = '42501', 'dados internos';
  assert pg_temp.codigo('delete from public.debrief_chamadas') = '42501' and pg_temp.codigo($q$update public.debrief_chamadas set segundos = 0$q$) = '42501';
  assert pg_temp.codigo('select * from public.uso_chamada') = '42501' and pg_temp.codigo('select * from public.chamada_turnos') = '42501' and pg_temp.codigo('select * from public.chamada_conversas') = '42501';
  assert pg_temp.codigo('select public.chamadas_por_acertar()') = '42501' and pg_temp.codigo('select public.config_chamada_servidor()') = '42501';
end $$;
reset role;
select set_config('teste.chamada', (select id::text from public.debrief_chamadas where user_id = '00000000-0000-4000-8000-0000006400b0'), true);
-- Outro piloto e o Super Admin não veem nada dele.
select pg_temp.como('00000000-0000-4000-8000-0000006400f0');
do $$ begin
  assert (select count(*) from public.debrief_chamadas) = 0 and (select count(*) from public.debrief_mensagens) = 0, 'outro piloto lê';
  assert public.estado_chamada(current_setting('teste.chamada')::uuid) is null, 'outro piloto lê a conversa';
end $$;
reset role;
-- O próprio, com 2FA e só com o primeiro passo: nem a conversa nem se pode falar. Com os dois, tudo.
savepoint dois_passos;
insert into auth.mfa_factors (user_id, status) values ('00000000-0000-4000-8000-0000006400b0', 'verified');
insert into auth.sessions (id, user_id) values ('00000000-0000-4000-8000-0000006400b0', '00000000-0000-4000-8000-0000006400b0');
select pg_temp.como('00000000-0000-4000-8000-0000006400b0');
do $$ begin
  assert pg_temp.codigo($q$select public.estado_chamada(current_setting('teste.chamada')::uuid)$q$) = '42501'
     and pg_temp.codigo('select public.estado_chamada()') = '42501', 'só com o primeiro passo';
  assert (select count(*) from public.debrief_chamadas) = 0 and (select count(*) from public.debrief_mensagens) = 0, 'as tabelas também o pedem';
end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000006400b0', 'aal2');
do $$ begin
  assert public.estado_chamada(current_setting('teste.chamada')::uuid) ->> 'estado' = 'terminada'
     and (select count(*) from public.debrief_chamadas) = 1, 'com os dois passos';
end $$;
reset role;
rollback to savepoint dois_passos;
select pg_temp.como('00000000-0000-4000-8000-0000006400a0', 'aal2');
do $$ begin
  assert (select count(*) from public.debrief_chamadas) = 0 and public.estado_chamada(current_setting('teste.chamada')::uuid) is null, 'nem o Super Admin';
end $$;
reset role;
select pg_temp.como(null);
do $$ begin
  assert pg_temp.codigo('select id from public.debrief_chamadas') = '42501' and pg_temp.codigo('select * from public.chamada_config') = '42501', 'anónimo';
end $$;
reset role;
rollback to savepoint leitura;

-- ---------------------------------------------------------------------------------------
-- 12. Apagar a sessão ou a conta não devolve minutos.
savepoint apagar;
do $$
declare
  b constant uuid := '00000000-0000-4000-8000-0000006400b0';
  sb constant uuid := '00000000-0000-4000-8000-0000006401b0';
  ch uuid := pg_temp.abre(b, sb, 'conv_sintetica0100');
  outra uuid;
  r jsonb;
begin
  perform public.terminar_chamada(b, ch, 'piloto');
  perform public.liquidar_conversa('conv_sintetica0100', 500, 0.6, null);
  outra := pg_temp.abre(b, sb, 'conv_sintetica0101');
  -- Com uma a meio: a sessão desaparece, a chamada fica sem sessão e acaba na mesma.
  delete from public.sessions where sessions.id = sb;
  assert (select count(*) from public.debrief_chamadas where user_id = b and session_id is null) = 2 and not exists (select 1 from public.debrief_mensagens where user_id = b);
  assert (select segundos = 1100 and tentativas = 2 from public.uso_chamada where user_id = b), 'apagar a sessão devolveu minutos: ' || pg_temp.uso(b);
  perform pg_temp.diz(pg_temp.turno('conv_sintetica0101', 2, 'Ainda aí estás?'), jsonb_build_array(pg_temp.frase('Estou.')), 'despedida');
  assert public.liquidar_conversa('conv_sintetica0101', 100, 0.1, 'Est') ->> 'estado' = 'liquidada';
  assert (select segundos = 600 from public.uso_chamada where user_id = b) and (select segundos = 600 from public.uso_chamada_total);
  assert not exists (select 1 from public.debrief_mensagens where user_id = b), 'nada se escreve numa sessão apagada';

  -- A conta, com uma conversa aberta: sai tudo o que é dele; o total de todos fica.
  insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values (sb, b, 'f1-25', 2026, 'pista:5', 'f1', 'treino');
  update public.debrief_chamadas set criada_em = criada_em - interval '1 day' where user_id = b;
  ch := pg_temp.abre(b, sb, 'conv_sintetica0102');
  delete from auth.users where users.id = b;
  assert not exists (select 1 from public.debrief_chamadas where user_id = b) and not exists (select 1 from public.uso_chamada where user_id = b)
     and not exists (select 1 from public.chamada_turnos), 'ficou alguma coisa dele';
  assert (select segundos = 1200 from public.uso_chamada_total), 'apagar a conta devolveu minutos';
  assert pg_temp.turno('conv_sintetica0102', 2, 'Olá?') = '{"acao": "fim", "motivo": "desconhecida"}'
     and public.liquidar_conversa('conv_sintetica0102', 10, 0.1, null) = '{"ok": false, "motivo": "desconhecida"}';

  -- Só ficam os ids da ElevenLabs, sem piloto nem chamada, para lhe pedir que apague as transcrições.
  assert (select count(*) from public.chamada_conversas where chamada_id is null) = 3;
  assert (select string_agg(x ->> 'conversa', ',') from jsonb_array_elements(public.chamadas_por_acertar()) x) is null, 'a última ainda pode estar a decorrer';
  update public.chamada_conversas set criada_em = now() - interval '31 minutes', lida_em = null where chamada_id is null;
  r := public.chamadas_por_acertar();
  assert (select string_agg(x ->> 'conversa' || ' ' || (x ->> 'acao'), ',' order by x ->> 'conversa') from jsonb_array_elements(r) x)
    = 'conv_sintetica0100 apagar,conv_sintetica0101 apagar,conv_sintetica0102 apagar', r::text;
  perform public.conversa_apagada('conv_sintetica0102');
  assert not exists (select 1 from public.chamada_conversas where conversa_id = 'conv_sintetica0102'), 'apagada lá, apaga-se cá';
  -- Se a ElevenLabs não responder, desiste-se ao fim de 3 dias (lá, a transcrição já saiu).
  update public.chamada_conversas set criada_em = now() - interval '3 days 1 minute' where chamada_id is null;
  assert public.chamadas_por_acertar() = '[]';
  perform public.rever_chamadas();
  assert not exists (select 1 from public.chamada_conversas), 'ficou um id para sempre';
end $$;
rollback to savepoint apagar;

-- ---------------------------------------------------------------------------------------
-- 13. O debrief escrito: as falas por voz não gastam as 20 mensagens da sessão.
savepoint escrito;
insert into public.debrief_mensagens (session_id, user_id, papel, texto, origem)
select '00000000-0000-4000-8000-0000006401b0', '00000000-0000-4000-8000-0000006400b0', 'piloto', 'Fala ' || i, 'voz' from generate_series(1, 25) i;
insert into public.debrief_mensagens (session_id, user_id, papel, texto)
select '00000000-0000-4000-8000-0000006401b0', '00000000-0000-4000-8000-0000006400b0', 'piloto', 'Escrita ' || i from generate_series(1, 19) i;
select pg_temp.como('00000000-0000-4000-8000-0000006400b0');
do $$ begin
  assert public.pedir_debrief('00000000-0000-4000-8000-0000006401b0') = 'ok', 'as falas por voz contaram';
  assert pg_temp.codigo($q$select public.guardar_debrief('00000000-0000-4000-8000-0000006401b0', 'A vigésima.', 'Certo.', null)$q$) = 'ok';
  assert public.pedir_debrief('00000000-0000-4000-8000-0000006401b0') = 'cheio', 'as 20 escritas continuam a ser o limite';
  assert (select count(*) from public.debrief_mensagens where origem = 'texto' and especialista is null and chamada_id is null) = 21, 'o que se escreve nasce como texto';
end $$;
reset role;
rollback to savepoint escrito;

-- ---------------------------------------------------------------------------------------
-- 14. Exportação, custos por piloto e métricas.
savepoint contas;
do $$ begin
  perform public.terminar_chamada('00000000-0000-4000-8000-0000006400b0',
    pg_temp.abre('00000000-0000-4000-8000-0000006400b0', '00000000-0000-4000-8000-0000006401b0', 'conv_sintetica0110'), 'piloto');
  perform public.liquidar_conversa('conv_sintetica0110', 240, 0.32, null);
  -- De outro piloto, ainda por acertar: conta no mês (reserva), não nos custos por piloto.
  perform pg_temp.pede('00000000-0000-4000-8000-0000006400f0', '00000000-0000-4000-8000-0000006401f0');
end $$;
-- A exportação pede uma entrada recente (a sessão existe no Auth) e estas colunas do auth.users.
insert into auth.sessions (id, user_id) values ('00000000-0000-4000-8000-0000006400b0', '00000000-0000-4000-8000-0000006400b0') on conflict do nothing;
alter table auth.users add column if not exists created_at timestamptz default now();
alter table auth.users add column if not exists last_sign_in_at timestamptz;
select pg_temp.como('00000000-0000-4000-8000-0000006400b0');
do $$
declare
  r jsonb := public.exportar_meus_dados();
  k jsonb := public.exportar_meus_dados('conversas', 0);
begin
  assert jsonb_array_length(r -> 'debrief_chamadas') = 1 and r #>> '{debrief_chamadas,0,segundos}' = '240' and r #>> '{debrief_chamadas,0,aviso_versao}' = '2026-12-24', r -> 'debrief_chamadas';
  assert not (r -> 'debrief_chamadas' -> 0) ?| array['user_id', 'valores', 'notas', 'abertura'];
  assert r #>> '{uso_chamada,0,segundos}' = '240' and not (r #> '{uso_chamada,0}') ? 'user_id';
  assert k #>> '{debrief_mensagens,0,origem}' = 'voz' and k #>> '{debrief_mensagens,0,texto}' = 'Olá. Começamos pelos pneus?', k::text;
  -- Nada do que já se exportava se perde (o que a 058000 e as de antes acrescentaram).
  assert r ?& array['uso_voz', 'lugares_compras', 'pagamentos_referencia', 'recompensas', 'avisos', 'debrief_decisoes'] and k ?& array['sessao_concorrentes', 'radio_messages']
     and public.exportar_meus_dados('voltas', 0) ?& array['lap_extras', 'lap_consumo', 'laps'] and public.exportar_meus_dados('ficheiros', 0) ? 'telemetria';
end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000006400a0', 'aal2');
do $$
declare
  r record;
  m jsonb := public.admin_metricas() -> 'chamadas_mes';
begin
  select * into strict r from public.custos_por_piloto(current_date - 1, current_date + 1) where user_id = '00000000-0000-4000-8000-0000006400b0';
  assert r.segundos_chamada = 240 and r.eur_chamada = round((0.32 + 0.0113) / 1.0695, 4), r::text;
  assert (select segundos_chamada = 0 and eur_chamada = 0 from public.custos_por_piloto(current_date - 1, current_date + 1) where user_id = '00000000-0000-4000-8000-0000006400f0');
  assert m - 'eur' = '{"segundos": 840, "chamadas": 2, "teto_segundos": 60000, "teto_eur": 1000.00}' and (m ->> 'eur')::numeric = r.eur_chamada + 1.1, m::text;
end $$;
reset role;
rollback;

-- ---------------------------------------------------------------------------------------
-- 15. Ao mesmo tempo, com ligações a sério. Precisa de dados gravados: no fim apaga-se tudo.
create schema teste_dblink;
create extension dblink schema teste_dblink;
begin;
insert into auth.users (id) select ('00000000-0000-4000-8000-00000064a0' || lpad(i::text, 2, '0'))::uuid from generate_series(1, 8) i;
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
select id, 'Par', 'Alelo', '1990-01-01', 'paralelo_' || right(id::text, 2) from auth.users where id::text like '%-00000064a0__';
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico like 'paralelo\_%';
insert into public.subscriptions (user_id, fornecedor, estado, plano) select id, 'stripe', 'ativa', 'pro' from public.profiles where nome_publico like 'paralelo\_%';
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao)
select replace(id::text, '64a0', '64b0')::uuid, id, 'f1-25', 2026, 'pista:5', 'f1', 'treino' from public.profiles where nome_publico like 'paralelo\_%';
update public.chamada_config set ligada = true, so_admin = false, treino_excluido_em = '2026-01-01', max_segundos = 60, teto_minutos_mes = 1,
  agentes = '{"pt-PT": "agent_sintetico01"}',
  vozes = '{"pt-PT": {"engenheiro": "vozSintetica00", "voz1": "vozSintetica01", "voz2": "vozSintetica02", "voz3": "vozSintetica03"}}' where id;
commit;

create function pg_temp.pedido(i int) returns text language sql as $$
  select format('select public.pedir_chamada(%L, %L, ''pt-PT'', ''[{"ref": "a", "texto": "x"}]'', '''', ''[]'', ''Olá.'', ''1'')::text',
    '00000000-0000-4000-8000-00000064a0' || lpad(i::text, 2, '0'), '00000000-0000-4000-8000-00000064b0' || lpad(i::text, 2, '0')) $$;
create function pg_temp.agora(ligacao text, q text) returns jsonb language sql as $$
  select r::jsonb from teste_dblink.dblink(ligacao, q) x (r text) $$;
create function pg_temp.resposta(ligacao text) returns jsonb language plpgsql as $$
declare r jsonb;
begin
  select x.r::jsonb into r from teste_dblink.dblink_get_result(ligacao) x (r text);
  perform * from teste_dblink.dblink_get_result(ligacao) x (r text);  -- o fim do pedido
  return r;
end $$;
-- Aqui a sessão principal só lê: um trinco dela ficava preso até ao fim do bloco e parava as outras.
-- Manda `q` pela ligação `b` e só volta quando ela estiver parada num trinco da ligação `a`.
create function pg_temp.espera_por(b text, q text) returns void language plpgsql as $$
declare pid_b int := (pg_temp.agora(b, 'select pg_backend_pid()::text'))::int;
begin
  perform teste_dblink.dblink_send_query(b, q);
  for i in 1..500 loop
    if exists (select 1 from pg_locks where pid = pid_b and not granted) then return; end if;
    perform pg_sleep(0.01);
  end loop;
  raise exception 'a segunda ligação não esperou pela primeira';
end $$;

do $$
declare
  r jsonb;
  p jsonb;
begin
  for i in 1..8 loop
    perform teste_dblink.dblink_connect('l' || i, format('host=%s port=%s dbname=%s user=postgres',
      current_setting('unix_socket_directories'), current_setting('port'), current_database()));
    perform teste_dblink.dblink_exec('l' || i, 'set role service_role; set lock_timeout = ''20s''');
  end loop;

  -- a) Dois pilotos e lugar só para um: o segundo espera pelo primeiro e recebe a recusa.
  perform teste_dblink.dblink_exec('l1', 'begin');
  p := pg_temp.agora('l1', pg_temp.pedido(1));
  assert p ->> 'max_s' = '60', p::text;
  perform pg_temp.espera_por('l2', pg_temp.pedido(2));
  perform teste_dblink.dblink_exec('l1', 'commit');
  r := pg_temp.resposta('l2');
  assert r = '{"ok": false, "erro": "teto"}', 'o teto passou: ' || r::text;
  assert (select segundos from public.uso_chamada_total) = 60;

  -- b) O mesmo piloto em dois separadores: uma só chamada, e o segundo fica a saber qual é.
  assert pg_temp.agora('l3', format('select public.terminar_chamada(%L, %L, ''falhou'')::text', '00000000-0000-4000-8000-00000064a001', p ->> 'chamada')) = '{"estado": "sem_efeito"}';
  perform teste_dblink.dblink_exec('l1', 'begin');
  p := pg_temp.agora('l1', pg_temp.pedido(1));
  perform pg_temp.espera_por('l2', pg_temp.pedido(1));
  perform teste_dblink.dblink_exec('l1', 'commit');
  r := pg_temp.resposta('l2');
  assert r = jsonb_build_object('ok', false, 'erro', 'em_curso', 'chamada', p ->> 'chamada'), r::text;

  -- c) O mesmo pedido de resposta duas vezes ao mesmo tempo: só um fala.
  assert pg_temp.agora('l3', format('select public.ligar_conversa(%L, ''conv_paralela0001'')::text', p ->> 'chamada')) ->> 'ok' = 'true';
end $$;
do $$
declare
  c uuid := (select id from public.debrief_chamadas where estado = 'a_tocar');
  t constant text := format('select public.turno_chamada(''conv_paralela0001'', 0, %L, null, null)::text', repeat('a', 64));
  r jsonb;
begin
  perform teste_dblink.dblink_exec('l1', 'begin');
  assert pg_temp.agora('l1', t) ->> 'acao' = 'abertura';
  perform pg_temp.espera_por('l2', t);
  perform teste_dblink.dblink_exec('l1', 'commit');
  r := pg_temp.resposta('l2');
  assert r = '{"acao": "esperar"}', r::text;

  -- Quem não é o dono recebe a resposta sem chegar ao trinco de todos (aqui, preso pela primeira ligação).
  perform teste_dblink.dblink_exec('l1', 'begin');
  perform pg_temp.agora('l1', 'select to_json(pg_advisory_xact_lock(hashtextextended(''chamada'', 0))::text)::text');
  perform teste_dblink.dblink_exec('l4', 'set lock_timeout = ''500ms''');
  assert pg_temp.agora('l4', format('select public.terminar_chamada(%L, %L, ''piloto'')::text', '00000000-0000-4000-8000-00000064a002', c)) = '{"estado": "desconhecida"}';
  perform teste_dblink.dblink_exec('l4', 'set lock_timeout = ''20s''');
  perform teste_dblink.dblink_exec('l1', 'commit');

  -- d) O piloto termina no mesmo instante em que chegam o aviso final, outro aviso igual e a resposta que se estava a
  --    escrever: acerta-se uma vez, e o que ele ouviu fica no debrief uma só vez.
  perform teste_dblink.dblink_exec('l1', 'begin');
  assert pg_temp.agora('l1', format('select public.terminar_chamada(%L, %L, ''piloto'')::text', '00000000-0000-4000-8000-00000064a001', c)) ->> 'estado' = 'terminada';
  perform pg_temp.espera_por('l2', 'select public.liquidar_conversa(''conv_paralela0001'', 40, 0.05, null, null, ''Olá.'')::text');
  perform pg_temp.espera_por('l3', 'select public.liquidar_conversa(''conv_paralela0001'', 40, 0.05, null, null, ''Olá.'')::text');
  perform pg_temp.espera_por('l4', format('select public.guardar_turno(%s, ''abertura'', %L, ''[]'', ''{"entrada": 0, "escrita": 0, "leitura": 0, "saida": 0}'', null)::text',
    (select id from public.chamada_turnos where chamada_id = c), jsonb_build_array(pg_temp.frase('Olá.'))));
  perform teste_dblink.dblink_exec('l1', 'commit');
  assert (select array_agg(x order by x) from unnest(array[pg_temp.resposta('l2') ->> 'repetida', pg_temp.resposta('l3') ->> 'repetida']) x) = '{false,true}';
  assert pg_temp.resposta('l4') ->> 'motivo' = 'terminada';
  perform pg_temp.agora('l1', 'select public.chamadas_por_acertar()::text');  -- se o aviso chegou antes da resposta
  assert pg_temp.mensagens(c) = '[["engenheiro", null, "Olá."]]', pg_temp.mensagens(c)::text;
  assert (select estado from public.debrief_chamadas where id = c) = 'liquidada' and (select segundos from public.uso_chamada_total) = 40
     and (select segundos from public.uso_chamada where user_id = '00000000-0000-4000-8000-00000064a001') = 40;
end $$;
-- A resposta que chega no fim de tudo também acerta, mas nunca espera pelo trinco de todos (aqui, preso pela primeira
-- ligação): nesse caso, acerta o aviso repetido ou a ronda.
update public.chamada_config set teto_minutos_mes = 5 where id;
do $$
declare
  c uuid;
  preso boolean;
begin
  perform teste_dblink.dblink_exec('l4', 'set lock_timeout = ''500ms''');
  foreach preso in array array[false, true] loop
    c := pg_temp.agora('l1', pg_temp.pedido(2)) ->> 'chamada';
    perform pg_temp.agora('l1', format('select public.ligar_conversa(%L, ''conv_paralela%s'')::text', c, preso));
    perform pg_temp.agora('l1', format('select public.turno_chamada(''conv_paralela%s'', 0, %L, null, null)::text', preso, repeat('a', 64)));
    perform pg_temp.agora('l1', format('select public.terminar_chamada(%L, %L, ''piloto'')::text', '00000000-0000-4000-8000-00000064a002', c));
    assert pg_temp.agora('l1', format('select public.liquidar_conversa(''conv_paralela%s'', 40, 0.05, null, null, ''Olá.'')::text', preso)) ->> 'estado' = 'terminada';
    if preso then
      perform teste_dblink.dblink_exec('l1', 'begin');
      perform pg_temp.agora('l1', 'select to_json(pg_advisory_xact_lock(hashtextextended(''chamada'', 0))::text)::text');
    end if;
    assert pg_temp.agora('l4', format('select public.guardar_turno(%s, ''abertura'', %L, ''[]'', ''{"entrada": 0, "escrita": 0, "leitura": 0, "saida": 0}'', null)::text',
      (select id from public.chamada_turnos where chamada_id = c), jsonb_build_array(pg_temp.frase('Olá.')))) ->> 'motivo' = 'terminada';
    assert pg_temp.mensagens(c) = '[["engenheiro", null, "Olá."]]', pg_temp.mensagens(c)::text;
    if preso then
      assert (select estado from public.debrief_chamadas where id = c) = 'terminada';
      perform teste_dblink.dblink_exec('l1', 'commit');
      assert pg_temp.agora('l1', format('select public.liquidar_conversa(''conv_paralela%s'', 40, 0.05, null, null, ''Olá.'')::text', preso))
        = '{"ok": true, "repetida": true, "estado": "liquidada"}';
    end if;
    assert (select estado from public.debrief_chamadas where id = c) = 'liquidada' and (select segundos from public.uso_chamada_total) = case when preso then 120 else 80 end;
  end loop;
  perform teste_dblink.dblink_exec('l4', 'set lock_timeout = ''20s''');
end $$;
-- e) Oito pilotos de uma vez, sem ordem combinada, com lugar para três.
do $$
declare
  r jsonb;
  aceites int := 0;
begin
  for i in 1..8 loop perform teste_dblink.dblink_send_query('l' || i, pg_temp.pedido(i)); end loop;
  for i in 1..8 loop
    r := pg_temp.resposta('l' || i);
    aceites := aceites + (r ->> 'ok')::boolean::int;
    assert (r ->> 'ok')::boolean or r ->> 'erro' = 'teto', r::text;
  end loop;
  assert aceites = 3 and (select segundos from public.uso_chamada_total) = 300, format('%s aceites, %s s', aceites, (select segundos from public.uso_chamada_total));
end $$;
-- f) A conta desaparece enquanto o dono espera para terminar: já não há nada a terminar.
do $$
declare
  c public.debrief_chamadas := (select x from public.debrief_chamadas x where x.estado = 'a_tocar' limit 1);
begin
  perform teste_dblink.dblink_exec('l1', 'reset role; begin');
  perform pg_temp.agora('l1', 'select to_json(pg_advisory_xact_lock(hashtextextended(''chamada'', 0))::text)::text');
  perform pg_temp.espera_por('l2', format('select public.terminar_chamada(%L, %L, ''piloto'')::text', c.user_id, c.id));
  perform teste_dblink.dblink_exec('l1', format('delete from auth.users where id = %L', c.user_id));
  perform teste_dblink.dblink_exec('l1', 'commit');
  assert pg_temp.resposta('l2') = '{"estado": "desconhecida"}';
  for i in 1..8 loop perform teste_dblink.dblink_disconnect('l' || i); end loop;
end $$;

-- Arrumar: os testes seguintes encontram a base como estava.
delete from auth.users where id::text like '%-00000064a0__';
delete from public.chamada_conversas where chamada_id is null;
delete from public.uso_chamada_total where mes is not null;
delete from public.chamada_config where id;
insert into public.chamada_config (id) values (true);
drop extension dblink;
drop schema teste_dblink;
do $$ begin
  assert not exists (select 1 from public.debrief_chamadas) and not exists (select 1 from public.uso_chamada) and not exists (select 1 from public.chamada_conversas);
end $$;

select 'Conversa por voz no debrief: todos os testes passaram' as resultado;
