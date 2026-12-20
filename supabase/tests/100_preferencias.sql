-- Preferências do piloto: só o próprio; só o formato que a app escreve.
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
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000b1'), ('00000000-0000-0000-0000-0000000000b2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000b1', 'Eva', 'M', '1990-01-01', 'eva_m'),
  ('00000000-0000-0000-0000-0000000000b2', 'Rui', 'N', '1990-01-01', 'rui_n');

select pg_temp.as_user('00000000-0000-0000-0000-0000000000b1');
do $$ begin
  -- Como a app: upsert do texto.
  insert into public.driver_prefs (texto) values (E'versao=1\nquando=antes\ncalados=pneus,velocidade-curva\nvoz_volume=55\n')
    on conflict (user_id) do update set texto = excluded.texto;
  insert into public.driver_prefs (texto) values (E'versao=1\nvoz_volume=60\n')
    on conflict (user_id) do update set texto = excluded.texto;
  assert (select texto from public.driver_prefs) = E'versao=1\nvoz_volume=60\n';
  assert public.minhas_preferencias() = E'versao=1\nvoz_volume=60\n';
  -- Fora do formato: recusado (maiúsculas, espaços, outros caracteres, enorme).
  assert pg_temp.fails($q$update public.driver_prefs set texto = 'Versao=1'$q$);
  assert pg_temp.fails($q$update public.driver_prefs set texto = '<script>'$q$);
  assert pg_temp.fails($q$update public.driver_prefs set texto = repeat('a', 4097)$q$);
  -- A data é a do servidor.
  update public.driver_prefs set atualizado_em = '2000-01-01';
  assert (select atualizado_em from public.driver_prefs) > '2020-01-01';
  -- Não escreve as de outro piloto.
  assert pg_temp.fails($q$insert into public.driver_prefs (user_id, texto) values ('00000000-0000-0000-0000-0000000000b2', 'x')$q$);
end $$;
reset role;

select pg_temp.as_user('00000000-0000-0000-0000-0000000000b2');
do $$ begin
  assert (select count(*) from public.driver_prefs) = 0, 'vê as de outro piloto';
  assert public.minhas_preferencias() is null;
  update public.driver_prefs set texto = 'x';
  delete from public.driver_prefs;
end $$;
reset role;
do $$ begin
  assert (select texto from public.driver_prefs where user_id = '00000000-0000-0000-0000-0000000000b1') = E'versao=1\nvoz_volume=60\n',
    'outro piloto mudou ou apagou';
end $$;
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails('select * from public.driver_prefs');
end $$;
reset role;
rollback;

select 'Preferências: todos os testes passaram' as resultado;
