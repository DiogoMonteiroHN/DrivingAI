-- Exportar os meus dados (RGPD art. 15/20): só o próprio, nada de outros pilotos, todas as
-- tabelas com ligação ao piloto contadas.
\set ON_ERROR_STOP on

-- Sessão do piloto com o `amr` do JWT (entrou há `seg` segundos, por `metodo`) e o `aal`.
create function pg_temp.como(u uuid, seg int default 60, metodo text default 'otp', aal text default 'aal1') returns void language plpgsql as $$
begin
  -- A sessão existe no Auth (neste teste, com o id do próprio piloto).
  insert into auth.sessions (id, user_id) select x.id, x.id from auth.users x where x.id = u on conflict do nothing;
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal, 'session_id', u,
    'amr', json_build_array(json_build_object('method', metodo, 'timestamp', extract(epoch from now())::bigint - seg)))::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlerrm;
end $$;
grant execute on function pg_temp.como(uuid, int, text, text), pg_temp.erro(text) to public;
-- O stub do auth.users só tem id e e-mail; o Supabase tem também estas.
alter table auth.users add column if not exists created_at timestamptz default now();
alter table auth.users add column if not exists last_sign_in_at timestamptz;

begin;
-- Ana e Bruno na mesma equipa (a RLS deixa a Ana ler as voltas do Bruno: a exportação não).
insert into auth.users (id, email) values
  ('00000000-0000-0000-0000-0000000043a0', 'ana.export@exemplo.pt'),
  ('00000000-0000-0000-0000-0000000043b0', 'bruno.export@exemplo.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000043a0', 'Ana', 'Exporta', '1990-01-01', 'ana_exporta'),
  ('00000000-0000-0000-0000-0000000043b0', 'Bruno', 'Outro', '1990-01-01', 'bruno_outro');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua ' || nome, '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles
where id in ('00000000-0000-0000-0000-0000000043a0', '00000000-0000-0000-0000-0000000043b0');
insert into public.teams (id, nome, owner_id) values
  ('00000000-0000-0000-0000-0000000043fa', 'Equipa Exporta', '00000000-0000-0000-0000-0000000043a0');
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-0000-0000-0000000043fa', '00000000-0000-0000-0000-0000000043a0', 'dono', now() - interval '2 days'),
  ('00000000-0000-0000-0000-0000000043fa', '00000000-0000-0000-0000-0000000043b0', 'membro', now() - interval '2 days');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000043a1', '00000000-0000-0000-0000-0000000043a0', 'f1-25', 2026, 'pista:5', 'f1', 'treino'),
  ('00000000-0000-0000-0000-0000000043b1', '00000000-0000-0000-0000-0000000043b0', 'f1-25', 2026, 'pista:5', 'f1', 'treino');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-0000000043a1', '00000000-0000-0000-0000-0000000043a0', 1, 90000, true),
  ('00000000-0000-0000-0000-0000000043a1', '00000000-0000-0000-0000-0000000043a0', 2, 90500, true),
  ('00000000-0000-0000-0000-0000000043b1', '00000000-0000-0000-0000-0000000043b0', 1, 91000, true);
update public.laps set valida = false, anulada_m = 2310.5
where session_id = '00000000-0000-0000-0000-0000000043a1' and numero = 2;
insert into public.radio_messages (session_id, user_id, origem, texto) values
  ('00000000-0000-0000-0000-0000000043a1', '00000000-0000-0000-0000-0000000043a0', 'piloto', 'rádio da Ana'),
  ('00000000-0000-0000-0000-0000000043b1', '00000000-0000-0000-0000-0000000043b0', 'piloto', 'rádio do Bruno');
-- Setup público da Ana avaliado e copiado pelo Bruno: a Ana vê os totais, não quem.
insert into public.public_setups (id, user_id, jogo, carro, pista, condicao, tipo, valores, avaliacao_media, copias) values
  ('00000000-0000-0000-0000-0000000043c1', '00000000-0000-0000-0000-0000000043a0', 'f1-25', 'f1', 'pista:5', 'seco', 'corrida', '{"asa_frente": 30}', 4.0, 1);
insert into public.setup_ratings (setup_id, user_id, nota) values
  ('00000000-0000-0000-0000-0000000043c1', '00000000-0000-0000-0000-0000000043b0', 4);
insert into public.convites (user_id, codigo) values ('00000000-0000-0000-0000-0000000043a0', 'a0a0a0a0a0');
insert into public.convidados (convidado, convidou) values
  ('00000000-0000-0000-0000-0000000043b0', '00000000-0000-0000-0000-0000000043a0');
