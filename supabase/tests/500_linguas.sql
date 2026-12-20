-- Registo de línguas (passo 6.7): as regras de profiles.lingua, voz_config.lingua e
-- language_requests passam a ler a tabela public.linguas. Prova que nada do que hoje é aceite
-- deixa de o ser, que as 4 línguas se comportam como antes e que uma língua em preparação não
-- se escolhe.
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
/** O erro (código e mensagem) que a instrução dá, ou null. */
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate || ' ' || sqlerrm;
end $$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.fails(text), pg_temp.erro(text) to public;

begin;

-- 1. As 4 de hoje, ativas, com os caminhos do site (iguais a web/src/i18n/linguas.ts).
do $$ begin
  assert (select string_agg(codigo || '/' || caminho || '/' || estado, ',' order by codigo) from public.linguas)
    = 'en-GB/en/ativa,es-ES/es/ativa,pt-BR/br/ativa,pt-PT/pt/ativa';
  -- As regras escritas à mão saíram; ficaram as chaves estrangeiras e os triggers.
  assert not exists (select 1 from pg_constraint where conname in
    ('profiles_lingua_check', 'voz_config_lingua_check', 'language_requests_nova'));
  assert exists (select 1 from pg_constraint where conname = 'profiles_lingua_fkey' and convalidated);
  assert exists (select 1 from pg_constraint where conname = 'voz_config_lingua_fkey' and convalidated);
  assert exists (select 1 from pg_trigger where tgname = 'profiles_lingua');
  assert exists (select 1 from pg_trigger where tgname = 'language_requests_nova');
end $$;

-- 2. Os dados que já existem continuam válidos (as chaves estrangeiras validaram-nos ao
--    criar; aqui confirma-se que nenhuma linha ficou de fora).
do $$ begin
  assert not exists (select 1 from public.profiles p where not exists (select 1 from public.linguas l where l.codigo = p.lingua));
  assert not exists (select 1 from public.voz_config v where not exists (select 1 from public.linguas l where l.codigo = v.lingua));
end $$;

insert into auth.users (id) values
  ('00000000-0000-0000-0000-000000000501'), ('00000000-0000-0000-0000-000000000502'),
  ('00000000-0000-0000-0000-000000000503'), ('00000000-0000-0000-0000-000000000504'),
  ('00000000-0000-0000-0000-000000000505'), ('00000000-0000-0000-0000-000000000506');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-000000000501', 'Admin', 'L', '1990-01-01', 'admin_l');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-000000000501');

-- 3. As 4 línguas aceites como antes: por omissão pt-PT; cada uma das 4 no registo (como o
--    piloto, pela função registar) e ao mudar no perfil; valores fora da lista recusados.
do $$ begin
  assert (select lingua from public.profiles where id = '00000000-0000-0000-0000-000000000501') = 'pt-PT';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-000000000502');
select public.registar(
  '{"nome":"Bia","apelido":"B","data_nascimento":"1990-01-01","nome_publico":"bia_l","lingua":"pt-BR"}',
  '{"rua":"Rua A","codigo_postal":"1100-148","localidade":"Lisboa","pais":"PT"}');
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-000000000503');
select public.registar(
  '{"nome":"Edu","apelido":"E","data_nascimento":"1990-01-01","nome_publico":"edu_l","lingua":"es-ES"}',
  '{"rua":"Calle A","codigo_postal":"28001","localidade":"Madrid","pais":"ES"}');
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-000000000504');
select public.registar(
  '{"nome":"Gil","apelido":"G","data_nascimento":"1990-01-01","nome_publico":"gil_l","lingua":"en-GB"}',
  '{"rua":"Rue A","codigo_postal":"75001","localidade":"Paris","pais":"FR"}');
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-000000000505');
-- Sem língua no pedido: pt-PT, como antes.
select public.registar(
  '{"nome":"Ivo","apelido":"I","data_nascimento":"1990-01-01","nome_publico":"ivo_l"}',
  '{"rua":"Rua B","codigo_postal":"4000-001","localidade":"Porto","pais":"PT"}');
-- O piloto muda a sua língua para cada uma das 4 e volta; mudar outro campo continua livre.
update public.profiles set lingua = 'en-GB' where id = '00000000-0000-0000-0000-000000000505';
update public.profiles set lingua = 'pt-BR' where id = '00000000-0000-0000-0000-000000000505';
update public.profiles set lingua = 'es-ES' where id = '00000000-0000-0000-0000-000000000505';
update public.profiles set lingua = 'pt-PT' where id = '00000000-0000-0000-0000-000000000505';
update public.profiles set nome = 'Ivo Novo' where id = '00000000-0000-0000-0000-000000000505';
do $$ begin
  -- Fora das 4 (ou mal escrito): recusado, como antes (agora com check_violation do trigger).
  assert pg_temp.erro($q$update public.profiles set lingua = 'fr-FR' where id = '00000000-0000-0000-0000-000000000505'$q$)
    like '23514 lingua_indisponivel%';
  assert pg_temp.fails($q$update public.profiles set lingua = 'pt' where id = '00000000-0000-0000-0000-000000000505'$q$);
  assert pg_temp.erro($q$update public.profiles set lingua = null where id = '00000000-0000-0000-0000-000000000505'$q$) like '23502%';
