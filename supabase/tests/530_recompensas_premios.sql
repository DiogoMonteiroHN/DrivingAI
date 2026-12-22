-- Recompensas por convites e prémios do campeonato e do desafio semanal (20261220047000):
-- desligado por defeito, só o Super Admin com 2FA configura (auditado), o servidor dá só a
-- quem cumpriu, uma vez por evento, com aviso e dias de Pro; abusos de fora.
\set ON_ERROR_STOP on

create function pg_temp.as_user(u uuid, aal text default 'aal1') returns void language plpgsql as $$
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
-- ad: Super Admin. i1: convida. v1..v6: convidados. p1..p4: pilotos do desafio/campeonato.
insert into auth.users (id, email, email_confirmed_at) values
  ('00000000-0000-0000-0000-0000000530ad', 'admin@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000530a1', 'Rui.Silva@gmail.com', now()),
  ('00000000-0000-0000-0000-0000000530b1', 'v1@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000530b2', 'v2@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000530b3', 'v3@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000530b4', 'ruisilva+2@googlemail.com', now()),
  ('00000000-0000-0000-0000-0000000530b5', 'v5@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000530b6', 'v6@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000530c1', 'p1@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000530c2', 'p2@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000530c3', 'p3@exemplo.pt', now()),
  ('00000000-0000-0000-0000-0000000530c4', 'p4@exemplo.pt', now());
insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico)
select u.id, 'X', 'X', '1990-01-01', 'rec_' || right(u.id::text, 2)
from auth.users u where u.id::text like '00000000-0000-0000-0000-0000000530%';
insert into public.super_admins (user_id) values ('00000000-0000-0000-0000-0000000530ad');

-- 1. Permissões e estado inicial.
do $$
declare t text;
begin
  foreach t in array array['public.recompensas', 'public.recompensas_config', 'public.recompensas_eventos'] loop
    assert not has_table_privilege('authenticated', t, 'select'), 'authenticated lê ' || t;
    assert not has_table_privilege('authenticated', t, 'insert'), 'authenticated escreve ' || t;
    assert not has_table_privilege('anon', t, 'select'), 'anon lê ' || t;
    assert (select relrowsecurity from pg_class where oid = t::regclass), 'RLS ' || t;
  end loop;
  assert not has_function_privilege('authenticated', 'public.atribuir_recompensas()', 'execute'), 'atribuir interno';
  assert has_function_privilege('service_role', 'public.atribuir_recompensas()', 'execute'), 'servidor atribui';
  assert not has_function_privilege('authenticated', 'public.recompensa_dar(uuid, text, int, uuid, bigint, smallint, bigint, int, text)', 'execute'), 'dar interno';
  assert not has_function_privilege('service_role', 'public.recompensa_dar(uuid, text, int, uuid, bigint, smallint, bigint, int, text)', 'execute'), 'dar interno (servidor)';
  assert not has_function_privilege('authenticated', 'public.recompensa_pro_ate(uuid)', 'execute'), 'pro_ate interno';
  assert not has_function_privilege('authenticated', 'public.email_normalizado(text)', 'execute'), 'email interno';
  assert not has_function_privilege('anon', 'public.minhas_recompensas()', 'execute'), 'anon minhas';
  assert not has_function_privilege('anon', 'public.recompensas_publicas()', 'execute'), 'anon públicas';
  assert not has_function_privilege('anon', 'public.recompensas_definir(text, boolean, int, int, int, int, int)', 'execute'), 'anon definir';
  assert (select bool_and(p.prosecdef and p.proconfig @> array['search_path=""'])
          from pg_proc p where p.pronamespace = 'public'::regnamespace
            and p.proname in ('atribuir_recompensas', 'recompensa_dar', 'recompensa_pro_ate', 'minhas_recompensas',
              'recompensas_admin_config', 'recompensas_definir', 'recompensas_atribuir_agora',
              'recompensas_lista_admin', 'recompensas_eventos_admin', 'recompensas_publicas')), 'security definer + search_path';
  -- Desligado e sem valores por defeito.
  assert (select count(*) from public.recompensas_config where not ligado and dias is null) = 3, 'desligado, sem valores';
  assert public.atribuir_recompensas() = 0, 'desligado não dá nada';
  -- Normalizar e-mails.
  assert public.email_normalizado('Rui.Silva@gmail.com') = 'ruisilva@gmail.com', 'gmail pontos';
  assert public.email_normalizado('ruisilva+2@googlemail.com') = 'ruisilva@gmail.com', 'gmail etiqueta';
  assert public.email_normalizado('A.B+x@Exemplo.pt') = 'a.b@exemplo.pt', 'outros: só etiqueta';
