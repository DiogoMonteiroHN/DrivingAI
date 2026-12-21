-- Super Admin → Países e Utilizadores: só o Super Admin com 2FA; piloto, anon e um admin sem
-- 2FA não chegam a nada; cada pesquisa, ficha e mudança fica registada; limites de pedidos;
-- a pesquisa devolve o mínimo (e-mail mascarado salvo pesquisa exata, sem morada).
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal2') returns void language plpgsql as $$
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

begin;
insert into auth.users (id, email, last_sign_in_at) values
  ('00000000-0000-0000-0000-0000000510a1', 'chefe@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000510b1', 'diogo.piloto@exemplo.pt', now() - interval '2 days'),
  ('00000000-0000-0000-0000-0000000510b2', 'dina@exemplo.pt', null),
  ('00000000-0000-0000-0000-0000000510b3', 'outro_x@exemplo.pt', null);
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000510a1', 'Ana', 'Admin', '1980-01-01', 'adm_510'),
  ('00000000-0000-0000-0000-0000000510b1', 'Diogo', 'Silva', '1992-05-05', 'dio_510'),
  ('00000000-0000-0000-0000-0000000510b2', 'Dina', 'Costa', '1995-01-01', 'dina_510'),
  ('00000000-0000-0000-0000-0000000510b3', 'Outro', 'Nome', '1995-01-01', 'zz_510');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais) values
  ('00000000-0000-0000-0000-0000000510b1', 'Rua Secreta', '7', '1000-001', 'Lisboa', 'Lisboa', 'PT');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000510a1');
insert into public.country_waitlist (email, country) values ('w1@exemplo.pt', 'GB'), ('w2@exemplo.pt', 'GB');

-- Piloto normal: nada.
select pg_temp.as_user('00000000-0000-0000-0000-0000000510b1');
do $$ begin
  assert pg_temp.sqlstate('select * from public.admin_paises()') = '42501', 'piloto lê países admin';
  assert pg_temp.sqlstate($q$select public.admin_definir_notas_pais('PT', 'x')$q$) = '42501', 'piloto muda notas';
  assert pg_temp.sqlstate('select * from public.admin_paises_historico()') = '42501', 'piloto lê histórico';
  assert pg_temp.sqlstate($q$select * from public.admin_pesquisar_utilizadores('dio')$q$) = '42501', 'piloto pesquisa';
  assert pg_temp.sqlstate($q$select public.admin_ver_utilizador('00000000-0000-0000-0000-0000000510b2', true)$q$) = '42501', 'piloto vê ficha';
  assert pg_temp.sqlstate($q$select public.mudar_estado_pais('GB', 'aberto')$q$) = '42501', 'piloto abre país';
  assert pg_temp.sqlstate($q$select public.admin_limite('x', 1, 1)$q$) = '42501', 'piloto chama admin_limite';
  assert pg_temp.sqlstate($q$select public.mascarar_email('a@b.pt')$q$) = '42501', 'piloto chama mascarar_email';
  assert not exists (select 1 from public.admin_auditoria), 'piloto lê a auditoria';
  assert pg_temp.sqlstate('select 1 from public.pais_notas') = '42501', 'piloto lê notas';
  assert pg_temp.sqlstate($q$insert into public.admin_auditoria (feito_por, acao) values (auth.uid(), 'ver_utilizador')$q$) = '42501', 'piloto escreve auditoria';
  assert pg_temp.sqlstate($q$insert into public.pais_notas (code, notas) values ('PT', 'x')$q$) = '42501', 'piloto escreve notas';
end $$;
reset role;

-- Anónimo: nada.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate('select * from public.admin_paises()') = '42501', 'anon lê países admin';
  assert pg_temp.sqlstate($q$select public.admin_definir_notas_pais('PT', 'x')$q$) = '42501', 'anon muda notas';
  assert pg_temp.sqlstate('select * from public.admin_paises_historico()') = '42501', 'anon lê histórico';
  assert pg_temp.sqlstate($q$select * from public.admin_pesquisar_utilizadores('dio')$q$) = '42501', 'anon pesquisa';
  assert pg_temp.sqlstate($q$select public.admin_ver_utilizador('00000000-0000-0000-0000-0000000510b2')$q$) = '42501', 'anon vê ficha';
  assert pg_temp.sqlstate($q$select public.mudar_estado_pais('GB', 'aberto')$q$) = '42501', 'anon abre país';
  assert pg_temp.sqlstate('select 1 from public.admin_auditoria') = '42501', 'anon lê auditoria';
  assert pg_temp.sqlstate('select 1 from public.pais_notas') = '42501', 'anon lê notas';
