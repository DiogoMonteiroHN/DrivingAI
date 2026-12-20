-- Plano Equipa: só o dono com plano Equipa cria e convida; convites de uso único; lugares;
-- sair e remover; ninguém escreve nas tabelas diretamente.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1')::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate || ':' || sqlerrm;
end $$;
grant execute on function pg_temp.as_user(uuid), pg_temp.erro(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000287a1'), ('00000000-0000-0000-0000-0000000287a2'),
  ('00000000-0000-0000-0000-0000000287a3'), ('00000000-0000-0000-0000-0000000287a4'),
  ('00000000-0000-0000-0000-0000000287a5');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000287a1', 'Dono', 'D', '1990-01-01', 'eq_dono'),
  ('00000000-0000-0000-0000-0000000287a2', 'B', 'B', '1990-01-01', 'eq_b'),
  ('00000000-0000-0000-0000-0000000287a3', 'C', 'C', '1990-01-01', 'eq_c'),
  ('00000000-0000-0000-0000-0000000287a4', 'D', 'D', '1990-01-01', 'eq_d'),
  ('00000000-0000-0000-0000-0000000287a5', 'Pro', 'P', '1990-01-01', 'eq_pro');
insert into public.subscriptions (user_id, fornecedor, estado, plano) values
  ('00000000-0000-0000-0000-0000000287a1', 'stripe', 'ativa', 'equipa'),
  ('00000000-0000-0000-0000-0000000287a5', 'stripe', 'ativa', 'pro');
create temp table cod (n int, c text);
grant all on cod to public;

-- Sem plano Equipa não cria.
select pg_temp.as_user('00000000-0000-0000-0000-0000000287a5');
do $$ begin
  assert pg_temp.erro($q$select public.criar_equipa('X')$q$) like 'P0001:plano%', 'Pro não cria';
  assert public.minha_equipa() is null, 'sem equipa';
end $$;
reset role;

-- O dono cria, com nome validado; uma só equipa.
select pg_temp.as_user('00000000-0000-0000-0000-0000000287a1');
do $$ begin
  assert pg_temp.erro($q$select public.criar_equipa('')$q$) like '22023%', 'nome vazio';
  assert pg_temp.erro($q$select public.criar_equipa(E'A\u202eB')$q$) like '22023%', 'bidi';
  assert pg_temp.erro($q$select public.criar_equipa(E'\u00a0\u3000')$q$) like '22023%', 'só espaços invisíveis';
  assert pg_temp.erro($q$select public.criar_equipa(E'A\u2028B')$q$) like '22023%', 'separador de linha';
  assert pg_temp.erro($q$select public.criar_equipa(E'\u2007\u202f')$q$) like '22023%', 'espaços estreitos';
  assert pg_temp.erro($q$select public.criar_equipa(E'\u3164')$q$) like '22023%', 'hangul vazio';
  perform public.criar_equipa('  Os Rápidos  ');
  assert pg_temp.erro($q$select public.criar_equipa('Outra')$q$) like 'P0001:ja_tem%', 'segunda equipa';
  assert (public.minha_equipa() ->> 'nome') = 'Os Rápidos', 'nome aparado';
  assert (public.minha_equipa() ->> 'lugares')::int = 3, '3 lugares';
  insert into cod select g, public.criar_convite_equipa() from generate_series(1, 3) g;
  -- Escrita direta proibida.
  assert pg_temp.erro($q$insert into public.team_members (team_id, user_id) select id, '00000000-0000-0000-0000-0000000287a4' from public.teams$q$) like '42501%', 'insert direto';
  assert pg_temp.erro($q$select * from public.convites_equipa$q$) like '42501%', 'ler convites';
  assert pg_temp.erro($q$update public.teams set lugares = 100$q$) like '42501%', 'mudar lugares';
end $$;
reset role;

-- B entra; o convite só serve uma vez; ver o convite antes.
select pg_temp.as_user('00000000-0000-0000-0000-0000000287a2');
do $$ begin
  assert (select dono from public.ver_convite_equipa((select c from cod where n = 1))) = 'eq_dono', 'ver convite';
  perform public.entrar_equipa((select c from cod where n = 1));
  assert (select count(*) from public.ver_convite_equipa((select c from cod where n = 1))) = 0, 'convite gasto';
  assert pg_temp.erro($q$select public.entrar_equipa((select c from cod where n = 2))$q$) like 'P0001:ja_membro%', 'já membro';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000287a3');
do $$ begin
  assert pg_temp.erro($q$select public.entrar_equipa((select c from cod where n = 1))$q$) like 'P0001:convite%', 'convite usado';
  assert pg_temp.erro($q$select public.entrar_equipa('zzz')$q$) like 'P0001:convite%', 'código inválido';
  perform public.entrar_equipa((select c from cod where n = 2));
end $$;
reset role;
-- Cheia: dono + B + C = 3.
select pg_temp.as_user('00000000-0000-0000-0000-0000000287a4');
do $$ begin
  assert pg_temp.erro($q$select public.entrar_equipa((select c from cod where n = 3))$q$) like 'P0001:cheia%', 'cheia';
end $$;
reset role;

-- Plano pago dos membros (o dono tem Equipa ativo).
do $$ begin
  assert public.tem_plano_pago('00000000-0000-0000-0000-0000000287a3'), 'C tem plano pago';
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000287a4'), 'D não';
end $$;

-- O dono vê os membros (sem ids) e remove C; C perde o plano pago; D entra.
select pg_temp.as_user('00000000-0000-0000-0000-0000000287a1');
do $$ begin
  assert jsonb_array_length(public.minha_equipa() -> 'membros') = 3, 'três membros';
  assert (public.minha_equipa()::text not like '%0000287a%'), 'sem ids';
  assert public.remover_membro_equipa('EQ_C'), 'remove C';
  assert not public.remover_membro_equipa('eq_dono'), 'não remove o dono';
end $$;
reset role;
do $$ begin
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000287a3'), 'C sem plano';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-0000000287a4');
do $$ begin
  perform public.entrar_equipa((select c from cod where n = 3));
  -- Membro sai; o dono não sai.
  assert public.sair_equipa((select id from public.teams)), 'D sai';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000287a1');
