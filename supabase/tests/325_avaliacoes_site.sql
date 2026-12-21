-- Avaliações no site (4.10): só com autorização e revistas pelo Super Admin; qualquer mudança
-- volta a "por rever"; a média pública é de todas; o público vê só o que se publica.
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

begin;
-- A: avalia e autoriza; B: avaliação negativa sem autorização; N: piloto qualquer; S: admin.
insert into auth.users (id) values
  ('00000000-0000-0000-0000-0000000325a1'), ('00000000-0000-0000-0000-0000000325a2'),
  ('00000000-0000-0000-0000-0000000325a3'), ('00000000-0000-0000-0000-0000000325a9');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000325a1', 'Ana', 'Real', '1990-01-01', 'site_a'),
  ('00000000-0000-0000-0000-0000000325a2', 'B', 'B', '1990-01-01', 'site_b'),
  ('00000000-0000-0000-0000-0000000325a3', 'N', 'N', '1990-01-01', 'site_n'),
  ('00000000-0000-0000-0000-0000000325a9', 'S', 'S', '1990-01-01', 'site_s');
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000325a9');
insert into public.sessions (user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at) values
  ('00000000-0000-0000-0000-0000000325a1', 'f1-25', 2026, 'pista:10', 'f1', 'treino', now() - interval '40 days');
insert into public.avaliacoes (user_id, estrelas, frase) values ('00000000-0000-0000-0000-0000000325a2', 1, 'Não gostei');

select pg_temp.as_user('00000000-0000-0000-0000-0000000325a1');
do $$ begin
  assert public.minha_avaliacao_site() is null, 'sem avaliação';
  assert public.guardar_avaliacao(5, 'Ótimo', true), 'A guarda';
  assert public.minha_avaliacao_site() = 'por_rever', 'A por rever';
end $$;
reset role;

-- Ninguém vê a tabela das revisões; só o Super Admin (com 2FA) revê.
select pg_temp.as_user(null);
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.avaliacoes_revistas$q$) = '42501', 'anon tabela';
  assert pg_temp.sqlstate($q$select * from public.avaliacoes_site_admin()$q$) = '42501', 'anon lista';
  assert pg_temp.sqlstate($q$select public.rever_avaliacao('00000000-0000-0000-0000-0000000325a1', now(), 'site_a', true)$q$) = '42501', 'anon revê';
  assert pg_temp.sqlstate($q$select public.minha_avaliacao_site()$q$) = '42501', 'anon estado';
  assert pg_temp.sqlstate($q$select public.avaliacao_estado_site(null::public.avaliacoes, null::public.avaliacoes_revistas, null::text)$q$) = '42501', 'anon interna';
  -- Antes de rever: nada público, mas a média conta as duas.
  assert (select count(*) from public.avaliacoes_publicas()) = 0, 'nada publicado';
  assert (select (total, media, publicadas) = (2::bigint, 3.0::numeric, 0::bigint) from public.avaliacoes_resumo()), 'média de todas';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000325a3');
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.avaliacoes_revistas$q$) = '42501', 'piloto tabela';
  assert pg_temp.sqlstate($q$select * from public.avaliacoes_site_admin()$q$) = '42501', 'piloto lista';
  assert pg_temp.sqlstate($q$select public.rever_avaliacao('00000000-0000-0000-0000-0000000325a1', now(), 'site_a', true)$q$) = '42501', 'piloto revê';
  assert public.minha_avaliacao_site() is null, 'N sem avaliação';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000325a9', 'aal1');
do $$ begin
  assert pg_temp.sqlstate($q$select * from public.avaliacoes_site_admin()$q$) = '42501', 'admin sem 2FA';
  assert pg_temp.sqlstate($q$select public.rever_avaliacao('00000000-0000-0000-0000-0000000325a1', now(), 'site_a', true)$q$) = '42501', 'admin sem 2FA revê';
end $$;
reset role;

-- O Super Admin vê só as autorizadas (A, não B) e publica a versão que viu.
select pg_temp.as_user('00000000-0000-0000-0000-0000000325a9', 'aal2');
do $$
declare c timestamptz;
begin
  assert (select count(*) from public.avaliacoes_site_admin()) = 1, 'só a autorizada';
  select consentimento_em into c from public.avaliacoes_site_admin() where nome_publico = 'site_a' and estado = 'por_rever';
  assert c is not null, 'A por rever na lista';
  assert pg_temp.sqlstate($q$select public.rever_avaliacao('00000000-0000-0000-0000-0000000325a1', null, 'site_a', true)$q$) = '23514', 'sem versão';
  assert not public.rever_avaliacao('00000000-0000-0000-0000-0000000325a1', c - interval '1 second', 'site_a', true), 'outra versão';
  assert not public.rever_avaliacao('00000000-0000-0000-0000-0000000325a2', now(), 'site_b', true), 'B sem autorização';
  assert not public.rever_avaliacao('00000000-0000-0000-0000-0000000325a1', c, 'outro_nome', true), 'nome que não viu';
  assert public.rever_avaliacao('00000000-0000-0000-0000-0000000325a1', c, 'site_a', true), 'publica';
  assert (select estado = 'publicada' and revista_em is not null from public.avaliacoes_site_admin()), 'publicada';
end $$;
reset role;

