-- Super Admin → Países.
\set ON_ERROR_STOP on

-- Sessão com 2FA (aal2), como a do Super Admin.
create function pg_temp.as_user(u uuid) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal2')::text, true);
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
  assert pg_temp.fails('select 1 from public.country_waitlist'), 'piloto vê a lista de espera';
  assert not exists (select 1 from public.lista_espera_contagem()), 'piloto vê as contagens';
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
  assert (select por_avisar from public.lista_espera_contagem() where country = 'GB') = 1, 'lista de espera por avisar';
  assert (select por_avisar from public.lista_espera_contagem() where country = 'US') = 0, 'avisou outro país';
  assert (select count(*) from public.country_changes) = 1, 'alteração não registada';
  assert (select a_espera from public.lista_espera_contagem() where country = 'GB') = 1, 'contagem';
  assert pg_temp.fails('select email from public.country_waitlist'), 'o Super Admin vê os e-mails';
  -- Um país da UE sozinho: recusado; a zona inteira: sim.
  assert pg_temp.fails($q$select public.mudar_estado_pais('PT', 'fechado')$q$), 'fechou só Portugal';
  assert cardinality(public.mudar_estado_pais('ue', 'espera')) = 27, 'zona UE inteira';
  assert (select count(*) from public.countries where zone_id = 'ue' and estado = 'espera') = 27;
  assert pg_temp.fails($q$select public.mudar_estado_pais('XX', 'aberto')$q$), 'país desconhecido';
  assert pg_temp.fails($q$select public.mudar_estado_pais('GB', 'talvez')$q$), 'estado inválido';
end $$;
rollback;


-- ===================== Revisão independente (falham até corrigir) =====================

-- R1. 2FA obrigatório no Super Admin (COMO-TRABALHAMOS, Segurança): sessão só com aal1
-- não muda países nem lê a lista de espera. (O stub precisa de auth.jwt(), que lê
-- request.jwt.claims, como no Supabase; e pg_temp.as_user passa a pôr aal2 nos claims.)
begin;
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-00000000000a');
insert into public.country_waitlist (email, country) values ('a@exemplo.pt', 'GB');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
select set_config('request.jwt.claims',
  '{"sub":"00000000-0000-0000-0000-00000000000a","role":"authenticated","aal":"aal1"}', true);
do $$ begin
  assert pg_temp.fails($q$select public.mudar_estado_pais('GB', 'aberto')$q$),
    'Super Admin sem 2FA (aal1) abriu um país';
  assert pg_temp.fails('select 1 from public.country_waitlist'), 'Super Admin sem 2FA lê a lista de espera';
  assert not exists (select 1 from public.lista_espera_contagem()), 'Super Admin sem 2FA vê as contagens';
end $$;
reset role;
rollback;

-- R2. A UE abre e fecha inteira mesmo que um país da UE mude de zona (o plano deixa criar
-- e editar zonas). "Ser da UE" não pode depender só de zone_id = 'ue'.
begin;
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-00000000000a');
update public.countries set zone_id = 'lusofonia' where code = 'PT'; -- edição de zonas (servidor)
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert pg_temp.fails($q$select public.mudar_estado_pais('lusofonia', 'fechado')$q$)
    and (select estado from public.countries where code = 'PT') = 'aberto',
    'fechou Portugal sozinho (através de outra zona)';
  assert pg_temp.fails($q$select public.mudar_estado_pais('PT', 'fechado')$q$),
    'fechou Portugal sozinho (fora da zona ue)';
end $$;
reset role;
rollback;

-- R3. Registo de alterações imutável e com autor mesmo depois de apagar a conta do admin.
begin;
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-00000000000a');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
select public.mudar_estado_pais('GB', 'aberto');
reset role;
delete from public.profiles where id = '00000000-0000-0000-0000-00000000000a';
do $$ begin
  assert (select feito_por from public.country_changes) = '00000000-0000-0000-0000-00000000000a',
    'registo perdeu quem abriu (on delete set null)';
end $$;
set local role service_role;
do $$ begin
  assert pg_temp.fails($q$update public.country_changes set estado = 'fechado'$q$), 'registo alterável';
  assert pg_temp.fails($q$delete from public.country_changes$q$), 'registo apagável';
end $$;
reset role;
rollback;

-- R4. Fechar o país antes de o e-mail sair: ninguém recebe "já abrimos" de um país fechado.
begin;
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-00000000000a');
insert into public.country_waitlist (email, country) values ('a@exemplo.pt', 'GB');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
select public.mudar_estado_pais('GB', 'aberto');
select public.mudar_estado_pais('GB', 'fechado');
reset role;
do $$ begin
  assert (select avisar_em from public.country_waitlist where country = 'GB') is null,
    'país fechado continua marcado para avisar';
end $$;
rollback;

-- R5. Quem tem morada num país que fechou continua a poder corrigir a rua. Desde
-- 20261220025100 o país não vai no pedido (o piloto já não o muda; corrigir-morada não o envia).
begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000c1');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
  values ('00000000-0000-0000-0000-0000000000c1', 'C', 'C', '1990-01-01', 'piloto_br');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
  values ('00000000-0000-0000-0000-0000000000c1', 'Rua A', '1', '01001-000', 'São Paulo', 'SP', 'BR');
update public.countries set estado = 'fechado' where zone_id = 'lusofonia';
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c1');
do $$ begin
  assert not pg_temp.fails($q$update public.addresses set rua = 'Rua B'
    where user_id = '00000000-0000-0000-0000-0000000000c1'$q$),
    'morada num país fechado ficou impossível de corrigir';
  begin
    update public.addresses set pais = 'BR' where user_id = '00000000-0000-0000-0000-0000000000c1';
    raise exception 'o piloto ainda consegue escrever o país da morada';
  exception when insufficient_privilege then null;  -- 42501: sem permissão (não outra falha)
  end;
end $$;
reset role;
rollback;

-- R6. A lista de espera mostra quantos esperam (PLANO §4.21), não os e-mails.
begin;
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-00000000000a');
insert into public.country_waitlist (email, country) values ('a@exemplo.pt', 'GB');
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');
do $$ begin
  assert pg_temp.fails($q$select email from public.country_waitlist$q$), 'Super Admin lê os e-mails da lista de espera';
end $$;
reset role;
rollback;

select 'Super Admin: todos os testes passaram' as resultado;