do $$ begin
  assert not public.sair_equipa((select id from public.teams)), 'dono não sai';
  -- Sem plano Equipa ativo não convida.
end $$;
reset role;
update public.subscriptions set estado = 'cancelada' where user_id = '00000000-0000-0000-0000-0000000287a1';
-- Com o plano do dono parado, ninguém entra (e o convite diz que o plano não está ativo).
insert into public.convites_equipa (codigo, team_id) select 'abcdefabcdef', id from public.teams where owner_id = '00000000-0000-0000-0000-0000000287a1';
select pg_temp.as_user('00000000-0000-0000-0000-0000000287a3');
do $$ begin
  assert (select not plano_ativo from public.ver_convite_equipa('abcdefabcdef')), 'convite diz plano inativo';
  assert pg_temp.erro($q$select public.entrar_equipa('abcdefabcdef')$q$) like 'P0001:plano%', 'não entra sem plano do dono';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000287a1');
do $$ begin
  assert pg_temp.erro($q$select public.criar_convite_equipa()$q$) like 'P0001:plano%', 'sem plano não convida';
  assert (public.minha_equipa() ->> 'plano_ativo')::boolean = false, 'plano inativo';
  assert public.apagar_minha_equipa(), 'apaga';
  assert public.minha_equipa() is null, 'apagada';
end $$;
reset role;
-- Anónimo: nada.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.erro($q$select public.ver_convite_equipa('000000000000')$q$) like '42501%', 'anon ver';
  assert pg_temp.erro($q$select public.entrar_equipa('000000000000')$q$) like '42501%', 'anon entrar';
end $$;
reset role;
rollback;
