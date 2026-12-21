-- 4.7 Convites para a beta (a quem ainda não se inscreveu): só o Super Admin com 2FA convida;
-- código de uso único, guardado só como SHA-256; só serve ao e-mail confirmado do convite;
-- validade, revogação, limites, registo de quem convidou e apagar a conta.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal2') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal)::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlstate || ':' || sqlerrm;
end $$;
grant execute on function pg_temp.as_user(uuid, text), pg_temp.erro(text) to public;

begin;
-- Códigos devolvidos ao Super Admin, guardados só durante o teste.
create temp table cod (nome text primary key, codigo text not null);
grant all on cod to public;

insert into auth.users (id, email, email_confirmed_at) values
  ('00000000-0000-0000-0000-0000000505ad', 'admin@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000505a1', 'Ana.Convite@Exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000505a2', 'bruno@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000505a3', 'carla@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000505a4', 'dani@exemplo.pt', null),
  ('00000000-0000-0000-0000-0000000505a5', 'eva@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000505a6', 'filipe@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000505a7', 'gil@exemplo.pt', now());
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000505ad', 'S', 'S', '1990-01-01', 'conv_admin'),
  ('00000000-0000-0000-0000-0000000505a1', 'A', 'A', '1990-01-01', 'conv_ana'),
  ('00000000-0000-0000-0000-0000000505a2', 'B', 'B', '1990-01-01', 'conv_bruno'),
  ('00000000-0000-0000-0000-0000000505a4', 'D', 'D', '1990-01-01', 'conv_dani'),
  ('00000000-0000-0000-0000-0000000505a5', 'E', 'E', '1990-01-01', 'conv_eva'),
  ('00000000-0000-0000-0000-0000000505a6', 'F', 'F', '1990-01-01', 'conv_filipe'),
  ('00000000-0000-0000-0000-0000000505a7', 'G', 'G', '1990-01-01', 'conv_gil');
-- A Carla (a3) tem conta no Auth mas ainda não tem perfil (registo por acabar).
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000505ad');

-- 1. Permissões: tabela fechada, funções internas fechadas, anónimo fora.
do $$ begin
  assert not has_table_privilege('authenticated', 'public.beta_convites', 'select'), 't1';
  assert not has_table_privilege('authenticated', 'public.beta_convites', 'insert'), 't2';
  assert not has_table_privilege('authenticated', 'public.beta_convites', 'update'), 't3';
  assert not has_table_privilege('authenticated', 'public.beta_convites', 'delete'), 't4';
  assert not has_table_privilege('anon', 'public.beta_convites', 'select'), 't5';
  assert (select relrowsecurity from pg_class where oid = 'public.beta_convites'::regclass), 'RLS ligada';
  assert not has_function_privilege('authenticated', 'public.beta_convite_hash(text)', 'execute'), 'hash interno';
  assert not has_function_privilege('anon', 'public.beta_convite_hash(text)', 'execute'), 'hash interno anon';
  assert not has_function_privilege('authenticated', 'public.beta_meu_email()', 'execute'), 'email interno';
  assert not has_function_privilege('anon', 'public.beta_meu_email()', 'execute'), 'email interno anon';
  assert not has_function_privilege('anon', 'public.beta_convidar(text, text, date, int)', 'execute'), 'anon convidar';
  assert not has_function_privilege('anon', 'public.beta_convites_lista()', 'execute'), 'anon lista';
  assert not has_function_privilege('anon', 'public.beta_convite_revogar(bigint)', 'execute'), 'anon revogar';
  assert not has_function_privilege('anon', 'public.ver_convite_beta(text)', 'execute'), 'anon ver';
  assert not has_function_privilege('anon', 'public.usar_convite_beta(text, text[], text, boolean)', 'execute'), 'anon usar';
  assert has_function_privilege('authenticated', 'public.ver_convite_beta(text)', 'execute'), 'piloto ver';
  assert has_function_privilege('authenticated', 'public.usar_convite_beta(text, text[], text, boolean)', 'execute'), 'piloto usar';
  -- Todas as funções novas: security definer com search_path vazio.
  assert (select bool_and(p.prosecdef and p.proconfig @> array['search_path=""'])
          from pg_proc p where p.pronamespace = 'public'::regnamespace
            and p.proname in ('beta_convidar', 'beta_convites_lista', 'beta_convite_revogar',
              'ver_convite_beta', 'usar_convite_beta', 'beta_meu_email')), 'security definer + search_path';
  assert (select count(*) from pg_proc p where p.pronamespace = 'public'::regnamespace
            and p.proname in ('beta_convidar', 'beta_convites_lista', 'beta_convite_revogar',
              'ver_convite_beta', 'usar_convite_beta', 'beta_meu_email')) = 6, 'seis funções';