end $$;
reset role;
do $$ begin
  assert (select string_agg(nome_publico || '=' || lingua, ',' order by nome_publico) from public.profiles
           where id between '00000000-0000-0000-0000-000000000502' and '00000000-0000-0000-0000-000000000505')
    = 'bia_l=pt-BR,edu_l=es-ES,gil_l=en-GB,ivo_l=pt-PT';
end $$;
select pg_temp.as_user('00000000-0000-0000-0000-000000000506');
do $$ begin
  assert pg_temp.erro($q$select public.registar(
    '{"nome":"Rui","apelido":"R","data_nascimento":"1990-01-01","nome_publico":"rui_l","lingua":"en-US"}',
    '{"rua":"Rua C","codigo_postal":"1100-148","localidade":"Lisboa","pais":"PT"}')$q$) like '23514 lingua_indisponivel%';
end $$;
reset role;

-- 4. Pedidos de línguas: as 4 continuam sem se poder pedir; as outras sim.
select pg_temp.as_user('00000000-0000-0000-0000-000000000502');
insert into public.language_requests (lingua, pais) values ('es', 'MX'), ('en', 'US'), ('pt', 'AO');
do $$ begin
  assert pg_temp.erro($q$insert into public.language_requests (lingua, pais) values ('es', 'ES')$q$) like '23514 lingua_existe%';
  assert pg_temp.fails($q$insert into public.language_requests (lingua, pais) values ('pt', 'PT')$q$);
  assert pg_temp.fails($q$insert into public.language_requests (lingua, pais) values ('pt', 'BR')$q$);
  assert pg_temp.fails($q$insert into public.language_requests (lingua, pais) values ('en', 'GB')$q$);
end $$;
reset role;

-- 5. Quem vê o quê, e quem muda.
select pg_temp.as_user(null);
do $$ begin
  assert (select count(*) from public.linguas) = 4;
  assert pg_temp.fails($q$select atualizado_por from public.linguas$q$), 'anon lê quem mudou';
  assert pg_temp.fails($q$select atualizado_em from public.linguas$q$), 'anon lê quando mudou';
  assert pg_temp.fails($q$select public.criar_lingua('fr-FR', 'fr', 'Français')$q$);
  assert pg_temp.fails($q$select public.lingua_disponivel('pt-PT')$q$);
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-000000000502');
do $$ begin
  assert pg_temp.fails($q$select public.criar_lingua('fr-FR', 'fr', 'Français')$q$), 'o piloto criou uma língua';
  assert pg_temp.fails($q$select public.definir_estado_lingua('es-ES', 'em-preparacao')$q$);
  assert pg_temp.fails($q$insert into public.linguas (codigo, caminho, nome) values ('fr-FR', 'fr', 'Français')$q$);
  assert pg_temp.fails($q$update public.linguas set estado = 'em-preparacao'$q$);
  assert pg_temp.fails($q$delete from public.linguas$q$);
  assert pg_temp.fails($q$select public.lingua_disponivel('pt-PT')$q$);
  assert pg_temp.fails($q$select atualizado_por from public.linguas$q$), 'o piloto lê quem mudou';
end $$;
reset role;
-- Sem 2FA o Super Admin também não muda.
select pg_temp.as_user('00000000-0000-0000-0000-000000000501', 'aal1');
do $$ begin
  assert pg_temp.fails($q$select public.criar_lingua('fr-FR', 'fr', 'Français')$q$);
end $$;
reset role;

