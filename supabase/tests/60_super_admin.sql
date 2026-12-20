-- Super Admin → Países.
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
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-00000000000a');
insert into public.country_waitlist (email, country) values ('a@exemplo.pt', 'GB'), ('b@exemplo.pt', 'US');

-- Piloto normal: não muda nada nem lê a lista de espera.
select pg_temp.as_user('00000000-0000-0000-0000-00000000000b');
do $$ begin
  assert pg_temp.fails($q$select public.mudar_estado_pais('GB', 'aberto')$q$), 'piloto abriu um país';
  assert not exists (select 1 from public.country_waitlist), 'piloto vê a lista de espera';
  assert pg_temp.fails($q$update public.countries set estado = 'aberto' where code = 'GB'$q$)
    or (select estado from public.countries where code = 'GB') = 'fechado', 'piloto mudou países';
  assert pg_temp.fails($q$insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-00000000000b')$q$),
    'piloto fez-se Super Admin';
end $$;
reset role;

select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.fails($q$select public.mudar_estado_pais('GB', 'aberto')$q$), 'anónimo chamou';
end $$;
reset role;

-- Super Admin: abre o Reino Unido (fora da UE), marca a lista de espera, regista quem.
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert public.mudar_estado_pais('GB', 'aberto') = array['GB']::char(2)[];
  assert (select estado from public.countries where code = 'GB') = 'aberto';
  assert (select aberto_por from public.countries where code = 'GB') = '00000000-0000-0000-0000-00000000000a';
  assert (select avisar_em from public.country_waitlist where country = 'GB') is not null, 'lista de espera por avisar';
  assert (select avisar_em from public.country_waitlist where country = 'US') is null, 'avisou outro país';
  assert (select count(*) from public.country_changes) = 1, 'alteração não registada';
  -- Um país da UE sozinho: recusado; a zona inteira: sim.
  assert pg_temp.fails($q$select public.mudar_estado_pais('PT', 'fechado')$q$), 'fechou só Portugal';
  assert cardinality(public.mudar_estado_pais('ue', 'espera')) = 27, 'zona UE inteira';
  assert (select count(*) from public.countries where zone_id = 'ue' and estado = 'espera') = 27;
  assert pg_temp.fails($q$select public.mudar_estado_pais('XX', 'aberto')$q$), 'país desconhecido';
  assert pg_temp.fails($q$select public.mudar_estado_pais('GB', 'talvez')$q$), 'estado inválido';
end $$;
rollback;

select 'Super Admin: todos os testes passaram' as resultado;
