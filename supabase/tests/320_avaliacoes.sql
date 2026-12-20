-- Avaliação (4.10): pede-se a todos depois de 30 dias; negativa conta; números calculados
-- pela base de dados; mostrar no site é à parte e desligado por defeito; só o próprio lê.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal1') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.sqlstate(text) to public;

begin;
-- A: primeira sessão há 40 dias (melhorou em Spa); B: há 10 dias; C: sem sessões; S: admin.
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000320a1'), ('00000000-0000-0000-0000-0000000320a2'),
  ('00000000-0000-0000-0000-0000000320a3'), ('00000000-0000-0000-0000-0000000320a9');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000320a1', 'A', 'A', '1990-01-01', 'av_a'),
  ('00000000-0000-0000-0000-0000000320a2', 'B', 'B', '1990-01-01', 'av_b'),
  ('00000000-0000-0000-0000-0000000320a3', 'C', 'C', '1990-01-01', 'av_c'),
  ('00000000-0000-0000-0000-0000000320a9', 'S', 'S', '1990-01-01', 'av_s');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000320a9');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at) values
  ('00000000-0000-0000-0000-0000000320e1', '00000000-0000-0000-0000-0000000320a1', 'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '40 days'),
  ('00000000-0000-0000-0000-0000000320e2', '00000000-0000-0000-0000-0000000320a1', 'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '2 days'),
  ('00000000-0000-0000-0000-0000000320e3', '00000000-0000-0000-0000-0000000320a1', 'f1-25', 2026, 'pista:11', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '1 day'),
  ('00000000-0000-0000-0000-0000000320e4', '00000000-0000-0000-0000-0000000320a2', 'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '10 days');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-0000000320e1', '00000000-0000-0000-0000-0000000320a1', 1, 110000, true),
  ('00000000-0000-0000-0000-0000000320e1', '00000000-0000-0000-0000-0000000320a1', 2, 108000, true),
  ('00000000-0000-0000-0000-0000000320e2', '00000000-0000-0000-0000-0000000320a1', 1, 106800, true),
  ('00000000-0000-0000-0000-0000000320e2', '00000000-0000-0000-0000-0000000320a1', 2, 100000, false),
  ('00000000-0000-0000-0000-0000000320e3', '00000000-0000-0000-0000-0000000320a1', 1, 80000, true),
  ('00000000-0000-0000-0000-0000000320e4', '00000000-0000-0000-0000-0000000320a2', 1, 90000, true);

select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate($q$select public.minha_avaliacao()$q$) = '42501', 'anon';
  assert pg_temp.sqlstate($q$select public.guardar_avaliacao(5, 'x', true)$q$) = '42501', 'anon guardar';
  assert pg_temp.sqlstate($q$select * from public.avaliacoes$q$) = '42501', 'anon tabela';
end $$;
reset role;

-- B: menos de 30 dias: não se pede e não se guarda.
select pg_temp.as_user('00000000-0000-0000-0000-0000000320a2');
do $$ begin
  assert (public.minha_avaliacao() ->> 'pedir')::boolean = false, 'B ainda não';
  assert public.guardar_avaliacao(5, 'ótimo', true) = false, 'B não guarda';
end $$;
reset role;
-- C: sem sessões.
select pg_temp.as_user('00000000-0000-0000-0000-0000000320a3');
do $$ begin
  assert (public.minha_avaliacao() ->> 'pedir')::boolean = false, 'C sem sessões';
end $$;
reset role;

-- A: pede-se; a melhoria é a de Spa (mais voltas): 108 000 na 1.ª semana → 106 800.
select pg_temp.as_user('00000000-0000-0000-0000-0000000320a1');
do $$
declare
  m jsonb := public.minha_avaliacao();
begin
  assert (m ->> 'pedir')::boolean, 'A pede-se';
  assert m -> 'melhoria' ->> 'pista' = 'pista:10', 'pista com mais voltas';
  assert (m -> 'melhoria' ->> 'antes_ms')::int = 108000 and (m -> 'melhoria' ->> 'agora_ms')::int = 106800, 'números reais (a inválida não conta)';
  -- Adiar: deixa de pedir; não escreve direto.
  assert public.adiar_avaliacao(), 'adiar';
  assert (public.minha_avaliacao() ->> 'pedir')::boolean = false, 'adiada';
  assert pg_temp.sqlstate($q$insert into public.avaliacoes (user_id, estrelas) values ('00000000-0000-0000-0000-0000000320a1', 5)$q$) = '42501', 'sem escrita direta';
  assert pg_temp.sqlstate($q$select public.guardar_avaliacao(6, null, false)$q$) = '23514', 'estrelas inválidas';
  assert pg_temp.sqlstate(format($q$select public.guardar_avaliacao(3, %L, false)$q$, repeat('a', 501))) = '23514', 'frase longa';
  assert pg_temp.sqlstate($q$select * from public.avaliacoes_admin()$q$) = '42501', 'piloto não vê as outras';
  -- Negativa conta; mostrar desligado por defeito.
  assert public.guardar_avaliacao(1, '  Não me ajudou.  ', null), 'guarda negativa';
  assert (select frase from public.avaliacoes) = 'Não me ajudou.', 'frase limpa';
  assert (select not mostrar_no_site and consentimento_em is null from public.avaliacoes), 'sem consentimento';
  assert (select (melhoria ->> 'agora_ms')::int from public.avaliacoes) = 106800, 'melhoria guardada';
  assert (public.minha_avaliacao() ->> 'pedir')::boolean = false, 'respondida';
  -- Dar e tirar o consentimento.
  assert public.guardar_avaliacao(4, '', true), 'muda';
  assert (select mostrar_no_site and consentimento_em is not null and frase is null from public.avaliacoes), 'consentimento dado';
  assert public.guardar_avaliacao(4, null, false), 'tira';
  assert (select consentimento_em is null from public.avaliacoes), 'consentimento tirado';
end $$;
reset role;

-- B não vê a avaliação de A.
select pg_temp.as_user('00000000-0000-0000-0000-0000000320a2');
do $$ begin
  assert (select count(*) from public.avaliacoes) = 0, 'B não vê';
end $$;
reset role;

-- Super Admin (2FA): vê todas e a média.
select pg_temp.as_user('00000000-0000-0000-0000-0000000320a9', 'aal1');
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.avaliacoes_media()$q$) = '42501', 'sem 2FA';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000320a9', 'aal2');
do $$ begin
  assert (select count(*) from public.avaliacoes_admin()) = 1, 'uma';
  assert (select total = 1 and media = 4 and por_estrelas[4] = 1 from public.avaliacoes_media()), 'média';
end $$;
reset role;
rollback;
