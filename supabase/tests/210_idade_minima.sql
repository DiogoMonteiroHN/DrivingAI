-- Idade mínima (16 anos) no perfil, também na escrita direta.
\set ON_ERROR_STOP on

create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when check_violation then
  return true;
end $$;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000f1'), ('00000000-0000-0000-0000-0000000000f2');
do $$ begin
  assert pg_temp.fails(format($q$insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
    values ('00000000-0000-0000-0000-0000000000f1', 'Jovem', 'J', %L, 'jovem_j')$q$,
    (current_date - interval '15 years')::date)), 'com 15 anos não';
  -- No dia em que faz 16, já pode.
  insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
  values ('00000000-0000-0000-0000-0000000000f2', 'Feito', 'F', (current_date - interval '16 years')::date, 'feito_f');
  assert pg_temp.fails($q$update public.profiles set data_nascimento = current_date - 100
    where id = '00000000-0000-0000-0000-0000000000f2'$q$), 'mudar para menor também não';
end $$;
rollback;

select 'Idade mínima: todos os testes passaram' as resultado;