end $$;

-- 2. Só o Super Admin com 2FA configura.
select pg_temp.as_user('00000000-0000-0000-0000-0000000530c1', 'aal2');
do $$ begin
  assert pg_temp.erro($q$select public.recompensas_definir('desafio', true, 7, 1, 2, null, null)$q$) like '42501%', 'piloto não define';
  assert pg_temp.erro('select * from public.recompensas_admin_config()') like '42501%', 'piloto não lê config';
  assert pg_temp.erro('select public.recompensas_atribuir_agora()') like '42501%', 'piloto não atribui';
  assert pg_temp.erro('select * from public.recompensas_lista_admin()') like '42501%', 'piloto não vê lista';
  assert pg_temp.erro('select * from public.recompensas') like '42501%', 'piloto não lê a tabela';
  assert pg_temp.erro('select public.atribuir_recompensas()') like '42501%', 'piloto não chama atribuir';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000530ad', 'aal1');
do $$ begin
  assert pg_temp.erro($q$select public.recompensas_definir('desafio', true, 7, 1, 2, null, null)$q$) like '42501%', 'admin sem 2FA';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000530ad', 'aal2');
do $$ begin
  assert pg_temp.erro($q$select public.recompensas_definir('desafio', true, null, 1, 2, null, null)$q$) like 'P0001:incompleto%', 'sem dias não liga';
  assert pg_temp.erro($q$select public.recompensas_definir('convite', true, 7, null, null, 5, null)$q$) like 'P0001:incompleto%', 'convite sem dias pagos';
  assert pg_temp.erro($q$select public.recompensas_definir('desafio', false, 400, 1, 2, null, null)$q$) like 'P0001:valores%', 'dias a mais';
  assert pg_temp.erro($q$select public.recompensas_definir('desafio', false, 7, 3, 3, null, null)$q$) like 'P0001:participantes%', 'mínimo > top';
  assert pg_temp.erro($q$select public.recompensas_definir('desafio', false, 7, 1, 2, 5, null)$q$) like 'P0001:valores%', 'campo de convite no desafio';
  assert pg_temp.erro($q$select public.recompensas_definir('convite', false, 7, 1, null, 5, 14)$q$) like 'P0001:valores%', 'top no convite';
  assert pg_temp.erro($q$select public.recompensas_definir('convite', false, 7, null, null, 5, 10)$q$) like 'P0001:valores%', 'menos de 14 dias pagos';
  assert pg_temp.erro($q$select public.recompensas_definir('outro', false, 7, null, null, null, null)$q$) like 'P0001:tipo%', 'tipo';
  assert public.recompensas_definir('convite', true, 30, null, null, 1, 14), 'liga convites';
  assert public.recompensas_definir('desafio', true, 7, 1, 2, null, null), 'liga desafio';
  assert public.recompensas_definir('campeonato', true, 14, 2, 3, null, null), 'liga campeonato';
  assert (select count(*) from public.recompensas_admin_config() where ligado and ligado_desde is not null) = 3, 'ligados';
end $$;
reset role;
do $$ begin
  assert (select count(*) from public.admin_auditoria where area = 'recompensas' and acao = 'mudar'
            and feito_por = '00000000-0000-0000-0000-0000000530ad') = 3, 'auditado';
  assert exists (select 1 from public.admin_auditoria where area = 'recompensas' and alvo = 'desafio'
                   and depois ->> 'ligado' = 'true' and depois ->> 'dias' = '7'), 'auditoria com o depois';