end $$;

select pg_temp.as_user('00000000-0000-0000-0000-0000000505a1');
do $$ begin
  assert pg_temp.erro('select * from public.beta_convites') like '42501%', 'piloto não lê a tabela';
  assert pg_temp.erro($q$insert into public.beta_convites (email, lingua, codigo_hash, acesso_ate, expira_em)
    values ('x@exemplo.pt', 'pt', repeat('a', 64), current_date + 40, now() + interval '1 day')$q$) like '42501%', 'piloto não insere';
  assert pg_temp.erro($q$select public.beta_convidar('x@exemplo.pt', 'pt', current_date + 40, 7)$q$) like '42501%', 'piloto não convida';
  assert pg_temp.erro('select * from public.beta_convites_lista()') like '42501%', 'piloto não lista';
  assert pg_temp.erro('select public.beta_convite_revogar(1)') like '42501%', 'piloto não revoga';
  assert pg_temp.erro($q$select public.beta_convite_hash('x')$q$) like '42501%', 'piloto sem hash';
  assert pg_temp.erro('select public.beta_meu_email()') like '42501%', 'piloto sem beta_meu_email';
end $$;
reset role;

select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.erro($q$select * from public.ver_convite_beta('x')$q$) like '42501%', 'anon não vê';
  assert pg_temp.erro($q$select public.usar_convite_beta('x', array['acc'], '', true)$q$) like '42501%', 'anon não usa';
  assert pg_temp.erro($q$select public.beta_convidar('x@exemplo.pt', 'pt', current_date + 40, 7)$q$) like '42501%', 'anon não convida';
end $$;
reset role;

-- Super Admin sem 2FA não convida.
select pg_temp.as_user('00000000-0000-0000-0000-0000000505ad', 'aal1');
do $$ begin
  assert pg_temp.erro($q$select public.beta_convidar('x@exemplo.pt', 'pt', current_date + 40, 7)$q$) like '42501%', 'sem 2FA';
  assert pg_temp.erro('select * from public.beta_convites_lista()') like '42501%', 'sem 2FA lista';
  assert pg_temp.erro('select public.beta_convite_revogar(1)') like '42501%', 'sem 2FA revoga';
end $$;
reset role;

-- 2. Criar: validação.
select pg_temp.as_user('00000000-0000-0000-0000-0000000505ad');
do $$ begin
  assert pg_temp.erro($q$select public.beta_convidar('sem-arroba', 'pt', current_date + 40, 7)$q$) like '%email%', 'e-mail sem @';
  assert pg_temp.erro($q$select public.beta_convidar('a@b', 'pt', current_date + 40, 7)$q$) like '%email%', 'sem domínio';
  assert pg_temp.erro($q$select public.beta_convidar('', 'pt', current_date + 40, 7)$q$) like '%email%', 'vazio';
  assert pg_temp.erro($q$select public.beta_convidar(null, 'pt', current_date + 40, 7)$q$) like '%email%', 'nulo';
  assert pg_temp.erro($q$select public.beta_convidar('a b@exemplo.pt', 'pt', current_date + 40, 7)$q$) like '%email%', 'espaço';
  assert pg_temp.erro($q$select public.beta_convidar(E'a\u202E@exemplo.pt', 'pt', current_date + 40, 7)$q$) like '%email%', 'bidi';
  assert pg_temp.erro($q$select public.beta_convidar(repeat('a', 65) || '@exemplo.pt', 'pt', current_date + 40, 7)$q$) like '%email%', 'parte local longa';
  assert pg_temp.erro($q$select public.beta_convidar('a@@exemplo.pt', 'pt', current_date + 40, 7)$q$) like '%email%', 'dois @';
  assert pg_temp.erro($q$select public.beta_convidar('x@exemplo.pt', 'fr', current_date + 40, 7)$q$) like '%lingua%', 'língua';
  assert pg_temp.erro($q$select public.beta_convidar('x@exemplo.pt', null, current_date + 40, 7)$q$) like '%lingua%', 'língua nula';
  assert pg_temp.erro($q$select public.beta_convidar('x@exemplo.pt', 'pt', current_date + 40, 0)$q$) like '%dias%', '0 dias';
  assert pg_temp.erro($q$select public.beta_convidar('x@exemplo.pt', 'pt', current_date + 40, 31)$q$) like '%dias%', '31 dias';
  assert pg_temp.erro($q$select public.beta_convidar('x@exemplo.pt', 'pt', current_date + 40, null)$q$) like '%dias%', 'dias nulos';
  assert pg_temp.erro($q$select public.beta_convidar('x@exemplo.pt', 'pt', null, 7)$q$) like '%data%', 'data nula';
  assert pg_temp.erro($q$select public.beta_convidar('x@exemplo.pt', 'pt', (now() at time zone 'UTC')::date + 6, 7)$q$) like '%data%',
    'acesso acaba antes da validade';
  assert pg_temp.erro($q$select public.beta_convidar('x@exemplo.pt', 'pt', current_date + 400, 7)$q$) like '%data%', 'mais de um ano';
  assert (select count(*) from public.beta_convites_lista()) = 0, 'nada criado com erros';
