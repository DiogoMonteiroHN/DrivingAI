-- Passo 5.2: `acc` é aceite como jogo; continua a recusar-se o que não está na lista.
\set ON_ERROR_STOP on

create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000a7');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000a7', 'Ana', 'C', '1990-01-01', 'ana_c');

do $$ begin
  insert into public.sessions (user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
    ('00000000-0000-0000-0000-0000000000a7', 'acc', 2026, 'pista:monza', 'carro:porsche_991ii_gt3_r', 'treino');
  assert (select count(*) from public.sessions where jogo = 'acc') = 1, 'sessão do ACC';
  assert pg_temp.fails($q$insert into public.sessions (user_id, jogo, ano_regras, pista, carro, tipo_sessao)
    values ('00000000-0000-0000-0000-0000000000a7', 'acc2', 2026, 'p', 'c', 'treino')$q$), 'jogo desconhecido';
  -- Uma só restrição de jogo por tabela (a antiga saiu).
  assert (select count(*) from pg_constraint
          where conrelid = 'public.sessions'::regclass and pg_get_constraintdef(oid) like '%jogo%') = 1;
  assert (select count(*) from pg_constraint
          where conrelid = 'public.public_setups'::regclass and pg_get_constraintdef(oid) like '%jogo%') = 1;
  assert (select count(*) from pg_constraint
          where conrelid = 'public.desafios_semanais'::regclass and pg_get_constraintdef(oid) like '%jogo%') = 1;
  assert (select pg_get_constraintdef(oid) from pg_constraint
          where conname = 'sessions_jogo_check') like '%''acc''%';
  assert (select pg_get_constraintdef(oid) from pg_constraint
          where conname = 'public_setups_jogo_check') like '%''acc''%';
  assert (select pg_get_constraintdef(oid) from pg_constraint
          where conname = 'desafios_semanais_jogo_check') like '%''acc''%';
  assert (select count(*) from pg_constraint
          where conrelid = 'public.campeonatos'::regclass and pg_get_constraintdef(oid) like '%jogo%') = 1;
  assert (select pg_get_constraintdef(oid) from pg_constraint
          where conname = 'campeonatos_jogo_check') like '%''acc''%';
  -- As novas estão validadas (não ficaram `not valid`).
  assert (select bool_and(convalidated) from pg_constraint
          where conname in ('sessions_jogo_check', 'public_setups_jogo_check',
                            'desafios_semanais_jogo_check', 'campeonatos_jogo_check'));
end $$;
rollback;