end $$;
reset role;

-- Super Admin sem 2FA nesta sessão (aal1): nada.
select pg_temp.as_user('00000000-0000-0000-0000-0000000510a1', 'aal1');
do $$ begin
  assert pg_temp.sqlstate('select * from public.admin_paises()') = '42501', 'aal1 lê países admin';
  assert pg_temp.sqlstate($q$select * from public.admin_pesquisar_utilizadores('dio')$q$) = '42501', 'aal1 pesquisa';
  assert pg_temp.sqlstate($q$select public.admin_ver_utilizador('00000000-0000-0000-0000-0000000510b2')$q$) = '42501', 'aal1 vê ficha';
  assert pg_temp.sqlstate($q$select public.admin_definir_notas_pais('PT', 'x')$q$) = '42501', 'aal1 muda notas';
end $$;
reset role;
do $$ begin
  assert not exists (select 1 from public.admin_auditoria where coalesce(area, '') <> 'super_admins'), 'tentativas recusadas ficaram registadas como feitas';
end $$;

-- Super Admin com 2FA.
select pg_temp.as_user('00000000-0000-0000-0000-0000000510a1');
do $$
declare f jsonb;
begin
  -- Países: lista com língua, moeda, espera e notas.
  assert (select a_espera from public.admin_paises() where code = 'GB') = 2, 'contagem da espera';
  assert (select lingua_nome is not null from public.admin_paises() where code = 'PT'), 'nome da língua';
  assert (select count(*) from public.admin_paises()) = (select count(*) from public.countries), 'todos os países';
  perform public.admin_definir_notas_pais('pt', 'IVA 23 %; OSS.');
  assert (select notas_fiscais from public.admin_paises() where code = 'PT') = 'IVA 23 %; OSS.', 'notas guardadas';
  assert pg_temp.sqlstate($q$select public.admin_definir_notas_pais('PT', E'a\u202eb')$q$) = '23514', 'notas com caracteres de direção';
  assert pg_temp.sqlstate($q$select public.admin_definir_notas_pais('XX', 'a')$q$) = 'P0002', 'país desconhecido';
  perform public.admin_definir_notas_pais('PT', '   ');
  assert (select notas_fiscais from public.admin_paises() where code = 'PT') is null, 'notas vazias apagam';
  assert (select count(*) from public.admin_auditoria where acao = 'notas_pais' and alvo = 'PT') = 2, 'notas auditadas';

  -- Mudar estado continua a registar em country_changes; o histórico mostra quem.
  perform public.mudar_estado_pais('GB', 'espera');
  assert (select feito_por_nome from public.admin_paises_historico(5) limit 1) = 'adm_510', 'histórico com quem';

  -- Pesquisa: mínimo 3 caracteres.
  assert pg_temp.sqlstate($q$select * from public.admin_pesquisar_utilizadores(' di ')$q$) = '22023', 'pesquisa curta';
end $$;