end $$;

-- Criar: o código só aparece agora; na base de dados fica o SHA-256.
do $$
declare c text;
begin
  c := public.beta_convidar('  ANA.convite@exemplo.PT ', 'pt', (now() at time zone 'UTC')::date + 40, 7);
  insert into cod values ('ana', c);
  assert c ~ '^[A-Za-z0-9_-]{43}$', 'código base64url de 43 caracteres';
  insert into cod values ('bruno', public.beta_convidar('bruno@exemplo.pt', 'br', (now() at time zone 'UTC')::date + 30, 30));
  insert into cod values ('carla', public.beta_convidar('carla@exemplo.pt', 'es', (now() at time zone 'UTC')::date + 30, 1));
  insert into cod values ('dani', public.beta_convidar('dani@exemplo.pt', 'en', (now() at time zone 'UTC')::date + 30, 7));
  insert into cod values ('eva', public.beta_convidar('eva@exemplo.pt', 'pt', (now() at time zone 'UTC')::date + 40, 7));
  insert into cod values ('filipe', public.beta_convidar('filipe@exemplo.pt', 'pt', (now() at time zone 'UTC')::date + 40, 7));
  assert (select count(distinct codigo) from cod) = 6, 'códigos diferentes';
  assert pg_temp.erro($q$select public.beta_convidar('ana.convite@exemplo.pt', 'pt', current_date + 40, 7)$q$) like '%ja_convidado%',
    'um convite aberto por e-mail';
  assert pg_temp.erro($q$select public.beta_convidar(' Ana.Convite@Exemplo.pt', 'en', current_date + 40, 7)$q$) like '%ja_convidado%',
    'maiúsculas e espaços contam como o mesmo e-mail';
  assert (select count(*) from public.beta_convites_lista()) = 6, 'seis na lista';
  assert (select estado = 'aberto' and convidou = 'conv_admin' and usou is null and email = 'ana.convite@exemplo.pt'
          from public.beta_convites_lista() where lingua = 'pt' and email like 'ana%'), 'lista: e-mail normalizado e quem convidou';
  assert not exists (select 1 from information_schema.routines r
    join information_schema.parameters p on p.specific_name = r.specific_name
    where r.routine_name = 'beta_convites_lista' and p.parameter_name ilike '%codigo%'), 'a lista não devolve códigos';
end $$;
reset role;

