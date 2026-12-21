-- Campeonatos por região (4.8): a região da morada só conta se bater com a lista oficial;
-- só entra quem tem a morada no país e na região; a região fica guardada ao entrar; com
-- menos de 5 participantes cada um só se vê a si; o Super Admin cria e vê só contagens.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal1') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.sqlstate(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate;
end $$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.sqlstate(text) to public;

-- Normalização e lista (sem sessão de utilizador: como o servidor).
do $$ begin
  assert public.regiao_de('PT', 'Braga') = '03', 'Braga';
  assert public.regiao_de('pt', '  distrito de  BRAGANÇA ') = '04', 'distrito de Bragança';
  assert public.regiao_de('PT', 'Évora') = '07' and public.regiao_de('PT', 'evora') = '07', 'acentos';
  assert public.regiao_de('PT', 'E' || chr(769) || 'vora') = '07', 'acento à parte (NFD)';
  assert public.regiao_de('PT', 'Região Autónoma dos Açores') = '20', 'Açores';
  assert public.regiao_de('PT', 'Algarve') = '08', 'Algarve = Faro';
  assert public.regiao_de('PT', 'Grande Lisboa') is null, 'não bate';
  assert public.regiao_de('PT', 'Madrid') is null, 'de outro país';
  assert public.regiao_de('ES', 'provincia de León') = 'LE', 'León';
  assert public.regiao_de('ES', 'La Coruña') = 'C', 'sinónimo ES';
  assert public.regiao_de('BR', 'SP') = 'SP' and public.regiao_de('BR', 'Estado de São Paulo') = 'SP', 'UF';
  assert public.regiao_de('BR', 'Distrito Federal') = 'DF', 'DF';
  assert public.regiao_de('FR', 'Paris') is null, 'outros países: em preparação';
  assert public.regiao_de('PT', null) is null and public.regiao_de('PT', '  ') is null, 'vazio';
  assert (select count(*) from public.regioes where pais = 'PT') = 20, 'PT 20';
  assert (select count(*) from public.regioes where pais = 'ES') = 52, 'ES 52';
  assert (select count(*) from public.regioes where pais = 'BR') = 27, 'BR 27';
end $$;
-- Nenhuma forma de escrever bate com duas regiões do mesmo país.
do $$ begin
  assert not exists (
    select 1 from (
      select r.pais, public.normalizar_regiao(x) as n
      from public.regioes r, unnest(r.sinonimos || r.nome) as x
      group by 1, 2 having count(distinct r.codigo) > 1
    ) d
  ), 'formas ambíguas';
end $$;

begin;
-- R1..R6: Braga (R6 escreve "distrito de braga"); L1: Lisboa; Z: sem região; X: Braga mas FR;
-- S: super admin.
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000315a1'), ('00000000-0000-0000-0000-0000000315a2'),
  ('00000000-0000-0000-0000-0000000315a3'), ('00000000-0000-0000-0000-0000000315a4'),
  ('00000000-0000-0000-0000-0000000315a5'), ('00000000-0000-0000-0000-0000000315a6'),
  ('00000000-0000-0000-0000-0000000315b1'), ('00000000-0000-0000-0000-0000000315b2'),
  ('00000000-0000-0000-0000-0000000315b3'), ('00000000-0000-0000-0000-0000000315b9');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000315a1', 'R1', 'R', '1990-01-01', 'rg_1'),
  ('00000000-0000-0000-0000-0000000315a2', 'R2', 'R', '1990-01-01', 'rg_2'),
  ('00000000-0000-0000-0000-0000000315a3', 'R3', 'R', '1990-01-01', 'rg_3'),
  ('00000000-0000-0000-0000-0000000315a4', 'R4', 'R', '1990-01-01', 'rg_4'),
  ('00000000-0000-0000-0000-0000000315a5', 'R5', 'R', '1990-01-01', 'rg_5'),
  ('00000000-0000-0000-0000-0000000315a6', 'R6', 'R', '1990-01-01', 'rg_6'),
  ('00000000-0000-0000-0000-0000000315b1', 'L1', 'L', '1990-01-01', 'rg_l'),
  ('00000000-0000-0000-0000-0000000315b2', 'Z', 'Z', '1990-01-01', 'rg_z'),
  ('00000000-0000-0000-0000-0000000315b3', 'X', 'X', '1990-01-01', 'rg_x'),
  ('00000000-0000-0000-0000-0000000315b9', 'S', 'S', '1990-01-01', 'rg_s');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '1', '4700-001', 'Braga',
       case nome when 'R6' then 'distrito de braga' when 'L1' then 'Lisboa' when 'Z' then null else 'Braga' end,
       case nome when 'X' then 'FR' else 'PT' end
