-- Testes da RLS (correm como no Supabase: papel authenticated + auth.uid()).
-- Cada bloco falha com uma exceção se a regra não se cumprir.
\set ON_ERROR_STOP on

-- Dados de teste (como o servidor, sem RLS).
insert into auth.users (id) values
  ('00000000-0000-0000-0000-00000000000a'),  -- Ana (equipa X)
  ('00000000-0000-0000-0000-00000000000b'),  -- Bruno (equipa X)
  ('00000000-0000-0000-0000-00000000000c'),  -- Carla (sem equipa)
  ('00000000-0000-0000-0000-00000000000d');  -- Duarte (saiu da equipa X)
begin;
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-00000000000a', 'Ana', 'Silva', '1995-01-01', 'ana_s'),
  ('00000000-0000-0000-0000-00000000000b', 'Bruno', 'Sousa', '1990-02-02', 'bruno'),
  ('00000000-0000-0000-0000-00000000000c', 'Carla', 'Reis', '1999-03-03', 'carla'),
  ('00000000-0000-0000-0000-00000000000d', 'Duarte', 'Lima', '1988-04-04', 'duarte');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua ' || nome, '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles;
commit;
insert into public.teams (id, nome, owner_id) values
  ('10000000-0000-0000-0000-000000000001', 'Equipa X', '00000000-0000-0000-0000-00000000000a');
insert into public.team_members (team_id, user_id, papel, left_at) values
  ('10000000-0000-0000-0000-000000000001', '00000000-0000-0000-0000-00000000000a', 'dono', null),
  ('10000000-0000-0000-0000-000000000001', '00000000-0000-0000-0000-00000000000b', 'membro', null),
  ('10000000-0000-0000-0000-000000000001', '00000000-0000-0000-0000-00000000000d', 'membro', now());
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('20000000-0000-0000-0000-00000000000b', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'Portimão', 'F1', 'treino'),
  ('20000000-0000-0000-0000-00000000000c', '00000000-0000-0000-0000-00000000000c', 'f1-25', 2026, 'Portimão', 'F1', 'treino'),
  ('20000000-0000-0000-0000-00000000000d', '00000000-0000-0000-0000-00000000000d', 'f1-25', 2026, 'Portimão', 'F1', 'treino');
insert into public.laps (session_id, user_id, numero, tempo_ms) values
  ('20000000-0000-0000-0000-00000000000b', '00000000-0000-0000-0000-00000000000b', 1, 92000),
  ('20000000-0000-0000-0000-00000000000c', '00000000-0000-0000-0000-00000000000c', 1, 93000);
insert into public.radio_messages (session_id, user_id, origem, texto) values
  ('20000000-0000-0000-0000-00000000000b', '00000000-0000-0000-0000-00000000000b', 'piloto', 'privado do Bruno');
insert into public.crash_reports (device_id, versao, relatorio) values
  (repeat('ab', 16), '0.1.0', '{}');

-- Ajuda: corre SQL como um piloto e diz se deu erro.
create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;

create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;

-- As funções novas nascem fechadas (migração): as de ajuda dos testes abrem-se aqui.
grant execute on function pg_temp.as_user(uuid), pg_temp.fails(text) to public;

-- 1. Anónimo: vê países, não vê perfis nem sessões.
begin;
select pg_temp.as_user(null);
do $$ begin
  assert (select count(*) from public.countries where estado = 'aberto') = 28, 'UE-27 + BR abertos';
  assert pg_temp.fails('select 1 from public.profiles'), 'anónimo lê perfis';
  assert pg_temp.fails('select 1 from public.sessions'), 'anónimo lê sessões';
  assert pg_temp.fails('insert into public.country_waitlist (email, country) values (''a@b.pt'', ''GB'')'),
    'anónimo escreve na lista de espera (só o servidor)';
end $$;
rollback;

-- 2. Ana: vê só o seu perfil; vê sessões e voltas do colega atual (Bruno), não da Carla
--    nem do Duarte (saiu); nunca o rádio do Bruno.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert (select count(*) from public.profiles) = 1, 'perfis de outros visíveis';
  assert (select count(*) from public.sessions) = 1, 'sessões: só a do Bruno (colega atual)';
  assert (select user_id from public.sessions) = '00000000-0000-0000-0000-00000000000b', 'sessão errada';
  assert (select count(*) from public.laps) = 1, 'voltas: só as do Bruno';
  assert (select count(*) from public.radio_messages) = 0, 'rádio do colega visível';
  assert (select count(*) from public.team_members) = 3, 'membros da equipa';
  assert not exists (select 1 from public.crash_reports), 'relatórios de erro legíveis';