end $$;

-- Ligado há 30 dias (para os eventos de teste começarem depois).
alter table public.recompensas_config disable trigger recompensas_config_antes;
update public.recompensas_config set ligado_desde = now() - interval '30 days', regras_desde = now() - interval '30 days';
alter table public.recompensas_config enable trigger recompensas_config_antes;

-- 3. Convites.
-- v1: paga há 20 dias → conta. v2: paga há 5 dias → ainda não. v3: em teste → não.
-- v4: o mesmo Gmail de quem convidou → nunca. v5: convidado antes de ligar → nunca.
-- v6: paga há 20 dias → conta, mas o limite é 1 por 30 dias → fica à espera.
insert into public.convidados (convidado, convidou, em)
select v, '00000000-0000-0000-0000-0000000530a1', case when v::text like '%b5' then now() - interval '40 days' else now() - interval '25 days' end
from unnest(array['00000000-0000-0000-0000-0000000530b1', '00000000-0000-0000-0000-0000000530b2',
  '00000000-0000-0000-0000-0000000530b3', '00000000-0000-0000-0000-0000000530b4',
  '00000000-0000-0000-0000-0000000530b5', '00000000-0000-0000-0000-0000000530b6']::uuid[]) v;
insert into public.subscriptions (user_id, fornecedor, estado, plano)
select v, 'stripe', case when v::text like '%b3' then 'teste' else 'ativa' end, 'pro'
from unnest(array['00000000-0000-0000-0000-0000000530b1', '00000000-0000-0000-0000-0000000530b2',
  '00000000-0000-0000-0000-0000000530b3', '00000000-0000-0000-0000-0000000530b4',
  '00000000-0000-0000-0000-0000000530b5', '00000000-0000-0000-0000-0000000530b6']::uuid[]) v;
