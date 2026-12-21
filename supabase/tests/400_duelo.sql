-- Duelo curva a curva (3.12): só com quem partilha, só a quem partilha, só voltas em equipa.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.fails(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000004a1'), ('00000000-0000-0000-0000-0000000004a2'),
  ('00000000-0000-0000-0000-0000000004a3'), ('00000000-0000-0000-0000-0000000004a4');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000004a1', 'Rui', 'A', '1990-01-01', 'rui_a'),
  ('00000000-0000-0000-0000-0000000004a2', 'Joana', 'B', '1990-01-01', 'joana_b'),
  ('00000000-0000-0000-0000-0000000004a3', 'Calado', 'C', '1990-01-01', 'calado_c'),
  ('00000000-0000-0000-0000-0000000004a4', 'Fora', 'D', '1990-01-01', 'fora_d');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua ' || nome, '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico like '%\_%' and id::text like '%04a_';
insert into public.teams (id, nome, owner_id) values
  ('00000000-0000-0000-0000-0000000004e1', 'Equipa D', '00000000-0000-0000-0000-0000000004a1');
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-0000-0000-0000000004e1', '00000000-0000-0000-0000-0000000004a1', 'dono', now() - interval '1 hour'),
  ('00000000-0000-0000-0000-0000000004e1', '00000000-0000-0000-0000-0000000004a2', 'membro', now() - interval '1 hour'),
  ('00000000-0000-0000-0000-0000000004e1', '00000000-0000-0000-0000-0000000004a3', 'membro', now() - interval '1 hour');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at) values
  -- Rui: uma sessão antiga (antes da equipa; as dele contam na mesma) e uma de agora à chuva.
  ('00000000-0000-0000-0000-0000000041c1', '00000000-0000-0000-0000-0000000004a1', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '2 days'),
  ('00000000-0000-0000-0000-0000000041c2', '00000000-0000-0000-0000-0000000004a1', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"chuva-forte"}', now()),
  -- Joana: agora (conta) e antes de entrar (não conta).
  ('00000000-0000-0000-0000-0000000042c1', '00000000-0000-0000-0000-0000000004a2', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}', now()),
  ('00000000-0000-0000-0000-0000000042c2', '00000000-0000-0000-0000-0000000004a2', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '2 hours'),
  -- Sem condição conhecida (os dois): nunca emparelham.
  ('00000000-0000-0000-0000-0000000041c3', '00000000-0000-0000-0000-0000000004a1', 'f1-25', 2026, 'pista:7', 'f1', 'treino', '{}', now()),
  ('00000000-0000-0000-0000-0000000042c3', '00000000-0000-0000-0000-0000000004a2', 'f1-25', 2026, 'pista:7', 'f1', 'treino', '{}', now()),
  -- Calado: não partilha.
  ('00000000-0000-0000-0000-0000000043c1', '00000000-0000-0000-0000-0000000004a3', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}', now());
