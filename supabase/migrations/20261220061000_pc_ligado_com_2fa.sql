-- Um PC ligado continua ligado quando o piloto entra no site com o código (2FA).
-- Porquê assim, o que se protege e o que fica de fora: docs/PC-LIGADO-COM-2FA.md.
--
-- Quando alguém escreve o código, o servidor de Auth apaga todas as outras sessões dessa conta que só
-- fizeram o primeiro passo. A de um PC ligado é sempre uma delas (nasce na função ligar-app), e o PC
-- ficava desligado, com "Os meus PCs" a mostrá-lo como ligado.
--
-- 1. Cada PC passa a guardar com que app de autenticação (fator) o piloto o confirmou no site.
-- 2. Um gatilho em auth.sessions deixa ficar a sessão de um PC só nesse momento (na mesma transação em que
--    o Auth aceita um código), se o fator que o confirmou ainda for da conta e se ela ainda se renovar. Tudo
--    o resto continua a acabar com ela: "Desligar", terminar todas as sessões, mudar a palavra-passe, apagar
--    a conta.
-- 3. Ativar o 2FA continua a tirar os PCs ligados antes: não têm nenhum fator que os tenha confirmado.
-- 4. meus_pcs() diz ao site que PCs ainda estão ligados, e quando cada um renovou a sessão pela última vez.
--
-- Funciona antes ou depois da 20261220060000 (não depende dela) e não obriga a mudar a app nem a função
-- ligar-app. Corre-se uma só vez (a segunda pára na primeira coluna, sem mudar nada): o que se preenche
-- aqui nas ligações que já existem só é certo antes de haver o gatilho.
--
-- Funções mudadas (reposição: a definição anterior está em 20261220001000):
--   confirmar_ligacao(text), entregar_ligacao(text, uuid)
-- Desfazer só a parte do Auth: drop trigger manter_pc_ligado on auth.sessions;

-- Os fatores confirmados que a conta tinha quando o piloto confirmou a ligação (vazio: não tinha 2FA).
alter table public.app_links add column fatores uuid[];
alter table public.app_dispositivos add column fatores uuid[] not null default '{}';

-- O que já existe. Uma sessão de PC que ainda vive é de depois do último código aceite (cada um apaga
-- todas), por isso os fatores que a conta tem hoje já lá estavam quando o piloto o ligou.
update public.app_dispositivos d
   set fatores = array(select f.id from auth.mfa_factors f where f.user_id = d.user_id and f.status::text = 'verified')
 where exists (select 1 from auth.sessions s where s.id = d.session_id and s.user_id = d.user_id);
update public.app_links l
   set fatores = array(select f.id from auth.mfa_factors f where f.user_id = l.user_id and f.status::text = 'verified')
 where l.user_id is not null and l.entregue_em is null and l.expira_em > now();

-- Uma ligação confirmada com estes fatores ainda serve? Sim se a conta não tem 2FA, ou se um deles ainda é
-- da conta. Desligar o 2FA e voltar a ligá-lo cria outro fator: não serve.
create function public.fatores_servem(p_user uuid, p_fatores uuid[]) returns boolean
language sql stable security definer set search_path = '' as $$
  select coalesce(bool_or(f.id = any (coalesce(p_fatores, '{}'))), true)
  from auth.mfa_factors f where f.user_id = p_user and f.status::text = 'verified'
$$;
revoke execute on function public.fatores_servem(uuid, uuid[]) from public, anon, authenticated, service_role;

-- Esta sessão ainda se consegue renovar? Não, se já não existe, se passou do prazo dela ou se o Auth
-- invalidou os tokens dela (o mesmo usado duas vezes fora do intervalo). O Auth tem duas formas de guardar
-- o token de renovação: as sessões novas têm a chave na própria linha, as outras uma linha por token.
create function public.sessao_renovavel(p_session uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1 from auth.sessions s
    where s.id = p_session and (s.not_after is null or s.not_after > now())
      and (to_jsonb(s) ->> 'refresh_token_hmac_key' is not null
           or exists (select 1 from auth.refresh_tokens r where r.session_id = s.id and r.revoked is not true)))
$$;
revoke execute on function public.sessao_renovavel(uuid) from public, anon, authenticated, service_role;

-- A sessão que o Auth está a apagar é a de um PC que fica? Só com as três coisas:
--  - está em app_dispositivos, com um fator que ainda serve;
--  - ainda se renova. Se o Auth já a invalidou (uma cópia do token foi usada), o PC já não volta com ela, e
--    segurá-la só deixava o token de acesso da cópia a ler e a escrever até ao fim da hora;
--  - nesta mesma transação o Auth aceitou um código desta conta (xmin: a linha do desafio foi escrita por
--    ela). É assim que se distingue de todas as outras razões para apagar sessões.
create function public.sessao_de_pc_fica(p_user uuid, p_session uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.app_dispositivos d
                 where d.session_id = p_session and d.user_id = p_user and public.fatores_servem(d.user_id, d.fatores))
     and public.sessao_renovavel(p_session)
     and exists (select 1 from auth.mfa_challenges m join auth.mfa_factors f on f.id = m.factor_id
                 where f.user_id = p_user and f.status::text = 'verified' and m.verified_at is not null
                   and m.xmin = pg_catalog.pg_current_xact_id()::xid)
