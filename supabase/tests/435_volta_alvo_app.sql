-- Volta-alvo para a app (3.6 parte 2): os mesmos números do teste do site
-- (web/src/lib/estilo.test.ts, "alvos por pista, carro e condição"), só do próprio.
\set ON_ERROR_STOP on

create function pg_temp.codigo(q text) returns text language plpgsql as $$
begin
  execute q;
  return 'ok';
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.codigo(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000435a1'), ('00000000-0000-0000-0000-0000000435a2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000435a1', 'Vera', 'V', '1990-01-01', 'vera_alvo'),
  ('00000000-0000-0000-0000-0000000435a2', 'Tó', 'T', '1990-01-01', 'to_alvo');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico in ('vera_alvo', 'to_alvo');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
  ('00000000-0000-0000-0000-0000000435e1', '00000000-0000-0000-0000-0000000435a1', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio": "seco"}'),
  ('00000000-0000-0000-0000-0000000435e2', '00000000-0000-0000-0000-0000000435a1', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio": "Seco"}'),
  ('00000000-0000-0000-0000-0000000435e3', '00000000-0000-0000-0000-0000000435a1', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{}'),
  ('00000000-0000-0000-0000-0000000435e4', '00000000-0000-0000-0000-0000000435a2', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio": "seco"}');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, microsetores_ms) values
  ('00000000-0000-0000-0000-0000000435e1', '00000000-0000-0000-0000-0000000435a1', 1, 90000, true, '{45000,45000}'),
  ('00000000-0000-0000-0000-0000000435e1', '00000000-0000-0000-0000-0000000435a1', 2, 89000, true, '{44000,45000}'),
  ('00000000-0000-0000-0000-0000000435e2', '00000000-0000-0000-0000-0000000435a1', 1, 89500, true, '{45000,44500}'),
  ('00000000-0000-0000-0000-0000000435e2', '00000000-0000-0000-0000-0000000435a1', 2, 80000, false, null),
  ('00000000-0000-0000-0000-0000000435e3', '00000000-0000-0000-0000-0000000435a1', 1, 70000, true, null),
  ('00000000-0000-0000-0000-0000000435e4', '00000000-0000-0000-0000-0000000435a2', 1, 60000, true, '{30000,30000}');
commit;

begin;
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000435a1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000435a1"}', true);
end $$;
set local role authenticated;
do $$ declare r record; begin
  -- Sem licença: kart (0,4): 89000 − 0,4 × 500 = 88800.
  select * into strict r from public.minha_volta_alvo('f1-25', 'pista:5', 'f1', 'seco');
  assert (r.melhor_ms, r.ideal_ms, r.alvo_ms) = (89000, 88500, 88800), format('kart: %s', r);
  assert (select count(*) from public.minha_volta_alvo('f1-25', 'pista:5', 'f1', 'chuva-fraca')) = 0, 'outra condição';
  assert (select count(*) from public.minha_volta_alvo('f1-25', 'pista:6', 'f1', 'seco')) = 0, 'outra pista';
end $$;
reset role;
-- Elite: o alvo é a própria ideal (como no site).
insert into public.licenses (user_id, nivel) values ('00000000-0000-0000-0000-0000000435a1', 'elite');
set local role authenticated;
do $$ declare r record; begin
  select * into strict r from public.minha_volta_alvo('f1-25', 'pista:5', 'f1', 'SECO');
  assert (r.melhor_ms, r.ideal_ms, r.alvo_ms) = (89000, 88500, 88500), format('elite: %s', r);
end $$;
-- Como o site, só as 50 sessões mais recentes: com 50 sessões novas noutra pista, as de
-- Portimão saem e já não há alvo.
reset role;
insert into public.sessions (user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at)
select '00000000-0000-0000-0000-0000000435a1', 'f1-25', 2026, 'pista:9', 'f1', 'treino', '{"inicio": "seco"}', now() + n * interval '1 minute'
  from generate_series(1, 50) n;
set local role authenticated;
do $$ begin
  assert (select count(*) from public.minha_volta_alvo('f1-25', 'pista:5', 'f1', 'seco')) = 0, 'só as 50 mais recentes';
end $$;
rollback;

-- Sem ideal mais rápida: o alvo é a melhor; o Tó só vê as dele.
begin;
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000435a2', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000435a2"}', true);
end $$;
set local role authenticated;
do $$ declare r record; begin
  select * into strict r from public.minha_volta_alvo('f1-25', 'pista:5', 'f1', 'seco');
  assert (r.melhor_ms, r.ideal_ms, r.alvo_ms) is not distinct from (60000, null::int, 60000), format('só as dele: %s', r);
end $$;
rollback;

begin;
set local role anon;
do $$ begin
  assert pg_temp.codigo($q$select * from public.minha_volta_alvo('f1-25', 'pista:5', 'f1', 'seco')$q$) = '42501';
end $$;
rollback;

delete from auth.users where id in ('00000000-0000-0000-0000-0000000435a1', '00000000-0000-0000-0000-0000000435a2');
delete from public.profiles where id in ('00000000-0000-0000-0000-0000000435a1', '00000000-0000-0000-0000-0000000435a2');

select 'ok 435_volta_alvo_app';