insert into public.laps (id, session_id, user_id, numero, tempo_ms, valida, ficheiro_storage) values
  ('00000000-0000-0000-0000-00000000411a', '00000000-0000-0000-0000-0000000041c1', '00000000-0000-0000-0000-0000000004a1', 1, 90000, true,
   'laps/00000000-0000-0000-0000-0000000004a1/00000000-0000-0000-0000-0000000041c1/1.zst'),
  ('00000000-0000-0000-0000-00000000411b', '00000000-0000-0000-0000-0000000041c1', '00000000-0000-0000-0000-0000000004a1', 2, 89000, false,
   'laps/00000000-0000-0000-0000-0000000004a1/00000000-0000-0000-0000-0000000041c1/2.zst'),
  -- Mais rápida, mas sem ficheiro: não serve para o duelo.
  ('00000000-0000-0000-0000-00000000411c', '00000000-0000-0000-0000-0000000041c1', '00000000-0000-0000-0000-0000000004a1', 3, 88000, true, null),
  ('00000000-0000-0000-0000-00000000412a', '00000000-0000-0000-0000-0000000041c2', '00000000-0000-0000-0000-0000000004a1', 1, 99000, true,
   'laps/00000000-0000-0000-0000-0000000004a1/00000000-0000-0000-0000-0000000041c2/1.zst'),
  ('00000000-0000-0000-0000-00000000421a', '00000000-0000-0000-0000-0000000042c1', '00000000-0000-0000-0000-0000000004a2', 1, 89500, true,
   'laps/00000000-0000-0000-0000-0000000004a2/00000000-0000-0000-0000-0000000042c1/1.zst'),
  ('00000000-0000-0000-0000-00000000422a', '00000000-0000-0000-0000-0000000042c2', '00000000-0000-0000-0000-0000000004a2', 1, 80000, true,
   'laps/00000000-0000-0000-0000-0000000004a2/00000000-0000-0000-0000-0000000042c2/1.zst'),
  ('00000000-0000-0000-0000-00000000413a', '00000000-0000-0000-0000-0000000041c3', '00000000-0000-0000-0000-0000000004a1', 1, 95000, true,
   'laps/00000000-0000-0000-0000-0000000004a1/00000000-0000-0000-0000-0000000041c3/1.zst'),
  ('00000000-0000-0000-0000-00000000423a', '00000000-0000-0000-0000-0000000042c3', '00000000-0000-0000-0000-0000000004a2', 1, 94000, true,
   'laps/00000000-0000-0000-0000-0000000004a2/00000000-0000-0000-0000-0000000042c3/1.zst'),
  ('00000000-0000-0000-0000-00000000431a', '00000000-0000-0000-0000-0000000043c1', '00000000-0000-0000-0000-0000000004a3', 1, 70000, true,
   'laps/00000000-0000-0000-0000-0000000004a3/00000000-0000-0000-0000-0000000043c1/1.zst');
commit;

-- Sem acesso direto à tabela.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a1');
do $$ begin
  assert pg_temp.fails('select 1 from public.duelo_partilha'), 'a tabela lê-se diretamente';
  assert pg_temp.fails($q$insert into public.duelo_partilha values ('00000000-0000-0000-0000-0000000004e1', '00000000-0000-0000-0000-0000000004a2')$q$),
    'escreve-se diretamente (e por outro)';
end $$;
rollback;