insert into public.app_links (device_hash, user_code, ip_hash, pais, versao_app, user_id, expira_em)
values (repeat('d', 64), 'ABCDEFGH', repeat('e', 64), 'PT', '1.0.0', '00000000-0000-0000-0000-0000000043a0', now() + interval '10 minutes');
update public.laps set ficheiro_storage = 'laps/00000000-0000-0000-0000-0000000043a0/00000000-0000-0000-0000-0000000043a1/1.zst'
where session_id = '00000000-0000-0000-0000-0000000043a1' and numero = 1;
insert into public.clips (id, user_id, momento, tamanho_bytes, duracao_ms, gravado_em, estado) values
  ('00000000-0000-0000-0000-0000000043d1', '00000000-0000-0000-0000-0000000043a0', 'volta-recorde', 1000, 1000, now(), 'enviado'),
  ('00000000-0000-0000-0000-0000000043d2', '00000000-0000-0000-0000-0000000043a0', 'volta-recorde', 1000, 1000, now(), 'reservado');
-- Anomalia em nome da Ana com o cliente do Stripe de outra conta (o detalhe não sai).
insert into public.pagamentos_anomalias (evento_id, user_id, motivo, detalhe) values
  ('evt_Export1', '00000000-0000-0000-0000-0000000043a0', 'cliente_de_outra_conta', '{"subscricao": "sub_DoBruno1", "cliente": "cus_DoBruno1"}');
-- Conversas por voz no debrief: uma de cada um (dados sintéticos).
insert into public.debrief_chamadas (user_id, session_id, lingua, estado, mes, prazo, segundos_reservados, eur_reservados, valores, notas, abertura, aviso_versao, aviso_em) values
  ('00000000-0000-0000-0000-0000000043a0', '00000000-0000-0000-0000-0000000043a1', 'pt-PT', 'terminada', '2026-12-01', now(), 600, 1.1, '[{"ref": "interno"}]', 'notas internas', 'abertura interna', '2026-12-24', now()),
  ('00000000-0000-0000-0000-0000000043b0', '00000000-0000-0000-0000-0000000043b1', 'pt-PT', 'terminada', '2026-12-01', now(), 540, 1.0, null, null, null, '2026-12-24', now());
insert into public.uso_chamada (user_id, mes, segundos, eur, tentativas) values
  ('00000000-0000-0000-0000-0000000043a0', '2026-12-01', 600, 1.1, 1), ('00000000-0000-0000-0000-0000000043b0', '2026-12-01', 540, 1.0, 1);
insert into public.debrief_mensagens (session_id, user_id, papel, texto, origem, especialista) values
  ('00000000-0000-0000-0000-0000000043a1', '00000000-0000-0000-0000-0000000043a0', 'engenheiro', 'falado com a Ana', 'voz', 'pneus');
insert into public.country_waitlist (email, country) values ('ANA.EXPORT@exemplo.pt', 'US'), ('outra.export@exemplo.pt', 'US');

-- 1. Permissões: o anónimo não exporta; a função interna do JWT não é para o anónimo.
do $$ begin
  assert not has_function_privilege('anon', 'public.exportar_meus_dados(text, int)', 'execute');
  assert has_function_privilege('authenticated', 'public.exportar_meus_dados(text, int)', 'execute');
  assert not has_table_privilege('authenticated', 'public.exportacoes', 'select');
end $$;

-- 2. A Ana exporta (as 4 partes): as dela, nada do Bruno (nem o id, nem o nome, nem o
--    rádio, nem a volta, nem o cliente do Stripe dele).
select pg_temp.como('00000000-0000-0000-0000-0000000043a0');
do $$
declare
  r jsonb := public.exportar_meus_dados();
  v jsonb := public.exportar_meus_dados('voltas', 0);
  c jsonb := public.exportar_meus_dados('conversas', 0);
  f jsonb := public.exportar_meus_dados('ficheiros', 0);
  t text := r::text || v::text || c::text || f::text;