do $$ begin
  -- Na tabela: nunca o código; o hash certo; validade; quem convidou.
  assert not exists (select 1 from public.beta_convites c join cod on cod.codigo = c.codigo_hash), 'código nunca guardado';
  assert (select count(*) from public.beta_convites c join cod on public.beta_convite_hash(cod.codigo) = c.codigo_hash) = 6, 'só o hash';
  assert (select bool_and(criado_por = '00000000-0000-0000-0000-0000000505ad') from public.beta_convites), 'quem convidou';
  assert (select expira_em between now() + interval '6 days 23 hours' and now() + interval '7 days 1 hour'
          from public.beta_convites where email = 'ana.convite@exemplo.pt'), 'validade de 7 dias';
  assert (select expira_em between now() + interval '29 days 23 hours' and now() + interval '30 days 1 hour'
          from public.beta_convites where email = 'bruno@exemplo.pt'), 'validade de 30 dias';
  assert (select lingua from public.beta_convites where email = 'bruno@exemplo.pt') = 'br', 'língua guardada';
  assert (select usado_em is null and usado_por is null and revogado_em is null from public.beta_convites where email = 'bruno@exemplo.pt'),
    'por usar';
  -- Regras da tabela (mesmo para o servidor).
  assert pg_temp.erro($q$insert into public.beta_convites (email, lingua, codigo_hash, acesso_ate, expira_em)
    values ('X@exemplo.pt', 'pt', repeat('a', 64), current_date + 40, now() + interval '1 day')$q$) like '23514%', 'e-mail em minúsculas';
  assert pg_temp.erro($q$insert into public.beta_convites (email, lingua, codigo_hash, acesso_ate, expira_em)
    values ('x@exemplo.pt', 'pt', 'abc', current_date + 40, now() + interval '1 day')$q$) like '23514%', 'hash hexadecimal';
  assert pg_temp.erro($q$insert into public.beta_convites (email, lingua, codigo_hash, acesso_ate, expira_em)
    values ('x@exemplo.pt', 'fr', repeat('a', 64), current_date + 40, now() + interval '1 day')$q$) like '23514%', 'língua da lista';
  assert pg_temp.erro($q$insert into public.beta_convites (email, lingua, codigo_hash, acesso_ate, expira_em)
    values ('x@exemplo.pt', 'pt', repeat('a', 64), current_date + 40, now() - interval '1 day')$q$) like '23514%', 'expira depois de criado';
  assert pg_temp.erro($q$update public.beta_convites set usado_em = now() where email = 'bruno@exemplo.pt'$q$) like '23514%',
    'usado tem quem usou';
  assert pg_temp.erro($q$insert into public.beta_convites (email, lingua, codigo_hash, acesso_ate, expira_em)
    select 'y@exemplo.pt', 'pt', codigo_hash, current_date + 40, now() + interval '1 day' from public.beta_convites limit 1$q$) like '23505%',
    'hash único';
end $$;

-- 3. Ver e usar.
-- A Ana (e-mail confirmado, com maiúsculas no Auth) vê o seu convite.
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a1');
do $$
declare c text := (select codigo from cod where nome = 'ana');
begin
  assert (select estado from public.ver_convite_beta(c)) = 'valido', 'válido para a Ana';
  assert (select acesso_ate from public.ver_convite_beta(c)) = (now() at time zone 'UTC')::date + 40, 'mostra até quando';
  assert (select estado from public.ver_convite_beta(null)) = 'invalido', 'nulo';
  assert (select estado from public.ver_convite_beta('curto')) = 'invalido', 'formato';
  assert (select estado from public.ver_convite_beta(c || 'x')) = 'invalido', 'comprido';
  assert (select estado from public.ver_convite_beta(repeat('A', 43))) = 'invalido', 'não existe';
  assert (select estado from public.ver_convite_beta(replace(c, substr(c, 1, 1), '.'))) = 'invalido', 'caracteres fora';
  assert (select acesso_ate from public.ver_convite_beta(repeat('A', 43))) is null, 'sem data quando inválido';
  -- O convite de outra pessoa não lhe serve (sem revelar o e-mail).
  assert (select estado from public.ver_convite_beta((select codigo from cod where nome = 'bruno'))) = 'outro_email', 'outro e-mail';
  assert (select acesso_ate from public.ver_convite_beta((select codigo from cod where nome = 'bruno'))) is null, 'outro: sem data';
  assert public.usar_convite_beta((select codigo from cod where nome = 'bruno'), array['acc'], '', true) = 'outro_email',
    'não usa o do Bruno';
  assert public.usar_convite_beta(repeat('A', 43), array['acc'], '', true) = 'invalido', 'usar inexistente';
  assert public.usar_convite_beta('mau', array['acc'], '', true) = 'invalido', 'usar mal formado';
  -- Consentimento, jogos e motivo como na inscrição.
  assert pg_temp.erro(format($q$select public.usar_convite_beta(%L, array['acc'], '', false)$q$, c)) like '%consentimento%', 'sem consentimento';
  assert pg_temp.erro(format($q$select public.usar_convite_beta(%L, array['acc'], '', null)$q$, c)) like '%consentimento%', 'consentimento nulo';
  assert pg_temp.erro(format($q$select public.usar_convite_beta(%L, array['gt7'], '', true)$q$, c)) like '%jogos%', 'jogo inválido';
  assert pg_temp.erro(format($q$select public.usar_convite_beta(%L, array[]::text[], '', true)$q$, c)) like '%jogos%', 'sem jogos';
  assert pg_temp.erro(format($q$select public.usar_convite_beta(%L, null, '', true)$q$, c)) like '%jogos%', 'jogos nulos';
  assert pg_temp.erro(format($q$select public.usar_convite_beta(%L, array['acc'], repeat('a', 501), true)$q$, c)) like '%motivo%', 'motivo longo';
  assert pg_temp.erro(format($q$select public.usar_convite_beta(%L, array['acc'], E'a\u202Eb', true)$q$, c)) like '%motivo%', 'motivo bidi';
  assert (select estado from public.ver_convite_beta(c)) = 'valido', 'ainda por usar depois dos erros';