end $$;
rollback;

-- 3. Duarte saiu da equipa: deixa de ver o Bruno, e o Bruno deixa de o ver.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000d');
do $$ begin
  assert (select count(*) from public.sessions) = 1, 'quem saiu continua a ver a equipa';
  assert (select count(*) from public.teams) = 0, 'quem saiu vê a equipa';
end $$;
rollback;
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000b');
do $$ begin
  assert not exists (select 1 from public.sessions where user_id = '00000000-0000-0000-0000-00000000000d'),
    'o Bruno vê sessões de quem saiu';
  assert (select count(*) from public.radio_messages) = 1, 'o próprio vê o seu rádio';
end $$;
rollback;

-- 4. Escrever: só em nome próprio; voltas só em sessões próprias; plano não se muda.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert pg_temp.fails($q$insert into public.sessions (user_id, jogo, ano_regras, pista, carro, tipo_sessao)
    values ('00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'Monza', 'F1', 'treino')$q$),
    'criou sessão em nome de outro';
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, tempo_ms)
    values ('20000000-0000-0000-0000-00000000000b', 9, 90000)$q$),
    'escreveu volta na sessão de outro';
  assert pg_temp.fails($q$update public.profiles set plano = 'pro'$q$), 'mudou o próprio plano';
  assert pg_temp.fails($q$insert into public.subscriptions (user_id, fornecedor, estado, plano)
    values ('00000000-0000-0000-0000-00000000000c', 'stripe', 'ativa', 'pro')$q$), 'criou subscrição';
  assert pg_temp.fails($q$insert into public.billing_details (user_id, tipo, numero, validado_por)
    values ('00000000-0000-0000-0000-00000000000c', 'NIF', '123456789', 'digito')$q$),
    'escreveu dados fiscais sem validação do servidor';
  -- Em nome próprio funciona.
  insert into public.sessions (jogo, ano_regras, pista, carro, tipo_sessao)
    values ('f1-25', 2026, 'Monza', 'F1', 'treino');
  insert into public.laps (session_id, numero, tempo_ms)
    values ('20000000-0000-0000-0000-00000000000c', 2, 91000);
  update public.profiles set nome = 'Carla M.';
  assert (select nome from public.profiles) = 'Carla M.', 'não mudou o próprio nome';
  -- Alterar as voltas do Bruno não acontece (0 linhas visíveis para mudar).
  update public.laps set tempo_ms = 1 where user_id = '00000000-0000-0000-0000-00000000000b';
end $$;
rollback;
do $$ begin
  assert (select tempo_ms from public.laps where user_id = '00000000-0000-0000-0000-00000000000b') = 92000,
    'volta do Bruno alterada por outra pessoa';
end $$;

-- 5. Morada: obrigatória num país aberto; só o próprio a vê e muda.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert pg_temp.fails($q$update public.addresses set pais = 'GB'$q$), 'morada mudada para país fechado';
  update public.addresses set localidade = 'Lagos';
  assert (select localidade from public.addresses) = 'Lagos', 'não mudou a própria morada';
  assert (select count(*) from public.addresses) = 1, 'vê moradas de outros';
  assert pg_temp.fails($q$insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
    values ('00000000-0000-0000-0000-00000000000a', 'Rua B', '2', '1000-000', 'Lisboa', 'Lisboa', 'PT')$q$),
    'escreveu a morada de outro';
  update public.addresses set localidade = 'X' where user_id = '00000000-0000-0000-0000-00000000000a';
end $$;
rollback;
do $$ begin
  assert (select localidade from public.addresses where user_id = '00000000-0000-0000-0000-00000000000a') = 'Portimão',
    'morada de outro alterada';
end $$;

