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
-- O código do erro (para não passar por outro motivo).
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.sqlstate(text) to public;

begin;
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000000e1'), ('00000000-0000-0000-0000-0000000000e2'),
  ('00000000-0000-0000-0000-0000000000e3'), ('00000000-0000-0000-0000-0000000000e4'),
  ('00000000-0000-0000-0000-0000000000e5'), ('00000000-0000-0000-0000-0000000000e6');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000e1', 'Pro', 'A', '1990-01-01', 'pro_a'),
  ('00000000-0000-0000-0000-0000000000e2', 'Dono', 'B', '1990-01-01', 'dono_b'),
  ('00000000-0000-0000-0000-0000000000e3', 'Membro', 'C', '1990-01-01', 'membro_c'),
  ('00000000-0000-0000-0000-0000000000e4', 'Gratis', 'D', '1990-01-01', 'gratis_d'),
  ('00000000-0000-0000-0000-0000000000e5', 'Extra', 'E', '1990-01-01', 'extra_e'),
  ('00000000-0000-0000-0000-0000000000e6', 'Colega', 'F', '1990-01-01', 'colega_f');
insert into public.subscriptions (user_id, fornecedor, estado, plano) values
  ('00000000-0000-0000-0000-0000000000e1', 'stripe', 'ativa', 'pro'),
  ('00000000-0000-0000-0000-0000000000e2', 'stripe', 'teste', 'equipa');
-- Equipa V: 2 lugares pagos; o 3.º membro (e5) não conta. Equipa W: o dono (e1) só tem Pro.
insert into public.teams (id, nome, owner_id, lugares) values
  ('00000000-0000-0000-0000-0000000000f9', 'Equipa V', '00000000-0000-0000-0000-0000000000e2', 2),
  ('00000000-0000-0000-0000-0000000000f8', 'Equipa W', '00000000-0000-0000-0000-0000000000e1', 5);
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-0000-0000-0000000000f9', '00000000-0000-0000-0000-0000000000e2', 'dono', now() - interval '3 days'),
  ('00000000-0000-0000-0000-0000000000f9', '00000000-0000-0000-0000-0000000000e3', 'membro', now() - interval '2 days'),
  ('00000000-0000-0000-0000-0000000000f9', '00000000-0000-0000-0000-0000000000e5', 'membro', now() - interval '1 day'),
  ('00000000-0000-0000-0000-0000000000f8', '00000000-0000-0000-0000-0000000000e1', 'dono', now()),
  ('00000000-0000-0000-0000-0000000000f8', '00000000-0000-0000-0000-0000000000e6', 'membro', now());

-- Um piloto (authenticated) não chama as funções dos limites.
set local role authenticated;
do $$ begin
  assert pg_temp.fails($q$select public.pedir_voz('00000000-0000-0000-0000-0000000000e1')$q$);
  assert pg_temp.fails($q$select public.gastar_voz('00000000-0000-0000-0000-0000000000e1', 10)$q$);
  assert pg_temp.fails($q$select public.tem_plano_pago('00000000-0000-0000-0000-0000000000e1')$q$);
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
  -- Outro piloto tem o seu limite (o dono do plano Equipa, e um membro da equipa).
  assert public.pedir_voz('00000000-0000-0000-0000-0000000000e2') = 'ok';
  assert public.pedir_voz('00000000-0000-0000-0000-0000000000e3') = 'ok';
  -- Plano grátis: só as frases gravadas (responde 'plano').
  assert public.pedir_voz('00000000-0000-0000-0000-0000000000e4') = 'plano';
  -- Além dos lugares pagos da equipa: não conta.
  assert public.pedir_voz('00000000-0000-0000-0000-0000000000e5') = 'plano';
  -- Membro de uma equipa cujo dono só tem Pro: não conta.
  assert public.pedir_voz('00000000-0000-0000-0000-0000000000e6') = 'plano';
  -- Sem plano também tem o limite por minuto (antes do plano): o 31.º pedido é LR429.
  for i in 1..29 loop
    perform public.pedir_voz('00000000-0000-0000-0000-0000000000e4');
  end loop;
  assert pg_temp.sqlstate($q$select public.pedir_voz('00000000-0000-0000-0000-0000000000e4')$q$) = 'LR429';
  -- Caracteres por dia: 10 000.
  perform public.gastar_voz('00000000-0000-0000-0000-0000000000e1', 1000);
  for i in 1..9 loop
    perform public.gastar_voz('00000000-0000-0000-0000-0000000000e1', 1000);
  end loop;
  assert pg_temp.fails($q$select public.gastar_voz('00000000-0000-0000-0000-0000000000e1', 1)$q$);
  -- Pedidos estranhos.
  assert pg_temp.fails($q$select public.gastar_voz('00000000-0000-0000-0000-0000000000e2', 0)$q$);
  assert pg_temp.fails($q$select public.gastar_voz('00000000-0000-0000-0000-0000000000e2', 5000)$q$);
  assert pg_temp.fails($q$select public.pedir_voz(null)$q$);
end $$;
reset role;
-- Quem sai da equipa perde a voz da ElevenLabs; uma subscrição cancelada também.
update public.team_members set left_at = now() where user_id = '00000000-0000-0000-0000-0000000000e3';
update public.subscriptions set estado = 'cancelada' where user_id = '00000000-0000-0000-0000-0000000000e1';
set local role service_role;
do $$ begin
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000000e3');
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000000e1');
  assert public.tem_plano_pago('00000000-0000-0000-0000-0000000000e2');
end $$;
reset role;
-- O bucket da cache é privado.
do $$ begin
  assert (select not public from storage.buckets where id = 'voz-cache');
end $$;
rollback;

select 'Voz: todos os testes passaram' as resultado;