end $$;
reset role;

-- Aceitar: entra na beta até ao fim do dia do convite (UTC), com registo de quem convidou.
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a1');
do $$
declare c text := (select codigo from cod where nome = 'ana');
begin
  assert public.usar_convite_beta(c, array['iracing', 'acc', 'acc'], '  vim por convite ', true) = 'aceite', 'aceite';
  assert (select estado = 'ativo' and jogos = array['acc', 'iracing'] and motivo = 'vim por convite'
          from public.minha_beta()), 'inscrição ativa com os dados';
  assert (select acesso_ate from public.minha_beta())
    = (((now() at time zone 'UTC')::date + 41)::timestamp at time zone 'UTC'), 'até ao fim do dia escolhido (UTC)';
  assert public.meu_plano() = 'beta', 'plano beta';
  -- Usar outra vez não muda nada (abrir o link de novo).
  assert public.usar_convite_beta(c, array['f1-25'], 'outra', true) = 'aceite', 'idempotente';
  assert (select jogos = array['acc', 'iracing'] from public.minha_beta()), 'não muda os dados';
  assert (select estado from public.ver_convite_beta(c)) = 'aceite', 'ver: aceite';
  assert (select acesso_ate from public.ver_convite_beta(c)) = (now() at time zone 'UTC')::date + 40, 'ver: data';
  -- Já está na beta: pode mandar feedback.
  assert public.enviar_feedback_beta('site', 'convite ok'), 'feedback';
end $$;
reset role;

do $$ begin
  assert public.na_beta('00000000-0000-0000-0000-0000000505a1'), 'na beta';
  assert public.tem_plano_pago('00000000-0000-0000-0000-0000000505a1'), 'funções pagas';
  assert (select usado_por = '00000000-0000-0000-0000-0000000505a1' and usado_em is not null
          from public.beta_convites where email = 'ana.convite@exemplo.pt'), 'marcado como usado';
  assert (select count(*) from public.beta_registo where piloto_id = '00000000-0000-0000-0000-0000000505a1') = 1, 'um registo só';
  assert (select admin = '00000000-0000-0000-0000-0000000505ad' and acao = 'convite' and piloto = 'conv_ana'
          and acesso_ate = (((now() at time zone 'UTC')::date + 41)::timestamp at time zone 'UTC')
          from public.beta_registo where piloto_id = '00000000-0000-0000-0000-0000000505a1'), 'registo: quem convidou';
  assert (select decidido_em is not null and consentimento_em is not null from public.beta_inscricoes
          where user_id = '00000000-0000-0000-0000-0000000505a1'), 'consentimento e decisão com data';
end $$;

-- O Bruno não consegue usar o convite já usado da Ana.
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a2');
do $$ begin
  assert (select estado from public.ver_convite_beta((select codigo from cod where nome = 'ana'))) = 'usado', 'usado por outro';
  assert public.usar_convite_beta((select codigo from cod where nome = 'ana'), array['acc'], '', true) = 'usado', 'não usa';
  assert public.meu_plano() = 'gratis', 'Bruno continua grátis';
  assert (select count(*) from public.minha_beta()) = 0, 'Bruno sem inscrição';
end $$;
reset role;

-- A Carla tem conta mas não acabou o registo (sem perfil): vê o convite, mas para aceitar
-- precisa do perfil.
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a3');
do $$
declare c text := (select codigo from cod where nome = 'carla');
begin
  assert (select estado from public.ver_convite_beta(c)) = 'valido', 'Carla vê';
  assert pg_temp.erro(format($q$select public.usar_convite_beta(%L, array['acc'], '', true)$q$, c)) like '%perfil%', 'sem perfil';
end $$;
reset role;
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
  values ('00000000-0000-0000-0000-0000000505a3', 'C', 'C', '1990-01-01', 'conv_carla');
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a3');
do $$ begin
  assert public.usar_convite_beta((select codigo from cod where nome = 'carla'), array['f1-25'], '', true) = 'aceite',
    'depois do registo, aceita';
  assert public.meu_plano() = 'beta', 'Carla na beta';
