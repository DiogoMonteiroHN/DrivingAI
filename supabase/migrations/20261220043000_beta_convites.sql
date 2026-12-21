-- 4.7 Convites para a beta a quem ainda não se inscreveu (pedido do Diogo, 21/12).
-- O Super Admin convida um e-mail: nasce um convite de uso único, com validade, que dá acesso
-- à beta (até uma data escolhida) a quem criar conta ou entrar com ESSE e-mail e aceitar
-- (consentimento e jogos, como na inscrição normal). Nada é enviado sozinho: o Super Admin
-- vê o link uma vez e envia-o ele (copiar ou abrir no seu programa de e-mail).
--
-- Segurança:
-- - O código do convite (SHA-256 de dois UUID v4 aleatórios, ~244 bits; 43 caracteres
--   base64url) nunca fica guardado: só o SHA-256 do código.
--   Só aparece uma vez, na resposta a quem o criou.
-- - Só serve à conta cujo e-mail (confirmado, no Auth) é o do convite; serve uma vez; não
--   serve depois da validade nem se for revogado.
-- - Limites: até 20 convites criados em 24 h e até 100 por usar ao mesmo tempo; um só convite
--   por usar por e-mail.
-- - Quem convidou fica no convite e no registo da beta (beta_registo, ação 'convite').
-- - Dados mínimos: o e-mail de quem ainda não tem conta. Convites por usar apagam-se 30 dias
--   depois de acabarem (validade ou revogação), todos os dias pelo pg_cron; o usado apaga-se
--   com a conta de quem o usou; ao apagar a conta, saem também os por usar com o e-mail dela.
-- - Quem tem 2FA tem de o ter feito na sessão para ver ou aceitar (como o site já pede).

create table public.beta_convites (
  id bigint generated always as identity primary key,
  email text not null check (length(email) between 6 and 254 and email = lower(btrim(email))
    and email ~ '^[^[:space:]@]{1,64}@[^[:space:]@]{1,190}\.[A-Za-z]{2,24}$'),
  lingua text not null check (lingua in ('pt', 'br', 'es', 'en')),
  codigo_hash text not null unique check (codigo_hash ~ '^[0-9a-f]{64}$'),
  acesso_ate date not null,
  expira_em timestamptz not null,
  criado_em timestamptz not null default now(),
  criado_por uuid references public.profiles (id) on delete set null,
  usado_em timestamptz,
  usado_por uuid references public.profiles (id) on delete cascade,
  revogado_em timestamptz,
  check ((usado_em is null) = (usado_por is null)),
  check (not (usado_em is not null and revogado_em is not null)),
  check (expira_em > criado_em)
);
create index beta_convites_email on public.beta_convites (email);
create index beta_convites_criado_em on public.beta_convites (criado_em);
create index beta_convites_usado_por on public.beta_convites (usado_por);
create index beta_convites_criado_por on public.beta_convites (criado_por);

alter table public.beta_convites enable row level security;
revoke all on public.beta_convites from public, anon, authenticated;

-- O registo da beta passa a ter também a ação 'convite' (quem convidou = admin).
alter table public.beta_registo drop constraint beta_registo_acao_check,
  add constraint beta_registo_acao_check check (acao in ('ativo', 'recusado', 'terminado', 'prolongado', 'convite'));

-- SHA-256 do código, em hexadecimal (interna).
create function public.beta_convite_hash(p_codigo text) returns text
language sql immutable set search_path = '' as $$
  select encode(pg_catalog.sha256(convert_to(p_codigo, 'UTF8')), 'hex')
$$;
revoke execute on function public.beta_convite_hash(text) from public, anon, authenticated;

-- Convites por usar acabados (validade ou revogação) há mais de 30 dias: só guardavam um
-- e-mail. Corre todos os dias (pg_cron) e também antes de cada convite novo.
create function public.apagar_convites_beta_antigos() returns int
language plpgsql volatile security definer set search_path = '' as $$
declare n int;
begin
  delete from public.beta_convites
  where usado_em is null and coalesce(revogado_em, expira_em) < now() - interval '30 days';
  get diagnostics n = row_count;
  return n;
end $$;
revoke execute on function public.apagar_convites_beta_antigos() from public, anon, authenticated;
grant execute on function public.apagar_convites_beta_antigos() to service_role;

