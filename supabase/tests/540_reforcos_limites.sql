-- Reforços de limites e de entrada recente (20261220048000).
\set ON_ERROR_STOP on
create function pg_temp.como(u uuid, sessao uuid, metodo text default 'otp') returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', u::text, true);
  perform set_config('request.jwt.claims', json_build_object('sub', u, 'aal', 'aal1', 'session_id', sessao,
    'amr', json_build_array(json_build_object('method', metodo, 'timestamp', extract(epoch from now())::bigint - 5)))::text, true);
  set local role authenticated;
end $$;
create function pg_temp.codigo(q text) returns text language plpgsql as $$
begin
  execute q;
  return 'ok';
exception when others then
  return sqlstate || ' ' || sqlerrm;
end $$;
grant execute on function pg_temp.como(uuid, uuid, text), pg_temp.codigo(text) to public;

begin;
insert into auth.users (id, email) values
  ('00000000-0000-4000-8000-0000000054a0', 'ana.limites@exemplo.pt'), ('00000000-0000-4000-8000-0000000054b0', 'bruno.limites@exemplo.pt');
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values
  ('00000000-0000-4000-8000-0000000054a0', 'Ana', 'L', '1990-01-01', 'ana_limites'),
  ('00000000-0000-4000-8000-0000000054b0', 'Bruno', 'L', '1990-01-01', 'bruno_limites');
insert into public.addresses (user_id, rua, codigo_postal, localidade, regiao, pais)
select id, 'Rua', '8500-000', 'Portimão', 'Faro', 'PT' from public.profiles where nome_publico in ('ana_limites', 'bruno_limites');
insert into auth.sessions (id, user_id) values
  ('00000000-0000-4000-8000-0000000054a1', '00000000-0000-4000-8000-0000000054a0'),  -- entrou no site
  ('00000000-0000-4000-8000-0000000054a2', '00000000-0000-4000-8000-0000000054a0'),  -- PC ligado
  ('00000000-0000-4000-8000-0000000054b1', '00000000-0000-4000-8000-0000000054b0');
insert into public.app_dispositivos (user_id, session_id) values
  ('00000000-0000-4000-8000-0000000054a0', '00000000-0000-4000-8000-0000000054a2');
insert into public.app_links (device_hash, user_code, ip_hash) values (repeat('5', 64), 'LMTSABCD', repeat('5', 64));

-- 1. Entrada recente: só a sessão do site, que exista e seja do próprio.
select pg_temp.como('00000000-0000-4000-8000-0000000054a0', '00000000-0000-4000-8000-0000000054a1');
do $$ begin
  assert public.entrada_recente(900), 'a sessão do site devia servir';
  assert public.exportar_meus_dados() ->> 'parte' = 'conta';
end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000000054a0', '00000000-0000-4000-8000-0000000054a2');
do $$ begin
  assert not public.entrada_recente(900), 'a sessão da app contou como entrada';
  assert pg_temp.codigo('select public.exportar_meus_dados()') like '%reentrar', 'a app exportou';
  assert pg_temp.codigo($q$select public.confirmar_ligacao('LMTSABCD')$q$) = '42501 sem_conta', 'a app ligou outro PC';
end $$;
reset role;
-- Desligar o PC apaga a sessão: o token que sobra também não serve.
delete from public.app_dispositivos where session_id = '00000000-0000-4000-8000-0000000054a2';
delete from auth.sessions where id = '00000000-0000-4000-8000-0000000054a2';
select pg_temp.como('00000000-0000-4000-8000-0000000054a0', '00000000-0000-4000-8000-0000000054a2');
do $$ begin
  assert not public.entrada_recente(900), 'sessão terminada contou';
  assert pg_temp.codigo($q$select public.confirmar_ligacao('LMTSABCD')$q$) = '42501 sem_conta', 'um PC desligado ligou outro';
end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000000054a0', '00000000-0000-4000-8000-0000000054b1');
do $$ begin assert not public.entrada_recente(900), 'sessão de outra conta contou'; end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000000054a0', null);
do $$ begin assert not public.entrada_recente(900), 'sem session_id contou'; end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000000054a0', '00000000-0000-4000-8000-0000000054a1', 'password');
do $$ begin
  assert not public.entrada_recente(900), 'palavra-passe contou';
  assert pg_temp.codigo($q$select public.confirmar_ligacao('LMTSABCD')$q$) = 'ok', 'o site deixou de ligar PCs';
end $$;
reset role;

-- 2. Tetos: 200 sessões por dia; o erro chega como 429; o outro piloto não é afetado.
select pg_temp.como('00000000-0000-4000-8000-0000000054a0', '00000000-0000-4000-8000-0000000054a1');
do $$
declare q text := $q$insert into public.sessions (jogo, ano_regras, pista, carro, tipo_sessao) values ('f1-25', 2026, 'pista:5', 'f1', 'treino')$q$;
begin
  for i in 1..200 loop execute q; end loop;
  assert pg_temp.codigo(q) = 'PT429 limite diário', pg_temp.codigo(q);
  -- Apagar não devolve o que já gastou.
  delete from public.sessions where user_id = '00000000-0000-4000-8000-0000000054a0' and id <> (select max(id::text)::uuid from public.sessions where user_id = '00000000-0000-4000-8000-0000000054a0');
  assert pg_temp.codigo(q) like 'PT429%', 'apagar sessões devolveu o limite';