end $$;
reset role;

-- A Dani ainda não confirmou o e-mail no Auth: o convite com esse e-mail não lhe serve.
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a4');
do $$ begin
  assert (select estado from public.ver_convite_beta((select codigo from cod where nome = 'dani'))) = 'outro_email', 'e-mail por confirmar';
  assert public.usar_convite_beta((select codigo from cod where nome = 'dani'), array['acc'], '', true) = 'outro_email', 'não usa';
end $$;
reset role;
update auth.users set email_confirmed_at = now() where id = '00000000-0000-0000-0000-0000000505a4';
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a4');
do $$ begin
  assert (select estado from public.ver_convite_beta((select codigo from cod where nome = 'dani'))) = 'valido', 'confirmado: válido';
end $$;
reset role;
-- Mudar o e-mail da conta para outro: o convite deixa de servir.
update auth.users set email = 'dani.nova@exemplo.pt' where id = '00000000-0000-0000-0000-0000000505a4';
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a4');
do $$ begin
  assert public.usar_convite_beta((select codigo from cod where nome = 'dani'), array['acc'], '', true) = 'outro_email', 'e-mail mudado';
end $$;
reset role;

-- A Eva já estava na beta até mais tarde: fica a data maior. O Filipe tinha sido recusado:
-- o convite (decisão do Super Admin) põe-no na beta.
update auth.users set email = 'dani@exemplo.pt' where id = '00000000-0000-0000-0000-0000000505a4';
insert into public.beta_inscricoes (user_id, jogos, motivo, consentimento_em, estado, acesso_ate, decidido_em) values
  ('00000000-0000-0000-0000-0000000505a5', array['acc'], '', now(), 'ativo', now() + interval '200 days', now()),
  ('00000000-0000-0000-0000-0000000505a6', array['acc'], '', now(), 'recusado', null, now());
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a5');
do $$ begin
  assert public.usar_convite_beta((select codigo from cod where nome = 'eva'), array['f1-25'], '', true) = 'aceite', 'Eva aceita';
  assert (select acesso_ate > now() + interval '199 days' from public.minha_beta()), 'Eva fica com a data maior';
  assert (select jogos = array['f1-25'] from public.minha_beta()), 'jogos atualizados';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a6');
do $$ begin
  assert (select estado from public.minha_beta()) = 'recusado', 'antes: recusado';
  assert public.usar_convite_beta((select codigo from cod where nome = 'filipe'), array['acc'], '', true) = 'aceite', 'Filipe aceita';
  assert (select estado = 'ativo' and acesso_ate > now() + interval '40 days' from public.minha_beta()), 'Filipe ativo';
end $$;
reset role;
do $$ begin
  assert (select acao from public.beta_registo where piloto_id = '00000000-0000-0000-0000-0000000505a6') = 'convite', 'registo do Filipe';
  assert (select acesso_ate > now() + interval '199 days' from public.beta_registo
          where piloto_id = '00000000-0000-0000-0000-0000000505a5'), 'registo da Eva com a data que ficou';
end $$;

-- 4. Validade: um convite acabado não serve.
update public.beta_convites set expira_em = now() - interval '1 second', criado_em = now() - interval '2 days'
where email = 'bruno@exemplo.pt';
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a2');
do $$ begin
  assert (select estado from public.ver_convite_beta((select codigo from cod where nome = 'bruno'))) = 'expirado', 'expirado';
  assert public.usar_convite_beta((select codigo from cod where nome = 'bruno'), array['acc'], '', true) = 'expirado', 'não usa expirado';
  assert public.meu_plano() = 'gratis', 'continua grátis';
end $$;
reset role;

-- 5. Revogar: só convites por usar; depois pode convidar-se outra vez o mesmo e-mail.
select pg_temp.as_user('00000000-0000-0000-0000-0000000505ad');
do $$
declare idd bigint := (select id from public.beta_convites_lista() where email = 'dani@exemplo.pt');
  ida bigint := (select id from public.beta_convites_lista() where email = 'ana.convite@exemplo.pt');
