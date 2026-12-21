-- Exportar os meus dados (RGPD art. 15/20): só o próprio, nada de outros pilotos, todas as
-- tabelas com ligação ao piloto contadas.
\set ON_ERROR_STOP on

-- Sessão do piloto com o `amr` do JWT (entrou há `seg` segundos, por `metodo`) e o `aal`.
create function pg_temp.como(u uuid, seg int default 60, metodo text default 'otp', aal text default 'aal1') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', coalesce(u::text, ''), true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', aal,
    'amr', json_build_array(json_build_object('method', metodo, 'timestamp', extract(epoch from now())::bigint - seg)))::text, true);
  execute 'set local role ' || case when u is null then 'anon' else 'authenticated' end;
end $$;
create function pg_temp.erro(q text) returns text language plpgsql as $$
begin
  execute q;
  return null;
exception when others then
  return sqlerrm;
end $$;
grant execute on function pg_temp.como(uuid, int, text, text), pg_temp.erro(text) to public;

begin;
-- Ana e Bruno na mesma equipa (a RLS deixa a Ana ler as voltas do Bruno: a exportação não).
insert into auth.users (id, email) values
  ('00000000-0000-0000-0000-0000000043a0', 'ana.export@exemplo.pt'),
  ('00000000-0000-0000-0000-0000000043b0', 'bruno.export@exemplo.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-0000-0000-0000000043a0', 'Ana', 'Exporta', '1990-01-01', 'ana_exporta'),
  ('00000000-0000-0000-0000-0000000043b0', 'Bruno', 'Outro', '1990-01-01', 'bruno_outro');
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select id, 'Rua ' || nome, '1', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles
where id in ('00000000-0000-0000-0000-0000000043a0', '00000000-0000-0000-0000-0000000043b0');
insert into public.teams (id, nome, owner_id) values
  ('00000000-0000-0000-0000-0000000043fa', 'Equipa Exporta', '00000000-0000-0000-0000-0000000043a0');
insert into public.team_members (team_id, user_id, papel, joined_at) values
  ('00000000-0000-0000-0000-0000000043fa', '00000000-0000-0000-0000-0000000043a0', 'dono', now() - interval '2 days'),
  ('00000000-0000-0000-0000-0000000043fa', '00000000-0000-0000-0000-0000000043b0', 'membro', now() - interval '2 days');
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao) values
  ('00000000-0000-0000-0000-0000000043a1', '00000000-0000-0000-0000-0000000043a0', 'f1-25', 2026, 'pista:5', 'f1', 'treino'),
  ('00000000-0000-0000-0000-0000000043b1', '00000000-0000-0000-0000-0000000043b0', 'f1-25', 2026, 'pista:5', 'f1', 'treino');
insert into public.laps (session_id, user_id, numero, tempo_ms, valida) values
  ('00000000-0000-0000-0000-0000000043a1', '00000000-0000-0000-0000-0000000043a0', 1, 90000, true),
  ('00000000-0000-0000-0000-0000000043a1', '00000000-0000-0000-0000-0000000043a0', 2, 90500, true),
  ('00000000-0000-0000-0000-0000000043b1', '00000000-0000-0000-0000-0000000043b0', 1, 91000, true);
insert into public.radio_messages (session_id, user_id, origem, texto) values
  ('00000000-0000-0000-0000-0000000043a1', '00000000-0000-0000-0000-0000000043a0', 'piloto', 'rádio da Ana'),
  ('00000000-0000-0000-0000-0000000043b1', '00000000-0000-0000-0000-0000000043b0', 'piloto', 'rádio do Bruno');
-- Setup público da Ana avaliado e copiado pelo Bruno: a Ana vê os totais, não quem.
insert into public.public_setups (id, user_id, jogo, carro, pista, condicao, tipo, valores, avaliacao_media, copias) values
  ('00000000-0000-0000-0000-0000000043c1', '00000000-0000-0000-0000-0000000043a0', 'f1-25', 'f1', 'pista:5', 'seco', 'corrida', '{"asa_frente": 30}', 4.0, 1);
insert into public.setup_ratings (setup_id, user_id, nota) values
  ('00000000-0000-0000-0000-0000000043c1', '00000000-0000-0000-0000-0000000043b0', 4);
insert into public.convites (user_id, codigo) values ('00000000-0000-0000-0000-0000000043a0', 'a0a0a0a0a0');
insert into public.convidados (convidado, convidou) values
  ('00000000-0000-0000-0000-0000000043b0', '00000000-0000-0000-0000-0000000043a0');
insert into public.app_links (device_hash, user_code, ip_hash, pais, versao_app, user_id, expira_em)
values (repeat('d', 64), 'ABCDEFGH', repeat('e', 64), 'PT', '1.0.0', '00000000-0000-0000-0000-0000000043a0', now() + interval '10 minutes');
insert into public.country_waitlist (email, country) values ('ANA.EXPORT@exemplo.pt', 'US'), ('outra.export@exemplo.pt', 'US');

-- 1. Permissões: o anónimo não exporta; a função interna do JWT não é para o anónimo.
do $$ begin
  assert not has_function_privilege('anon', 'public.exportar_meus_dados()', 'execute');
  assert has_function_privilege('authenticated', 'public.exportar_meus_dados()', 'execute');
  assert not has_table_privilege('authenticated', 'public.exportacoes', 'select');