from public.profiles where nome_publico like 'rg\_%';
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000315b9');

select pg_temp.as_user('00000000-0000-0000-0000-0000000315b9', 'aal2');
do $$
declare
  novo bigint;
begin
  assert pg_temp.sqlstate($q$select public.criar_campeonato_regional('X', 'f1-25', 'f1', 'PT', '99', null, null, null)$q$) = '23514', 'região inexistente';
  assert pg_temp.sqlstate($q$select public.criar_campeonato_regional('X', 'f1-25', 'f1', 'ES', '03', null, null, null)$q$) = '23514', 'região de outro país';
  assert pg_temp.sqlstate($q$select public.criar_campeonato_regional('X', 'f1-25', 'f1', null, '03', null, null, null)$q$) = '23514', 'sem país';
  novo := public.criar_campeonato_regional('Taça de Braga', 'f1-25', 'f1', 'pt', '03', null, null, '{10,6,4}');
  assert (select paises from public.campeonatos where id = novo) = '{PT}', 'um país';
  assert (select regiao from public.campeonatos where id = novo) = '03', 'região';
  -- Contagens por região: Braga 7 (R1..R6 e S; X é FR); Lisboa 1, ou seja, menos de 5.
  assert (select pilotos from public.regioes_pilotos('PT') where codigo = '03') = 7, 'Braga 7';
  assert (select pilotos from public.regioes_pilotos('pt') where codigo = '11') is null, 'Lisboa < 5';
  assert (select count(*) from public.regioes_pilotos('PT')) = 20, 'todas as regiões';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315b9', 'aal1');
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.regioes_pilotos('PT')$q$) = '42501', 'sem 2FA';
  assert pg_temp.sqlstate($q$select public.criar_campeonato_regional('X', 'f1-25', 'f1', 'PT', '03', null, null, null)$q$) = '42501', 'sem 2FA cria';
end $$;
reset role;

-- Direto na tabela: a região tem de ser da lista e de um campeonato com um só país.
do $$ begin
  assert pg_temp.sqlstate($q$insert into public.campeonatos (nome, jogo, carro, paises, regiao, criado_por) values ('Mau', 'f1-25', 'f1', '{PT,ES}', '03', '00000000-0000-0000-0000-0000000315b9')$q$) = '23514', 'dois países';
  assert pg_temp.sqlstate($q$insert into public.campeonatos (nome, jogo, carro, paises, regiao, criado_por) values ('Mau', 'f1-25', 'f1', '{ES}', '03', '00000000-0000-0000-0000-0000000315b9')$q$) = '23503', 'região de outro país';
end $$;

create temp table ids as select
  (select id from public.campeonatos where nome = 'Taça de Braga') as br;
grant select on ids to public;
insert into public.campeonato_rondas (campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms) values
  ((select br from ids), 1, 'pista:10', 'seco', now() - interval '1 day', now() + interval '1 day', 60000);

-- Sem sessão: nada.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.regioes$q$) = '42501', 'anon lista';
  assert pg_temp.sqlstate($q$select * from public.minha_regiao()$q$) = '42501', 'anon minha região';
  assert pg_temp.sqlstate($q$select public.regiao_de('PT', 'Braga')$q$) = '42501', 'anon regiao_de';
end $$;
reset role;