do $$
declare f jsonb;
begin
  assert (select count(*) from public.admin_pesquisar_utilizadores('din')) = 1, 'prefixo do nome';
  assert (select email from public.admin_pesquisar_utilizadores('din')) = 'd***@e***.pt', 'e-mail mascarado no prefixo';
  assert (select count(*) from public.admin_pesquisar_utilizadores('dio_')) = 1, '_ não é curinga';
  assert (select count(*) from public.admin_pesquisar_utilizadores('di%')) = 0, '% não é curinga';
  -- E-mail exato (maiúsculas não contam): e-mail completo.
  assert (select email from public.admin_pesquisar_utilizadores('Diogo.Piloto@exemplo.pt')) = 'diogo.piloto@exemplo.pt', 'e-mail exato';
  -- Com '@' só procura no e-mail.
  assert (select count(*) from public.admin_pesquisar_utilizadores('zz_510@')) = 0, 'nome com @';
  assert pg_temp.sqlstate($q$select * from public.admin_pesquisar_utilizadores(E'ab\u0000c')$q$) is not null, 'controlo recusado';
  -- Auditoria: sem o texto pesquisado, com os ids que apareceram.
  assert (select count(*) from public.admin_auditoria where acao = 'pesquisar_utilizadores') >= 5, 'pesquisas auditadas';
  assert exists (select 1 from public.admin_auditoria where acao = 'pesquisar_utilizadores'
           and alvo = 'nome' and utilizadores = array['00000000-0000-0000-0000-0000000510b2'::uuid]), 'ids na auditoria';
  assert not exists (select 1 from public.admin_auditoria a where a::text like '%diogo.piloto%'), 'texto pesquisado guardado';

  -- Ficha: plano, datas, país; sem morada, data de nascimento nem nome civil.
  f := public.admin_ver_utilizador('00000000-0000-0000-0000-0000000510b1');
  assert f ->> 'nome_publico' = 'dio_510' and f ->> 'pais' = 'PT' and f ->> 'plano' = 'gratis', 'ficha';
  assert f ->> 'email' = 'd***@e***.pt', 'ficha com e-mail inteiro sem pedir';
  assert f ? 'ultimo_acesso' and f ->> 'ultimo_acesso' is not null, 'último acesso';
  assert f::text not like '%Rua Secreta%' and f::text not like '%1992%' and f::text not like '%Silva%', 'ficha com dados a mais';
  assert (select count(*) from public.admin_auditoria where acao = 'ver_utilizador'
           and utilizadores = array['00000000-0000-0000-0000-0000000510b1'::uuid]) = 1, 'ficha auditada';
  assert public.admin_ver_utilizador('00000000-0000-0000-0000-000000000999') is null, 'conta inexistente';
  assert (select count(*) from public.admin_auditoria where acao = 'ver_utilizador') = 2, 'tentativa auditada';
  f := public.admin_ver_utilizador('00000000-0000-0000-0000-0000000510b1', true);
  assert f ->> 'email' = 'diogo.piloto@exemplo.pt', 'mostrar e-mail';
  assert (select count(*) from public.admin_auditoria where acao = 'ver_utilizador' and alvo = 'email') = 1, 'e-mail mostrado auditado';

  -- O registo não se muda nem se apaga (nem pelo admin).
  assert pg_temp.sqlstate('delete from public.admin_auditoria') is not null, 'admin apagou a auditoria';
  assert pg_temp.sqlstate($q$update public.admin_auditoria set alvo = 'x'$q$) is not null, 'admin mudou a auditoria';
end $$;
reset role;
do $$ begin
  assert pg_temp.sqlstate('delete from public.admin_auditoria') = '42501', 'servidor apagou a auditoria';
  -- Retenção: com mais de 2 anos apaga-se.
  alter table public.admin_auditoria disable trigger admin_auditoria_imutavel;
  update public.admin_auditoria set feito_em = now() - interval '3 years' where acao = 'notas_pais';
  alter table public.admin_auditoria enable trigger admin_auditoria_imutavel;
  perform public.apagar_auditoria_antiga();
  assert not exists (select 1 from public.admin_auditoria where acao = 'notas_pais'), 'retenção';
end $$;
rollback;

-- Limites de pedidos: 20 pesquisas por minuto; a 21.ª é recusada (LR429).
begin;
insert into auth.users (id, email) values ('00000000-0000-0000-0000-0000000510a1', 'chefe@exemplo.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000510a1', 'Ana', 'Admin', '1980-01-01', 'adm_510');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000510a1');
select pg_temp.as_user('00000000-0000-0000-0000-0000000510a1');
do $$ begin
  for i in 1..20 loop
    perform * from public.admin_pesquisar_utilizadores('abc');
  end loop;
  assert pg_temp.sqlstate($q$select * from public.admin_pesquisar_utilizadores('abc')$q$) = 'LR429', 'pesquisa sem limite';
  for i in 1..10 loop
    perform public.mudar_estado_pais('GB', case when i % 2 = 0 then 'espera' else 'fechado' end);
  end loop;
  assert pg_temp.sqlstate($q$select public.mudar_estado_pais('GB', 'aberto')$q$) = 'LR429', 'estado sem limite';
  assert (select estado from public.countries where code = 'GB') <> 'aberto', 'abriu acima do limite';
end $$;
reset role;
rollback;