do $$
begin
  if exists (select 1 from pg_available_extensions where name = 'pg_cron') then
    create extension if not exists pg_cron;
    execute $c$select cron.schedule('apagar-convites-beta', '37 3 * * *',
      'select public.apagar_convites_beta_antigos()')$c$;
  end if;
exception when others then
  raise warning 'pg_cron indisponível: agendar apagar_convites_beta_antigos() à mão';
end $$;

-- 2FA: quem o tem ligado tem de o ter feito nesta sessão (aal2).
create function public.beta_dois_passos_ok() returns boolean
language sql stable security definer set search_path = '' as $$
  select coalesce(auth.jwt() ->> 'aal', 'aal1') = 'aal2'
    or not exists (select 1 from auth.mfa_factors f where f.user_id = auth.uid() and f.status = 'verified')
$$;
revoke execute on function public.beta_dois_passos_ok() from public, anon, authenticated;

-- ---------------------------------------------------------------------------------------
-- Super Admin (com 2FA: is_super_admin)

-- Cria o convite e devolve o código (só desta vez). p_dias: validade do convite (1 a 30);
-- p_ate: último dia de acesso à beta (como em beta_decidir).
create function public.beta_convidar(p_email text, p_lingua text, p_ate date, p_dias int) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare
  e text := lower(btrim(coalesce(p_email, '')));
  hoje date := (now() at time zone 'UTC')::date;
  codigo text;
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  if length(e) not between 6 and 254 or e !~ '^[^[:space:]@]{1,64}@[^[:space:]@]{1,190}\.[A-Za-z]{2,24}$'
     or not public.texto_limpo(e) then
    raise exception 'email' using errcode = 'P0001';
  end if;
  if p_lingua is null or p_lingua not in ('pt', 'br', 'es', 'en') then raise exception 'lingua' using errcode = 'P0001'; end if;
  if p_dias is null or p_dias not between 1 and 30 then raise exception 'dias' using errcode = 'P0001'; end if;
  -- O acesso tem de durar pelo menos até ao fim da validade do convite (senão podia ser
  -- aceite já sem acesso), e no máximo um ano.
  if p_ate is null or p_ate < hoje + p_dias or p_ate > hoje + 366 then
    raise exception 'data' using errcode = 'P0001';
  end if;
  -- Um pedido de cada vez (os limites contam todos os convites).
  perform pg_advisory_xact_lock(hashtextextended('beta_convites', 0));
  perform public.apagar_convites_beta_antigos();
  if (select count(*) from public.beta_convites where criado_em > now() - interval '24 hours') >= 20 then
    raise exception 'muitos_hoje' using errcode = 'P0001';
  end if;
  if (select count(*) from public.beta_convites
      where usado_em is null and revogado_em is null and expira_em > now()) >= 100 then
    raise exception 'muitos_abertos' using errcode = 'P0001';
  end if;
  if exists (select 1 from public.beta_convites
             where email = e and usado_em is null and revogado_em is null and expira_em > now()) then
    raise exception 'ja_convidado' using errcode = 'P0001';
  end if;
  -- 32 bytes aleatórios (gen_random_uuid usa o gerador seguro do Postgres), em base64url.
  codigo := rtrim(translate(encode(
    pg_catalog.sha256(convert_to(gen_random_uuid()::text || gen_random_uuid()::text, 'UTF8')),
    'base64'), '+/', '-_'), '=');
  insert into public.beta_convites (email, lingua, codigo_hash, acesso_ate, expira_em, criado_por)
  values (e, p_lingua, public.beta_convite_hash(codigo), p_ate, now() + make_interval(days => p_dias), auth.uid());
  return codigo;
end $$;

-- Lista para o Super Admin (sem códigos), mais recentes primeiro. `inscricao`: se o e-mail
-- já é de uma conta com inscrição na beta, o estado dela (para não voltar a pôr na beta,
-- sem dar por isso, quem foi recusado ou terminado).
create function public.beta_convites_lista()
returns table (id bigint, email text, lingua text, acesso_ate date, expira_em timestamptz,
  criado_em timestamptz, convidou text, usado_em timestamptz, usou text, revogado_em timestamptz, estado text,
  inscricao text)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  return query
    select c.id, c.email, c.lingua, c.acesso_ate, c.expira_em, c.criado_em,
      (select p.nome_publico from public.profiles p where p.id = c.criado_por),
      c.usado_em,
      (select p.nome_publico from public.profiles p where p.id = c.usado_por),
      c.revogado_em,
      case when c.usado_em is not null then 'usado'
           when c.revogado_em is not null then 'revogado'
           when c.expira_em <= now() then 'expirado'
           else 'aberto' end,
      (select b.estado from auth.users u join public.beta_inscricoes b on b.user_id = u.id
        where lower(u.email) = c.email order by b.criado_em desc limit 1)
    from public.beta_convites c
    order by c.criado_em desc, c.id desc
    limit 300;