begin
  assert r ->> 'formato' = 'lapsmate-exportacao-1' and r ->> 'parte' = 'conta';
  assert r -> 'conta' ->> 'email' = 'ana.export@exemplo.pt' and r -> 'conta' ? 'criada_em' and r -> 'conta' -> 'dois_passos' = 'false';
  assert r -> 'profiles' ->> 'nome_publico' = 'ana_exporta';
  assert r -> 'addresses' ->> 'rua' = 'Rua Ana';
  assert not (r ? 'laps') and not (r ? 'radio_messages'), 'voltas e conversas vão nas suas partes';
  assert jsonb_array_length(r -> 'sessions') = 1;
  assert exists (select 1 from jsonb_array_elements(v -> 'laps') l where (l ->> 'anulada_m')::numeric = 2310.5),
    'onde a volta foi anulada vai na exportação';
  assert jsonb_array_length(v -> 'laps') = 2 and jsonb_array_length(v -> 'sessions') = 1, 'só as voltas dela: ' || (v -> 'laps')::text;
  assert jsonb_array_length(c -> 'radio_messages') = 1;
  assert f -> 'laps' = '["laps/00000000-0000-0000-0000-0000000043a0/00000000-0000-0000-0000-0000000043a1/1.zst"]'::jsonb, f::text;
  assert f -> 'clips' = '["00000000-0000-0000-0000-0000000043d1"]'::jsonb, 'só os clips enviados: ' || f::text;
  assert jsonb_array_length(r -> 'team_members') = 1, 'só a pertença dela';
  assert jsonb_array_length(r -> 'public_setups') = 1 and (r -> 'public_setups' -> 0 ->> 'avaliacao_media')::numeric = 4.0;
  assert jsonb_array_length(r -> 'setup_ratings') = 0, 'as avaliações que ela deu (nenhuma), não as que recebeu';
  assert (r -> 'convidados' ->> 'convidei')::int = 1 and r -> 'convidados' -> 'fui_convidado_em' = 'null'::jsonb;
  assert r -> 'app_links' -> 0 ->> 'pais' = 'PT' and not (r -> 'app_links' -> 0 ? 'user_code')
         and position('ABCDEFGH' in t) = 0 and position(repeat('d', 64) in t) = 0 and position(repeat('e', 64) in t) = 0, 'sem códigos de segurança';
  assert r -> 'pagamentos_anomalias' -> 0 ->> 'motivo' = 'cliente_de_outra_conta' and position('DoBruno' in t) = 0, 'sem ids do Stripe de outra conta';
  assert jsonb_array_length(r -> 'country_waitlist') = 1, 'lista de espera pelo e-mail dela (sem maiúsculas)';
  assert jsonb_array_length(r -> 'debrief_chamadas') = 1 and r #>> '{debrief_chamadas,0,segundos_reservados}' = '600'
         and r #>> '{debrief_chamadas,0,aviso_versao}' = '2026-12-24' and position('intern' in t) = 0
         and not (r #> '{debrief_chamadas,0}') ?| array['user_id', 'valores', 'notas', 'abertura'], 'conversas por voz: ' || (r -> 'debrief_chamadas')::text;
  assert jsonb_array_length(r -> 'uso_chamada') = 1 and r #>> '{uso_chamada,0,segundos}' = '600' and not (r #> '{uso_chamada,0}') ? 'user_id', (r -> 'uso_chamada')::text;
  assert c #>> '{debrief_mensagens,0,texto}' = 'falado com a Ana' and c #>> '{debrief_mensagens,0,especialista}' = 'pneus', 'as falas saem com as conversas';
  -- O que as migrações anteriores acrescentaram continua lá.
  assert v ? 'lap_extras' and v ? 'lap_consumo' and c ? 'sessao_concorrentes' and f ? 'telemetria' and r ? 'lugares_compras' and r ? 'uso_voz';
  assert position('00000000-0000-0000-0000-0000000043b0' in t) = 0, 'o id do Bruno aparece';
  assert position('bruno' in lower(t)) = 0, 'o Bruno aparece';
  assert position('rádio do Bruno' in t) = 0;
  assert public.exportar_resumo() = '{"voltas": 1, "conversas": 1, "ficheiros": 1}'::jsonb, public.exportar_resumo()::text;
  assert pg_temp.erro($q$select public.exportar_meus_dados('tudo', 0)$q$) = 'pedido';
end $$;
reset role;

-- 3. Todas as tabelas ligadas ao piloto estão na exportação ou na lista de fora (decidida).
select pg_temp.como('00000000-0000-0000-0000-0000000043a0');
do $$
declare
  r jsonb := public.exportar_meus_dados() || public.exportar_meus_dados('voltas', 0) || public.exportar_meus_dados('conversas', 0);
  falta text;
begin
  select string_agg(t, ', ' order by t) into falta
  from (
    select distinct c.conrelid::regclass::text as t from pg_constraint c
    where c.contype = 'f' and c.confrelid in ('public.profiles'::regclass, 'auth.users'::regclass)
      and c.connamespace = 'public'::regnamespace
  ) x
  where not (r ? x.t)
    -- lugares_pedidos (4.4): trinco de 2 minutos de um pedido de lugares ao Stripe, sem dados.
    -- beta_convites (4.7): o convite usado já sai em beta_registo (ação 'convite', data e
    -- acesso); a linha só tem o e-mail da própria conta e o id de quem convidou.
    -- sessoes_2fa, desafios_2fa: ids internos do segundo passo (segurança), sem dados do piloto.
    -- chamada_config: configuração da conversa por voz (só o id do Super Admin que a mudou).
    and x.t not in ('debrief_config', 'chamada_config', 'empresa', 'voz_config', 'voz_modelo', 'linguas', 'lugares_pedidos', 'beta_convites',
                    'sessoes_2fa', 'desafios_2fa');
  assert falta is null, 'tabelas ligadas ao piloto fora da exportação (decidir): ' || falta;
end $$;
reset role;

-- 4. Recusas: sessão antiga; só o 2FA recente (sessão roubada + 2FA novo); 2FA por fazer;
--    mais de 60 ficheiros por hora; anónimo.
select pg_temp.como('00000000-0000-0000-0000-0000000043b0', 3600);
do $$ begin assert pg_temp.erro('select public.exportar_meus_dados()') = 'reentrar'; end $$;
reset role;
select pg_temp.como('00000000-0000-0000-0000-0000000043b0', 10, 'totp');
do $$ begin assert pg_temp.erro('select public.exportar_meus_dados()') = 'reentrar', 'o totp não é uma entrada'; end $$;
reset role;
insert into auth.mfa_factors (user_id, status) values ('00000000-0000-0000-0000-0000000043b0', 'verified');
select pg_temp.como('00000000-0000-0000-0000-0000000043b0', 10, 'otp', 'aal1');
do $$ begin assert pg_temp.erro('select public.exportar_meus_dados()') = 'dois_passos'; end $$;
reset role;
select pg_temp.como('00000000-0000-0000-0000-0000000043b0', 10, 'otp', 'aal2');
do $$ begin assert pg_temp.erro('select public.exportar_meus_dados()') is null, 'com o 2FA feito exporta'; end $$;
reset role;
-- A Ana já pediu 7 ficheiros; até 60 por hora passam, o 61.º não.
select pg_temp.como('00000000-0000-0000-0000-0000000043a0');
do $$ begin
  for i in 8..60 loop
    assert pg_temp.erro($q$select public.exportar_meus_dados('ficheiros', 0)$q$) is null, 'ficheiro ' || i;
  end loop;
  assert pg_temp.erro($q$select public.exportar_meus_dados('ficheiros', 0)$q$) = 'muitas';
end $$;
reset role;
select pg_temp.como(null);
do $$ begin assert pg_temp.erro('select public.exportar_meus_dados()') is not null, 'anónimo'; end $$;
reset role;
rollback;

select 'Exportar os meus dados: todos os testes passaram';

-- 5. O meu perfil: campeonatos regionais em curso em que o piloto está (para o aviso).
begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000043e0');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000043e0', 'Rita', 'R', '1990-01-01', 'rita_regiao');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais) values
  ('00000000-0000-0000-0000-0000000043e0', 'Rua', '1', '4700-000', 'Braga', 'Distrito de Braga', 'PT');