-- 6. Perfil: criar só o próprio e sempre no plano grátis.
begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-00000000000e');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000e');
do $$ begin
  assert pg_temp.fails($q$insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico, plano)
    values ('00000000-0000-0000-0000-00000000000e', 'Eva', 'Neves', '2000-01-01', 'eva', 'pro')$q$),
    'criou perfil já com plano pago';
  assert pg_temp.fails($q$select public.registar(
    '{"nome":"Eva","apelido":"Neves","data_nascimento":"2000-01-01","nome_publico":"eva"}',
    '{"rua":"High St","numero":"1","codigo_postal":"SW1","localidade":"London","regiao":"London","pais":"GB"}')$q$),
    'registo com morada num país fechado';
  perform public.registar(
    '{"nome":"Eva","apelido":"Neves","data_nascimento":"2000-01-01","nome_publico":"eva"}',
    '{"rua":"Rua C","numero":"3","codigo_postal":"4000-000","localidade":"Porto","regiao":"Porto","pais":"pt"}');
  assert (select pais from public.addresses) = 'PT', 'registo sem morada';
  assert (select validada_em from public.addresses) is null, 'morada marcada como validada';
  assert pg_temp.fails($q$insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
    values ('00000000-0000-0000-0000-00000000000a', 'X', 'Y', '2000-01-01', 'xpto')$q$),
    'criou perfil de outro';
  -- Pedir uma língua: uma vez por língua e país.
  insert into public.language_requests (lingua, pais) values ('fr', 'FR');
  assert pg_temp.fails($q$insert into public.language_requests (lingua, pais) values ('fr', 'FR')$q$),
    'votou duas vezes';
end $$;
rollback;

-- 7. Todas as tabelas de public têm RLS ligada.
do $$ begin
  assert not exists (
    select 1 from pg_tables where schemaname = 'public' and not rowsecurity
  ), 'tabela sem RLS';
end $$;

-- Revisão independente (passo 2.1): testes que mostram falhas confirmadas.
-- Cada bloco descreve o comportamento DESEJADO; hoje falham (ver relatório da revisão).
-- Para acrescentar ao fim de supabase/tests/10_rls.sql (usa pg_temp.as_user / pg_temp.fails).

-- R1. Apagar a conta (RGPD) não pode ficar bloqueado por ser dono de uma equipa.
begin;
do $$ begin
  assert not pg_temp.fails($q$delete from auth.users where id = '00000000-0000-0000-0000-00000000000a'$q$),
    'R1: apagar a conta do dono de uma equipa falha (teams.owner_id sem on delete)';
end $$;
rollback;

-- R2. validada_em e fonte da morada só podem ser escritos pelo servidor.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert pg_temp.fails($q$insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais, validada_em, fonte)
    values ('00000000-0000-0000-0000-00000000000c', 'Rua A', '1', '8500-000', 'Portimão', 'Faro', 'PT', now(), 'viacep')$q$),
    'R2: o browser marca a própria morada como validada pelo servidor';
end $$;
rollback;

-- R3. A morada é obrigatória: um perfil sem morada não pode ficar gravado.
begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000f1');
select pg_temp.as_user('00000000-0000-0000-0000-0000000000f1');
do $$ begin
  assert pg_temp.fails($q$insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
    values ('00000000-0000-0000-0000-0000000000f1', 'Sem', 'Morada', '2000-01-01', 'sem_morada');
    set constraints all immediate$q$),
    'R3: perfil criado sem morada (nada na base de dados obriga a ter morada)';
end $$;
rollback;

-- R4. ficheiro_storage tem de apontar para laps/<o próprio user_id>/<a própria sessão>/.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, tempo_ms, ficheiro_storage)
    values ('20000000-0000-0000-0000-00000000000c', 7, 90000,
      'laps/00000000-0000-0000-0000-00000000000b/20000000-0000-0000-0000-00000000000b/1.zst')$q$),
    'R4: volta aponta para o ficheiro de telemetria de outro piloto';
end $$;
rollback;

-- R5. Tabelas e funções criadas em migrações futuras não podem nascer abertas a anon/authenticated.
begin;
create table public.r5_futura (id int);
do $$ begin
  assert not has_table_privilege('anon', 'public.r5_futura', 'select'),
    'R5: tabela nova em public fica com privilégios para anon (revoke all só afeta as que já existem)';
end $$;
rollback;
begin;
create function public.r5_fn() returns int language sql as 'select 1';
do $$ begin
  assert not has_function_privilege('anon', 'public.r5_fn()', 'execute'),
    'R5: função nova em public executável por anon';
end $$;
rollback;

-- R6. nome_publico único sem distinguir maiúsculas (evita "Bruno" a fazer-se passar por "bruno").
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert pg_temp.fails($q$update public.profiles set nome_publico = 'BRUNO'$q$),
    'R6: nome público igual a outro só com maiúsculas diferentes';
end $$;
rollback;

-- R7. O piloto não muda as datas de criação (progresso, classificações).
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert pg_temp.fails($q$update public.sessions set created_at = '2020-01-01' where id = '20000000-0000-0000-0000-00000000000c'$q$),
    'R7: o piloto muda created_at da sessão';
