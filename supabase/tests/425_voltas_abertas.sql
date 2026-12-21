-- Voltas abertas (2.8, A5): só o dono abre e fecha; só voltas válidas com tempo e ficheiro;
-- quem tem sessão vê-as pelas funções (nome público, sem ids), nunca a linha nem as curvas;
-- anónimo nada.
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000425a1'), ('00000000-0000-0000-0000-0000000425a2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000425a1', 'Inês', 'I', '1990-01-01', 'ines_va'),
  ('00000000-0000-0000-0000-0000000425a2', 'Hugo', 'H', '1990-01-01', 'hugo_va');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico in ('ines_va', 'hugo_va');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes) values
  ('00000000-0000-0000-0000-0000000425e1', '00000000-0000-0000-0000-0000000425a1', 'f1-25', 2026, 'pista:9', 'f1', 'treino', '{"inicio": "seco"}');
insert into public.laps (id, session_id, user_id, numero, tempo_ms, valida, ficheiro_storage) values
  ('00000000-0000-0000-0000-0000000425b1', '00000000-0000-0000-0000-0000000425e1', '00000000-0000-0000-0000-0000000425a1', 1, 88000, true,
   'laps/00000000-0000-0000-0000-0000000425a1/00000000-0000-0000-0000-0000000425e1/1.zst'),
  ('00000000-0000-0000-0000-0000000425b2', '00000000-0000-0000-0000-0000000425e1', '00000000-0000-0000-0000-0000000425a1', 2, 89000, false,
   'laps/00000000-0000-0000-0000-0000000425a1/00000000-0000-0000-0000-0000000425e1/2.zst'),
  ('00000000-0000-0000-0000-0000000425b3', '00000000-0000-0000-0000-0000000425e1', '00000000-0000-0000-0000-0000000425a1', 3, 87500, true, null);
insert into public.corner_metrics (lap_id, user_id, curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms) values
  ('00000000-0000-0000-0000-0000000425b1', '00000000-0000-0000-0000-0000000425a1', 1, 100, 90, 200, 0);
-- O ficheiro da volta 1 no Storage (como a app o envia).
insert into storage.objects (bucket_id, name, owner) values
  ('laps', '00000000-0000-0000-0000-0000000425a1/00000000-0000-0000-0000-0000000425e1/1.zst', '00000000-0000-0000-0000-0000000425a1');
commit;

-- A Inês abre a volta 1; a 2 (inválida) e a 3 (sem ficheiro) não abrem.
begin;
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000425a1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000425a1"}', true);
end $$;
set local role authenticated;
update public.laps set partilhada = true where id = '00000000-0000-0000-0000-0000000425b1';
do $$ begin
  assert pg_temp.codigo($q$update public.laps set partilhada = true where id = '00000000-0000-0000-0000-0000000425b2'$q$) = 'VA001', 'inválida';
  assert pg_temp.codigo($q$update public.laps set partilhada = true where id = '00000000-0000-0000-0000-0000000425b3'$q$) = 'VA001', 'sem ficheiro';
  assert (select minha from public.volta_aberta('00000000-0000-0000-0000-0000000425b1')), 'é minha';
end $$;
commit;

-- O Hugo: vê-a pelas funções, nunca a linha nem as curvas; não a fecha.
begin;
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000425a2', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000425a2"}', true);
end $$;
set local role authenticated;
do $$ declare r record; begin
  select * into strict r from public.voltas_abertas('f1-25', 'pista:9');
  assert r.autor = 'ines_va' and r.tempo_ms = 88000 and r.condicao = 'seco' and not r.minha, format('%s', r);
  assert (select count(*) from public.volta_aberta('00000000-0000-0000-0000-0000000425b1')) = 1;
  assert (select count(*) from public.volta_aberta('00000000-0000-0000-0000-0000000425b2')) = 0, 'fechada';
  assert (select count(*) from public.laps where session_id = '00000000-0000-0000-0000-0000000425e1') = 0, 'a linha não se lê';
  assert (select count(*) from public.corner_metrics where lap_id = '00000000-0000-0000-0000-0000000425b1') = 0, 'as curvas não se leem';
  assert (select count(*) from storage.objects where name like '00000000-0000-0000-0000-0000000425a1/%') = 0, 'o ficheiro não se lê';
end $$;
-- Tenta fechá-la (fica gravado se conseguir: commit).
update public.laps set partilhada = false where id = '00000000-0000-0000-0000-0000000425b1';
commit;

-- Anónimo: nada.
begin;
set local role anon;
do $$ begin
  assert pg_temp.codigo($q$select * from public.voltas_abertas('f1-25')$q$) = '42501';
  assert pg_temp.codigo($q$select * from public.volta_aberta('00000000-0000-0000-0000-0000000425b1')$q$) = '42501';
end $$;
rollback;

-- Fecha-se sozinha se deixar de ser válida; o dono fecha.
do $$ begin
  assert (select partilhada from public.laps where id = '00000000-0000-0000-0000-0000000425b1'), 'o Hugo não a fechou';
end $$;
update public.laps set valida = false where id = '00000000-0000-0000-0000-0000000425b1';
do $$ begin
  assert not (select partilhada from public.laps where id = '00000000-0000-0000-0000-0000000425b1'), 'fechou sozinha';
end $$;

-- Limite de pedidos à função: 120 por hora; só o servidor conta.
do $$ declare i int; begin
  for i in 1..120 loop
    assert public.volta_aberta_pedido('00000000-0000-0000-0000-0000000425a2'), format('pedido %s', i);
  end loop;
  assert not public.volta_aberta_pedido('00000000-0000-0000-0000-0000000425a2'), '121.º recusado';
end $$;
begin;
set local role authenticated;
do $$ begin
  assert pg_temp.codigo($q$select public.volta_aberta_pedido('00000000-0000-0000-0000-0000000425a2')$q$) = '42501', 'só o servidor';
  assert pg_temp.codigo('select * from public.volta_aberta_pedidos') = '42501', 'contagem fechada';
end $$;
rollback;

delete from storage.objects where name like '00000000-0000-0000-0000-0000000425a1/%';
delete from auth.users where id in ('00000000-0000-0000-0000-0000000425a1', '00000000-0000-0000-0000-0000000425a2');
delete from public.profiles where id in ('00000000-0000-0000-0000-0000000425a1', '00000000-0000-0000-0000-0000000425a2');

select 'ok 425_voltas_abertas';