$$;
revoke execute on function public.sessao_de_pc_fica(uuid, uuid) from public, anon, authenticated, service_role;

-- Uma falha aqui nunca impede o Auth de trabalhar, e na dúvida a sessão apaga-se (o PC pede para ligar
-- outra vez, como até aqui).
create function public.manter_pc_ligado() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if public.sessao_de_pc_fica(old.user_id, old.id) then
    return null;  -- não se apaga
  end if;
  return old;
exception when others then
  raise warning 'manter_pc_ligado: sessão apagada na dúvida (%)', sqlstate;
  return old;
end $$;
revoke execute on function public.manter_pc_ligado() from public, anon, authenticated, service_role;
create trigger manter_pc_ligado before delete on auth.sessions
  for each row when (old.aal::text is distinct from 'aal2') execute function public.manter_pc_ligado();

-- Como a de 20261220001000, e guarda com que fatores foi confirmada.
create or replace function public.confirmar_ligacao(p_codigo text) returns text
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := public.piloto_pode_ligar();
begin
  if u is null then return 'limite'; end if;
  update public.app_links
    set user_id = u, confirmado_em = now(), expira_em = greatest(expira_em, now() + interval '1 minute'),
        fatores = array(select f.id from auth.mfa_factors f where f.user_id = u and f.status::text = 'verified')
    where user_code = public.codigo_ligacao(p_codigo) and user_id is null and expira_em > now();
  return case when found then 'ok' else 'invalido' end;
end $$;

-- Como a de 20261220001000, e mais:
--  - se o piloto ativou o 2FA entre confirmar e a app vir buscar a ligação, ela já não serve;
--  - se outra entrada com o código já apagou a sessão acabada de criar, não se entrega uma sessão morta;
--  - as ligações dele que já não se renovam saem da lista (ligar outra vez é o que se lhes pedia), e a sessão
--    que ainda sobrar acaba.
create or replace function public.entregar_ligacao(p_device_hash text, p_session uuid) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  l public.app_links%rowtype;
begin
  update public.app_links set entregue_em = now()
    where device_hash = p_device_hash and user_id is not null and entregue_em is null
      and reservado_em > now() - interval '30 seconds' and expira_em > now()
    returning * into l;
  if not found or not public.fatores_servem(l.user_id, l.fatores)
     or not exists (select 1 from auth.sessions s where s.id = p_session and s.user_id = l.user_id) then
    delete from auth.sessions where id = p_session;
    return false;
  end if;
  with fora as (
    delete from public.app_dispositivos d where d.user_id = l.user_id and not public.sessao_renovavel(d.session_id)
    returning d.session_id)
  delete from auth.sessions s using fora where s.id = fora.session_id and s.user_id = l.user_id;
  insert into public.app_dispositivos (user_id, session_id, pais, versao_app, fatores)
    values (l.user_id, p_session, l.pais, l.versao_app, coalesce(l.fatores, '{}'));
  return true;
end $$;

-- "Os meus PCs": os do próprio, os ligados primeiro. Só para uma sessão viva do site e com os dois passos a
-- quem os tem (um erro, e não uma lista vazia, que se lia como "não tens nenhum PC"). "Ligado" é o que o
-- servidor sabe: se o PC perdeu o que tinha guardado, só o diz a última vez que apareceu (visto_em).
create function public.meus_pcs()
returns table (id bigint, pais text, versao_app text, ligado_em timestamptz, ligado boolean, visto_em timestamptz)
language plpgsql stable security definer set search_path = '' as $$
declare
  u uuid := auth.uid();
begin
  if u is null or not public.sessao_de_entrada(u, public.sessao_do_jwt()) then
    raise exception 'sem_conta' using errcode = '42501';
  end if;
  if public.falta_2fa() then
    raise exception 'precisa_2fa' using errcode = '42501';
  end if;
  return query
    select d.id, d.pais, d.versao_app, d.ligado_em, r.renovavel,
           coalesce((select (to_jsonb(s) ->> 'refreshed_at')::timestamp at time zone 'utc' from auth.sessions s where s.id = d.session_id), d.ligado_em)
    from public.app_dispositivos d cross join lateral (select public.sessao_renovavel(d.session_id)) r (renovavel)
    where d.user_id = u
    order by r.renovavel desc, d.ligado_em desc, d.id desc
    limit 50;
end $$;
revoke execute on function public.meus_pcs() from public, anon;
grant execute on function public.meus_pcs() to authenticated;

-- Na tabela, o piloto (e o token de um PC, que é dele) só lê o que o site mostra: nem o id da sessão, nem os
-- fatores. O site em produção lê-a até passar a usar a meus_pcs(); a política de cada linha é a mesma.
revoke select on public.app_dispositivos from authenticated;
grant select (id, pais, versao_app, ligado_em) on public.app_dispositivos to authenticated;

-- Se faltar alguma permissão nas tabelas do Auth, falha já aqui e não fica nada a meio (o gatilho, na
-- dúvida, calava-se e apagava a sessão).
do $$ begin
  assert not public.sessao_de_pc_fica(gen_random_uuid(), gen_random_uuid());
  assert not public.sessao_renovavel(gen_random_uuid());
end $$;