end $$;

-- Revogar um convite por usar.
create function public.beta_convite_revogar(p_id bigint) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  update public.beta_convites set revogado_em = now()
  where id = p_id and usado_em is null and revogado_em is null;
  return found;
end $$;

-- ---------------------------------------------------------------------------------------
-- Quem recebeu o convite (com sessão)

-- O e-mail confirmado da conta com sessão (null se não houver ou não estiver confirmado).
create function public.beta_meu_email() returns text
language sql stable security definer set search_path = '' as $$
  select lower(u.email) from auth.users u
  where u.id = auth.uid() and u.email_confirmed_at is not null
$$;
revoke execute on function public.beta_meu_email() from public, anon, authenticated;

-- Estado do convite para esta conta: 'valido', 'aceite' (já usado por esta conta),
-- 'outro_email', 'usado', 'expirado' ou 'invalido' (não existe ou foi revogado). Nunca
-- devolve o e-mail do convite. Com 'valido' e 'aceite', também o último dia de acesso.
create function public.ver_convite_beta(p_codigo text)
returns table (estado text, acesso_ate date)
language plpgsql stable security definer set search_path = '' as $$
declare eu uuid := auth.uid(); c public.beta_convites;
begin
  if eu is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  if not public.beta_dois_passos_ok() then raise exception 'dois_passos' using errcode = 'P0001'; end if;
  if p_codigo is null or p_codigo !~ '^[A-Za-z0-9_-]{43}$' then
    return query select 'invalido'::text, null::date; return;
  end if;
  select * into c from public.beta_convites where codigo_hash = public.beta_convite_hash(p_codigo);
  if c.id is null or c.revogado_em is not null then return query select 'invalido'::text, null::date; return; end if;
  if c.usado_em is not null then
    if c.usado_por = eu then return query select 'aceite'::text, c.acesso_ate; return; end if;
    return query select 'usado'::text, null::date; return;
  end if;
  if c.expira_em <= now() then return query select 'expirado'::text, null::date; return; end if;
  if public.beta_meu_email() is distinct from c.email then
    return query select 'outro_email'::text, null::date; return;
  end if;
  return query select 'valido'::text, c.acesso_ate;
end $$;

-- Aceitar: precisa de perfil, consentimento e jogos (como a inscrição). Fica na beta até ao
-- fim do dia escolhido no convite (UTC); se já estava na beta até mais tarde, fica a data
-- maior. Devolve o estado (o mesmo de ver_convite_beta): só 'aceite' quer dizer que entrou.
create function public.usar_convite_beta(p_codigo text, p_jogos text[], p_motivo text, p_consinto boolean) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare
  eu uuid := auth.uid();
  m text := btrim(coalesce(p_motivo, ''));
  c public.beta_convites;
  ate timestamptz;
  antes public.beta_inscricoes;
