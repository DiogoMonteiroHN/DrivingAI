-- Programas de treino dão pontos para a licença (3.4): só o servidor os dá, uma só vez por
-- programa (também com chamadas repetidas), e o recálculo da licença conta-os.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
-- Uma sessão de treino com voltas válidas a 90 000 ms (números dados). Devolve o id.
create function pg_temp.sessao(u uuid, nums int[], quando interval) returns uuid language plpgsql as $$
declare s uuid := gen_random_uuid(); k int;
begin
  insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at)
  values (s, u, 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{}', now() - quando);
  foreach k in array nums loop
    insert into public.laps (session_id, user_id, numero, tempo_ms, valida, microsetores_ms)
    values (s, u, k, 90000, true, '{30000,30000,30000}');
  end loop;
  return s;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.fails(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000455a1'), ('00000000-0000-0000-0000-0000000455a2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000455a1', 'P', 'P', '1990-01-01', 'pts_p'),
  ('00000000-0000-0000-0000-0000000455a2', 'Q', 'Q', '1990-01-01', 'pts_q');

-- O piloto (browser ou app) não dá pontos a si próprio por nenhum caminho.
select pg_temp.as_user('00000000-0000-0000-0000-0000000455a1');
do $$ begin
  assert pg_temp.fails($q$select public.atribuir_pontos_programas('00000000-0000-0000-0000-0000000455a1', 3)$q$), 'atribuir';
  assert pg_temp.fails($q$select public.gravar_licenca('00000000-0000-0000-0000-0000000455a1', 9, 'elite', 999, 100, 99, 9)$q$), 'gravar';
  assert pg_temp.fails($q$select public.resumos_para_licenca('00000000-0000-0000-0000-0000000455a1')$q$), 'resumos';
  assert pg_temp.fails($q$insert into public.license_events (user_id, tipo, pontos, programa)
    values ('00000000-0000-0000-0000-0000000455a1', 'programa_cumprido', 3, 'chuva')$q$), 'insert';
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select public.atribuir_pontos_programas('00000000-0000-0000-0000-0000000455a1', 3)$q$), 'anon';
end $$;
reset role;

do $$
declare
  u uuid := '00000000-0000-0000-0000-0000000455a1';
  q uuid := '00000000-0000-0000-0000-0000000455a2';
  s1 uuid;
  s2 uuid;
  r jsonb;
  n int;
begin
  -- Sem sessões: nada.
  assert public.atribuir_pontos_programas(u, 3) = 0, 'sem sessões';
  -- Valores impossíveis não dão nada.
  assert public.atribuir_pontos_programas(u, 0) = 0 and public.atribuir_pontos_programas(u, 11) = 0
     and public.atribuir_pontos_programas(u, null) = 0 and public.atribuir_pontos_programas(null, 3) = 0, 'valores';

  -- 3 voltas: só o reconhecimento (e a qualificação: 3 voltas a menos de 0,3 s da ideal).
  s1 := pg_temp.sessao(u, '{1,2,3}', interval '2 days');
  n := public.atribuir_pontos_programas(u, 3);
  assert exists (select 1 from public.license_events where user_id = u and programa = 'reconhecimento' and session_id = s1 and pontos = 3), 'reconhecimento';
  assert not exists (select 1 from public.license_events where user_id = u and programa = 'limites'), 'limites ainda não';
  assert n = (select count(*) from public.license_events where user_id = u and tipo = 'programa_cumprido'), 'devolve quantos';

  -- Idempotente: chamar outra vez não dá os mesmos pontos.
  assert public.atribuir_pontos_programas(u, 3) = 0, 'segunda vez';
  -- Fazer o reconhecimento noutra sessão também não; os limites (5 seguidas) sim, uma vez.
  s2 := pg_temp.sessao(u, '{1,2,3,4,5}', interval '1 day');
  perform public.atribuir_pontos_programas(u, 3);
  perform public.atribuir_pontos_programas(u, 3);
  assert (select count(*) from public.license_events where user_id = u and programa = 'reconhecimento') = 1, 'uma vez';
  assert (select session_id from public.license_events where user_id = u and programa = 'reconhecimento') = s1, 'a primeira sessão';
  assert (select count(*) from public.license_events where user_id = u and programa = 'limites' and session_id = s2) = 1, 'limites';
  assert (select count(*) from public.license_events where user_id = u and programa is not null)
       = (select count(distinct programa) from public.license_events where user_id = u and programa is not null), 'sem repetidos';
  -- Nem com uma inserção direta (o índice único segura, mesmo com pedidos em paralelo).
  assert pg_temp.fails($q$insert into public.license_events (user_id, tipo, pontos, programa)
    values ('00000000-0000-0000-0000-0000000455a1', 'programa_cumprido', 3, 'reconhecimento')$q$), 'único';
  -- Coerência do evento: programa só com o tipo certo e pontos positivos.
  assert pg_temp.fails($q$insert into public.license_events (user_id, tipo, pontos)
    values ('00000000-0000-0000-0000-0000000455a1', 'programa_cumprido', 3)$q$), 'sem programa';
  assert pg_temp.fails($q$insert into public.license_events (user_id, tipo, pontos, programa)
    values ('00000000-0000-0000-0000-0000000455a2', 'corrida_limpa', 10, 'chuva')$q$), 'programa noutro tipo';
  assert pg_temp.fails($q$insert into public.license_events (user_id, tipo, pontos, programa)
    values ('00000000-0000-0000-0000-0000000455a2', 'programa_cumprido', -3, 'chuva')$q$), 'pontos negativos';
  assert pg_temp.fails($q$insert into public.license_events (user_id, tipo, pontos, programa)
    values ('00000000-0000-0000-0000-0000000455a2', 'programa_cumprido', 3, 'outro')$q$), 'programa desconhecido';
  -- Os outros pilotos não ganham nada com as sessões deste.
  assert public.atribuir_pontos_programas(q, 3) = 0, 'outro piloto';

  -- Apagar a sessão não tira os pontos nem os deixa ganhar outra vez.
  delete from public.sessions where id = s1;
  assert (select session_id from public.license_events where user_id = u and programa = 'reconhecimento') is null, 'sessão apagada';
  perform public.atribuir_pontos_programas(u, 3);
  assert (select count(*) from public.license_events where user_id = u and programa = 'reconhecimento') = 1, 'não volta a dar';

  -- O recálculo da licença vê os programas (como itens sem km, com o evento) e quantos são.
  r := public.resumos_para_licenca(u);
  n := (select count(*) from public.license_events where user_id = u and programa is not null);
  assert (r ->> 'programas')::int = n, 'programas';
  assert jsonb_array_length(r -> 'lista') = n, 'lista';
  assert (r -> 'lista' -> 0 ->> 'tipo') = 'programa' and (r -> 'lista' -> 0 -> 'eventos') = '["programa_cumprido"]'
     and (r -> 'lista' -> 0 ->> 'km')::numeric = 0, 'item';
  assert (r ->> 'ate')::bigint = 0, 'sem resumos';

  -- Gravar: um cálculo com menos programas (ou menos resumos) não substitui o guardado.
  perform public.gravar_licenca(u, 5, 'kart', 9, null, 0, 3);
  perform public.gravar_licenca(u, 5, 'kart', 6, null, 0, 2);
  assert (select pontos from public.licenses where user_id = u) = 9, 'menos programas';
  perform public.gravar_licenca(u, 6, 'kart', 4, null, 0, 1);
  assert (select pontos from public.licenses where user_id = u) = 9, 'mais resumos mas menos programas';
  perform public.gravar_licenca(u, 4, 'kart', 4, null, 0, 4);
  assert (select pontos from public.licenses where user_id = u) = 9, 'menos resumos';
  perform public.gravar_licenca(u, 6, 'kart', 12, null, 0, 4);
  assert (select (pontos, programas_ate) = (12, 4) from public.licenses where user_id = u), 'mais recente';
  -- A chamada de 6 argumentos (função antiga) continua a atualizar e não mexe em programas_ate.
  perform public.gravar_licenca(u, 7, 'kart', 15, null, 0);
  assert (select (pontos, programas_ate) = (15, 4) from public.licenses where user_id = u), 'antiga não congela';
  perform public.gravar_licenca(u, 6, 'kart', 1, null, 0);
  assert (select pontos from public.licenses where user_id = u) = 15, 'antiga mais velha';
  perform public.gravar_licenca(q, 1, 'kart', 3, null, 0);
  assert (select programas_ate from public.licenses where user_id = q) = 0, 'seis argumentos';
end $$;

-- O piloto vê os seus pontos de programas no histórico; os de outro não.
select pg_temp.as_user('00000000-0000-0000-0000-0000000455a1');
do $$ begin
  assert (select count(*) from public.license_events where programa is not null) >= 2, 'lê os seus';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000455a2');
do $$ begin
  assert (select count(*) from public.license_events) = 0, 'não lê os de outro';
end $$;
reset role;
rollback;