end $$;
reset role;
select pg_temp.como('00000000-0000-4000-8000-0000000054b0', '00000000-0000-4000-8000-0000000054b1');
do $$ begin
  assert pg_temp.codigo($q$insert into public.sessions (jogo, ano_regras, pista, carro, tipo_sessao) values ('f1-25', 2026, 'pista:5', 'f1', 'treino')$q$) = 'ok', 'o limite de um afetou outro';
end $$;
reset role;

-- Storage: dentro do teto envia; com 500 MB no dia, ou 10 GB ao todo, dá erro 429 (não false).
create function pg_temp.envia(n int) returns text language sql as $$
  select pg_temp.codigo(format($q$insert into storage.objects (bucket_id, name) select 'laps', %L || s.id || '/%s.zst' from public.sessions s where s.user_id = %L limit 1$q$,
    '00000000-0000-4000-8000-0000000054b0/', n, '00000000-0000-4000-8000-0000000054b0'))
$$;
grant execute on function pg_temp.envia(int) to public;
insert into storage.objects (bucket_id, name, metadata) values ('laps', '00000000-0000-4000-8000-0000000054a0/x/1.zst', '{"size": 99999999999}');
select pg_temp.como('00000000-0000-4000-8000-0000000054b0', '00000000-0000-4000-8000-0000000054b1');
do $$ begin
  assert pg_temp.envia(1) = 'ok', pg_temp.envia(2);
  perform set_config('storage.operation', 'storage.object.sign_upload_url', true);
  assert pg_temp.envia(2) like '42501%', 'criou um link de envio assinado';
  perform set_config('storage.operation', 'storage.object.upload', true);
end $$;
reset role;
insert into storage.objects (bucket_id, name, metadata) values ('laps', '00000000-0000-4000-8000-0000000054b0/x/1.zst', jsonb_build_object('size', 500 * 1024 * 1024));
select pg_temp.como('00000000-0000-4000-8000-0000000054b0', '00000000-0000-4000-8000-0000000054b1');
do $$ begin assert pg_temp.envia(3) = 'PT429 limite_envio', pg_temp.envia(3); end $$;
reset role;
update storage.objects set created_at = now() - interval '2 days' where name = '00000000-0000-4000-8000-0000000054b0/x/1.zst';
select pg_temp.como('00000000-0000-4000-8000-0000000054b0', '00000000-0000-4000-8000-0000000054b1');
do $$ begin assert pg_temp.envia(4) = 'ok', 'o dia seguinte devia passar'; end $$;
reset role;
update storage.objects set metadata = '{"size": 10737418240}' where name = '00000000-0000-4000-8000-0000000054b0/x/1.zst';
select pg_temp.como('00000000-0000-4000-8000-0000000054b0', '00000000-0000-4000-8000-0000000054b1');
do $$ begin assert pg_temp.envia(5) = 'PT429 limite_envio', 'teto total'; end $$;
reset role;
do $$ begin
  assert (select file_size_limit from storage.buckets where id = 'laps') = 8 * 1024 * 1024;
  assert not has_function_privilege('anon', 'public.pode_enviar_volta()', 'execute');
  assert not has_function_privilege('authenticated', 'public.sessao_de_entrada(uuid, uuid)', 'execute');
  assert not has_function_privilege('authenticated', 'public.limite_link_enviado(text)', 'execute') and not has_function_privilege('anon', 'public.limite_link_enviado(text)', 'execute');
end $$;

-- 3. Pedidos que o Auth não aceitou (CAPTCHA falso) não gastam o limite do e-mail da vítima.
do $$ begin
  for i in 1..30 loop
    perform public.limite_link(lpad(to_hex(i + 5400), 64, '0'), lpad(to_hex(i + 5400), 64, '0'), repeat('e', 64));
  end loop;
  assert public.limite_link(repeat('d', 64), repeat('d', 64), repeat('e', 64)), 'a vítima ficou bloqueada';
end $$;

-- 4. Relatórios: 3 MB por IP; sem sessão, 35 MB; quem tem sessão ainda passa.
do $$
declare
  grande jsonb := jsonb_build_object('log', repeat('x', 240000));
  ok int := 0;
begin
  for i in 1..20 loop
    begin
      perform public.guardar_relatorio(md5(i::text || 'z'), md5(i::text || 'z'), repeat('7', 64), null, '1', grande);
      ok := ok + 1;
    exception when sqlstate 'LR429' then null;
    end;
  end loop;
  assert ok between 12 and 13, format('por IP passaram %s relatórios grandes', ok);
  update public.crash_report_limits set n = 35 * 1024 * 1024 where chave = 'bytes-sem-sessao';
  begin
    perform public.guardar_relatorio(repeat('d1', 16), repeat('d1', 16), repeat('8', 64), null, '1', '{}');
    assert false, 'teto sem sessão';
  exception when sqlstate 'LR429' then null;
  end;
  perform public.guardar_relatorio(repeat('d2', 16), repeat('d2', 16), repeat('8', 64), '00000000-0000-4000-8000-0000000054a0', '1', '{}');
end $$;
rollback;
select 'ok 540_reforcos_limites';