do $$ begin
  assert (select paga_desde from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000530b3') is null, 'teste sem paga_desde';
  assert (select paga_desde from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000530b1') = now(), 'ativa: agora';
end $$;
alter table public.subscriptions disable trigger subscriptions_paga_desde;
update public.subscriptions set paga_desde = now() - interval '20 days' where user_id <> '00000000-0000-0000-0000-0000000530b2' and estado = 'ativa'
  and user_id::text like '00000000-0000-0000-0000-0000000530%';
update public.subscriptions set paga_desde = now() - interval '19 days' where user_id = '00000000-0000-0000-0000-0000000530b6';
update public.subscriptions set paga_desde = now() - interval '5 days' where user_id = '00000000-0000-0000-0000-0000000530b2';
alter table public.subscriptions enable trigger subscriptions_paga_desde;
-- O trigger: continuar ativa mantém; falhar o pagamento apaga; voltar recomeça.
do $$ begin
  update public.subscriptions set renova_em = now() where user_id = '00000000-0000-0000-0000-0000000530b1';
  assert (select paga_desde from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000530b1') < now() - interval '19 days', 'mantém';
  update public.subscriptions set estado = 'pagamento_falhou' where user_id = '00000000-0000-0000-0000-0000000530b2';
  assert (select paga_desde from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000530b2') is null, 'falhou: apaga';
  update public.subscriptions set estado = 'ativa' where user_id = '00000000-0000-0000-0000-0000000530b2';
  assert (select paga_desde from public.subscriptions where user_id = '00000000-0000-0000-0000-0000000530b2') = now(), 'voltou: recomeça';
end $$;

-- 4. Desafio semanal. Semana passada (começou depois de ligar): p1 e p2 com 74 000; p2
-- enviou primeiro (desempate); p3 tem 70 000 sem ficheiro (suspeita); p4 não entrou.
-- Há 3 semanas: só p1 (poucos participantes). Há 5 semanas: antes de ligar (não se decide).
insert into public.desafios_semanais (semana, jogo, pista, carro, condicao, tempo_minimo_ms, criado_por)
select date_trunc('week', now() at time zone 'UTC')::date - 7 * k, 'f1-25', 'pista:5', 'f1', 'seco', 60000,
       '00000000-0000-0000-0000-0000000530ad'
from unnest(array[1, 3, 5]) k;
create temp table sem as
select k, d.id, public.desafio_inicio(d.semana) as ini from public.desafios_semanais d,
  unnest(array[1, 3, 5]) k where d.semana = date_trunc('week', now() at time zone 'UTC')::date - 7 * k;
grant select on sem to public;
insert into public.desafio_participantes (desafio_id, user_id)
select s.id, u from sem s, unnest(array['00000000-0000-0000-0000-0000000530c1', '00000000-0000-0000-0000-0000000530c2',
  '00000000-0000-0000-0000-0000000530c3']::uuid[]) u where s.k = 1
union all select s.id, '00000000-0000-0000-0000-0000000530c1' from sem s where s.k in (3, 5);
-- Sessões e voltas: (piloto, semana, minutos depois do início, tempo, com ficheiro).
create temp table vv (u uuid, k int, mins int, t int, f boolean, sid uuid default gen_random_uuid());
insert into vv (u, k, mins, t, f) values
  ('00000000-0000-0000-0000-0000000530c1', 1, 120, 74000, true),
  ('00000000-0000-0000-0000-0000000530c2', 1, 60, 74000, true),
  ('00000000-0000-0000-0000-0000000530c3', 1, 60, 70000, false),
  ('00000000-0000-0000-0000-0000000530c4', 1, 60, 65000, true),
  ('00000000-0000-0000-0000-0000000530c1', 3, 60, 74000, true),
  ('00000000-0000-0000-0000-0000000530c1', 5, 60, 74000, true);
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at)
select v.sid, v.u, 'f1-25', 2026, 'pista:5', 'f1', 'treino', '{"inicio":"seco"}', s.ini + make_interval(mins => v.mins - 30)
from vv v join sem s on s.k = v.k;
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, ficheiro_storage, criado_em)
select v.sid, v.u, 1, v.t, true, 'laps/' || v.u || '/' || v.sid || '/1.zst', s.ini + make_interval(mins => v.mins)
from vv v join sem s on s.k = v.k;
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', v.u || '/' || v.sid || '/1.zst', '{"size": 50000}', s.ini + make_interval(mins => v.mins)
from vv v join sem s on s.k = v.k where v.f;

-- 5. Campeonato (Silverstone, para não se misturar com o desafio): ronda 1 acabada (fecha agora), ronda 2 a correr. Top 2, mínimo 3.
insert into public.campeonatos (nome, jogo, carro, paises, criado_por) values
  ('Taça Recompensas', 'f1-25', 'f1', '{PT}', '00000000-0000-0000-0000-0000000530ad');
insert into public.campeonato_rondas (campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms)
select id, 1, 'pista:7', 'seco', now() - interval '10 days', now() - interval '2 hours', 60000 from public.campeonatos where nome = 'Taça Recompensas'
union all
select id, 2, 'pista:7', 'seco', now() - interval '1 hour', now() + interval '5 days', 60000 from public.campeonatos where nome = 'Taça Recompensas';
insert into public.addresses (user_id, rua, numero, codigo_postal, localidade, regiao, pais)
select u, 'Rua', '1', '1000-001', 'Lisboa', 'Lisboa', 'PT'
from unnest(array['00000000-0000-0000-0000-0000000530c1', '00000000-0000-0000-0000-0000000530c2',
  '00000000-0000-0000-0000-0000000530c3', '00000000-0000-0000-0000-0000000530c4']::uuid[]) u;
insert into public.campeonato_participantes (campeonato_id, user_id, pais)
select c.id, u, 'PT' from public.campeonatos c,
  unnest(array['00000000-0000-0000-0000-0000000530c1', '00000000-0000-0000-0000-0000000530c2',
  '00000000-0000-0000-0000-0000000530c3', '00000000-0000-0000-0000-0000000530c4']::uuid[]) u
where c.nome = 'Taça Recompensas';
-- Voltas da ronda 1: c4 70 000, c3 71 000, c1 72 000 (e c2 nada).
create temp table cv (u uuid, t int, sid uuid default gen_random_uuid());
insert into cv (u, t) values ('00000000-0000-0000-0000-0000000530c4', 70000),
  ('00000000-0000-0000-0000-0000000530c3', 71000), ('00000000-0000-0000-0000-0000000530c1', 72000);
insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, condicoes, created_at)
select sid, u, 'f1-25', 2026, 'pista:7', 'f1', 'treino', '{"inicio":"seco"}', now() - interval '5 days' from cv;
insert into public.laps (session_id, user_id, numero, tempo_ms, valida, ficheiro_storage, criado_em)
select sid, u, 1, t, true, 'laps/' || u || '/' || sid || '/1.zst', now() - interval '5 days' from cv;
insert into storage.objects (bucket_id, name, metadata, created_at)
select 'laps', u || '/' || sid || '/1.zst', '{"size": 50000}', now() - interval '5 days' from cv;
select public.fechar_rondas_campeonato();
-- c4 (1.º) saiu do campeonato depois do fecho: perde o prémio; ninguém sobe.
update public.campeonato_participantes set saiu_em = now() where user_id = '00000000-0000-0000-0000-0000000530c4';

-- 6. Atribuir.
do $$
declare
  d1 bigint := (select id from sem where k = 1);
  d3 bigint := (select id from sem where k = 3);
  d5 bigint := (select id from sem where k = 5);
  c bigint := (select id from public.campeonatos where nome = 'Taça Recompensas');
begin
  -- convite (v1 ou v6, só 1 pelo limite) + desafio (p2) + campeonato (c3, 2.º; c4 saiu).
  assert public.atribuir_recompensas() = 3, 'deu 3';
  assert (select count(*) from public.recompensas where tipo = 'convite') = 1, 'um convite (limite)';
  assert (select convidado from public.recompensas where tipo = 'convite') = '00000000-0000-0000-0000-0000000530b1', 'o que paga há mais tempo primeiro';
  assert (select user_id from public.recompensas where tipo = 'convite') = '00000000-0000-0000-0000-0000000530a1', 'quem convidou';
  assert (select dias from public.recompensas where tipo = 'convite') = 30, 'dias do convite';
  assert (select user_id from public.recompensas where tipo = 'desafio' and desafio_id = d1) = '00000000-0000-0000-0000-0000000530c2',
    'desafio: empate desfeito por quem enviou primeiro; suspeita e quem não entrou de fora';
  assert (select posicao from public.recompensas where tipo = 'desafio' and desafio_id = d1) = 1, 'posição 1';
  assert (select participantes from public.recompensas_eventos where tipo = 'desafio' and ref = d1::text) = 2, '2 classificados';
  assert (select motivo from public.recompensas_eventos where tipo = 'desafio' and ref = d3::text) = 'poucos_participantes', 'poucos';
  assert not exists (select 1 from public.recompensas where desafio_id = d3), 'poucos: sem prémio';
  assert not exists (select 1 from public.recompensas_eventos where tipo = 'desafio' and ref = d5::text), 'antes de ligar: fora';
  assert (select string_agg(user_id::text || '@' || posicao, ',') from public.recompensas where tipo = 'campeonato')
         = '00000000-0000-0000-0000-0000000530c3@2', 'campeonato: 2.º recebe, 1.º saiu, 3.º não sobe';
  assert (select descricao from public.recompensas where tipo = 'campeonato') = 'Taça Recompensas', 'nome guardado';
  assert (select premiados from public.recompensas_eventos where tipo = 'campeonato' and ref = c || ':1') = 1, 'evento do campeonato';
  assert not exists (select 1 from public.recompensas_eventos where tipo = 'campeonato' and ref = c || ':2'), 'ronda aberta fora';
  -- Avisos no sino.
  assert exists (select 1 from public.avisos where user_id = '00000000-0000-0000-0000-0000000530c2' and tipo = 'recompensa'
                   and modulo = 'plano' and dados = '{"tipo": "desafio", "dias": 7, "posicao": 1}'), 'aviso desafio';
  assert exists (select 1 from public.avisos where user_id = '00000000-0000-0000-0000-0000000530a1' and tipo = 'recompensa'
                   and dados = '{"tipo": "convite", "dias": 30}'), 'aviso convite (sem o convidado)';
  -- Pro pelos dias ganhos (não é pagamento real).
  assert public.tem_plano_pago('00000000-0000-0000-0000-0000000530c2'), 'Pro';
  assert not public.plano_pago_real('00000000-0000-0000-0000-0000000530c2'), 'não é pagamento';
  assert not public.tem_plano_pago('00000000-0000-0000-0000-0000000530c1'), 'c1 sem nada';

  -- Outra vez: nada de novo (uma vez por evento), mesmo com mudanças depois.
  delete from public.laps where user_id = '00000000-0000-0000-0000-0000000530c2' and session_id in (select sid from vv);
  assert public.atribuir_recompensas() = 0, 'segunda vez: nada';
  assert (select count(*) from public.recompensas where tipo = 'desafio') = 1, 'o desafio não muda depois de decidido';

  -- O limite passa (a de há 31 dias já não conta): v6 recebe, a seguir ao fim da primeira.
  update public.recompensas set criado_em = now() - interval '31 days' where tipo = 'convite';
  assert public.atribuir_recompensas() = 1, 'v6 agora';
  assert (select r2.inicio = r1.ate from public.recompensas r1, public.recompensas r2
          where r1.convidado = '00000000-0000-0000-0000-0000000530b1' and r2.convidado = '00000000-0000-0000-0000-0000000530b6'),
         'dias somam-se a seguir';
  assert not exists (select 1 from public.recompensas where convidado in ('00000000-0000-0000-0000-0000000530b2',
    '00000000-0000-0000-0000-0000000530b3', '00000000-0000-0000-0000-0000000530b4', '00000000-0000-0000-0000-0000000530b5')),
    'pago há pouco, em teste, mesmo e-mail e convidado antes de ligar: fora';

  -- Desligar: nada mais (mesmo com um convidado que já cumpre).
  update public.recompensas set criado_em = now() - interval '31 days' where tipo = 'convite';
  alter table public.subscriptions disable trigger subscriptions_paga_desde;
  update public.subscriptions set paga_desde = now() - interval '20 days' where user_id = '00000000-0000-0000-0000-0000000530b2';
  alter table public.subscriptions enable trigger subscriptions_paga_desde;
  update public.recompensas_config set ligado = false where tipo = 'convite';
  assert (select ligado_desde from public.recompensas_config where tipo = 'convite') is null, 'desligar apaga a hora';
  assert public.atribuir_recompensas() = 0, 'desligado';
end $$;

-- 7. O piloto vê o que ganhou (sem o convidado); o plano diz 'oferta'.
select pg_temp.as_user('00000000-0000-0000-0000-0000000530a1');
do $$ begin
  assert (select count(*) from public.minhas_recompensas()) = 2, 'duas recompensas';
  assert (select bool_and(tipo = 'convite' and dias = 30 and posicao is null) from public.minhas_recompensas()), 'convites';
  assert public.meu_plano() = 'oferta', 'plano oferta';
end $$;
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-0000000530c3');
do $$ begin
  assert (select tipo || ':' || posicao || ':' || ronda || ':' || descricao from public.minhas_recompensas()) = 'campeonato:2:1:Taça Recompensas', 'campeonato';
  assert (select count(*) from public.minhas_recompensas()) = 1, 'só as suas';
  assert (select string_agg(tipo || ':' || dias, ',' order by tipo) from public.recompensas_publicas()) = 'campeonato:14,desafio:7', 'regras públicas: só as ligadas';
end $$;
reset role;
-- Quem paga continua com o plano pago no menu.
select pg_temp.as_user('00000000-0000-0000-0000-0000000530b1');
do $$ begin
  assert public.meu_plano() = 'pro', 'pagante';
  assert (select count(*) from public.minhas_recompensas()) = 0, 'o convidado não recebe nem vê';
end $$;
reset role;

-- 8. Super Admin vê a lista e os eventos.
select pg_temp.as_user('00000000-0000-0000-0000-0000000530ad', 'aal2');
do $$ begin
  assert (select count(*) from public.recompensas_lista_admin()) = 4, 'lista';
  assert (select count(*) from public.recompensas_eventos_admin()) = 3, 'eventos';
  assert public.recompensas_atribuir_agora() = 0, 'correr agora';
end $$;
reset role;

-- 8b. Mudar as regras de um prémio ligado recomeça regras_desde (os eventos já começados
-- deixam de ter prémio); mudar só para o mesmo não.
do $$
declare antes timestamptz := (select regras_desde from public.recompensas_config where tipo = 'desafio');
begin
  update public.recompensas_config set dias = 7 where tipo = 'desafio';
  assert (select regras_desde from public.recompensas_config where tipo = 'desafio') = antes, 'igual: não muda';
  update public.recompensas_config set top_n = 1, min_participantes = 3 where tipo = 'desafio';
  assert (select regras_desde from public.recompensas_config where tipo = 'desafio') = now(), 'mudou: recomeça';
  update public.recompensas_config set ligado = false where tipo = 'desafio';
  assert (select regras_desde is null and ligado_desde is null from public.recompensas_config where tipo = 'desafio'), 'desligar apaga';
end $$;

-- 8c. A recompensa começa depois da beta e do período já pago; um convidado sem e-mail não conta.
do $$
declare ini timestamptz;
begin
  insert into public.beta_inscricoes (user_id, jogos, consentimento_em, estado, acesso_ate)
  values ('00000000-0000-0000-0000-0000000530c1', '{f1-25}', now(), 'ativo', now() + interval '10 days');
  assert public.recompensa_dar('00000000-0000-0000-0000-0000000530c1', 'desafio', 5, null, null, null, 999999, 1, 'x');
  select inicio into ini from public.recompensas where desafio_id = 999999;
  assert ini = now() + interval '10 days', 'depois da beta';
  -- O índice único trava a repetição mesmo chamando direto.
  assert not public.recompensa_dar('00000000-0000-0000-0000-0000000530c1', 'desafio', 5, null, null, null, 999999, 1, 'x'), 'repetida';
  -- Ainda não começou: não dá Pro agora (a beta é que dá).
  assert public.recompensa_pro_ate('00000000-0000-0000-0000-0000000530c1') is null, 'ainda não corre';
  insert into public.subscriptions (user_id, fornecedor, estado, plano, renova_em)
  values ('00000000-0000-0000-0000-0000000530c4', 'stripe', 'ativa', 'pro', now() + interval '25 days');
  assert public.recompensa_dar('00000000-0000-0000-0000-0000000530c4', 'desafio', 5, null, null, null, 999998, 1, 'x');
  assert (select inicio from public.recompensas where desafio_id = 999998) = now() + interval '25 days', 'depois do período pago';
  -- Sem e-mail: não conta.
  update auth.users set email = null where id = '00000000-0000-0000-0000-0000000530b2';
  update public.recompensas set criado_em = now() - interval '31 days' where tipo = 'convite';
  update public.recompensas_config set ligado = true where tipo = 'convite';
  update public.convidados set em = now() where convidado = '00000000-0000-0000-0000-0000000530b2';
  assert public.atribuir_recompensas() = 0, 'sem e-mail não conta';
end $$;

-- 9. Apagar a conta: as recompensas de quem recebeu saem; as de quem convidou ficam sem o
-- convidado.
delete from auth.users where id = '00000000-0000-0000-0000-0000000530b1';
delete from public.profiles where id = '00000000-0000-0000-0000-0000000530b1';
do $$ begin
  assert exists (select 1 from public.recompensas where user_id = '00000000-0000-0000-0000-0000000530a1' and convidado is null), 'convidado sai';
end $$;
delete from public.profiles where id = '00000000-0000-0000-0000-0000000530c3';
do $$ begin
  assert not exists (select 1 from public.recompensas where user_id = '00000000-0000-0000-0000-0000000530c3'), 'as próprias saem';
end $$;

rollback;
select 'ok 530_recompensas_premios';