-- Ainda ninguém partilha: nada.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a1');
do $$ begin
  assert not public.duelo_partilho('00000000-0000-0000-0000-0000000004e1');
  assert (select count(*) from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = 0;
end $$;
commit;

-- Só o Rui partilha: continua sem ninguém com quem comparar.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a1');
do $$ begin
  assert public.duelo_mudar_partilha('00000000-0000-0000-0000-0000000004e1', true);
  assert public.duelo_partilho('00000000-0000-0000-0000-0000000004e1');
  -- Ligar duas vezes não dá erro.
  assert public.duelo_mudar_partilha('00000000-0000-0000-0000-0000000004e1', true);
  assert (select count(*) from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = 0;
end $$;
commit;

-- A Joana partilha; o Calado não.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a2');
select public.duelo_mudar_partilha('00000000-0000-0000-0000-0000000004e1', true);
commit;

begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a1');
do $$ begin
  -- Uma só opção: seco (a chuva do Rui não tem par), com a Joana, a volta dela de agora.
  assert (select count(*) from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = 1;
  assert (select colega from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = 'joana_b';
  assert (select condicao from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = 'seco';
  -- A melhor do Rui com ficheiro e válida (a de 88 000 não tem ficheiro; a de 89 000 é inválida).
  assert (select minha_volta from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = '00000000-0000-0000-0000-00000000411a';
  assert (select meu_ms from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = 90000;
  -- A da Joana feita antes da equipa (80 000) não conta.
  assert (select volta_colega from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = '00000000-0000-0000-0000-00000000421a';
  assert not exists (select 1 from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1') where colega = 'calado_c'),
    'mostra quem não partilha';
end $$;
commit;

-- Quem não é da equipa: não liga a partilha nem vê nada.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a4');
do $$ begin
  assert pg_temp.fails($q$select public.duelo_mudar_partilha('00000000-0000-0000-0000-0000000004e1', true)$q$);
  assert (select count(*) from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = 0;
  assert not public.duelo_partilho('00000000-0000-0000-0000-0000000004e1');
end $$;
rollback;

-- Anónimo: sem acesso às funções.
begin;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')$q$);
  assert pg_temp.fails($q$select public.duelo_mudar_partilha('00000000-0000-0000-0000-0000000004e1', true)$q$);
end $$;
rollback;

-- A Joana desliga: o Rui deixa de a ver.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a2');
do $$ begin
  assert not public.duelo_mudar_partilha('00000000-0000-0000-0000-0000000004e1', false);
end $$;
commit;
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a1');
do $$ begin
  assert (select count(*) from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = 0;
end $$;
commit;

-- Quem sai da equipa deixa de partilhar e de ver (mesmo com a linha ainda lá).
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a2');
select public.duelo_mudar_partilha('00000000-0000-0000-0000-0000000004e1', true);
commit;
update public.team_members set left_at = now() where user_id = '00000000-0000-0000-0000-0000000004a2';
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a1');
do $$ begin
  assert (select count(*) from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = 0;
end $$;
commit;
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a2');
do $$ begin
  assert not public.duelo_partilho('00000000-0000-0000-0000-0000000004e1');
  assert (select count(*) from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = 0;
end $$;
commit;

-- Volta à equipa: o "sim" antigo não vale; tem de partilhar outra vez.
update public.team_members set left_at = null where user_id = '00000000-0000-0000-0000-0000000004a2';
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a2');
do $$ begin
  assert not public.duelo_partilho('00000000-0000-0000-0000-0000000004e1'), 'o sim antigo voltou sozinho';
end $$;
commit;
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at) values
  ('00000000-0000-0000-0000-0000000042c4', '00000000-0000-0000-0000-0000000004a2', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}', clock_timestamp() + interval '1 minute');
insert into public.laps (id, session_id, user_id, numero, tempo_ms, valida, ficheiro_storage) values
  ('00000000-0000-0000-0000-00000000424a', '00000000-0000-0000-0000-0000000042c4', '00000000-0000-0000-0000-0000000004a2', 1, 91000, true,
   'laps/00000000-0000-0000-0000-0000000004a2/00000000-0000-0000-0000-0000000042c4/1.zst');
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a1');
do $$ begin
  assert (select count(*) from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = 0, 'vê quem voltou sem partilhar';
end $$;
commit;
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a2');
select public.duelo_mudar_partilha('00000000-0000-0000-0000-0000000004e1', true);
commit;
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a1');
do $$ begin
  assert (select volta_colega from public.duelo_opcoes('00000000-0000-0000-0000-0000000004e1')) = '00000000-0000-0000-0000-00000000424a';
end $$;
commit;

-- A app (em pista): a volta do colega mais rápido, só o ficheiro e o tempo.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a1');
do $$ begin
  assert (select ficheiro from public.duelo_volta_app('f1-25', 'pista:5', 'f1', 'seco'))
    = 'laps/00000000-0000-0000-0000-0000000004a2/00000000-0000-0000-0000-0000000042c4/1.zst';
  assert (select tempo_ms from public.duelo_volta_app('f1-25', 'pista:5', 'f1', 'seco')) = 91000;
  assert (select count(*) from public.duelo_volta_app('f1-25', 'pista:5', 'f1', 'chuva-forte')) = 0;
  assert (select count(*) from public.duelo_volta_app('f1-25', 'pista:7', 'f1', 'seco')) = 0;
end $$;
commit;
-- Se o colega deixa de partilhar (ou eu deixo), a app deixa de receber a volta.
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a2');
select public.duelo_mudar_partilha('00000000-0000-0000-0000-0000000004e1', false);
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a1');
do $$ begin
  assert (select count(*) from public.duelo_volta_app('f1-25', 'pista:5', 'f1', 'seco')) = 0, 'colega sem partilha';
end $$;
rollback;
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a1');
select public.duelo_mudar_partilha('00000000-0000-0000-0000-0000000004e1', false);
do $$ begin
  assert (select count(*) from public.duelo_volta_app('f1-25', 'pista:5', 'f1', 'seco')) = 0, 'eu sem partilha';
end $$;
rollback;
begin;
select pg_temp.as_user('00000000-0000-0000-0000-0000000004a4');
do $$ begin
  assert (select count(*) from public.duelo_volta_app('f1-25', 'pista:5', 'f1', 'seco')) = 0, 'fora da equipa vê';
end $$;
rollback;
begin;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select * from public.duelo_volta_app('f1-25', 'pista:5', 'f1', 'seco')$q$);
end $$;
rollback;

select 'ok 400_duelo';