end $$;

-- 2. A Ana exporta: as dela, nada do Bruno (nem o id, nem o nome, nem o rádio, nem a volta).
select pg_temp.como('00000000-0000-0000-0000-0000000043a0');
do $$
declare
  r jsonb := public.exportar_meus_dados();
  t text := r::text;
begin
  assert r ->> 'formato' = 'lapsmate-exportacao-1';
  assert r -> 'conta' ->> 'email' = 'ana.export@exemplo.pt';
  assert r -> 'profiles' ->> 'nome_publico' = 'ana_exporta';
  assert r -> 'addresses' ->> 'rua' = 'Rua Ana';
  assert jsonb_array_length(r -> 'sessions') = 1 and jsonb_array_length(r -> 'laps') = 2, 'só as voltas dela: ' || (r -> 'laps')::text;
  assert jsonb_array_length(r -> 'radio_messages') = 1;
  assert r -> 'team_members' = '[{"equipa": "Equipa Exporta", "papel": "dono", "entrou_em": null, "saiu_em": null}]'::jsonb
         or jsonb_array_length(r -> 'team_members') = 1, 'só a pertença dela';
  assert jsonb_array_length(r -> 'public_setups') = 1 and (r -> 'public_setups' -> 0 ->> 'avaliacao_media')::numeric = 4.0;
  assert jsonb_array_length(r -> 'setup_ratings') = 0, 'as avaliações que ela deu (nenhuma), não as que recebeu';
  assert (r -> 'convidados' ->> 'convidei')::int = 1 and r -> 'convidados' -> 'fui_convidado_em' = 'null'::jsonb;
  assert r -> 'app_links' -> 0 ->> 'pais' = 'PT' and not (r -> 'app_links' -> 0 ? 'user_code')
         and position('ABCDEFGH' in t) = 0 and position(repeat('d', 64) in t) = 0 and position(repeat('e', 64) in t) = 0, 'sem códigos de segurança';
  assert jsonb_array_length(r -> 'country_waitlist') = 1, 'lista de espera pelo e-mail dela (sem maiúsculas)';
  assert position('00000000-0000-0000-0000-0000000043b0' in t) = 0, 'o id do Bruno aparece';
  assert position('bruno' in lower(t)) = 0, 'o Bruno aparece';
  assert position('rádio do Bruno' in t) = 0;
  assert jsonb_array_length(r -> 'exportacoes') = 1;
end $$;
reset role;

-- 3. Todas as tabelas ligadas ao piloto estão na exportação ou na lista de fora (decidida).
select pg_temp.como('00000000-0000-0000-0000-0000000043a0');
do $$
declare
  r jsonb := public.exportar_meus_dados();
  falta text;
begin
  select string_agg(t, ', ' order by t) into falta
  from (
    select distinct c.conrelid::regclass::text as t from pg_constraint c
    where c.contype = 'f' and c.confrelid in ('public.profiles'::regclass, 'auth.users'::regclass)
      and c.connamespace = 'public'::regnamespace
  ) x
  where not (r ? x.t)
    and x.t not in ('debrief_config', 'empresa', 'voz_config', 'voz_modelo', 'linguas');
  assert falta is null, 'tabelas ligadas ao piloto fora da exportação (decidir): ' || falta;
end $$;
reset role;

-- 4. Recusas: sessão antiga; só o 2FA recente (sessão roubada + 2FA novo); 2FA por fazer;
--    mais de 5 por hora; anónimo.
select pg_temp.como('00000000-0000-0000-0000-0000000043b0', 3600);
do $$ begin assert pg_temp.erro('select public.exportar_meus_dados()') = 'reentrar'; end $$;
reset role;
select pg_temp.como('00000000-0000-0000-0000-0000000043b0', 10, 'totp');
do $$ begin assert pg_temp.erro('select public.exportar_meus_dados()') = 'reentrar', 'o totp não é uma entrada'; end $$;
reset role;
insert into auth.mfa_factors (user_id, status) values ('00000000-0000-0000-0000-0000000043b0', 'verified');
select pg_temp.como('00000000-0000-0000-0000-0000000043b0', 10, 'otp', 'aal1');
do $$ begin assert pg_temp.erro('select public.exportar_meus_dados()') = 'dois_passos'; end $$;
reset role;
select pg_temp.como('00000000-0000-0000-0000-0000000043b0', 10, 'otp', 'aal2');
do $$ begin assert pg_temp.erro('select public.exportar_meus_dados()') is null, 'com o 2FA feito exporta'; end $$;
reset role;
-- A Ana já exportou 2 vezes; mais 3 passam, a 6.ª não.
select pg_temp.como('00000000-0000-0000-0000-0000000043a0');
do $$ begin
  for i in 1..3 loop
    assert pg_temp.erro('select public.exportar_meus_dados()') is null, 'exportação ' || i;
  end loop;
  assert pg_temp.erro('select public.exportar_meus_dados()') = 'muitas';
end $$;
reset role;
select pg_temp.como(null);
do $$ begin assert pg_temp.erro('select public.exportar_meus_dados()') is not null, 'anónimo'; end $$;
reset role;
rollback;

select 'Exportar os meus dados: todos os testes passaram';