-- Quem não é de Braga não entra.
select pg_temp.as_user('00000000-0000-0000-0000-0000000315b1');
do $$ begin
  assert (select count(*) from public.regioes) = 99, 'com sessão vê a lista';
  assert pg_temp.sqlstate($q$select public.regiao_de('PT', 'Braga')$q$) = '42501', 'regiao_de interna';
  assert pg_temp.sqlstate($q$select public.campeonato_regional_visivel(1)$q$) = '42501', 'visível interna';
  assert (select codigo from public.minha_regiao()) = '11', 'L1 é de Lisboa';
  assert (select regiao from public.campeonatos where id = (select br from ids)) = '03', 'região visível';
  assert pg_temp.sqlstate($q$select regiao_pais from public.campeonatos$q$) = '42501', 'regiao_pais fechada';
  assert pg_temp.sqlstate($q$select * from public.regioes_pilotos('PT')$q$) = '42501', 'piloto não conta';
  assert public.entrar_campeonato((select br from ids)) = 'regiao', 'Lisboa não entra';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315b2');
do $$ begin
  assert not exists (select 1 from public.minha_regiao()), 'Z sem região';
  assert public.entrar_campeonato((select br from ids)) = 'regiao', 'sem região não entra';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315b3');
do $$ begin
  assert public.entrar_campeonato((select br from ids)) = 'pais', 'FR não entra';
end $$;
reset role;

-- R1..R4 entram (4 participantes: menos de 5).
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a1');
do $$ begin
  assert public.entrar_campeonato((select br from ids)) = 'ok', 'R1 entra';
  assert (select regiao from public.campeonato_participantes) = '03', 'região guardada';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a2'); select public.entrar_campeonato((select br from ids)); reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a3'); select public.entrar_campeonato((select br from ids)); reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a4'); select public.entrar_campeonato((select br from ids)); reset role;

-- Voltas da ronda 1: R1 90 000, R2 91 000, R3 92 000 (R4 sem voltas).
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at)
select ('00000000-0000-0000-0000-0000000315e' || n)::uuid, ('00000000-0000-0000-0000-0000000315a' || n)::uuid,
       'f1-25', 2026, 'pista:10', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '1 hour'
from unnest(array['1', '2', '3', '5']) as n;
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, ficheiro_storage, criado_em)
select ('00000000-0000-0000-0000-0000000315e' || n)::uuid, ('00000000-0000-0000-0000-0000000315a' || n)::uuid, 1, t, true,
       'laps/00000000-0000-0000-0000-0000000315a' || n || '/00000000-0000-0000-0000-0000000315e' || n || '/1.zst',
       now() - interval '30 minutes'
from (values ('1', 90000), ('2', 91000), ('3', 92000), ('5', 89000)) as x (n, t);
-- 4.5: o ficheiro da telemetria de cada volta está no Storage (sem ele a volta é suspeita).
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', substr(l.ficheiro_storage, 6), '{"size": 100000}', now() - interval '30 days' from public.laps l
where l.ficheiro_storage is not null
on conflict (bucket_id, name) do nothing;

select pg_temp.as_user('00000000-0000-0000-0000-0000000315a2');
do $$ begin
  -- Menos de 5: só a própria linha, com a posição e o total certos.
  assert (select count(*) from public.classificacao_campeonato((select br from ids))) = 1, 'só a minha linha';
  assert (select posicao from public.classificacao_campeonato((select br from ids))) = 2, 'posição certa';
  assert (select total from public.classificacao_campeonato((select br from ids))) = 4, 'total';
  assert (select eu from public.classificacao_campeonato((select br from ids))), 'é a minha';
  assert (select count(*) from public.resultado_ronda_campeonato((select br from ids), 1)) = 1, 'ronda: só a minha';
  assert (select melhor_ms from public.resultado_ronda_campeonato((select br from ids), 1)) = 91000, 'ronda: o meu tempo';
  assert (select count(*) from public.classificacao_campeonato_paises((select br from ids))) = 0, 'países: nada com menos de 5';
end $$;
reset role;

-- L1 (Lisboa) põe "Braga" na morada só para entrar e depois repõe: não conta para os 5.
update public.addresses set regiao = 'Braga' where user_id = '00000000-0000-0000-0000-0000000315b1';
select pg_temp.as_user('00000000-0000-0000-0000-0000000315b1');
do $$ begin
  assert public.entrar_campeonato((select br from ids)) = 'ok', 'L1 entra com Braga';