-- O público vê A tal como foi guardada: nome público (nunca o nome verdadeiro), estrelas,
-- frase, só as chaves conhecidas dos números e o mês.
update public.avaliacoes set melhoria = '{"jogo":"f1-25","pista":"pista:10","carro":"f1","condicao":"seco","antes_ms":108000,"agora_ms":106800,"x":"fora"}'
where user_id = '00000000-0000-0000-0000-0000000325a1';
select pg_temp.as_user(null);
do $$ begin
  assert (select count(*) from public.avaliacoes_publicas()) = 1, 'uma publicada';
  assert (select (nome_publico, estrelas, frase) = ('site_a', 5::smallint, 'Ótimo') from public.avaliacoes_publicas()), 'como guardada';
  assert (select melhoria = '{"pista":"pista:10","condicao":"seco","antes_ms":108000,"agora_ms":106800}'::jsonb
          from public.avaliacoes_publicas()), 'só pista, condição e os tempos';
  assert (select mes = date_trunc('month', now() at time zone 'UTC')::date from public.avaliacoes_publicas()), 'o mês';
  assert (select publicadas = 1 from public.avaliacoes_resumo()), 'uma publicada no resumo';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000325a1');
do $$ begin
  assert public.minha_avaliacao_site() = 'publicada', 'A vê publicada';
end $$;
reset role;

-- A muda o nome público: volta a "por rever" (o nome novo não aparece sem revisão).
update public.profiles set nome_publico = 'site_a2' where id = '00000000-0000-0000-0000-0000000325a1';
select pg_temp.as_user(null);
do $$ begin
  assert (select count(*) from public.avaliacoes_publicas()) = 0, 'nome novo não aparece';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000325a9', 'aal2');
do $$ begin
  assert (select estado = 'por_rever' and nome_publico = 'site_a2' from public.avaliacoes_site_admin()), 'nome novo por rever';
end $$;
reset role;
update public.profiles set nome_publico = 'site_a' where id = '00000000-0000-0000-0000-0000000325a1';

-- A muda a frase: a data do consentimento renova-se e volta a "por rever" (sai do site).
-- (now() é o mesmo dentro da transação: recua-se a data guardada para se ver a diferença.
-- Os números postos à mão saem: o guardar_avaliacao volta a calculá-los, e A não tem voltas.)
update public.avaliacoes set melhoria = null where user_id = '00000000-0000-0000-0000-0000000325a1';
update public.avaliacoes set consentimento_em = consentimento_em - interval '2 days' where user_id = '00000000-0000-0000-0000-0000000325a1';
update public.avaliacoes_revistas set consentimento_em = consentimento_em - interval '2 days' where user_id = '00000000-0000-0000-0000-0000000325a1';
select pg_temp.as_user('00000000-0000-0000-0000-0000000325a1');
do $$ begin
  assert public.minha_avaliacao_site() = 'publicada', 'ainda publicada';
  assert public.guardar_avaliacao(5, 'Ótimo', true), 'igual';
  assert public.minha_avaliacao_site() = 'publicada', 'igual continua';
  assert public.guardar_avaliacao(5, 'Muito bom', true), 'frase nova';
  assert public.minha_avaliacao_site() = 'por_rever', 'mudou: por rever';
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert (select count(*) from public.avaliacoes_publicas()) = 0, 'saiu do site';
end $$;
reset role;

-- Recusar: não aparece, mas continua na média.
select pg_temp.as_user('00000000-0000-0000-0000-0000000325a9', 'aal2');
do $$
declare c timestamptz;
begin
  select consentimento_em into c from public.avaliacoes_site_admin();
  assert public.rever_avaliacao('00000000-0000-0000-0000-0000000325a1', c, 'site_a', false), 'recusa';
  assert (select estado = 'recusada' from public.avaliacoes_site_admin()), 'recusada';
end $$;
reset role;
select pg_temp.as_user(null);
do $$ begin
  assert (select count(*) from public.avaliacoes_publicas()) = 0, 'recusada não aparece';
  assert (select (total, media, publicadas) = (2::bigint, 3.0::numeric, 0::bigint) from public.avaliacoes_resumo()), 'continua na média';
end $$;
reset role;

-- Publicada e depois tirada a autorização: sai na hora; voltar a autorizar volta a "por rever".
select pg_temp.as_user('00000000-0000-0000-0000-0000000325a9', 'aal2');
select public.rever_avaliacao('00000000-0000-0000-0000-0000000325a1', (select consentimento_em from public.avaliacoes_site_admin()), 'site_a', true);
reset role;
update public.avaliacoes set consentimento_em = consentimento_em - interval '1 day' where user_id = '00000000-0000-0000-0000-0000000325a1';
update public.avaliacoes_revistas set consentimento_em = consentimento_em - interval '1 day' where user_id = '00000000-0000-0000-0000-0000000325a1';
select pg_temp.as_user('00000000-0000-0000-0000-0000000325a1');
do $$ begin
  assert public.minha_avaliacao_site() = 'publicada', 'publicada outra vez';
  assert public.guardar_avaliacao(5, 'Muito bom', false), 'tira';
  assert public.minha_avaliacao_site() = 'nao', 'sem autorização';
  assert (select count(*) from public.avaliacoes_publicas()) = 0, 'saiu na hora';
  assert public.guardar_avaliacao(5, 'Muito bom', true), 'volta a dar';
  assert public.minha_avaliacao_site() = 'por_rever', 'nova autorização: por rever';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000325a9', 'aal2');
do $$ begin
  assert (select count(*) from public.avaliacoes_site_admin() where estado = 'por_rever') = 1, 'na lista outra vez';
end $$;
reset role;

-- Apagar a conta apaga a revisão.
delete from public.profiles where id = '00000000-0000-0000-0000-0000000325a1';
do $$ begin
  assert not exists (select 1 from public.avaliacoes_revistas where user_id = '00000000-0000-0000-0000-0000000325a1'), 'revisão apagada';
end $$;
rollback;
