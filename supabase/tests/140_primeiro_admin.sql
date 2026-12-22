-- Primeiro Super Admin: uma só vez; pilotos não chamam as funções.
\set ON_ERROR_STOP on

create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.fails(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000c7'), ('00000000-0000-0000-0000-0000000000c8'), ('00000000-0000-0000-0000-0000000000c9');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000c7', 'Diogo', 'M', '1990-01-01', 'diogo_m'),
  ('00000000-0000-0000-0000-0000000000c8', 'Outro', 'N', '1990-01-01', 'outro_n');

set local role authenticated;
do $$ begin
  assert pg_temp.fails($q$select public.criar_primeiro_super_admin('00000000-0000-0000-0000-0000000000c8', null)$q$);
  assert pg_temp.fails($q$select public.tentativa_primeiro_admin('00000000-0000-0000-0000-0000000000c8')$q$);
  assert not public.ha_super_admin();
end $$;
reset role;

set local role service_role;
do $$ declare i int;
begin
  -- 5 tentativas por hora; a 6.ª não.
  for i in 1..5 loop
    assert public.tentativa_primeiro_admin('00000000-0000-0000-0000-0000000000c7');
  end loop;
  assert not public.tentativa_primeiro_admin('00000000-0000-0000-0000-0000000000c7');
  -- O primeiro cria; o segundo já não.
  -- Sem perfil (registo por acabar): não cria e diz porquê.
  assert public.criar_primeiro_super_admin('00000000-0000-0000-0000-0000000000c9', null) = 'perfil';
  assert not public.ha_super_admin();
  assert public.criar_primeiro_super_admin('00000000-0000-0000-0000-0000000000c7', null) = 'ok';
  assert public.criar_primeiro_super_admin('00000000-0000-0000-0000-0000000000c8', null) = 'existe';
  assert public.ha_super_admin();
  assert (select count(*) from public.super_admins) = 1;
end $$;
reset role;
rollback;

select 'Primeiro Super Admin: todos os testes passaram' as resultado;