-- 6. Uma língua nova: começa em preparação; não se escolhe, não aparece, mas já tem voz.
select pg_temp.as_user('00000000-0000-0000-0000-000000000501');
select public.criar_lingua('fr-FR', 'fr', '  Français (France) ');
do $$ begin
  assert (select estado || '/' || nome from public.linguas where codigo = 'fr-FR') = 'em-preparacao/Français (France)';
  assert (select count(*) from public.linguas) = 5, 'o Super Admin vê todas';
  -- Valores impossíveis recusados.
  assert pg_temp.fails($q$select public.criar_lingua('fr-FR', 'fx', 'Outra')$q$), 'código repetido';
  assert pg_temp.fails($q$select public.criar_lingua('it-IT', 'pt', 'Italiano')$q$), 'caminho repetido';
  assert pg_temp.fails($q$select public.criar_lingua('it', 'it', 'Italiano')$q$);
  assert pg_temp.fails($q$select public.criar_lingua('it-IT', 'ita', 'Italiano')$q$);
  assert pg_temp.fails($q$select public.criar_lingua('it-IT', 'it', '  ')$q$);
  assert pg_temp.fails($q$select public.definir_estado_lingua('fr-FR', 'publica')$q$);
  assert pg_temp.fails($q$select public.definir_estado_lingua('it-IT', 'ativa')$q$), 'língua que não existe';
  -- A voz prepara-se antes de abrir.
  perform public.definir_voz_lingua('fr-FR', 'AbCdEfGh12345678', 'Ingénieur');
  assert pg_temp.fails($q$select public.definir_voz_lingua('it-IT', 'AbCdEfGh12345678', '')$q$), 'voz de língua fora do registo';
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert not exists (select 1 from public.linguas where codigo = 'fr-FR'), 'anon vê uma língua em preparação';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-000000000502');
do $$ begin
  assert not exists (select 1 from public.linguas where codigo = 'fr-FR'), 'o piloto vê uma língua em preparação';
  assert pg_temp.erro($q$update public.profiles set lingua = 'fr-FR' where id = '00000000-0000-0000-0000-000000000502'$q$)
    like '23514 lingua_indisponivel%';
end $$;
-- Ainda se pode pedir (vale como voto).
insert into public.language_requests (lingua, pais) values ('fr', 'FR'), ('fr', 'BE');
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-000000000506');
do $$ begin
  assert pg_temp.erro($q$select public.registar(
    '{"nome":"Rui","apelido":"R","data_nascimento":"1990-01-01","nome_publico":"rui_l","lingua":"fr-FR"}',
    '{"rua":"Rue A","codigo_postal":"75001","localidade":"Paris","pais":"FR"}')$q$) like '23514 lingua_indisponivel%';
end $$;
reset role;
set local role service_role;
do $$ declare c jsonb := public.config_voz_servidor();
begin
  assert c -> 'linguas' = '["en-GB", "es-ES", "pt-BR", "pt-PT"]'::jsonb, c::text;
  assert c -> 'vozes' ->> 'fr-FR' = 'AbCdEfGh12345678';
  assert public.lingua_disponivel('pt-PT') and not public.lingua_disponivel('fr-FR') and not public.lingua_disponivel('xx-XX');
end $$;
reset role;

-- 7. Em beta: já se escolhe e já não se pede; os pedidos antigos ficam.
select pg_temp.as_user('00000000-0000-0000-0000-000000000501');
select public.definir_estado_lingua('fr-FR', 'beta');
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-000000000502');
update public.profiles set lingua = 'fr-FR' where id = '00000000-0000-0000-0000-000000000502';
do $$ begin
  assert exists (select 1 from public.linguas where codigo = 'fr-FR');
  assert pg_temp.erro($q$insert into public.language_requests (lingua, pais) values ('fr', 'FR')$q$) is not null;
  assert (select count(*) from public.language_requests where lingua = 'fr') = 2, 'pedidos antigos apagados';
end $$;
reset role;
-- Mudar o comentário de um pedido antigo não esbarra na regra (só a língua e o país contam).
update public.language_requests set comentario = 'ok' where lingua = 'fr' and pais = 'FR';
set local role service_role;
do $$ begin
  assert public.config_voz_servidor() -> 'linguas' = '["en-GB", "es-ES", "fr-FR", "pt-BR", "pt-PT"]'::jsonb;
end $$;
reset role;

-- 8. De volta a "em-preparacao": quem já a tem fica com ela (nada se muda nos dados), pode
--    mudar outros campos; não pode voltar a escolhê-la depois de a trocar.
select pg_temp.as_user('00000000-0000-0000-0000-000000000501');
select public.definir_estado_lingua('fr-FR', 'em-preparacao');
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-000000000502');
update public.profiles set nome = 'Bia Nova' where id = '00000000-0000-0000-0000-000000000502';
update public.profiles set lingua = 'fr-FR' where id = '00000000-0000-0000-0000-000000000502';
do $$ begin
  assert (select lingua from public.profiles where id = '00000000-0000-0000-0000-000000000502') = 'fr-FR';
end $$;
update public.profiles set lingua = 'pt-PT' where id = '00000000-0000-0000-0000-000000000502';
do $$ begin
  assert pg_temp.fails($q$update public.profiles set lingua = 'fr-FR' where id = '00000000-0000-0000-0000-000000000502'$q$);
end $$;
reset role;

-- 9. Uma língua em uso não se apaga nem muda de código (nem pelo servidor).
do $$ begin
  assert pg_temp.fails($q$delete from public.linguas where codigo = 'pt-PT'$q$);
  assert pg_temp.fails($q$update public.linguas set codigo = 'pt-AO' where codigo = 'pt-PT'$q$);
  assert pg_temp.fails($q$delete from public.linguas where codigo = 'fr-FR'$q$), 'fr-FR tem voz configurada';
end $$;

rollback;

select 'Línguas: todos os testes passaram' as resultado;
