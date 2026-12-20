-- Voz da ElevenLabs: limites só pelo servidor; pilotos não chamam as funções.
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
-- Um piloto (authenticated) não chama as funções dos limites.
set local role authenticated;
do $$ begin
  assert pg_temp.fails($q$select public.pedir_voz('00000000-0000-0000-0000-0000000000e1')$q$);
  assert pg_temp.fails($q$select public.gastar_voz('00000000-0000-0000-0000-0000000000e1', 10)$q$);
end $$;
reset role;

set local role service_role;
do $$
declare i int;
begin
  -- 30 pedidos por minuto passam; o 31.º não.
  for i in 1..30 loop
    perform public.pedir_voz('00000000-0000-0000-0000-0000000000e1');
  end loop;
  assert pg_temp.fails($q$select public.pedir_voz('00000000-0000-0000-0000-0000000000e1')$q$);
  -- Outro piloto tem o seu limite.
  perform public.pedir_voz('00000000-0000-0000-0000-0000000000e2');
  -- Caracteres por dia: 20 000.
  perform public.gastar_voz('00000000-0000-0000-0000-0000000000e1', 1000);
  for i in 1..19 loop
    perform public.gastar_voz('00000000-0000-0000-0000-0000000000e1', 1000);
  end loop;
  assert pg_temp.fails($q$select public.gastar_voz('00000000-0000-0000-0000-0000000000e1', 1)$q$);
  -- Pedidos estranhos.
  assert pg_temp.fails($q$select public.gastar_voz('00000000-0000-0000-0000-0000000000e2', 0)$q$);
  assert pg_temp.fails($q$select public.gastar_voz('00000000-0000-0000-0000-0000000000e2', 5000)$q$);
  assert pg_temp.fails($q$select public.pedir_voz(null)$q$);
end $$;
reset role;
-- O bucket da cache é privado.
do $$ begin
  assert (select not public from storage.buckets where id = 'voz-cache');
end $$;
rollback;

select 'Voz: todos os testes passaram' as resultado;
