-- Setups partilhados conferidos pelas regras do jogo (2.8): parâmetros do jogo e limites
-- medidos; os antigos ficam "por verificar"; jogo sem regras também.
\set ON_ERROR_STOP on

create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.erro(text) to public;

begin;
insert into auth.users (id) values ('00000000-0000-0000-0000-0000000000c1');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000000c1', 'Autor', 'C', '1990-01-01', 'autor_c');

-- Um setup "antigo" (partilhado antes disto): sem o gatilho, como estava.
alter table public.public_setups disable trigger public_setups_regras;
insert into public.public_setups (id, user_id, jogo, carro, pista, condicao, tipo, valores) values
  ('00000000-0000-0000-0000-00000000a0a1', '00000000-0000-0000-0000-0000000000c1', 'f1-25', 'F1', 'pista:5', 'seco', 'corrida',
   '{"asa_inventada": 99}');
alter table public.public_setups enable trigger public_setups_regras;

do $$ begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000c1', true);
  perform set_config('request.jwt.claims', '{"sub":"00000000-0000-0000-0000-0000000000c1"}', true);
end $$;
set local role authenticated;
do $$
declare
  q text := $q$insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores)
                values ('%s', 'F1', 'pista:5', 'seco', 'corrida', '%s')$q$;
begin
  -- Todos leem os parâmetros de cada jogo.
  assert (select count(*) from public.regras_parametros where jogo = 'f1-25') = 23;

  -- Parâmetros do jogo (com as pressões em pneus_psi): passa, marcado "sem limites" (por medir).
  execute format(q, 'f1-25', '{"asa_frente": 30, "combustivel": 10.5, "pneus_psi": {"te": 22.5, "fd": 23}}');
  assert (select verificacao from public.public_setups where valores ? 'combustivel') = 'sem_limites';

  -- Recusados: parâmetro que o jogo não tem, roda desconhecida, valor que não é número,
  -- booleano, pneus_psi que não é objeto, setup vazio.
  assert pg_temp.erro(format(q, 'f1-25', '{"asa_frente": 30, "turbo": 1}')) = '23514', 'parâmetro desconhecido';
  assert pg_temp.erro(format(q, 'f1-25', '{"pneus_psi": {"xx": 22}}')) = '23514', 'roda desconhecida';
  assert pg_temp.erro(format(q, 'f1-25', '{"asa_frente": true}')) = '23514', 'booleano';
  assert pg_temp.erro(format(q, 'f1-25', '{"pneus_psi": 22}')) = '23514', 'pneus_psi escalar';
  assert pg_temp.erro(format(q, 'f1-25', '{}')) = '23514', 'vazio';
  assert pg_temp.erro(format(q, 'f1-25', '{"pressao_pneu_frente_esq": 22}')) is null,
    'a pressão também pode vir com o id das regras';

  -- O autor não escolhe a marca.
  assert pg_temp.erro($u$update public.public_setups set verificacao = 'regras'$u$) = '42501', 'sem permissão';

  -- Jogo sem regras: passa, "por verificar".
  execute format(q, 'iracing', '{"qualquer_coisa": 1}');
  assert (select verificacao from public.public_setups where jogo = 'iracing') = 'por_verificar';

  -- O antigo continua como estava, "por verificar".
  assert (select verificacao from public.public_setups where id = '00000000-0000-0000-0000-00000000a0a1') = 'por_verificar';
  -- Se o autor lhe mudar os valores, é conferido como os novos.
  assert pg_temp.erro($u$update public.public_setups set valores = '{"asa_inventada": 98}'
                        where id = '00000000-0000-0000-0000-00000000a0a1'$u$) = '23514';
  update public.public_setups set valores = '{"asa_frente": 25}' where id = '00000000-0000-0000-0000-00000000a0a1';
  assert (select verificacao from public.public_setups where id = '00000000-0000-0000-0000-00000000a0a1') = 'sem_limites';
end $$;
reset role;

-- Quando houver limites medidos: fora deles ou do passo, recusado; dentro, "regras".
update public.regras_parametros set minimo = 0, maximo = 50, passo = 1 where jogo = 'f1-25';
set local role authenticated;
do $$
declare
  q text := $q$insert into public.public_setups (jogo, carro, pista, condicao, tipo, valores)
                values ('f1-25', 'F1', 'pista:9', 'seco', 'corrida', '%s')$q$;
begin
  assert pg_temp.erro(format(q, '{"asa_frente": 51}')) = '23514', 'acima do máximo';
  assert pg_temp.erro(format(q, '{"asa_frente": 20.5}')) = '23514', 'fora do passo';
  assert pg_temp.erro(format(q, '{"pneus_psi": {"te": -1}}')) = '23514', 'pressão abaixo do mínimo';
  execute format(q, '{"asa_frente": 20, "pneus_psi": {"te": 22}}');
  assert (select verificacao from public.public_setups where pista = 'pista:9') = 'regras';
end $$;
reset role;

-- Sem sessão: lê os parâmetros e a marca, não escreve nos parâmetros.
set local role anon;
do $$ begin
  assert (select count(*) from public.regras_parametros) >= 23;
  assert (select count(*) from public.public_setups where verificacao is not null) >= 1;
  assert pg_temp.erro($i$insert into public.regras_parametros (jogo, parametro) values ('f1-25', 'x')$i$) = '42501';
end $$;
reset role;
rollback;

select 'Setups pelas regras: todos os testes passaram' as resultado;
