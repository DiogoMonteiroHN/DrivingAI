-- Dois passos também na base de dados (20261220060000): a quem tem 2FA, uma sessão só com o primeiro
-- passo não lê nem escreve nada pela API; quem não tem 2FA e a app do Windows continuam iguais.
\set ON_ERROR_STOP on
create function pg_temp.como(u text, sessao text, aal text default 'aal1') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', '00000000-0000-4000-8000-0000000065' || u, true);
  perform set_config('request.jwt.claims', json_build_object('sub', '00000000-0000-4000-8000-0000000065' || u, 'aal', aal,
    'session_id', '00000000-0000-4000-8000-0000000065' || sessao)::text, true);
  set local role authenticated;
end $$;
create function pg_temp.codigo(q text) returns text language plpgsql as $$
begin
  execute q;
  return 'ok';
exception when others then
  return sqlstate;
end $$;
-- As linhas que esta sessão lê em cada tabela com a regra dos dois passos ("tabela=n", só as que têm).
create function pg_temp.le() returns text language plpgsql as $$
declare t text; n bigint; r text[] := '{}';
begin
  for t in select distinct p.polrelid::regclass::text from pg_policy p where not p.polpermissive and p.polcmd in ('r', '*') order by 1 loop
    execute 'select count(*) from ' || t into n;
    if n > 0 then r := r || (t || '=' || n); end if;
  end loop;
  return array_to_string(r, ' ');
end $$;
grant execute on function pg_temp.como(text, text, text), pg_temp.codigo(text), pg_temp.le() to public;

-- 1. Nenhuma tabela fica de fora: onde uma regra depende de quem pede, há a dos dois passos.
do $$
declare
  faltam text;
begin
  select string_agg(distinct p.polrelid::regclass || ' (' || c.cmd || ')', ', ') into faltam
  from pg_policy p
  join pg_class k on k.oid = p.polrelid
  -- As ações que a política abre: a de "tudo" abre as quatro.
  cross join lateral unnest(case p.polcmd when '*' then array['r', 'a', 'w', 'd'] else array[p.polcmd::text] end) c (cmd)
  where p.polpermissive and k.relnamespace in ('public'::regnamespace, 'storage'::regnamespace)
    and exists (select 1 from pg_depend d join pg_proc f on f.oid = d.refobjid
                where d.classid = 'pg_policy'::regclass and d.objid = p.oid and d.refclassid = 'pg_proc'::regclass
                  and f.proname <> 'is_super_admin'
                  and (f.oid in ('auth.uid()'::regprocedure, 'auth.jwt()'::regprocedure) or f.prosrc ~ 'auth\.(uid|jwt)\('))
    and not exists (select 1 from pg_policy r
                    where r.polrelid = p.polrelid and not r.polpermissive and r.polcmd::text in ('*', c.cmd)
                      and coalesce(pg_get_expr(r.polqual, r.polrelid), pg_get_expr(r.polwithcheck, r.polrelid)) like '%falta_segundo_passo%');
  assert faltam is null, 'sem a regra dos dois passos (ver o fim da migração 20261220060000): ' || faltam;
  -- E as públicas continuam sem ela: abrem a quem estiver a meio de entrar.
  assert not exists (select 1 from pg_policy where not polpermissive and polrelid::regclass::text in ('countries', 'linguas', 'empresa', 'regras_parametros'));
  assert not has_function_privilege('anon', 'public.falta_segundo_passo()', 'execute');
end $$;

begin;
-- a: tem 2FA. b: colega de equipa, sem 2FA.
insert into auth.users (id, email) values
  ('00000000-0000-4000-8000-0000000065a0', 'ana.passos@exemplo.pt'), ('00000000-0000-4000-8000-0000000065b0', 'rui.passos@exemplo.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-4000-8000-0000000065a0', 'Ana', 'P', '1990-01-01', 'ana_passos'),
  ('00000000-0000-4000-8000-0000000065b0', 'Rui', 'P', '1990-01-01', 'rui_passos');
