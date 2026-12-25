-- Dois passos (2FA) também na base de dados. Estudo: docs/DOIS-PASSOS-NA-BASE.md.
--
-- Até aqui só as páginas do site pediam o segundo passo a quem o tem ligado. As políticas das
-- tabelas do piloto olhavam só para quem ele é: com a palavra-passe ou o link do e-mail, sem o
-- código, dava para ler e escrever tudo pela API, sem passar pelo site.
--
-- Agora, a quem tem 2FA, uma sessão que ainda não o passou não lê nem escreve nada seu (nem da
-- equipa), nas tabelas e no Storage. Quem não tem 2FA não nota nada. A app do Windows também não:
-- a sessão de um PC ligado nasce só com o primeiro passo, mas, com o 2FA já ativo, para a criar o
-- piloto teve de fazer os dois no site (piloto_pode_ligar), e pode desligá-la quando quiser. As dos
-- PCs ligados antes de haver 2FA, o Auth apaga-as quando o piloto o ativa: sem sessão, não contam.
--
-- Tem de ser aplicada depois das migrações que criem tabelas com dados do piloto (ver o fim).

/** Esta sessão é de uma conta com 2FA que ainda não o passou? (A de um PC ligado conta como feita.) */
create or replace function public.falta_segundo_passo() returns boolean
language plpgsql stable security definer set search_path = '' as $$
declare
  sessao uuid := public.sessao_do_jwt();
begin
  if not public.falta_2fa() then
    return false;
  end if;
  -- Antes de olhar para os PCs: a linha de um PC pode ficar depois de a sessão dele acabar.
  -- A sessão já acabou (ex.: o PC que o piloto acabou de desligar, ou que ligou antes de ativar o
  -- 2FA; o token ainda dura até 1 h).
  -- A API responde 401, como a um token fora de prazo: a app tenta renovar, percebe que foi
  -- desligada e guarda as voltas que tem por enviar. Com uma recusa (403) deitava-as fora.
  if sessao is not null and not exists (select 1 from auth.sessions s where s.id = sessao) then
    raise exception 'a sessão deste jwt já acabou' using errcode = 'PT401';
  end if;
  return not exists (select 1 from public.app_dispositivos d where d.session_id = sessao and d.user_id = auth.uid());
end $$;
revoke execute on function public.falta_segundo_passo() from public, anon;
grant execute on function public.falta_segundo_passo() to authenticated;

-- Uma política restritiva em cada tabela de `public` em que alguma regra dependa de quem pede. As
-- restritivas só tiram: o que cada um pode ver continua escrito nas políticas de sempre. Onde a
-- leitura é igual para toda a gente (a biblioteca de setups), fecha-se só a escrita. As tabelas
-- públicas e as do Super Admin (que já exige os dois passos) ficam como estão.
do $$
declare
  t record;
  c text;
begin
  perform set_config('client_min_messages', 'warning', true);  -- sem um aviso por cada "if exists"
  for t in
    with regras as (
      select p.polrelid, p.polcmd, exists (
        select 1 from pg_catalog.pg_depend d join pg_catalog.pg_proc f on f.oid = d.refobjid
        where d.classid = 'pg_catalog.pg_policy'::regclass and d.objid = p.oid and d.refclassid = 'pg_catalog.pg_proc'::regclass
          and f.proname <> 'is_super_admin'
          and (f.oid in ('auth.uid()'::regprocedure, 'auth.jwt()'::regprocedure) or f.prosrc ~ 'auth\.(uid|jwt)\(')
      ) as de_quem
      from pg_catalog.pg_policy p join pg_catalog.pg_class k on k.oid = p.polrelid
      where p.polpermissive and k.relnamespace = 'public'::regnamespace
    )
    select polrelid::regclass as tabela, bool_or(polcmd in ('r', '*') and not de_quem) as leitura_publica
    from regras group by polrelid having bool_or(de_quem) order by 1
  loop
    foreach c in array case when t.leitura_publica then array['insert', 'update', 'delete'] else array['all'] end loop
      execute format('drop policy if exists %I on %s', 'dois passos: ' || c, t.tabela);
      execute format('create policy %I on %s as restrictive for %s to authenticated %s (not (select public.falta_segundo_passo()))',
        'dois passos: ' || c, t.tabela, c, case c when 'insert' then 'with check' else 'using' end);
    end loop;
  end loop;
end $$;

-- Os ficheiros (telemetria das voltas e clips; qualquer balde que venha a existir).
drop policy if exists "dois passos: all" on storage.objects;
create policy "dois passos: all" on storage.objects as restrictive for all to authenticated
  using (not (select public.falta_segundo_passo()));

-- O segundo passo também para quem ainda não acabou o registo (conta sem perfil). O site pede-lhe o
-- código antes de mostrar o registo, mas só contava os desafios de quem já tem perfil: um código certo
-- dava sempre erro e a conta ficava presa. Passam a ser da conta (auth.users), como os fatores do Auth.
alter table public.sessoes_2fa drop constraint if exists sessoes_2fa_user_id_fkey,
  add constraint sessoes_2fa_user_id_fkey foreign key (user_id) references auth.users (id) on delete cascade;
alter table public.desafios_2fa drop constraint if exists desafios_2fa_user_id_fkey,
  add constraint desafios_2fa_user_id_fkey foreign key (user_id) references auth.users (id) on delete cascade;
-- Como a de 20261220049000, sem pedir o perfil.
create or replace function public.registar_desafio_2fa() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  insert into public.desafios_2fa (desafio, user_id)
    select new.id, f.user_id from auth.mfa_factors f where f.id = new.factor_id
    on conflict do nothing;
  return null;
exception when others then
  raise warning '2fa: desafio por registar (%)', sqlstate;
  return null;
end $$;

-- Tabela nova com dados do piloto numa migração depois desta: juntar-lhe
--   create policy "dois passos: all" on public.a_tabela as restrictive for all to authenticated
--     using (not (select public.falta_segundo_passo()));
-- (supabase/tests/650_dois_passos_na_base.sql falha se alguma ficar sem ela).
