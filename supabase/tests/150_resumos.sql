-- Resumos das sessões (licença): só o servidor escreve, uma vez por sessão, ficam depois de
-- apagar a sessão; o piloto só lê os seus.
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000e1'), ('00000000-0000-0000-0000-0000000000e2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000e1', 'Rui', 'R', '1990-01-01', 'rui_r'),
  ('00000000-0000-0000-0000-0000000000e2', 'Eva', 'E', '1990-01-01', 'eva_e');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-00000000e101', '00000000-0000-0000-0000-0000000000e1', 'f1-25', 2026, 'pista:5', 'f1', 'corrida'),
  ('00000000-0000-0000-0000-00000000e102', '00000000-0000-0000-0000-0000000000e1', 'f1-25', 2026, 'pista:5', 'f1', 'treino');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-00000000e102', '00000000-0000-0000-0000-0000000000e1', 1, 90000, true),
  ('00000000-0000-0000-0000-00000000e102', '00000000-0000-0000-0000-0000000000e1', 2, 90100, true),
  ('00000000-0000-0000-0000-00000000e102', '00000000-0000-0000-0000-0000000000e1', 3, 80000, false),
  -- Voltas implausíveis (1 ms) ou sem tempo não contam como válidas.
  ('00000000-0000-0000-0000-00000000e102', '00000000-0000-0000-0000-0000000000e1', 4, 1, true),
  ('00000000-0000-0000-0000-00000000e102', '00000000-0000-0000-0000-0000000000e1', 5, null, true);

-- Pilotos não chamam as funções nem escrevem resumos.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000e1');
do $$ begin
  assert pg_temp.fails($q$select public.guardar_resumo('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-00000000e101', 'corrida', '{}', '{}', '{}')$q$);
  assert pg_temp.fails($q$select public.gravar_licenca('00000000-0000-0000-0000-0000000000e1', 999, 'elite', 999, 100, 99)$q$);
  assert pg_temp.fails($q$select public.resumos_para_licenca('00000000-0000-0000-0000-0000000000e1')$q$);
  assert pg_temp.fails($q$insert into public.session_summaries (user_id, tipo, km, incidentes, contactos, saidas_pista, acidentes_causados, penalizacoes, voltas_apagadas, adversarios, terminou, eventos)
    values ('00000000-0000-0000-0000-0000000000e1', 'corrida', 50, 0, 0, 0, 0, 0, 0, 10, true, '{corrida_limpa}')$q$);
end $$;
reset role;

set local role service_role;
do $$
declare r record; i int;
  resumo jsonb := '{"km": 62.4, "incidentes": 0, "contactos": 1, "saidas_pista": 2, "acidentes_causados": 0, "penalizacoes": 0, "voltas_apagadas": 1, "adversarios": 19, "terminou": true}';
  u1 uuid := '00000000-0000-0000-0000-0000000000e1';
  corrida uuid := '00000000-0000-0000-0000-00000000e101';
begin
  -- O tipo e as voltas vêm da base de dados (voltas de 1 ms ou sem tempo não contam).
  select * into r from public.sessao_para_resumo(u1, '00000000-0000-0000-0000-00000000e102');
  assert r.estado = 'ok' and r.tipo = 'treino' and r.voltas_validas = 2 and r.voltas_total = 5, format('%s', r);
  -- Sessão de outro piloto ou inexistente: recusada.
  assert (select estado from public.sessao_para_resumo('00000000-0000-0000-0000-0000000000e2', corrida)) = 'sessao';
  assert (select estado from public.sessao_para_resumo(u1, '00000000-0000-0000-0000-00000000ffff')) = 'sessao';
  assert public.guardar_resumo('00000000-0000-0000-0000-0000000000e2', corrida, 'corrida', resumo, '{contacto}', '{-4}') = 'sessao';
  -- O tipo mudou desde que os eventos foram calculados: recusado.
  assert public.guardar_resumo(u1, corrida, 'treino', resumo, '{treino_cumprido}', '{3}') = 'sessao';
  -- Eventos e pontos têm de bater.
  assert public.guardar_resumo(u1, corrida, 'corrida', resumo, '{contacto}', '{}') = 'sessao';
  -- Uma vez por sessão; os pontos guardados são os que vieram (depois do limite diário).
  assert public.guardar_resumo(u1, corrida, 'corrida', resumo, '{contacto,volta_apagada}', '{-4,-1}') = 'ok';
  assert public.guardar_resumo(u1, corrida, 'corrida', resumo, '{contacto}', '{-4}') = 'repetido';
  assert (select estado from public.sessao_para_resumo(u1, corrida)) = 'repetido';
  assert (select tipo from public.session_summaries where session_id = corrida) = 'corrida';
  assert (select sum(pontos) from public.license_events where user_id = u1) = -5;
  -- Para recalcular: os resumos, por ordem, e o id do último.
  assert jsonb_array_length(public.resumos_para_licenca(u1) -> 'lista') = 1;
  assert (public.resumos_para_licenca(u1) -> 'lista' -> 0 ->> 'km')::numeric = 62.4;
  assert (public.resumos_para_licenca(u1) ->> 'ate')::bigint > 0;
  -- A licença nunca fica negativa e um cálculo mais velho não substitui um mais novo.
  perform public.gravar_licenca(u1, 5, 'kart', -5, null, 0);
  assert (select pontos from public.licenses where user_id = u1) = 0, 'nunca negativo';
  perform public.gravar_licenca(u1, 9, 'iniciacao', 40, 90, 3);
  perform public.gravar_licenca(u1, 7, 'kart', 10, 90, 1);
  assert (select nivel from public.licenses where user_id = u1) = 'iniciacao', 'o cálculo velho não ganha';
  -- Sessão antiga (mais de 2 dias): recusada nas duas funções.
  update public.sessions set created_at = now() - interval '3 days' where id = '00000000-0000-0000-0000-00000000e102';
  assert (select estado from public.sessao_para_resumo(u1, '00000000-0000-0000-0000-00000000e102')) = 'antiga';
  assert public.guardar_resumo(u1, '00000000-0000-0000-0000-00000000e102', 'treino', resumo, '{}', '{}') = 'antiga';
  -- No máximo 40 pedidos por dia (este piloto já fez 5 acima).
  for i in 1..35 loop
    perform public.guardar_resumo(u1, corrida, 'corrida', resumo, '{}', '{}');
  end loop;
  assert public.guardar_resumo(u1, corrida, 'corrida', resumo, '{}', '{}') = 'limite';
end $$;
reset role;

-- Apagar a sessão não apaga o resumo nem os eventos.
delete from public.sessions where id = '00000000-0000-0000-0000-00000000e101';
do $$ begin
  assert (select count(*) from public.session_summaries where user_id = '00000000-0000-0000-0000-0000000000e1') = 1;
  assert (select count(*) from public.license_events where user_id = '00000000-0000-0000-0000-0000000000e1') = 2;
end $$;

-- O piloto lê os seus; outro não.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000e1');
do $$ begin
  assert (select count(*) from public.session_summaries) = 1;
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000000e2');
do $$ begin
  assert (select count(*) from public.session_summaries) = 0;
end $$;
reset role;
rollback;

select 'Resumos: todos os testes passaram' as resultado;
