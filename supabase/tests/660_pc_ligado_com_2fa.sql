-- Um PC ligado continua ligado quando o piloto entra no site com o código (20261220061000), e só aí:
-- tudo o que tirava um PC da conta continua a tirá-lo.
-- Aqui cada passo é uma transação a sério (com commit), porque é por ela que o gatilho reconhece o código
-- aceite. No fim apaga-se tudo.
\set ON_ERROR_STOP on
create function pg_temp.id(x text) returns uuid language sql immutable as $$ select ('00000000-0000-4000-8000-0000000066' || x)::uuid $$;
create function pg_temp.como(u text, sessao text, aal text default 'aal1') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', pg_temp.id(u)::text, true);
  perform set_config('request.jwt.claims', json_build_object('sub', pg_temp.id(u), 'aal', aal, 'session_id', pg_temp.id(sessao))::text, true);
  set local role authenticated;
end $$;
create function pg_temp.codigo(q text) returns text language plpgsql as $$
begin
  execute q;
  return 'ok';
exception when others then
  return sqlstate || ' ' || sqlerrm;
end $$;
-- O que o Auth faz, numa só transação, quando aceita o código `fator` na sessão `sessao` do site: escreve
-- o desafio, confirma o fator se ainda não estava, sobe a sessão e apaga as que só têm o primeiro passo.
create function pg_temp.auth_aceita_codigo(u text, sessao text, fator text) returns void language plpgsql as $$
declare d uuid;
begin
  insert into auth.mfa_challenges (factor_id, verified_at) values (pg_temp.id(fator), now()) returning id into d;
  update auth.mfa_factors set status = 'verified' where id = pg_temp.id(fator);
  update auth.sessions set aal = 'aal2', factor_id = pg_temp.id(fator) where id = pg_temp.id(sessao);
  delete from auth.sessions where user_id = pg_temp.id(u) and (aal is null or aal < 'aal2');
end $$;
-- Nova sessão no Auth, com um token de renovação (como as antigas) ou a chave na linha (como as novas).
create function pg_temp.sessao(u text, s text, nova boolean default false) returns void language plpgsql as $$
begin
  insert into auth.sessions (id, user_id, aal, refresh_token_hmac_key) values (pg_temp.id(s), pg_temp.id(u), 'aal1', case when nova then 'k' end);
  if not nova then insert into auth.refresh_tokens (session_id, revoked) values (pg_temp.id(s), true), (pg_temp.id(s), false); end if;
end $$;
-- O piloto liga um PC, como na app e no site: a sessão do site `site`, a do PC `pc`.
create function pg_temp.liga_pc(u text, site text, aal text, pc text) returns text language plpgsql as $$
declare
  h text := md5(pc) || md5(u || pc);
  c text := translate(upper(substr(md5(pc || u), 1, 8)), '01', 'XY');
  r text;
begin
  insert into public.app_links (device_hash, user_code, ip_hash) values (h, c, repeat('6', 64));
  perform pg_temp.como(u, site, aal);
  r := public.confirmar_ligacao(c);
  reset role;
  if r <> 'ok' then return r; end if;
  update public.app_links set reservado_em = now() where device_hash = h;
  if not exists (select 1 from auth.sessions where id = pg_temp.id(pc)) then perform pg_temp.sessao(u, pc); end if;
  return case when public.entregar_ligacao(h, pg_temp.id(pc)) then 'ok' else 'recusada' end;
end $$;
create function pg_temp.vive(s text) returns boolean language sql as $$ select exists (select 1 from auth.sessions where id = pg_temp.id(s)) $$;
grant execute on function pg_temp.id(text), pg_temp.como(text, text, text), pg_temp.codigo(text) to public;