begin
  assert (select estado from public.beta_convites_lista() where id = ida) = 'usado', 'lista: usado';
  assert (select usou from public.beta_convites_lista() where id = ida) = 'conv_ana', 'lista: quem usou';
  assert (select estado from public.beta_convites_lista() where email = 'bruno@exemplo.pt') = 'expirado', 'lista: expirado';
  assert public.beta_convite_revogar(idd), 'revogado';
  assert not public.beta_convite_revogar(idd), 'segunda vez não';
  assert not public.beta_convite_revogar(ida), 'usado não se revoga';
  assert not public.beta_convite_revogar(-1), 'inexistente';
  assert (select estado from public.beta_convites_lista() where id = idd) = 'revogado', 'lista: revogado';
  insert into cod values ('dani2', public.beta_convidar('dani@exemplo.pt', 'pt', current_date + 40, 7));
  -- O expirado também deixa convidar de novo.
  insert into cod values ('bruno2', public.beta_convidar('bruno@exemplo.pt', 'pt', current_date + 40, 7));
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a4');
do $$ begin
  assert (select estado from public.ver_convite_beta((select codigo from cod where nome = 'dani'))) = 'invalido', 'revogado: inválido';
  assert public.usar_convite_beta((select codigo from cod where nome = 'dani'), array['acc'], '', true) = 'invalido', 'revogado não serve';
  assert public.usar_convite_beta((select codigo from cod where nome = 'dani2'), array['acc'], '', true) = 'aceite', 'o novo serve';
end $$;
reset role;

-- 5b. O Gil foi terminado da beta: a lista mostra-o ao lado do convite. Com 2FA ligado, só
-- vê e aceita com o 2FA feito na sessão.
insert into public.beta_inscricoes (user_id, jogos, motivo, consentimento_em, estado, acesso_ate, decidido_em)
  values ('00000000-0000-0000-0000-0000000505a7', array['acc'], '', now(), 'terminado', null, now());
insert into auth.mfa_factors (user_id, status) values ('00000000-0000-0000-0000-0000000505a7', 'verified');
select pg_temp.as_user('00000000-0000-0000-0000-0000000505ad');
do $$ begin
  insert into cod values ('gil', public.beta_convidar('GIL@exemplo.pt', 'pt', current_date + 40, 7));
  assert (select inscricao from public.beta_convites_lista() where email = 'gil@exemplo.pt') = 'terminado', 'lista: inscrição terminada';
  assert (select inscricao from public.beta_convites_lista() where email = 'eva@exemplo.pt') = 'ativo', 'lista: inscrição ativa';
  assert (select inscricao from public.beta_convites_lista() where email = 'dani@exemplo.pt' and estado = 'usado') = 'ativo',
    'lista: a Dani já aceitou o novo';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a7', 'aal1');
do $$ begin
  assert pg_temp.erro($q$select * from public.ver_convite_beta((select codigo from cod where nome = 'gil'))$q$) like '%dois_passos%', 'ver sem 2FA';
  assert pg_temp.erro($q$select public.usar_convite_beta((select codigo from cod where nome = 'gil'), array['acc'], '', true)$q$)
    like '%dois_passos%', 'usar sem 2FA';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000505a7', 'aal2');
do $$ begin
  assert (select estado from public.ver_convite_beta((select codigo from cod where nome = 'gil'))) = 'valido', 'com 2FA vê';
  assert pg_temp.erro('select public.apagar_convites_beta_antigos()') like '42501%', 'limpeza só do servidor';
  assert pg_temp.erro('select public.beta_dois_passos_ok()') like '42501%', 'verificação interna';
end $$;
reset role;
do $$ begin
  assert has_function_privilege('service_role', 'public.apagar_convites_beta_antigos()', 'execute'), 'servidor limpa';
  assert not has_function_privilege('anon', 'public.apagar_convites_beta_antigos()', 'execute'), 'anon não limpa';
end $$;

-- 6. Limites: até 20 criados em 24 h e até 100 por usar.
-- Já há 8 criados nas últimas 24 h (o do Bruno ficou com criado_em de há 2 dias).
select pg_temp.as_user('00000000-0000-0000-0000-0000000505ad');
do $$
declare i int; n int := (select count(*) from public.beta_convites_lista() where criado_em > now() - interval '24 hours');
begin
  assert n = 8, format('oito nas últimas 24 h, não %s', n);
  for i in 1..(20 - n) loop
    perform public.beta_convidar(format('lote%s@exemplo.pt', i), 'pt', current_date + 40, 7);
  end loop;
  assert pg_temp.erro($q$select public.beta_convidar('lote13@exemplo.pt', 'pt', current_date + 40, 7)$q$) like '%muitos_hoje%',
    'o 21.º em 24 h não';
