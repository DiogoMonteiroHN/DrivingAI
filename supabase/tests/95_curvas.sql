-- Medidas por curva: id_da_volta só devolve as voltas do próprio.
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000d1'), ('00000000-0000-0000-0000-0000000000d2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000d1', 'Ivo', 'Reis', '1990-01-01', 'ivo_r'),
  ('00000000-0000-0000-0000-0000000000d2', 'Lia', 'Paz', '1991-01-01', 'lia_p');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-00000000005a', '00000000-0000-0000-0000-0000000000d1', 'f1-25', 2026, 'pista:5', 'f1', 'treino');
insert into public.laps (id, session_id, user_id, numero, tempo_ms) values
  ('00000000-0000-0000-0000-0000000000a1', '00000000-0000-0000-0000-00000000005a', '00000000-0000-0000-0000-0000000000d1', 3, 80000);

select pg_temp.as_user('00000000-0000-0000-0000-0000000000d1');
do $$ begin
  assert public.id_da_volta('00000000-0000-0000-0000-00000000005a', 3) = '00000000-0000-0000-0000-0000000000a1';
  assert public.id_da_volta('00000000-0000-0000-0000-00000000005a', 4) is null;
  -- As medidas: ignorar duplicados não falha (a app reenvia sem medo).
  insert into public.corner_metrics (lap_id, curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms)
    values ('00000000-0000-0000-0000-0000000000a1', 1, 600, 92.5, 780, -35);
  insert into public.corner_metrics (lap_id, curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms)
    values ('00000000-0000-0000-0000-0000000000a1', 1, 600, 92.5, 780, -35) on conflict do nothing;
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000000d2');
do $$ begin
  assert public.id_da_volta('00000000-0000-0000-0000-00000000005a', 3) is null, 'viu a volta de outro';
  assert pg_temp.fails($q$insert into public.corner_metrics (lap_id, curva) values ('00000000-0000-0000-0000-0000000000a1', 2)$q$),
    'escreveu medidas na volta de outro';
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select public.id_da_volta('00000000-0000-0000-0000-00000000005a', 3)$q$), 'anon chamou';
end $$;
reset role;
rollback;

select 'Curvas: todos os testes passaram' as resultado;
