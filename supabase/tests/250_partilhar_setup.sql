-- Partilhar o setup de uma volta (passo 2.8), como o site faz com a sessão do piloto: ler o
-- setup privado da volta, criar o setup público (o tempo vem da volta), outro piloto copia,
-- avalia, muda e retira a nota; o autor não avalia o seu e retira o setup.
\set ON_ERROR_STOP on

create function pg_temp.recusado(q text) returns boolean language plpgsql as $$
begin
  execute q;
  return false;
exception when insufficient_privilege or check_violation then
  return true;
end $$;
grant execute on function pg_temp.recusado(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000b1'), ('00000000-0000-0000-0000-0000000000b2');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000b1', 'Autor', 'A', '1990-01-01', 'autor_a'),
  ('00000000-0000-0000-0000-0000000000b2', 'Outro', 'O', '1990-01-01', 'outro_b');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000000e1', '00000000-0000-0000-0000-0000000000b1', 'f1-25', 2026, 'pista:5', 'F1 2026', 'corrida');

-- O autor: a volta chega com o setup (como a app) e partilha-o.
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000b1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000b1"}', true);
end $$;
set local role authenticated;
insert into public.laps (id, session_id, numero, tempo_ms, valida, setup) values
  ('00000000-0000-0000-0000-0000000000f1', '00000000-0000-0000-0000-0000000000e1', 4, 91234, true,
   '{"asa_frente": 30, "pneus_psi": {"te": 22.5}}');
insert into public.public_setups (id, jogo, carro, pista, condicao, tipo, valores, lap_id)
  select '00000000-0000-0000-0000-0000000000c1', s.jogo, s.carro, s.pista, 'seco', 'corrida', ls.setup, ls.lap_id
    from public.lap_setups ls join public.laps l on l.id = ls.lap_id join public.sessions s on s.id = l.session_id
   where ls.lap_id = '00000000-0000-0000-0000-0000000000f1';
do $$ begin
  assert (select tempo_ms from public.public_setups) = 91234, 'o tempo vem da volta';
  assert (select valores ->> 'asa_frente' from public.public_setups) = '30', 'os valores vêm do setup da volta';
  assert (select public.nome_publico('00000000-0000-0000-0000-0000000000b1')) = 'autor_a', 'nome público visível';
  assert pg_temp.recusado($q$insert into public.setup_ratings (setup_id, nota) values
    ('00000000-0000-0000-0000-0000000000c1', 5)$q$), 'o autor não avalia o seu';
end $$;
select public.copiar_setup('00000000-0000-0000-0000-0000000000c1');
do $$ begin
  assert (select copias from public.public_setups) = 0, 'a cópia do próprio não conta';
end $$;
reset role;

-- Outro piloto: não lê o setup privado; avalia só depois de copiar; muda e retira a nota.
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000b2', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000b2"}', true);
end $$;
set local role authenticated;
do $$ begin
  assert (select count(*) from public.lap_setups) = 0, 'o setup da volta é privado';
  assert pg_temp.recusado($q$insert into public.setup_ratings (setup_id, nota) values
    ('00000000-0000-0000-0000-0000000000c1', 4)$q$), 'sem copiar não avalia';
  delete from public.public_setups where id = '00000000-0000-0000-0000-0000000000c1';
  assert (select count(*) from public.public_setups) = 1, 'apagar o de outro não faz nada';
end $$;
select public.copiar_setup('00000000-0000-0000-0000-0000000000c1');
select public.copiar_setup('00000000-0000-0000-0000-0000000000c1');
insert into public.setup_ratings (setup_id, nota) values ('00000000-0000-0000-0000-0000000000c1', 4);
-- Mudar a nota como o site faz (update só da nota).
update public.setup_ratings set nota = 2 where setup_id = '00000000-0000-0000-0000-0000000000c1';
do $$ begin
  assert (select copias from public.public_setups) = 1, 'conta uma cópia por piloto';
  assert (select (avaliacoes, avaliacao_media) from public.public_setups) = (1, 2.00::numeric), 'média com a nota nova';
end $$;
delete from public.setup_ratings where setup_id = '00000000-0000-0000-0000-0000000000c1';
do $$ begin
  assert (select avaliacoes from public.public_setups) = 0, 'nota retirada';
end $$;
reset role;

-- O autor retira o setup da biblioteca; a volta e o setup privado ficam.
do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000b1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000b1"}', true);
end $$;
set local role authenticated;
delete from public.public_setups where id = '00000000-0000-0000-0000-0000000000c1';
do $$ begin
  assert (select count(*) from public.public_setups) = 0, 'retirado';
  assert (select count(*) from public.lap_setups) = 1, 'o setup da volta fica na conta';
end $$;
reset role;
rollback;

select 'Partilhar setup: todos os testes passaram' as resultado;