end $$;
reset role;
update public.addresses set regiao = 'Lisboa' where user_id = '00000000-0000-0000-0000-0000000315b1';
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a2');
do $$ begin
  assert (select count(*) from public.classificacao_campeonato((select br from ids))) = 1, 'quem mudou a região não conta para os 5';
  assert (select total from public.classificacao_campeonato((select br from ids))) = 5, 'mas está no total';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315b2');
do $$ begin
  assert (select count(*) from public.classificacao_campeonato((select br from ids))) = 0, 'quem não entrou não vê ninguém';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315b1');
select public.sair_campeonato((select br from ids));
reset role;

-- R5 e R6 ("distrito de braga") entram: 6 participantes, todos se veem.
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a5'); select public.entrar_campeonato((select br from ids)); reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a6');
do $$ begin
  assert public.entrar_campeonato((select br from ids)) = 'ok', 'R6 entra (escrito de outra forma)';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a2');
do $$ begin
  assert (select count(*) from public.classificacao_campeonato((select br from ids))) = 6, 'seis linhas';
  assert (select nome_publico from public.classificacao_campeonato((select br from ids)) where posicao = 1) = 'rg_5', 'R5 1.º';
  assert (select pontos from public.classificacao_campeonato((select br from ids)) where posicao = 1) = 10, 'R5 10';
  assert (select count(*) from public.resultado_ronda_campeonato((select br from ids), 1)) = 4, 'ronda: os quatro com tempo';
  assert (select count(*) from public.classificacao_campeonato_paises((select br from ids))) = 1, 'países: com 6, aparece';
end $$;
reset role;

-- R5 muda a morada para Lisboa: fica fora das rondas abertas e não volta com outra região.
update public.addresses set regiao = 'Lisboa' where user_id = '00000000-0000-0000-0000-0000000315a5';
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a5');
do $$ begin
  assert (select fora from public.classificacao_campeonato((select br from ids)) where eu) = 'morada', 'fora pela região';
  assert (select pontos from public.classificacao_campeonato((select br from ids)) where eu) = 0, 'sem pontos';
  assert public.sair_campeonato((select br from ids)), 'sai';
  assert public.entrar_campeonato((select br from ids)) = 'regiao', 'não volta como Lisboa';
end $$;
reset role;
update public.addresses set regiao = 'BRAGA' where user_id = '00000000-0000-0000-0000-0000000315a5';
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a5');
do $$ begin
  assert public.entrar_campeonato((select br from ids)) = 'ok', 'volta';
  assert (select pontos from public.classificacao_campeonato((select br from ids)) where eu) = 10, 'volta a pontuar';
end $$;
reset role;

-- Saem dois: 4 participantes, outra vez só a própria linha.
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a4'); select public.sair_campeonato((select br from ids)); reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a6'); select public.sair_campeonato((select br from ids)); reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315a1');
do $$ begin
  assert (select count(*) from public.classificacao_campeonato((select br from ids))) = 1, 'de novo menos de 5';
end $$;
reset role;

-- Nos campeonatos nacionais nada muda: a região não conta e todos se veem.
insert into public.campeonatos (nome, jogo, carro, paises, criado_por)
values ('Nacional', 'f1-25', 'f1', '{PT}', '00000000-0000-0000-0000-0000000315b9');
insert into public.campeonato_rondas (campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms)
select id, 1, 'pista:10', 'seco', now() - interval '1 day', now() + interval '1 day', 60000
from public.campeonatos where nome = 'Nacional';
select pg_temp.as_user('00000000-0000-0000-0000-0000000315b2');
do $$ begin
  assert public.entrar_campeonato((select id from public.campeonatos where nome = 'Nacional')) = 'ok', 'Z entra no nacional';
  assert (select regiao from public.campeonato_participantes where campeonato_id = (select id from public.campeonatos where nome = 'Nacional')) is null, 'sem região guardada';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000315b1');
do $$ begin
  assert public.entrar_campeonato((select id from public.campeonatos where nome = 'Nacional')) = 'ok', 'L1 entra no nacional';
  assert (select count(*) from public.classificacao_campeonato((select id from public.campeonatos where nome = 'Nacional'))) = 2, 'nacional: todos se veem';
end $$;
reset role;

rollback;
