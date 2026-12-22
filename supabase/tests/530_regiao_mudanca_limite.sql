-- Corrigir a região da morada (4.8, 20261220046000): com a sessão do piloto, a região (código
-- da lista) só muda uma vez a cada 30 dias (a 1.ª depois do registo é livre); a forma de
-- escrever muda à vontade; o servidor/suporte não fica limitado; quem mudou a região depois
-- de começar a 1.ª ronda de um regional não entra nele; quem já entrou continua com a região
-- de quando entrou.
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
  return sqlstate || ':' || split_part(sqlerrm, ':', 1);
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.sqlstate(text) to public;

begin;
-- A: Braga. B: Lisboa (vai mudar para Braga). C: Braga, já no regional. D: França (sem lista).
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000530a1'), ('00000000-0000-0000-0000-0000000530a2'),
  ('00000000-0000-0000-0000-0000000530a3'), ('00000000-0000-0000-0000-0000000530a4');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000530a1', 'A', 'A', '1990-01-01', 'rm_a'),
  ('00000000-0000-0000-0000-0000000530a2', 'B', 'B', '1990-01-01', 'rm_b'),
  ('00000000-0000-0000-0000-0000000530a3', 'C', 'C', '1990-01-01', 'rm_c'),
  ('00000000-0000-0000-0000-0000000530a4', 'D', 'D', '1990-01-01', 'rm_d');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais) values
  ('00000000-0000-0000-0000-0000000530a1', 'Rua', '1', '4700-001', 'Braga', 'Braga', 'PT'),
  ('00000000-0000-0000-0000-0000000530a2', 'Rua', '1', '1000-001', 'Lisboa', 'Lisboa', 'PT'),
  ('00000000-0000-0000-0000-0000000530a3', 'Rua', '1', '4700-001', 'Braga', 'Braga', 'PT'),
  ('00000000-0000-0000-0000-0000000530a4', 'Rue', '1', '75001', 'Paris', 'Paris', 'FR');
do $$ begin
  assert (select count(*) from public.addresses where user_id::text like '%530a%' and regiao_mudada_em is not null) = 0,
    'o registo não conta como mudança';
end $$;

-- Regional de Braga com a 1.ª ronda começada há 2 dias.
insert into public.campeonatos (nome, jogo, carro, paises, regiao, criado_por)
values ('Taça de Braga 530', 'f1-25', 'f1', '{PT}', '03', '00000000-0000-0000-0000-0000000530a1');
create temp table ids as select (select id from public.campeonatos where nome = 'Taça de Braga 530') as br;
grant select on ids to public;
insert into public.campeonato_rondas (campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms) values
  ((select br from ids), 1, 'pista:10', 'seco', now() - interval '2 days', now() + interval '1 day', 60000),
  ((select br from ids), 2, 'pista:11', 'seco', now() + interval '2 days', now() + interval '4 days', 60000);

-- C entra antes de mudar.
select pg_temp.as_user('00000000-0000-0000-0000-0000000530a3');
do $$ begin
  assert public.entrar_campeonato((select br from ids)) = 'ok', 'C entra';
end $$;
reset role;

-- A: escrever de outra forma não é mudar de região (sem data, sem limite).
select pg_temp.as_user('00000000-0000-0000-0000-0000000530a1');
do $$ begin
  update public.addresses set regiao = 'Distrito de Braga';
  update public.addresses set regiao = 'BRAGA';
  assert (select regiao_mudada_em from public.addresses) is null, 'mesma região: não conta';
  -- O piloto não escreve a data à mão.
  assert pg_temp.sqlstate($q$update public.addresses set regiao_mudada_em = now() - interval '1 year'$q$) like '42501%', 'coluna fechada';
  assert pg_temp.sqlstate($q$insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais, regiao_mudada_em) values ('00000000-0000-0000-0000-0000000530a1', 'R', '1', '1', 'L', 'Braga', 'PT', now())$q$) like '42501%', 'nem ao inserir';
  -- 1.ª mudança: livre.
  update public.addresses set regiao = 'Porto';
  assert (select regiao_mudada_em from public.addresses) is not null, '1.ª mudança registada';
  -- 2.ª mudança antes dos 30 dias: recusada (também voltar atrás).
  assert pg_temp.sqlstate($q$update public.addresses set regiao = 'Braga'$q$) = '23514:regiao_recente', '2.ª recusada';
  assert pg_temp.sqlstate($q$update public.addresses set regiao = 'Grande Porto'$q$) = '23514:regiao_recente', 'para fora da lista também conta';
  assert (select regiao from public.addresses) = 'Porto', 'ficou Porto';
  -- O resto da morada muda à vontade, e a forma de escrever também.
  update public.addresses set rua = 'Rua Nova', regiao = 'distrito do porto';
  assert (select rua from public.addresses) = 'Rua Nova', 'rua mudou';