insert into public.addresses (user_id, rua, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico in ('ana_passos', 'rui_passos');
insert into auth.mfa_factors (user_id, status) values
  ('00000000-0000-4000-8000-0000000065a0', 'verified'), ('00000000-0000-4000-8000-0000000065b0', 'unverified');
insert into auth.sessions (id, user_id, aal) values
  ('00000000-0000-4000-8000-0000000065a1', '00000000-0000-4000-8000-0000000065a0', 'aal1'),  -- só a palavra-passe ou o link
  ('00000000-0000-4000-8000-0000000065a2', '00000000-0000-4000-8000-0000000065a0', 'aal2'),  -- os dois passos
  ('00000000-0000-4000-8000-0000000065a3', '00000000-0000-4000-8000-0000000065a0', 'aal1'),  -- o PC ligado
  ('00000000-0000-4000-8000-0000000065b1', '00000000-0000-4000-8000-0000000065b0', 'aal1'),
  ('00000000-0000-4000-8000-0000000065b3', '00000000-0000-4000-8000-0000000065b0', 'aal1');  -- o PC do b
insert into public.app_dispositivos (user_id, session_id) values
  ('00000000-0000-4000-8000-0000000065a0', '00000000-0000-4000-8000-0000000065a3'),
  ('00000000-0000-4000-8000-0000000065b0', '00000000-0000-4000-8000-0000000065b3');
insert into public.teams (id, nome, owner_id) values ('00000000-0000-4000-8000-0000000065e0', 'Equipa P', '00000000-0000-4000-8000-0000000065b0');
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-4000-8000-0000000065e0', '00000000-0000-4000-8000-0000000065b0', 'dono', now() - interval '1 hour'),
  ('00000000-0000-4000-8000-0000000065e0', '00000000-0000-4000-8000-0000000065a0', 'membro', now() - interval '1 hour');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-4000-8000-0000000065d1', '00000000-0000-4000-8000-0000000065a0', 'f1-25', 2026, 'pista:5', 'f1', 'treino'),
  ('00000000-0000-4000-8000-0000000065d2', '00000000-0000-4000-8000-0000000065b0', 'f1-25', 2026, 'pista:5', 'f1', 'treino');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-4000-8000-0000000065d1', '00000000-0000-4000-8000-0000000065a0', 1, 90000, true),
  ('00000000-0000-4000-8000-0000000065d2', '00000000-0000-4000-8000-0000000065b0', 1, 91000, true);
insert into public.driver_prefs (user_id, texto) values ('00000000-0000-4000-8000-0000000065a0', 'versao=1');
insert into storage.objects (bucket_id, name, metadata) values
  ('laps', '00000000-0000-4000-8000-0000000065a0/00000000-0000-4000-8000-0000000065d1/1.zst', '{"size": 10}'),
  ('clips', '00000000-0000-4000-8000-0000000065a0/00000000-0000-4000-8000-0000000065c1.mp4', '{"size": 10}');

-- 2. Só com o primeiro passo: nada em tabela nenhuma, nem dele nem da equipa; e não escreve.
select pg_temp.como('a0', 'a1');
do $$
declare
  nova text := $q$insert into public.sessions (jogo, ano_regras, pista, carro, tipo_sessao) values ('f1-25', 2026, 'pista:5', 'f1', 'treino')$q$;
  n int;
begin
  assert public.falta_segundo_passo();
  assert pg_temp.le() = '', 'com o primeiro passo leu: ' || pg_temp.le();
  assert pg_temp.codigo(nova) = '42501', 'com o primeiro passo escreveu: ' || pg_temp.codigo(nova);
  assert pg_temp.codigo($q$insert into storage.objects (bucket_id, name) values ('laps', '00000000-0000-4000-8000-0000000065a0/00000000-0000-4000-8000-0000000065d1/2.zst')$q$) = '42501', 'enviou um ficheiro';
  update public.profiles set nome = 'Outra'; get diagnostics n = row_count; assert n = 0, 'mudou o perfil';
  delete from public.sessions; get diagnostics n = row_count; assert n = 0, 'apagou sessões';
  delete from storage.objects; get diagnostics n = row_count; assert n = 0, 'apagou ficheiros';
  -- O que é público continua a abrir, e pode-se tentar o código.
  assert (select count(*) > 0 from public.countries) and (select count(*) > 0 from public.linguas), 'o público fechou';
  assert (select count(*) >= 0 from public.public_setups), 'a biblioteca fechou';
  assert public.tentar_2fa(), 'não deixou tentar o código';
end $$;
reset role;
-- Nem com o id da sessão do PC de outro, nem sem dizer de que sessão é.
select pg_temp.como('a0', 'b3');
do $$ begin assert pg_temp.le() = '', 'serviu-se do PC de outro'; end $$;
reset role;
select pg_temp.como('a0', null);
do $$ begin assert pg_temp.le() = '', 'sem session_id leu'; end $$;
reset role;

-- 3. Com os dois passos: tudo como antes (o dele e o da equipa).
create function pg_temp.confere(quem text) returns void language plpgsql as $$
begin
  assert (select count(*) from public.profiles) = 1 and (select count(*) from public.addresses) = 1 and (select count(*) from public.driver_prefs) = 1
     and (select count(*) from public.sessions) = 2 and (select count(*) from public.laps) = 2 and (select count(*) from public.team_members) = 2
     and (select count(*) from storage.objects) = 2, quem || ' lê: ' || pg_temp.le();
  assert pg_temp.codigo($q$insert into public.laps (session_id, numero, tempo_ms, valida) values ('00000000-0000-4000-8000-0000000065d1', 2, 90500, true)$q$) = 'ok', quem || ' não envia voltas';
  assert pg_temp.codigo($q$insert into storage.objects (bucket_id, name) values ('laps', '00000000-0000-4000-8000-0000000065a0/00000000-0000-4000-8000-0000000065d1/2.zst')$q$) = 'ok', quem || ' não envia ficheiros';
  assert pg_temp.codigo($q$update public.driver_prefs set texto = texto$q$) = 'ok';
  -- Limpa o que enviou, para conferir outra vez com outra sessão.
  delete from public.laps where numero = 2;
  delete from storage.objects where name like '%/2.zst';
end $$;
grant execute on function pg_temp.confere(text) to public;
select pg_temp.como('a0', 'a2', 'aal2');
do $$ begin perform pg_temp.confere('com os dois passos'); end $$;
reset role;

-- 4. O PC ligado (nasce só com o primeiro passo): lê e envia como até aqui.
select pg_temp.como('a0', 'a3');
do $$ begin perform pg_temp.confere('o PC ligado'); end $$;
reset role;
-- Desligado no site: a sessão acabou e o token que sobra recebe 401 (não uma recusa, que fazia a
-- app deitar fora as voltas por enviar).
select pg_temp.como('a0', 'a2', 'aal2');
do $$ begin
  assert public.desligar_dispositivo((select id from public.app_dispositivos where session_id = '00000000-0000-4000-8000-0000000065a3'));
end $$;
reset role;
select pg_temp.como('a0', 'a3');
do $$ begin
  assert pg_temp.codigo('select 1 from public.laps') = 'PT401', pg_temp.codigo('select 1 from public.laps');
  assert pg_temp.codigo($q$insert into public.laps (session_id, numero, tempo_ms, valida) values ('00000000-0000-4000-8000-0000000065d1', 3, 90500, true)$q$) = 'PT401';
end $$;
reset role;

-- Ligado antes de a conta ter 2FA: ao ligar o 2FA o Auth apaga essa sessão, e a linha do PC fica. O
-- token que sobra (até 1 hora) já não lê, mesmo com o PC na lista.
insert into public.app_dispositivos (user_id, session_id) values ('00000000-0000-4000-8000-0000000065a0', '00000000-0000-4000-8000-0000000065a4');
select pg_temp.como('a0', 'a4');
do $$ begin
  assert pg_temp.codigo('select 1 from public.profiles') = 'PT401', 'PC sem sessão: ' || pg_temp.codigo('select 1 from public.profiles');
  assert pg_temp.codigo($q$insert into public.laps (session_id, numero, tempo_ms, valida) values ('00000000-0000-4000-8000-0000000065d1', 4, 90500, true)$q$) = 'PT401';
end $$;
reset role;

-- 5. Quem não tem 2FA (ou só o começou a ligar) não nota nada, nem deixa de ver o colega.
select pg_temp.como('b0', 'b1');
do $$ begin
  assert not public.falta_segundo_passo();
  assert (select count(*) from public.profiles) = 1 and (select count(*) from public.sessions) = 2 and (select count(*) from public.laps) = 2, pg_temp.le();
  assert pg_temp.codigo($q$insert into public.sessions (jogo, ano_regras, pista, carro, tipo_sessao) values ('f1-25', 2026, 'pista:5', 'f1', 'treino')$q$) = 'ok';
end $$;
reset role;

-- 6. Conta com 2FA e o registo por acabar (sem perfil): o segundo passo faz-se na mesma, senão ficava
-- presa entre o registo, que o pede, e um código certo que nunca servia.
insert into auth.users (id, email) values ('00000000-0000-4000-8000-0000000065f0', 'sem.perfil@exemplo.pt');
insert into auth.mfa_factors (id, user_id, status) values ('00000000-0000-4000-8000-0000000065f1', '00000000-0000-4000-8000-0000000065f0', 'verified');
insert into auth.sessions (id, user_id, aal) values ('00000000-0000-4000-8000-0000000065f2', '00000000-0000-4000-8000-0000000065f0', 'aal2');
insert into auth.mfa_challenges (id, factor_id, verified_at) values ('00000000-0000-4000-8000-0000000065f3', '00000000-0000-4000-8000-0000000065f1', now());
do $$
declare u uuid := '00000000-0000-4000-8000-0000000065f0'; d uuid := '00000000-0000-4000-8000-0000000065f3';
begin
  assert public.registar_2fa(u, d), 'sem perfil, o desafio não ficou registado';
  assert public.marcar_2fa(u, '00000000-0000-4000-8000-0000000065f2', d), 'sem perfil, a sessão não ficou marcada';
  -- Apagada a conta, não fica nada dela.
  delete from auth.users where id = u;
  assert not exists (select 1 from public.desafios_2fa where user_id = u) and not exists (select 1 from public.sessoes_2fa where user_id = u);
end $$;
rollback;