end $$;
rollback;

-- R8. Índice para a RLS do rádio (user_id = auth.uid()).
do $$ begin
  assert exists (select 1 from pg_indexes where schemaname = 'public' and tablename = 'radio_messages'
                 and indexdef like '%(user_id%'),
    'R8: radio_messages sem índice em user_id (predicado da RLS)';
end $$;

-- R9. Lista de espera: o mesmo e-mail com maiúsculas diferentes conta duas vezes.
begin;
do $$ begin
  insert into public.country_waitlist (email, country) values ('Ana@Exemplo.pt', 'GB');
  assert pg_temp.fails($q$insert into public.country_waitlist (email, country) values ('ana@exemplo.pt', 'GB')$q$),
    'R9: e-mail duplicado na lista de espera (sem normalizar)';
end $$;
rollback;

-- Controlos que passam hoje (sem falha): anónimo não chama as funções; quem saiu não vê.
begin;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select public.teammate_ids()$q$), 'anónimo chama teammate_ids';
end $$;
rollback;
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert cardinality(public.teammate_ids()) = 0, 'teammate_ids revela colegas de terceiros';
  assert public.teammates_since() = '{}'::jsonb, 'teammates_since revela colegas de terceiros';
  assert not public.is_team_member('10000000-0000-0000-0000-000000000001'), 'is_team_member revela equipas de terceiros';
  -- mover volta própria para a sessão de outro
  assert pg_temp.fails($q$update public.laps set session_id = '20000000-0000-0000-0000-00000000000b' where user_id = '00000000-0000-0000-0000-00000000000c'$q$)
    or not exists (select 1 from public.laps where session_id = '20000000-0000-0000-0000-00000000000b' and user_id = '00000000-0000-0000-0000-00000000000c'),
    'volta movida para a sessão de outro';
  update public.addresses set rua = 'x' where user_id = '00000000-0000-0000-0000-00000000000a';
end $$;
rollback;

-- Equipa: os colegas veem o que se fez enquanto equipa, não o histórico de antes.
begin;
insert into public.sessions (user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at)
  values ('00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'Monza', 'F1', 'treino', '2020-01-01');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert (select count(*) from public.sessions) = 1, 'a colega vê sessões de antes de entrar na equipa';
end $$;
rollback;


-- Revisão independente 2 (passo 2.1, commit bfd43e6): falhas confirmadas.
-- Cada bloco descreve o comportamento DESEJADO; hoje falham.

-- R10. Morada validada pelo servidor e depois mudada pelo piloto deixa de estar validada.
update public.addresses set validada_em = now(), fonte = 'photon'
  where user_id = '00000000-0000-0000-0000-00000000000c';
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  update public.addresses set rua = 'Rua Inventada';
  assert (select validada_em is null and fonte = 'manual' from public.addresses),
    'R10: morada mudada pelo piloto continua marcada como validada (validada_em/fonte antigos)';
  -- O país já não se muda com a sessão do piloto (20261220025100): só por e-mail.
  begin
    update public.addresses set pais = 'ES';
    raise exception 'R10: o piloto mudou o país da morada';
  exception when insufficient_privilege then null;  -- 42501: sem permissão (não outra falha)
  end;
end $$;
rollback;
update public.addresses set validada_em = null, fonte = 'manual'
  where user_id = '00000000-0000-0000-0000-00000000000c';

-- R11. Quem sai e volta à equipa não mostra o que fez enquanto esteve fora
--      (joined_at tem de recomeçar quando left_at volta a null).
begin;
update public.team_members set left_at = null
  where user_id = '00000000-0000-0000-0000-00000000000d';
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert not exists (select 1 from public.sessions where user_id = '00000000-0000-0000-0000-00000000000d'),
    'R11: ao voltar à equipa, os colegas veem as sessões feitas enquanto esteve fora';
end $$;
rollback;

-- R12. nome_publico só ASCII (sem homóglifos: "brunо" com o cirílico, "ｂｒｕｎｏ").
-- ⚠️ Só falha numa base UTF8 como a do Supabase: o script cria a base em SQL_ASCII/C;
--    usar `initdb -E UTF8 --locale=C.UTF-8` em scripts/test-supabase.sh.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert pg_temp.fails($q$update public.profiles set nome_publico = 'brun' || chr(1086)$q$),
    'R12: nome público com letra cirílica (faz-se passar por "bruno")';
  assert pg_temp.fails($q$update public.profiles set nome_publico = chr(65346) || chr(65362) || chr(65365) || chr(65358) || chr(65359)$q$),
    'R12: nome público com letras de largura total';
end $$;
rollback;

-- R13. Datas de envio/criação não vêm do browser (rádio, pedidos de língua).
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000b');
do $$ begin
  assert pg_temp.fails($q$insert into public.radio_messages (session_id, origem, texto, enviado_em)
    values ('20000000-0000-0000-0000-00000000000b', 'piloto', 'x', '2000-01-01')$q$),
    'R13: o piloto escolhe enviado_em do rádio';
  assert pg_temp.fails($q$insert into public.language_requests (lingua, pais, created_at)
    values ('fr', 'FR', '2000-01-01')$q$),
    'R13: o piloto escolhe created_at do pedido de língua';
end $$;
rollback;

-- ---------------- Secção A: supabase/tests/10_rls.sql ----------------

-- R14. O servidor valida a morada com o papel postgres (ligação direta à base, função
--      security definer, SQL do painel, pg_cron): a validação não pode ser apagada.
--      Hoje: reset_address_validation só reconhece current_user = 'service_role'. (FALHA)
begin;
update public.addresses set rua = 'Rua Confirmada', validada_em = now(), fonte = 'photon'
  where user_id = '00000000-0000-0000-0000-00000000000c';
do $$ begin
  assert (select validada_em is not null and fonte = 'photon' from public.addresses
          where user_id = '00000000-0000-0000-0000-00000000000c'),
    'R14: a validação feita pelo servidor (papel postgres) foi apagada pelo próprio trigger';
end $$;
rollback;

-- R15. Quem volta à equipa recomeça a contar no momento real em que volta, não no início
--      da transação (now()): uma sessão feita enquanto estava fora não pode ficar visível.
--      (FALHA; nit — só com transações longas do servidor)
begin;
select pg_sleep(0.05);
-- Sessão do Duarte criada (noutra ligação, já confirmada) enquanto ainda está fora.
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at) values
  ('40000000-0000-0000-0000-00000000000d', '00000000-0000-0000-0000-00000000000d', 'f1-25', 2026,
   'Monza', 'F1', 'treino', clock_timestamp());
