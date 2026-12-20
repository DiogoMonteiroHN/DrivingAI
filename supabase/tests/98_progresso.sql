-- Progresso: as voltas novas entram nos resumos quando o piloto abre a página, e a
-- condição que a app envia (`condicoes.inicio`) conta.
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000a7'), ('00000000-0000-0000-0000-0000000000a8');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000a7', 'Teo', 'Vaz', '1990-01-01', 'teo_v'),
  ('00000000-0000-0000-0000-0000000000a8', 'Iva', 'Sol', '1990-01-01', 'iva_s');

select pg_temp.as_user('00000000-0000-0000-0000-0000000000a7');
do $$
declare sid uuid;
begin
  -- Como a app: a sessão e as voltas (a condição vai em `inicio`).
  insert into public.sessions (jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
    ('f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio": "chuva-forte"}') returning id into sid;
  insert into public.laps (session_id, numero, tempo_ms, valida) values
    (sid, 1, 95000, true),
    (sid, 2, 94000, true),
    (sid, 3, 90000, false);
  assert (select count(*) from public.progress_rollups) = 0, 'ainda sem resumos';
  -- Abrir a página: recalcula (2 voltas válidas, condição da app).
  assert public.atualizar_meu_progresso();
  assert (select melhor_ms from public.progress_rollups where periodo = 'week') = 94000;
  assert (select voltas from public.progress_rollups where periodo = 'year') = 2;
  assert (select condicao from public.progress_rollups where periodo = 'month') = 'chuva-forte';
  -- A página lê os dois períodos mais recentes.
  assert (select count(*) from public.meu_progresso('week')) = 1;
  -- `condicao` tem prioridade sobre `inicio`; sem nenhuma, "desconhecida".
  insert into public.sessions (jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
    ('f1-25', 2026, 'pista:6', 'f1', 'treino', '{"condicao": "seco", "inicio": "chuva-fraca"}') returning id into sid;
  insert into public.laps (session_id, numero, tempo_ms, valida) values (sid, 1, 80000, true);
  insert into public.sessions (jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
    ('f1-25', 2026, 'pista:7', 'f1', 'treino', '{}') returning id into sid;
  insert into public.laps (session_id, numero, tempo_ms, valida) values (sid, 1, 70000, true);
  assert public.atualizar_meu_progresso();
  assert (select condicao from public.progress_rollups where pista = 'pista:6' and periodo = 'year') = 'seco';
  assert (select condicao from public.progress_rollups where pista = 'pista:7' and periodo = 'year') = 'desconhecida';
  select id into sid from public.sessions where pista = 'pista:5';
  -- Sem voltas novas: não recalcula.
  assert not public.atualizar_meu_progresso();
  -- Mais uma volta válida: recalcula outra vez.
  insert into public.laps (session_id, numero, tempo_ms, valida) values
    (sid, 4, 93500, true);
  assert public.atualizar_meu_progresso();
  assert (select melhor_ms from public.progress_rollups where periodo = 'week' and pista = 'pista:5') = 93500;
end $$;
reset role;

-- Outro piloto não vê nem mexe nos resumos de quem não é da equipa.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000a8');
do $$ begin
  assert not public.atualizar_meu_progresso();
  assert (select count(*) from public.progress_rollups) = 0;
  assert (select count(*) from public.meu_progresso('year')) = 0;
end $$;
reset role;

-- Sem sessão: recusado.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails('select public.atualizar_meu_progresso()');
end $$;
reset role;
rollback;

select 'Progresso: todos os testes passaram' as resultado;
