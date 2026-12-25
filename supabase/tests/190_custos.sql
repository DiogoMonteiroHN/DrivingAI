-- Custos por piloto (passo 2.5): só o Super Admin com 2FA vê; a voz fica registada por dia.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal2') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.fails(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when others then
  return true;
end $$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.fails(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000000c1'), ('00000000-0000-0000-0000-0000000000c2'),
  ('00000000-0000-0000-0000-0000000000c3');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000c1', 'Admin', 'A', '1990-01-01', 'admin_c'),
  ('00000000-0000-0000-0000-0000000000c2', 'Piloto', 'B', '1990-01-01', 'piloto_c'),
  ('00000000-0000-0000-0000-0000000000c3', 'Calado', 'C', '1990-01-01', 'calado_c');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000000c1');

-- O piloto c2: uma sessão com 2 voltas, 3 MB no Storage e 1500 caracteres de voz.
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000000d1', '00000000-0000-0000-0000-0000000000c2',
   'f1-25', 2026, 'pista:5', 'f1', 'treino');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-0000000000d1', '00000000-0000-0000-0000-0000000000c2', 1, 80000, true),
  ('00000000-0000-0000-0000-0000000000d1', '00000000-0000-0000-0000-0000000000c2', 2, 81000, true);
insert into storage.objects (bucket_id, name, owner, metadata) values
  ('laps', '00000000-0000-0000-0000-0000000000c2/00000000-0000-0000-0000-0000000000d1/1.zst',
   '00000000-0000-0000-0000-0000000000c2', '{"size": 1000000}'),
  ('laps', '00000000-0000-0000-0000-0000000000c2/00000000-0000-0000-0000-0000000000d1/2.zst',
   '00000000-0000-0000-0000-0000000000c2', '{"size": 2000000}');
-- Conversas por voz no debrief: duas acertadas do c2; uma do c3 por acertar (ainda não é custo).
insert into public.debrief_chamadas (user_id, lingua, estado, mes, prazo, segundos_reservados, eur_reservados, segundos, custo_eur, aviso_versao, aviso_em)
select ('00000000-0000-0000-0000-0000000000' || quem)::uuid, 'pt-PT', estado, date_trunc('month', now() at time zone 'utc')::date, now(), 600, 1.1, segundos, eur, '1', now()
from (values ('c2', 'liquidada', 120, 0.25), ('c2', 'liquidada', 60, 0.1), ('c2', 'sem_efeito', 0, 0), ('c3', 'terminada', null, null)) x (quem, estado, segundos, eur);
set local role service_role;
select public.gastar_voz('00000000-0000-0000-0000-0000000000c2', 1000);
select public.gastar_voz('00000000-0000-0000-0000-0000000000c2', 500);
reset role;

do $$ begin
  assert (select caracteres from public.uso_voz
    where user_id = '00000000-0000-0000-0000-0000000000c2') = 1500;
end $$;

-- Super Admin com 2FA: sem preços, só o uso.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c1');
do $$
declare r record;
begin
  select * into strict r from public.custos_por_piloto(current_date - 30, current_date)
    where user_id = '00000000-0000-0000-0000-0000000000c2';
  assert r.sessoes = 1 and r.voltas = 2 and r.bytes = 3000000 and r.caracteres_voz = 1500;
  assert r.eur_armazenamento is null and r.eur_voz is null, 'sem preço, sem custo';
  assert r.segundos_chamada = 180 and r.eur_chamada = 0.35, format('conversas por voz: %s', r);
  assert not exists (select 1 from public.custos_por_piloto(current_date - 30, current_date)
    where user_id = '00000000-0000-0000-0000-0000000000c3'), 'sem uso, não aparece';
  -- Com preços: 0,02 €/GB/mês e 0,30 € por 1000 caracteres.
  perform public.definir_precos_custos(0.02, 0.30);
  select * into strict r from public.custos_por_piloto(current_date - 30, current_date)
    where user_id = '00000000-0000-0000-0000-0000000000c2';
  assert r.eur_armazenamento = 0.0001 and r.eur_voz = 0.45, format('%s', r);
  -- Período fora: sem sessões nem voz (o espaço é o de agora).
  select * into strict r from public.custos_por_piloto(current_date - 400, current_date - 300)
    where user_id = '00000000-0000-0000-0000-0000000000c2';
  assert r.sessoes = 0 and r.caracteres_voz = 0 and r.bytes = 3000000 and r.segundos_chamada = 0 and r.eur_chamada = 0;
  assert pg_temp.fails($q$select * from public.custos_por_piloto(current_date, current_date - 1)$q$);
  assert pg_temp.fails($q$select * from public.custos_por_piloto(current_date - 366, current_date)$q$);
  assert not pg_temp.fails($q$select * from public.custos_por_piloto(current_date - 365, current_date)$q$);
  assert pg_temp.fails($q$select public.definir_precos_custos(-1, null)$q$);
  assert (select eur_por_mil_caracteres from public.custos_precos) = 0.30;
end $$;
reset role;

-- Sem 2FA, ou outro piloto: recusado, e não lê os preços nem o uso.
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c1', 'aal1');
do $$ begin
  assert pg_temp.fails($q$select * from public.custos_por_piloto(current_date - 30, current_date)$q$);
  assert pg_temp.fails($q$select public.definir_precos_custos(1, 1)$q$);
  assert (select count(*) from public.custos_precos) = 0;
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000000c2');
do $$ begin
  assert pg_temp.fails($q$select * from public.custos_por_piloto(current_date - 30, current_date)$q$);
  assert pg_temp.fails($q$select * from public.uso_voz$q$);
  assert pg_temp.fails($q$select public.gastar_voz('00000000-0000-0000-0000-0000000000c2', 10)$q$);
end $$;
reset role;
rollback;

select 'Custos por piloto: todos os testes passaram' as resultado;