end $$;
reset role;
-- Os de ontem deixam de contar para as 24 h, mas contam para os 100 abertos.
update public.beta_convites set criado_em = now() - interval '25 hours';
insert into public.beta_convites (email, lingua, codigo_hash, acesso_ate, expira_em, criado_em)
select format('massa%s@exemplo.pt', i), 'pt', encode(sha256(convert_to('massa' || i, 'UTF8')), 'hex'),
  current_date + 40, now() + interval '5 days', now() - interval '2 days'
from generate_series(1, 200) i
where i <= 100 - (select count(*) from public.beta_convites where usado_em is null and revogado_em is null and expira_em > now());
select pg_temp.as_user('00000000-0000-0000-0000-0000000505ad');
do $$ begin
  assert (select count(*) from public.beta_convites_lista() where estado = 'aberto') = 100, 'cem abertos';
  assert pg_temp.erro($q$select public.beta_convidar('mais@exemplo.pt', 'pt', current_date + 40, 7)$q$) like '%muitos_abertos%',
    'o 101.º aberto não';
  assert public.beta_convite_revogar((select id from public.beta_convites_lista() where email = 'massa1@exemplo.pt')), 'revoga um';
  assert pg_temp.erro($q$select public.beta_convidar('mais@exemplo.pt', 'pt', current_date + 40, 7)$q$) is null, 'há lugar de novo';
end $$;
reset role;

-- 7. Limpeza: por usar e acabados há mais de 30 dias apagam-se ao criar o próximo; os
-- usados ficam.
update public.beta_convites set expira_em = now() - interval '31 days', criado_em = now() - interval '40 days'
where email like 'massa%' and email <> 'massa1@exemplo.pt';
update public.beta_convites set revogado_em = now() - interval '31 days', criado_em = now() - interval '40 days',
  expira_em = now() - interval '35 days'
where email = 'massa1@exemplo.pt';
update public.beta_convites set expira_em = now() - interval '31 days', criado_em = now() - interval '40 days'
where email = 'ana.convite@exemplo.pt';
select pg_temp.as_user('00000000-0000-0000-0000-0000000505ad');
do $$ begin
  perform public.beta_convidar('limpa@exemplo.pt', 'pt', current_date + 40, 7);
end $$;
reset role;
do $$ begin
  assert not exists (select 1 from public.beta_convites where email like 'massa%'), 'acabados há muito apagados (também revogados)';
  assert exists (select 1 from public.beta_convites where email = 'ana.convite@exemplo.pt'), 'usado fica';
  assert exists (select 1 from public.beta_convites where email = 'limpa@exemplo.pt'), 'o novo existe';
end $$;

-- 7b. Preparar o apagamento da conta do Bruno: saem os convites por usar com o e-mail dele.
do $$
declare r jsonb;
begin
  assert exists (select 1 from public.beta_convites where email = 'bruno@exemplo.pt' and usado_em is null), 'antes: há';
  assert public.apagar_convites_beta_antigos() = 0, 'nada antigo para limpar';
  r := public.preparar_apagar_conta('00000000-0000-0000-0000-0000000505a2');
  assert (r ->> 'convites_beta')::int >= 1, r::text;
  assert not exists (select 1 from public.beta_convites where email = 'bruno@exemplo.pt'), 'convites do Bruno apagados';
  assert exists (select 1 from public.beta_convites where email = 'carla@exemplo.pt'), 'os dos outros ficam';
end $$;

-- 8. Apagar contas: o convite usado sai com a conta de quem o usou; o do Super Admin fica
-- sem quem convidou (como no registo).
delete from public.profiles where id = '00000000-0000-0000-0000-0000000505a1';
do $$ begin
  assert not exists (select 1 from public.beta_convites where email = 'ana.convite@exemplo.pt'), 'convite usado apagado com a conta';
  assert not exists (select 1 from public.beta_registo where piloto_id = '00000000-0000-0000-0000-0000000505a1'), 'registo apagado';
end $$;
delete from public.super_admins where user_id = '00000000-0000-0000-0000-0000000505ad';
delete from public.profiles where id = '00000000-0000-0000-0000-0000000505ad';
do $$ begin
  assert (select count(*) from public.beta_convites where criado_por is not null) = 0, 'sem quem convidou';
  assert (select count(*) from public.beta_convites) > 0, 'os convites ficam';
  assert (select bool_and(admin is null) from public.beta_registo
          where piloto_id in ('00000000-0000-0000-0000-0000000505a3', '00000000-0000-0000-0000-0000000505a6')), 'registo sem admin';
end $$;
rollback;