begin
  if eu is null then raise exception 'sem sessão' using errcode = '42501'; end if;
  if not exists (select 1 from public.profiles where id = eu) then raise exception 'perfil' using errcode = 'P0001'; end if;
  if not public.beta_dois_passos_ok() then raise exception 'dois_passos' using errcode = 'P0001'; end if;
  if p_codigo is null or p_codigo !~ '^[A-Za-z0-9_-]{43}$' then return 'invalido'; end if;
  select * into c from public.beta_convites where codigo_hash = public.beta_convite_hash(p_codigo) for update;
  if c.id is null or c.revogado_em is not null then return 'invalido'; end if;
  if c.usado_em is not null then return case when c.usado_por = eu then 'aceite' else 'usado' end; end if;
  if c.expira_em <= now() then return 'expirado'; end if;
  if public.beta_meu_email() is distinct from c.email then return 'outro_email'; end if;
  if p_consinto is not true then raise exception 'consentimento' using errcode = 'P0001'; end if;
  if p_jogos is null or cardinality(p_jogos) not between 1 and 3
     or not (p_jogos <@ array['f1-25', 'iracing', 'acc']::text[]) then
    raise exception 'jogos' using errcode = 'P0001';
  end if;
  if length(m) > 500 or not public.texto_limpo(m) then raise exception 'motivo' using errcode = 'P0001'; end if;
  ate := (c.acesso_ate + 1)::timestamp at time zone 'UTC';
  if ate <= now() then return 'expirado'; end if;

  select * into antes from public.beta_inscricoes where user_id = eu for update;
  if antes.user_id is not null and antes.estado = 'ativo' and antes.acesso_ate > ate then
    ate := antes.acesso_ate;
  end if;
  insert into public.beta_inscricoes (user_id, jogos, motivo, consentimento_em, estado, acesso_ate, decidido_em)
  values (eu, (select array_agg(distinct j order by j) from unnest(p_jogos) j), m, now(), 'ativo', ate, now())
  on conflict (user_id) do update set jogos = excluded.jogos, motivo = excluded.motivo,
    consentimento_em = excluded.consentimento_em, estado = 'ativo', acesso_ate = excluded.acesso_ate,
    decidido_em = excluded.decidido_em;
  update public.beta_convites set usado_em = now(), usado_por = eu where id = c.id;
  insert into public.beta_registo (admin, piloto_id, piloto, acao, acesso_ate)
  values (c.criado_por, eu, (select nome_publico from public.profiles where id = eu), 'convite', ate);
  return 'aceite';
end $$;

do $$
declare f text;
begin
  foreach f in array array['beta_convidar(text, text, date, int)', 'beta_convites_lista()',
    'beta_convite_revogar(bigint)', 'ver_convite_beta(text)',
    'usar_convite_beta(text, text[], text, boolean)'] loop
    execute format('revoke execute on function public.%s from public, anon', f);
    execute format('grant execute on function public.%s to authenticated', f);
  end loop;
end $$;

-- ---------------------------------------------------------------------------------------
-- Apagar a conta: igual à 20261220023000, mais os convites para a beta por usar com o e-mail
-- da conta.
create or replace function public.preparar_apagar_conta(p_user uuid) returns jsonb
language plpgsql volatile security definer set search_path = '' as $$
declare
  t record;
  novo uuid;
  feito jsonb := '[]'::jsonb;
  mail text := (select u.email from auth.users u where u.id = p_user);
  n int;
  nc int := 0;
begin
  if p_user is null then
    raise exception 'sem utilizador' using errcode = '22023';
  end if;
  perform pg_advisory_xact_lock(hashtextextended('apagar-conta:' || p_user::text, 0));
  -- A mesma ordem de trancas que entrar_equipa (equipa primeiro).
  for t in select id from public.teams where owner_id = p_user order by created_at, id for update loop
    novo := public.sucessor_equipa(t.id, p_user);
    if novo is null then
      delete from public.teams where id = t.id;
      feito := feito || jsonb_build_object('equipa', t.id, 'acao', 'apagada');
    else
      update public.teams set owner_id = novo where id = t.id;
      update public.team_members set papel = 'dono' where team_id = t.id and user_id = novo;
      update public.team_members set papel = 'membro', left_at = coalesce(left_at, now())
        where team_id = t.id and user_id = p_user;
      feito := feito || jsonb_build_object('equipa', t.id, 'acao', 'passou', 'para', novo);
    end if;
  end loop;
  -- Os avisos dos colegas que mostram o nome público do piloto ("X entrou na equipa").
  delete from public.avisos a
  where a.tipo = 'equipa_entrou'
    and lower(a.dados ->> 'nome') = lower((select p.nome_publico from public.profiles p where p.id = p_user));
  n := 0;
  if mail is not null and mail <> '' then
    delete from public.country_waitlist w where lower(w.email) = lower(mail);
    get diagnostics n = row_count;
    -- Convites para a beta por usar com o e-mail da conta (4.7; o usado sai em cascata).
    delete from public.beta_convites c where c.email = lower(mail) and c.usado_em is null;
    get diagnostics nc = row_count;
  end if;
  return jsonb_build_object('equipas', feito, 'lista_espera', n, 'convites_beta', nc);
end $$;
revoke execute on function public.preparar_apagar_conta(uuid) from public, anon, authenticated;
grant execute on function public.preparar_apagar_conta(uuid) to service_role;
