-- Marcar a morada como validada: só o servidor, e só a morada exata que foi validada.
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
-- Morada da Carla (fixture de 10_rls.sql), ainda não validada.
update public.addresses set rua = 'Rua A', numero = '1', complemento = null, codigo_postal = '8500-000',
  localidade = 'Portimão', regiao = 'Faro', pais = 'PT', validada_em = null, fonte = 'manual'
  where user_id = '00000000-0000-0000-0000-00000000000c';
do $$
declare
  v jsonb := '{"rua":"Rua A","numero":"1","codigo_postal":"8500-000","localidade":"Portimão","regiao":"Faro","pais":"PT"}';
begin
  -- O piloto não a pode chamar.
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-00000000000c', true);
  execute 'set local role authenticated';
  assert pg_temp.fails($q$select public.marcar_morada_validada('00000000-0000-0000-0000-00000000000c', '{}', 'photon')$q$),
    'o piloto marcou a própria morada como validada';
  execute 'reset role';
  -- O piloto mudou a morada entretanto: não marca.
  update public.addresses set rua = 'Rua Falsa' where user_id = '00000000-0000-0000-0000-00000000000c';
  assert not public.marcar_morada_validada('00000000-0000-0000-0000-00000000000c', v, 'photon'),
    'marcou uma morada diferente da validada';
  assert (select validada_em from public.addresses where user_id = '00000000-0000-0000-0000-00000000000c') is null;
  -- A mesma morada: marca, uma vez.
  update public.addresses set rua = 'Rua A' where user_id = '00000000-0000-0000-0000-00000000000c';
  assert public.marcar_morada_validada('00000000-0000-0000-0000-00000000000c', v, 'photon'), 'não marcou';
  assert (select fonte from public.addresses where user_id = '00000000-0000-0000-0000-00000000000c') = 'photon';
  assert not public.marcar_morada_validada('00000000-0000-0000-0000-00000000000c', v, 'photon'), 'marcou duas vezes';
  assert pg_temp.fails($q$select public.marcar_morada_validada('00000000-0000-0000-0000-00000000000c', '{}', 'manual')$q$),
    'fonte inválida aceite';
end $$;
rollback;

select 'Registo: todos os testes passaram' as resultado;
