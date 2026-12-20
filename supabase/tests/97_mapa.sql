-- Mapa da pista: a tabela só aceita o formato combinado com a app.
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000f1');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000f1', 'Ana', 'Lu', '1990-01-01', 'ana_l');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-00000000007a', '00000000-0000-0000-0000-0000000000f1', 'f1-25', 2026, 'pista:5', 'f1', 'treino');

select pg_temp.as_user('00000000-0000-0000-0000-0000000000f1');
do $$
declare
  pts text := (select jsonb_agg(jsonb_build_array(i * 10.5, -i))::text from generate_series(1, 12) i);
begin
  insert into public.laps (session_id, numero, tempo_ms, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 1, 90000,
     format('{"pts": %s, "curvas": [[1, 10.5, -1], [2, 20, -2]]}', pts)::jsonb);
  -- Sem curvas também serve.
  insert into public.laps (session_id, numero, tempo_ms, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 2, 90000, format('{"pts": %s, "curvas": []}', pts)::jsonb);
  -- Poucos pontos, ponto com 3 números, texto, longe demais, chave a mais.
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 3, '{"pts": [[1,2]], "curvas": []}')$q$);
  assert pg_temp.fails(format($q$insert into public.laps (session_id, numero, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 4, '{"pts": %s, "curvas": []}')$q$,
    (select jsonb_agg(jsonb_build_array(i, i, i))::text from generate_series(1, 12) i)));
  assert pg_temp.fails(format($q$insert into public.laps (session_id, numero, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 5, '{"pts": %s, "curvas": []}')$q$,
    (select jsonb_agg(jsonb_build_array(i::text, i))::text from generate_series(1, 12) i)));
  assert pg_temp.fails(format($q$insert into public.laps (session_id, numero, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 6, '{"pts": %s, "curvas": []}')$q$,
    (select jsonb_agg(jsonb_build_array(i * 100000, 0))::text from generate_series(1, 12) i)));
  assert pg_temp.fails(format($q$insert into public.laps (session_id, numero, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 7, '{"pts": %s, "curvas": [], "x": 1}')$q$, pts));
  -- Curvas: número repetido, fora de 1-60, fracionário, só dois números.
  assert pg_temp.fails(format($q$insert into public.laps (session_id, numero, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 8, '{"pts": %s, "curvas": [[1,0,0],[1,1,1]]}')$q$, pts));
  assert pg_temp.fails(format($q$insert into public.laps (session_id, numero, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 9, '{"pts": %s, "curvas": [[61,0,0]]}')$q$, pts));
  assert pg_temp.fails(format($q$insert into public.laps (session_id, numero, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 10, '{"pts": %s, "curvas": [[1.5,0,0]]}')$q$, pts));
  assert pg_temp.fails(format($q$insert into public.laps (session_id, numero, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 11, '{"pts": %s, "curvas": [[1,0]]}')$q$, pts));
  -- Não é um objeto.
  assert pg_temp.fails($q$insert into public.laps (session_id, numero, mapa) values
    ('00000000-0000-0000-0000-00000000007a', 12, '[]')$q$);
  -- A função responde falso (nunca erro) a formas inesperadas.
  assert not public.mapa_ok('[]');
  assert not public.mapa_ok('{"pts": {}, "curvas": []}');
  assert not public.mapa_ok(format('{"pts": %s, "curvas": [["abc", 0, 0]]}', pts)::jsonb);
  assert not public.mapa_ok('{"pts": [["abc", 1]], "curvas": []}');
  assert not public.mapa_ok(null);
  assert public.mapa_ok(format('{"pts": %s, "curvas": [[1.0, 0, 0]]}', pts)::jsonb);
  assert not public.mapa_ok(format('{"pts": %s, "curvas": [[1, 0, 0], [1.0, 1, 1]]}', pts)::jsonb);
  -- O mapa não se muda depois (só se insere com a volta).
  assert pg_temp.fails($q$update public.laps set mapa = null
    where session_id = '00000000-0000-0000-0000-00000000007a' and numero = 1$q$);
end $$;
reset role;
rollback;

select 'Mapa: todos os testes passaram' as resultado;