begin;
insert into auth.users (id, email) values (pg_temp.id('a0'), 'ana.pc@exemplo.pt'), (pg_temp.id('b0'), 'rui.pc@exemplo.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  (pg_temp.id('a0'), 'Ana', 'P', '1990-01-01', 'ana_pc'), (pg_temp.id('b0'), 'Rui', 'P', '1990-01-01', 'rui_pc');
insert into public.addresses (user_id, rua, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico in ('ana_pc', 'rui_pc');
commit;

-- 1. Ligado antes de haver 2FA: ao ativá-lo, sai (como até aqui) e não volta a contar.
select pg_temp.sessao('a0', '01');  -- a do site
do $$ begin assert pg_temp.liga_pc('a0', '01', 'aal1', '11') = 'ok'; end $$;
insert into auth.mfa_factors (id, user_id, status) values (pg_temp.id('f1'), pg_temp.id('a0'), 'unverified');
do $$ begin assert pg_temp.liga_pc('a0', '01', 'aal1', '12') = 'ok', 'com o 2FA só começado ainda se liga'; end $$;
select pg_temp.auth_aceita_codigo('a0', '01', 'f1');
do $$ begin
  assert pg_temp.vive('01'), 'a do site ficou sem sessão';
  assert not pg_temp.vive('11') and not pg_temp.vive('12'), 'ativar o 2FA não tirou os PCs ligados antes';
end $$;

-- 2. Confirmado antes de ativar o 2FA e por levantar: já não se entrega, e a ligação fica gasta.
insert into public.app_links (device_hash, user_code, ip_hash, user_id, confirmado_em, reservado_em, fatores)
  values (repeat('6', 64), 'PPPP6666', repeat('6', 64), pg_temp.id('a0'), now(), now(), '{}');
select pg_temp.sessao('a0', '13');
do $$ begin
  assert not public.entregar_ligacao(repeat('6', 64), pg_temp.id('13')), 'entregou uma ligação de antes do 2FA';
  assert not pg_temp.vive('13'), 'ficou uma sessão solta';
  assert (select entregue_em is not null from public.app_links where device_hash = repeat('6', 64)), 'a ligação ficou por gastar';
end $$;

-- 3. Ligado com os dois passos: outra entrada com o código não o tira. As do site só com o primeiro, sim.
-- Os dois de antes, sem sessão, saem da lista ao ligar este.
do $$ begin
  assert pg_temp.liga_pc('a0', '01', 'aal2', '21') = 'ok';
  assert (select array_agg(session_id) from public.app_dispositivos where user_id = pg_temp.id('a0')) = array[pg_temp.id('21')], 'os PCs sem sessão ficaram na lista';
end $$;
select pg_temp.sessao('a0', '02'), pg_temp.sessao('a0', '03');
select pg_temp.auth_aceita_codigo('a0', '02', 'f1');
do $$ begin
  assert pg_temp.vive('21'), 'entrar com o código desligou o PC';
  assert (select count(*) from auth.refresh_tokens where session_id = pg_temp.id('21') and not revoked) = 1, 'o PC ficou sem com que renovar';
  assert pg_temp.vive('01') and pg_temp.vive('02') and not pg_temp.vive('03'), 'as sessões do site';
end $$;
-- A sessão que ficou continua a ser a de um PC: para a base de dados não lhe falta o segundo passo, mas não
-- serve de sessão do site (não liga outros PCs, nem vê a lista deles).
begin;
select pg_temp.como('a0', '21');
do $$ begin
  assert not public.falta_segundo_passo(), 'ao PC que ficou falta o segundo passo';
  assert (select count(*) from public.profiles) = 1, 'o PC não lê';
  assert pg_temp.codigo('select public.confirmar_ligacao(''PPPP6666'')') like '42501 sem_conta', 'um PC ligou outro';
  assert pg_temp.codigo('select * from public.meus_pcs()') like '42501%', 'um PC viu a lista';
end $$;
commit;

-- 4. Só a transação em que o Auth aceita o código conta. A seguir, terminar todas as sessões ou mudar a
-- palavra-passe (o Auth apaga as outras) tira o PC, mesmo logo depois.
create table pg_temp.guardada as select * from public.app_dispositivos where session_id = pg_temp.id('21');
delete from auth.sessions where user_id = pg_temp.id('a0') and id <> pg_temp.id('02');
do $$ begin assert not pg_temp.vive('21'), 'terminar as outras sessões deixou o PC ligado'; end $$;

-- 5. "Os meus PCs" diz quais estão ligados: o que perdeu a sessão, o que tem os tokens invalidados e o que
-- passou do prazo, não; os outros, sim, com qualquer das duas formas de o Auth guardar o token.
select pg_temp.sessao('a0', '22'), pg_temp.sessao('a0', '23', true), pg_temp.sessao('a0', '24'), pg_temp.sessao('a0', '25');
insert into public.app_dispositivos (user_id, session_id, pais, versao_app, ligado_em, fatores)
  select pg_temp.id('a0'), pg_temp.id(s), 'PT', '0.2.' || s, now() - make_interval(mins => s::int), array[pg_temp.id('f1')] from unnest(array['22', '23', '24', '25']) s;
update auth.refresh_tokens set revoked = true where session_id = pg_temp.id('24');
update auth.sessions set not_after = now() - interval '1 minute' where id = pg_temp.id('25');
update auth.sessions set refreshed_at = '2026-12-01 10:00' where id = pg_temp.id('22');  -- o Auth escreve-a em UTC, sem fuso
begin;
select pg_temp.como('a0', '02', 'aal2');
do $$ begin
  assert (select string_agg(versao_app || '=' || ligado, ' ') from public.meus_pcs() where versao_app is not null)
    = '0.2.22=true 0.2.23=true 0.2.24=false 0.2.25=false', (select string_agg(versao_app || '=' || ligado, ' ') from public.meus_pcs());
  assert (select count(*) from public.meus_pcs() where not ligado) = 3, 'o que perdeu a sessão não aparece como desligado';
  -- E quando cada um renovou a sessão pela última vez (antes da primeira, quando foi ligado): "ligado" quer
  -- dizer que o servidor o aceita, não que o PC ainda tenha com que voltar.
  assert (select visto_em from public.meus_pcs() where versao_app = '0.2.22') = '2026-12-01 10:00+00'
     and (select visto_em = ligado_em from public.meus_pcs() where versao_app = '0.2.23'), 'visto pela última vez';
  -- Tirar da lista um desligado é o mesmo "Desligar".
  assert public.desligar_dispositivo((select id from public.meus_pcs() where versao_app = '0.2.24'));
end $$;
reset role;
do $$ begin assert not pg_temp.vive('24'), 'ficou a sessão de um PC tirado da lista'; end $$;
-- Só com o primeiro passo, com a sessão já terminada ou sem sessão: erro, e não uma lista vazia. E nada de outro piloto.
select pg_temp.como('a0', '02', 'aal1');
do $$ begin assert pg_temp.codigo('select * from public.meus_pcs()') like '42501 precisa_2fa', 'só com o primeiro passo viu a lista'; end $$;
reset role;
select pg_temp.como('a0', '03', 'aal2');
do $$ begin assert pg_temp.codigo('select * from public.meus_pcs()') like '42501 sem_conta', 'uma sessão terminada viu a lista'; end $$;
reset role;
insert into auth.sessions (id, user_id, aal) values (pg_temp.id('b1'), pg_temp.id('b0'), 'aal1');
select pg_temp.como('b0', 'b1');
do $$ begin assert not exists (select 1 from public.meus_pcs()), 'viu os PCs de outro'; end $$;
reset role;
-- Sem 2FA, o token de um PC (ou do site) lê na tabela o que a página já mostrava, e mais nada: nem o id da
-- sessão, nem com que app de autenticação foi confirmado.
insert into public.app_dispositivos (user_id, session_id, pais) values (pg_temp.id('b0'), pg_temp.id('b2'), 'ES');
select pg_temp.como('b0', 'b2');
do $$ begin
  assert (select string_agg(pais, ' ') from (select id, pais, versao_app, ligado_em from public.app_dispositivos) x) = 'ES', 'a lista de sempre';
  assert pg_temp.codigo('select session_id from public.app_dispositivos') like '42501%', 'leu o id da sessão';
  assert pg_temp.codigo('select fatores from public.app_dispositivos') like '42501%', 'leu os fatores';
end $$;
rollback;

-- 6. "Desligar" tira-o mesmo com um código aceite na mesma altura (outra transação), e sem a linha a sessão
-- que sobrasse não ficava.
begin;
select pg_temp.como('a0', '02', 'aal2');
do $$ begin assert public.desligar_dispositivo((select id from public.meus_pcs() where versao_app = '0.2.22')); end $$;
commit;
do $$ begin assert not pg_temp.vive('22'), '"Desligar" não acabou com a sessão'; end $$;
select pg_temp.sessao('a0', '22');
select pg_temp.auth_aceita_codigo('a0', '02', 'f1');
do $$ begin
  assert not pg_temp.vive('22'), 'ficou uma sessão que já não é de um PC ligado';
  assert pg_temp.vive('23'), 'o outro PC, de sessão nova, não ficou';
end $$;

-- 7. Trocar de app de autenticação. Juntar uma segunda não tira o PC; sem a que o confirmou, sai na próxima
-- entrada com o código. Desligar o 2FA e ativá-lo outra vez também o tira.
insert into auth.mfa_factors (id, user_id, status) values (pg_temp.id('f2'), pg_temp.id('a0'), 'unverified');
select pg_temp.auth_aceita_codigo('a0', '02', 'f2');
do $$ begin assert pg_temp.vive('23'), 'juntar outra app de autenticação desligou o PC'; end $$;
delete from auth.mfa_factors where id = pg_temp.id('f1');
do $$ begin assert pg_temp.liga_pc('a0', '02', 'aal2', '31') = 'ok'; end $$;
select pg_temp.auth_aceita_codigo('a0', '02', 'f2');
do $$ begin
  assert not pg_temp.vive('23'), 'ficou um PC confirmado com uma app que já não é da conta';
  assert pg_temp.vive('31'), 'o confirmado com a app de agora não ficou';
end $$;
delete from auth.mfa_factors where user_id = pg_temp.id('a0');
do $$ begin assert pg_temp.vive('31') and public.fatores_servem(pg_temp.id('a0'), '{}'), 'desligar o 2FA não mexe nos PCs'; end $$;
insert into auth.mfa_factors (id, user_id, status) values (pg_temp.id('f3'), pg_temp.id('a0'), 'unverified');
select pg_temp.auth_aceita_codigo('a0', '02', 'f3');
do $$ begin assert not pg_temp.vive('31'), 'ativar o 2FA outra vez não tirou o PC'; end $$;

-- 8. O código aceite é o da conta do PC: o de outra pessoa, na mesma transação, não segura nada.
do $$ begin assert pg_temp.liga_pc('a0', '02', 'aal2', '41') = 'ok'; end $$;
insert into auth.mfa_factors (id, user_id, status) values (pg_temp.id('f8'), pg_temp.id('b0'), 'verified');
begin;
insert into auth.mfa_challenges (factor_id, verified_at) values (pg_temp.id('f8'), now()), (pg_temp.id('f3'), null);
delete from auth.sessions where id = pg_temp.id('41');
do $$ begin assert not pg_temp.vive('41'), 'o código de outra conta segurou o PC'; end $$;
rollback;

-- 9. Se o gatilho falhar, o Auth não pára: a sessão apaga-se.
begin;
alter table public.app_dispositivos rename column fatores to outra;
select pg_temp.auth_aceita_codigo('a0', '02', 'f3');
do $$ begin assert not pg_temp.vive('41') and pg_temp.vive('02'), 'com o gatilho estragado'; end $$;
rollback;

-- 10. Uma sessão que outra entrada com o código já apagou não se entrega à app.
do $$
begin
  insert into public.app_links (device_hash, user_code, ip_hash, user_id, confirmado_em, reservado_em, fatores)
    values (repeat('7', 64), 'QQQQ6666', repeat('6', 64), pg_temp.id('a0'), now(), now(), array[pg_temp.id('f3')]);
  assert not public.entregar_ligacao(repeat('7', 64), pg_temp.id('42')), 'entregou uma sessão que já não existe';
end $$;

-- 11. A sessão que o Auth já invalidou (um token de renovação antigo usado outra vez: há uma cópia) e a que
-- passou do prazo não ficam: a entrada com o código acaba com elas, e com o token de acesso de quem copiou.
do $$ begin
  assert pg_temp.liga_pc('a0', '02', 'aal2', '51') = 'ok' and pg_temp.liga_pc('a0', '02', 'aal2', '52') = 'ok';
end $$;
update auth.refresh_tokens set revoked = true where session_id = pg_temp.id('51');
update auth.sessions set not_after = now() - interval '1 minute' where id = pg_temp.id('52');
-- Se o piloto ligar o PC outra vez antes disso, saem da lista e a sessão delas acaba logo ali.
begin;
do $$ begin
  assert pg_temp.liga_pc('a0', '02', 'aal2', '53') = 'ok';
  assert (select array_agg(session_id order by session_id) from public.app_dispositivos where user_id = pg_temp.id('a0'))
    = array[pg_temp.id('41'), pg_temp.id('53')], 'ligar outra vez deixou na lista os que já não se renovam';
  assert not pg_temp.vive('51') and not pg_temp.vive('52'), 'ficou a sessão de um PC tirado da lista';
  assert pg_temp.vive('41') and pg_temp.vive('53'), 'ligar um PC desligou outro';
end $$;
rollback;
select pg_temp.auth_aceita_codigo('a0', '02', 'f3');
do $$ begin
  assert not pg_temp.vive('51'), 'o código segurou uma sessão invalidada pelo Auth';
  assert not pg_temp.vive('52'), 'o código segurou uma sessão fora de prazo';
  assert pg_temp.vive('41'), 'o PC que ainda renova não ficou';
end $$;

-- 12. Ninguém de fora chama as funções internas; o piloto só a lista. E não escreve na linha do PC.
do $$
declare f text;
begin
  foreach f in array array['fatores_servem(uuid,uuid[])', 'sessao_de_pc_fica(uuid,uuid)', 'manter_pc_ligado()', 'sessao_renovavel(uuid)'] loop
    assert not has_function_privilege('anon', 'public.' || f, 'execute') and not has_function_privilege('authenticated', 'public.' || f, 'execute')
       and not has_function_privilege('service_role', 'public.' || f, 'execute'), f;
  end loop;
  assert has_function_privilege('authenticated', 'public.meus_pcs()', 'execute') and not has_function_privilege('anon', 'public.meus_pcs()', 'execute');
  assert not has_function_privilege('authenticated', 'public.entregar_ligacao(text,uuid)', 'execute') and has_function_privilege('authenticated', 'public.confirmar_ligacao(text)', 'execute');
  assert not has_any_column_privilege('authenticated', 'public.app_dispositivos', 'insert, update') and not has_table_privilege('authenticated', 'public.app_dispositivos', 'delete');
  -- O site em produção lê estas quatro colunas até passar a usar a meus_pcs().
  assert (select string_agg(a.attname, ' ' order by a.attnum) from pg_attribute a where a.attrelid = 'public.app_dispositivos'::regclass
          and a.attnum > 0 and not a.attisdropped and has_column_privilege('authenticated', a.attrelid, a.attnum, 'select')) = 'id pais versao_app ligado_em';
end $$;

-- 13. Apagar a conta leva tudo, mesmo com um PC ligado.
delete from auth.users where id in (pg_temp.id('a0'), pg_temp.id('b0'));
do $$ begin
  assert not pg_temp.vive('41') and not exists (select 1 from public.app_dispositivos where user_id = pg_temp.id('a0')), 'sobrou alguma coisa da conta';
end $$;
delete from auth.mfa_factors where user_id in (pg_temp.id('a0'), pg_temp.id('b0'));
delete from public.app_links where ip_hash = repeat('6', 64);
delete from public.limites_pedidos where chave like 'confirmar:%';
select 'PC ligado com 2FA: todos os testes passaram' as resultado;
