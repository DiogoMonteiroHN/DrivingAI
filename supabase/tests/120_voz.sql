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
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000000e1'), ('00000000-0000-0000-0000-0000000000e2'),
  ('00000000-0000-0000-0000-0000000000e3'), ('00000000-0000-0000-0000-0000000000e4');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000e1', 'Pro', 'A', '1990-01-01', 'pro_a'),
  ('00000000-0000-0000-0000-0000000000e2', 'Dono', 'B', '1990-01-01', 'dono_b'),
  ('00000000-0000-0000-0000-0000000000e3', 'Membro', 'C', '1990-01-01', 'membro_c'),
  ('00000000-0000-0000-0000-0000000000e4', 'Gratis', 'D', '1990-01-01', 'gratis_d');
insert into public.subscriptions (user_id, fornecedor, estado, plano) values
  ('00000000-0000-0000-0000-0000000000e1', 'stripe', 'ativa', 'pro'),
  ('00000000-0000-0000-0000-0000000000e2', 'stripe', 'teste', 'equipa');
insert into public.teams (id, nome, owner_id) values
  ('00000000-0000-0000-0000-0000000000f9', 'Equipa V', '00000000-0000-0000-0000-0000000000e2');
insert into public.team_members (team_id, user_id, papel) values
  ('00000000-0000-0000-0000-0000000000f9', '00000000-0000-0000-0000-0000000000e2', 'dono'),
  ('00000000-0000-0000-0000-0000000000f9', '00000000-0000-0000-0000-0000000000e3', 'membro');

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
  -- Outro piloto tem o seu limite (o dono do plano Equipa, e um membro da equipa).
  perform public.pedir_voz('00000000-0000-0000-0000-0000000000e2');
  perform public.pedir_voz('00000000-0000-0000-0000-0000000000e3');
  -- Plano grátis: só as frases gravadas.
  assert pg_temp.fails($q$select public.pedir_voz('00000000-0000-0000-0000-0000000000e4')$q$);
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