end $$;
reset role;
-- Passados 30 dias (simulado pelo servidor), volta a poder mudar.
update public.addresses set regiao_mudada_em = now() - interval '31 days'
where user_id = '00000000-0000-0000-0000-0000000530a1';
select pg_temp.as_user('00000000-0000-0000-0000-0000000530a1');
do $$ begin
  update public.addresses set regiao = 'Braga';
  assert (select regiao_mudada_em from public.addresses) > now() - interval '1 minute', 'nova data';
  -- Voltou para Braga depois de começar a 1.ª ronda: não entra neste regional.
  assert public.entrar_campeonato((select br from ids)) = 'regiao_recente', 'mudou a meio: não entra';
end $$;
reset role;

-- B: Lisboa → Braga com a sessão dele, depois de começar a 1.ª ronda: não entra.
select pg_temp.as_user('00000000-0000-0000-0000-0000000530a2');
do $$ begin
  update public.addresses set regiao = 'Braga';
  assert public.entrar_campeonato((select br from ids)) = 'regiao_recente', 'B não entra';
  assert (select count(*) from public.campeonato_participantes where user_id = '00000000-0000-0000-0000-0000000530a2') = 0, 'B fora';
end $$;
reset role;
-- Se a mudança foi antes da 1.ª ronda, entra.
update public.addresses set regiao_mudada_em = now() - interval '3 days'
where user_id = '00000000-0000-0000-0000-0000000530a2';
select pg_temp.as_user('00000000-0000-0000-0000-0000000530a2');
do $$ begin
  assert public.entrar_campeonato((select br from ids)) = 'ok', 'mudou antes de começar: entra';
end $$;
reset role;

-- C (já no regional) muda para Porto: continua com a região de quando entrou (guardada) e
-- fica fora das rondas abertas; não volta a entrar com outra região.
select pg_temp.as_user('00000000-0000-0000-0000-0000000530a3');
do $$ begin
  update public.addresses set regiao = 'Porto';
  assert (select regiao from public.campeonato_participantes where user_id = '00000000-0000-0000-0000-0000000530a3') = '03', 'região de entrada guardada';
  assert (select fora from public.classificacao_campeonato((select br from ids)) where eu) = 'morada', 'fora das rondas abertas';
  assert public.sair_campeonato((select br from ids)), 'sai';
  assert public.entrar_campeonato((select br from ids)) = 'regiao', 'não volta com Porto';
  assert pg_temp.sqlstate($q$update public.addresses set regiao = 'Braga'$q$) = '23514:regiao_recente', 'nem volta a Braga já';
end $$;
reset role;

-- O servidor/suporte (sem papel de piloto) corrige sem limite e sem mexer na data.
do $$
declare
  antes timestamptz := (select regiao_mudada_em from public.addresses where user_id = '00000000-0000-0000-0000-0000000530a3');
begin
  update public.addresses set regiao = 'Braga' where user_id = '00000000-0000-0000-0000-0000000530a3';
  assert (select regiao from public.addresses where user_id = '00000000-0000-0000-0000-0000000530a3') = 'Braga', 'suporte corrige';
  assert (select regiao_mudada_em from public.addresses where user_id = '00000000-0000-0000-0000-0000000530a3') = antes, 'data igual';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000530a3');
do $$ begin
  -- Voltou à região de entrada pelo suporte: volta a entrar (reentrada com a mesma região).
  assert public.entrar_campeonato((select br from ids)) = 'ok', 'C volta com Braga';
end $$;
reset role;

-- D (França, sem lista): o texto da região muda à vontade (o código é sempre null).
select pg_temp.as_user('00000000-0000-0000-0000-0000000530a4');
do $$ begin
  update public.addresses set regiao = 'Île-de-France';
  update public.addresses set regiao = 'Paris';
  assert (select regiao_mudada_em from public.addresses) is null, 'sem lista: não conta';
end $$;
reset role;

-- O trigger não se chama de fora.
select pg_temp.as_user('00000000-0000-0000-0000-0000000530a4');
do $$ begin
  assert pg_temp.sqlstate($q$select public.limitar_mudanca_regiao()$q$) like '42501%' or
         pg_temp.sqlstate($q$select public.limitar_mudanca_regiao()$q$) like '0A000%', 'interna';
end $$;
reset role;

rollback;