select pg_sleep(0.05);
update public.team_members set left_at = null where user_id = '00000000-0000-0000-0000-00000000000d';
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert not exists (select 1 from public.sessions where id = '40000000-0000-0000-0000-00000000000d'),
    'R15: joined_at = now() (início da transação) mostra sessões feitas antes de voltar à equipa';
end $$;
rollback;

-- R16 (regressão, passa hoje). Várias equipas em comum: conta a mais antiga das que
--      estão ativas para os dois; ao sair dessa, volta a contar a outra.
begin;
insert into public.teams (id, nome, owner_id) values
  ('10000000-0000-0000-0000-000000000002', 'Equipa Y', '00000000-0000-0000-0000-00000000000a');
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('10000000-0000-0000-0000-000000000002', '00000000-0000-0000-0000-00000000000a', 'dono', '2019-01-01'),
  ('10000000-0000-0000-0000-000000000002', '00000000-0000-0000-0000-00000000000b', 'membro', '2019-06-01');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at) values
  ('40000000-0000-0000-0000-0000000000b1', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'Monza', 'F1', 'treino', '2019-03-01'),
  ('40000000-0000-0000-0000-0000000000b2', '00000000-0000-0000-0000-00000000000b', 'f1-25', 2026, 'Monza', 'F1', 'treino', '2019-07-01');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert ((select public.teammates_since()) ->> '00000000-0000-0000-0000-00000000000b')::timestamptz
         = '2019-06-01', 'R16: teammates_since não é o mais cedo das equipas em comum';
  assert not exists (select 1 from public.sessions where id = '40000000-0000-0000-0000-0000000000b1'),
    'R16: sessão de antes de o Bruno entrar na equipa Y visível';
  assert exists (select 1 from public.sessions where id = '40000000-0000-0000-0000-0000000000b2'),
    'R16: sessão feita enquanto equipa Y invisível';
end $$;
reset role;
update public.team_members set left_at = now()
  where team_id = '10000000-0000-0000-0000-000000000002' and user_id = '00000000-0000-0000-0000-00000000000b';
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert not exists (select 1 from public.sessions where id = '40000000-0000-0000-0000-0000000000b2'),
    'R16: depois de sair da equipa Y, a equipa X (mais recente) ainda mostra o histórico da Y';
end $$;
rollback;


select 'RLS: todos os testes passaram' as resultado;