insert into public.campeonatos (id, nome, jogo, carro, paises, regiao, criado_por) overriding system value values
  (430001, 'Taça de Braga', 'f1-25', 'f1', '{PT}', '03', '00000000-0000-0000-0000-0000000043e0'),
  (430002, 'Taça acabada', 'f1-25', 'f1', '{PT}', '03', '00000000-0000-0000-0000-0000000043e0');
insert into public.campeonato_rondas (campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms) values
  (430001, 1, 'pista:5', 'seco', now() - interval '1 day', now() + interval '3 days', 60000),
  (430002, 1, 'pista:5', 'seco', now() - interval '10 days', now() - interval '3 days', 60000);
insert into public.campeonato_participantes (campeonato_id, user_id, pais, regiao) values
  (430001, '00000000-0000-0000-0000-0000000043e0', 'PT', '03'),
  (430002, '00000000-0000-0000-0000-0000000043e0', 'PT', '03');
select pg_temp.como('00000000-0000-0000-0000-0000000043e0');
do $$ begin
  assert (select array_agg(campeonato || '/' || regiao) from public.meus_regionais_ativos()) = '{Taça de Braga/Braga}',
    (select array_agg(campeonato || '/' || regiao) from public.meus_regionais_ativos())::text;
end $$;
reset role;
do $$ begin assert not has_function_privilege('anon', 'public.meus_regionais_ativos()', 'execute'); end $$;
rollback;

select 'Regionais em curso (perfil): todos os testes passaram';
