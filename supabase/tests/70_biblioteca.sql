-- Biblioteca da comunidade.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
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
select set_config('t.lap_bruno', (select id::text from public.laps where user_id = '00000000-0000-0000-0000-00000000000b' limit 1), false);
-- A Carla (sem equipa) partilha um setup ligado a uma volta sua.
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$
declare lap uuid; sid uuid;
begin
  select id into lap from public.laps where user_id = '00000000-0000-0000-0000-00000000000c' limit 1;
  insert into public.public_setups (jogo, carro, pista, condicao, temperatura_pista, tipo, valores, lap_id)
    values ('f1-25', 'F1', 'Portimão', 'seco', 38, 'qualificacao', '{"asa_frente": 30}', lap)
    returning id into sid;
  perform set_config('t.sid', sid::text, false);
  -- Não pode ligar a volta de outro piloto, nem mexer nos contadores.
  assert pg_temp.fails(format($q$insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores, lap_id)
    values ('f1-25', 'F1', 'X', 'seco', 'corrida', '{}', %L)$q$, current_setting('t.lap_bruno'))),
    'ligou a volta de outro piloto';
  assert pg_temp.fails($q$update public.public_setups set copias = 999$q$), 'mudou o contador de cópias';
  assert pg_temp.fails($q$update public.public_setups set avaliacao_media = 5$q$), 'mudou a média';
  assert pg_temp.fails(format($q$insert into public.setup_ratings (setup_id, nota) values (%L, 5)$q$, sid)),
    'avaliou o próprio setup';
  assert pg_temp.fails($q$insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores)
    values ('f1-25', 'F1', 'X', 'neve', 'corrida', '{}')$q$), 'condição inválida';
  assert pg_temp.fails($q$insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores)
    values ('f1-25', 'F1', 'X', 'seco', 'corrida', '[1,2]')$q$), 'valores que não são objeto';
  -- Partilha a volta para estudar.
  update public.laps set partilhada = true where id = lap;
end $$;
reset role;

-- O Bruno avalia e copia; o anónimo lê a biblioteca e o nome público, nada mais.
select pg_temp.as_user('00000000-0000-0000-0000-00000000000b');
do $$
declare sid uuid := current_setting('t.sid')::uuid;
begin
  assert pg_temp.fails(format($q$insert into public.setup_ratings (setup_id, nota) values (%L, 4)$q$, sid)),
    'avaliou sem ter copiado';
  assert public.copiar_setup(sid) = '{"asa_frente": 30}'::jsonb, 'copiar';
  insert into public.setup_ratings (setup_id, nota) values (sid, 4);
  assert (select avaliacao_media from public.public_setups where id = sid) = 4, 'média';
  assert (select tempo_ms from public.public_setups where id = sid) = 93000, 'tempo da volta';
  perform public.copiar_setup(sid);
  assert (select copias from public.public_setups where id = sid) = 1, 'cópias contadas duas vezes';
  assert pg_temp.fails($q$insert into public.setup_ratings (setup_id, nota) values (gen_random_uuid(), 9)$q$), 'nota 9';
  assert pg_temp.fails(format($q$update public.public_setups set valores = '{}' where id = %L$q$, sid))
    or (select valores from public.public_setups where id = sid) = '{"asa_frente": 30}', 'mudou o setup de outro';
  -- A volta partilhada da Carla lê-se (não é colega de equipa dela).
  assert exists (select 1 from public.laps where user_id = '00000000-0000-0000-0000-00000000000c' and partilhada),
    'volta partilhada invisível';
  assert not exists (select 1 from public.laps where user_id = '00000000-0000-0000-0000-00000000000c' and not partilhada),
    'voltas não partilhadas visíveis';
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert not exists (select 1 from public.setup_ratings), 'vê avaliações de outros';
end $$;
reset role;

select pg_temp.as_user(null);
do $$
declare sid uuid := current_setting('t.sid')::uuid;
begin
  assert (select count(*) from public.public_setups) = 1, 'anónimo não lê a biblioteca';
  -- O nome do autor vem por setup_publico (nome_publico(id da conta) já não está aberta).
  assert (select autor from public.setup_publico(sid)) = 'carla';
  assert pg_temp.fails($q$select public.nome_publico('00000000-0000-0000-0000-00000000000c')$q$), 'nome_publico fechada';
  assert pg_temp.fails('select 1 from public.laps'), 'anónimo lê voltas';
  assert pg_temp.fails(format('select public.copiar_setup(%L)', sid)), 'anónimo copiou';
  assert pg_temp.fails('select 1 from public.profiles'), 'anónimo lê perfis';
end $$;
rollback;


-- ---------------------------------------------------------------------------------------
-- Revisão independente (passo 2.8): falhas confirmadas. Cada bloco FALHA no estado atual.
-- ---------------------------------------------------------------------------------------
-- (Concorrência, não testável numa só ligação: duas avaliações ao mesmo tempo no mesmo
-- setup perdem uma — o trigger calcula count/avg com a fotografia antiga e a segunda
-- escrita apaga a primeira. Reproduzido com duas ligações: 2 avaliações (5 e 1) →
-- avaliacoes = 1, media = 1.00. Correção: `perform 1 from public.public_setups where id = sid
-- for no key update;` antes do UPDATE no trigger.)

begin;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000c');
do $$
declare sid uuid;
begin
  insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores)
    values ('f1-25', 'F1', 'Portimão', 'seco', 'corrida', '{"asa_frente": 30}') returning id into sid;
  perform set_config('t.sid2', sid::text, false);
  -- Tempo inventado: sem volta ligada não há tempo (ou vem da volta, nunca do piloto).
  assert pg_temp.fails($q$insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores, tempo_ms)
    values ('f1-25', 'F1', 'X', 'seco', 'corrida', '{}', 1)$q$), 'tempo sem volta (inventado)';
  -- Valores públicos só numéricos/booleanos (texto livre público = spam/XSS na página).
  assert pg_temp.fails($q$insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores)
    values ('f1-25', 'F1', 'X', 'seco', 'corrida', '{"asa": "<img src=x onerror=alert(1)>"}')$q$),
    'valores com texto livre';
end $$;
reset role;

-- Avaliar sem ter usado (copiado) o setup: PLANO §4.12 diz "avaliações de quem o usou".
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert pg_temp.fails(format($q$insert into public.setup_ratings (setup_id, nota) values (%L, 1)$q$,
    current_setting('t.sid2'))), 'avaliou sem copiar';
end $$;
reset role;

-- nome_publico já não está aberta (20261220006000): não serve para ligar ids de contas a nomes.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select public.nome_publico('00000000-0000-0000-0000-00000000000d')$q$),
    'nome_publico fechada ao anónimo';
end $$;
reset role;

-- (nit) Apagar a conta de quem copiou deixa o contador de cópias a contar com ela.
select pg_temp.as_user('00000000-0000-0000-0000-00000000000b');
select public.copiar_setup(current_setting('t.sid2')::uuid);
reset role;
delete from public.profiles where id = '00000000-0000-0000-0000-00000000000b';
do $$ begin
  assert (select copias from public.public_setups where id = current_setting('t.sid2')::uuid) = 0,
    'cópias de conta apagada continuam a contar';
end $$;
rollback;

select 'Biblioteca: todos os testes passaram' as resultado;
