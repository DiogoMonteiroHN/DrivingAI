-- Testes da RLS (correm como no Supabase: papel authenticated + auth.uid()).
-- Cada bloco falha com uma exceção se a regra não se cumprir.
\set ON_ERROR_STOP on

-- Dados de teste (como o servidor, sem RLS).
insert into auth.users (id) values
  ('00000000-0000-0000-0000-00000000000a'),  -- Ana (equipa X)
  ('00000000-0000-0000-0000-00000000000b'),  -- Bruno (equipa X)
  ('00000000-0000-0000-0000-00000000000c'),  -- Carla (sem equipa)
  ('00000000-0000-0000-0000-00000000000d');  -- Duarte (saiu da equipa X)
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-00000000000a', 'Ana', 'Silva', '1995-01-01', 'ana_s'),
  ('00000000-0000-0000-0000-00000000000b', 'Bruno', 'Sousa', '1990-02-02', 'bruno'),
  ('00000000-0000-0000-0000-00000000000c', 'Carla', 'Reis', '1999-03-03', 'carla'),
  ('00000000-0000-0000-0000-00000000000d', 'Duarte', 'Lima', '1988-04-04', 'duarte');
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
  assert pg_temp.fails('select 1 from public.crash_reports'), 'relatórios de erro legíveis';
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

-- 5. Morada: obrigatória num país aberto; só o próprio a vê.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$ begin
  assert pg_temp.fails($q$insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
    values ('00000000-0000-0000-0000-00000000000c', 'High St', '1', 'SW1A 1AA', 'London', 'London', 'GB')$q$),
    'morada num país fechado aceite';
  insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
    values ('00000000-0000-0000-0000-00000000000c', 'Rua A', '1', '8500-000', 'Portimão', 'Faro', 'PT');
  assert pg_temp.fails($q$insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
    values ('00000000-0000-0000-0000-00000000000a', 'Rua B', '2', '1000-000', 'Lisboa', 'Lisboa', 'PT')$q$),
    'escreveu a morada de outro';
end $$;
rollback;
begin;
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
  values ('00000000-0000-0000-0000-00000000000c', 'Rua A', '1', '8500-000', 'Portimão', 'Faro', 'PT');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert (select count(*) from public.addresses) = 0, 'morada de outro visível';
end $$;
rollback;

-- 6. Perfil: criar só o próprio e sempre no plano grátis.
begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-00000000000e');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000e');
do $$ begin
  assert pg_temp.fails($q$insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico, plano)
    values ('00000000-0000-0000-0000-00000000000e', 'Eva', 'Neves', '2000-01-01', 'eva', 'pro')$q$),
    'criou perfil já com plano pago';
  insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
    values ('00000000-0000-0000-0000-00000000000e', 'Eva', 'Neves', '2000-01-01', 'eva');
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

select 'RLS: todos os testes passaram' as resultado;
