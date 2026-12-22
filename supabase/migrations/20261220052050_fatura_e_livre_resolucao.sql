-- Dados para a fatura e livre resolução nos pagamentos por Multibanco e MB WAY.
--
-- - O piloto pode indicar o NIF português e o nome para a fatura (opcional). Sem isso, a fatura
--   sai em nome dele com a morada da conta. No cartão é o Stripe que recolhe esses dados.
-- - Super Admin: pagamentos a sério, com os dados para emitir a fatura no programa certificado e o
--   número da fatura emitida. Aqui não se emite nada nem se comunica à AT.
-- - Livre resolução (14 dias, sem motivo): o piloto pede no site; fica no pagamento e em
--   Super Admin → Pagamentos, com o e-mail para confirmar a receção e o prazo para devolver. O
--   plano só acaba quando o Super Admin o termina e devolve o dinheiro no fornecedor. Os Super
--   Admins são avisados no sino (há 24 horas para confirmar a receção).
-- - Conta apagada antes de a fatura ser emitida: os dados para a emitir ficam no pagamento até o
--   número da fatura ser registado, e aí apagam-se.

-- NIF português: 9 algarismos, início que exista e dígito de controlo (igual a
-- supabase/functions/_shared/fiscal.ts).
create function public.nif_pt_valido(p_nif text) returns boolean
language sql immutable set search_path = '' as $$
  select coalesce(p_nif ~ '^([123569][0-9]|45|7[0124578]|79)[0-9]{7}$'
    and (p_nif !~ '^9' or p_nif ~ '^9[0189]')
    and substr(p_nif, 9, 1)::int = (
      select case when s.x % 11 < 2 then 0 else 11 - s.x % 11 end
      from (select sum(substr(p_nif, i, 1)::int * (10 - i)) as x from generate_series(1, 8) i) s), false)
$$;
revoke execute on function public.nif_pt_valido(text) from public, anon, authenticated, service_role;

alter table public.billing_details add column nome text check (length(nome) between 2 and 160);

-- NIF e nome vazios: apaga os dados de fatura (um nome sem NIF dá 'nif'). Devolve 'ok', 'apagado', 'nif' ou 'nome'.
create function public.guardar_dados_fatura(p_nif text, p_nome text default null) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare
  eu uuid := auth.uid();
  v_nif text := regexp_replace(upper(coalesce(p_nif, '')), '^\s*PT|[\s.-]', '', 'g');
  v_nome text := nullif(btrim(regexp_replace(coalesce(p_nome, ''), '[[:cntrl:][:space:]]+', ' ', 'g')), '');
begin
  if eu is null or not exists (select 1 from public.profiles p where p.id = eu) then
    raise exception 'sem conta' using errcode = '42501';
  end if;
  if v_nif = '' and v_nome is null then
    delete from public.billing_details b where b.user_id = eu;
    return 'apagado';
  end if;
  if not public.nif_pt_valido(v_nif) then return 'nif'; end if;
  if length(v_nome) not between 2 and 160 then return 'nome'; end if;
  insert into public.billing_details as b (user_id, tipo, numero, validado_por, validado_em, nome)
    values (eu, 'NIF', v_nif, 'digito', now(), v_nome)
  on conflict (user_id) do update set tipo = excluded.tipo, numero = excluded.numero,
    validado_por = excluded.validado_por, validado_em = excluded.validado_em, nome = excluded.nome;
  return 'ok';
end $$;
revoke execute on function public.guardar_dados_fatura(text, text) from public, anon;
grant execute on function public.guardar_dados_fatura(text, text) to authenticated;

alter table public.pagamentos_referencia
  add column fatura_numero text check (fatura_numero ~ '^[A-Za-z0-9 ./_-]{1,60}$'),
  add column fatura_em timestamptz,
  add column resolucao_em timestamptz,
  -- Só de uma conta apagada com a fatura por emitir: nome, nif, morada e email.
  add column fatura_dados jsonb,
  add constraint pagamentos_referencia_fatura check ((fatura_numero is null) = (fatura_em is null) and (fatura_numero is null or fatura_dados is null));
create unique index pagamentos_referencia_fatura_numero on public.pagamentos_referencia (upper(fatura_numero));

-- Os dados de um piloto para a fatura, como estão agora.
create function public.dados_fatura(p_user uuid) returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object('nome', coalesce(b.nome, btrim(pr.nome || ' ' || pr.apelido)), 'nif', b.numero,
    'morada', concat_ws(', ', nullif(concat_ws(' ', a.rua, a.numero, a.complemento), ''), nullif(concat_ws(' ', a.codigo_postal, a.localidade), ''), c.nome),
    'email', u.email)
  from public.profiles pr
  left join public.billing_details b on b.user_id = pr.id
  left join public.addresses a on a.user_id = pr.id
  left join public.countries c on c.code = a.pais
  left join auth.users u on u.id = pr.id
  where pr.id = p_user
$$;
revoke execute on function public.dados_fatura(uuid) from public, anon, authenticated, service_role;

-- Super Admin: pagamentos a sério, para emitir a fatura. Sem número primeiro.
create function public.admin_faturas()
returns table (id text, pago_em timestamptz, valor_cents integer, plano text, periodo text, metodo text, fornecedor text, estado text,
  nome text, nif text, morada text, email text, fatura_numero text, fatura_em timestamptz, resolucao_em timestamptz, inicio timestamptz, fim timestamptz, conta_apagada boolean)
language sql stable security definer set search_path = '' as $$
  select p.id, p.pago_em, p.valor_cents, p.plano, p.periodo, p.metodo, p.fornecedor, p.estado,
    d.x ->> 'nome', d.x ->> 'nif', d.x ->> 'morada', d.x ->> 'email', p.fatura_numero, p.fatura_em, p.resolucao_em, p.inicio, p.fim, p.user_id is null
  from public.pagamentos_referencia p
  cross join lateral (select coalesce(public.dados_fatura(p.user_id), p.fatura_dados) as x) d
  where public.is_super_admin() and p.modo = 'real' and p.estado in ('pago', 'pago_sem_efeito')
  order by (p.fatura_numero is null) desc, p.pago_em desc, p.id
  limit 200
$$;
revoke execute on function public.admin_faturas() from public, anon;
grant execute on function public.admin_faturas() to authenticated;

-- Regista o número da fatura emitida (vazio: tira, se foi engano).
create function public.marcar_fatura_referencia(p_id text, p_numero text) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
declare v_numero text := nullif(btrim(coalesce(p_numero, '')), ''); v_antes text;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  select p.fatura_numero into v_antes from public.pagamentos_referencia p
    where p.id = p_id and p.modo = 'real' and p.estado in ('pago', 'pago_sem_efeito') for update;
  if not found then return false; end if;
  -- O mesmo número outra vez: a data não muda.
  if v_antes is not distinct from v_numero then return true; end if;
  update public.pagamentos_referencia p set fatura_numero = v_numero, fatura_em = case when v_numero is not null then now() end,
      fatura_dados = case when v_numero is null then p.fatura_dados end
    where p.id = p_id;
  insert into public.admin_auditoria (feito_por, acao, area, alvo, antes, depois)
    values ((select auth.uid()), 'mudar', 'pagamentos', p_id, jsonb_build_object('fatura', v_antes), jsonb_build_object('fatura', v_numero));
  return true;
end $$;
revoke execute on function public.marcar_fatura_referencia(text, text) from public, anon;
grant execute on function public.marcar_fatura_referencia(text, text) to authenticated;

-- ---------------------------------------------------------------------------------------
-- Livre resolução. O prazo acaba no fim do 14.º dia a seguir ao pagamento (hora de Lisboa); se
-- calhar ao fim de semana ou num feriado nacional de data fixa, passa para o dia útil seguinte. A
-- Sexta-feira Santa e o Corpo de Deus (datas móveis) tratam-se por e-mail.
create function public.fim_livre_resolucao(p_pago timestamptz) returns timestamptz
language sql stable set search_path = '' as $$
  select (min(d.dia) + 1 - interval '1 second') at time zone 'Europe/Lisbon'
  from (select (p_pago at time zone 'Europe/Lisbon')::date + 14 + n as dia from generate_series(0, 6) n) d
  where extract(isodow from d.dia) < 6
    and to_char(d.dia, 'MM-DD') not in ('01-01', '04-25', '05-01', '06-10', '08-15', '10-05', '11-01', '12-01', '12-08', '12-25')
$$;
revoke execute on function public.fim_livre_resolucao(timestamptz) from public, anon, authenticated, service_role;

alter table public.pagamentos_anomalias drop constraint pagamentos_anomalias_motivo_check,
  add constraint pagamentos_anomalias_motivo_check check (motivo in ('duas_subscricoes', 'cliente_de_outra_conta', 'sem_conta',
    'pais_nao_vendavel', 'preco_desconhecido', 'subscricao_sem_conta', 'cliente_diferente',
    'pais_cartao', 'reembolso', 'disputa', 'referencia_sem_efeito',
    'referencia_por_verificar', 'livre_resolucao'));

-- Aviso no sino de todos os Super Admins.
alter table public.avisos drop constraint avisos_tipo_check,
  add constraint avisos_tipo_check check (tipo in ('licenca_nivel', 'pc_ligado', 'equipa_entrou', 'beta_decisao', 'recompensa',
    'plano_pago', 'plano_acaba', 'livre_resolucao'));
create function public.aviso_livre_resolucao() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  perform public.criar_aviso(s.user_id, 'livre_resolucao', 'admin', '{}')
    from public.super_admins s join public.profiles p on p.id = s.user_id;
  return null;
end $$;
revoke execute on function public.aviso_livre_resolucao() from public, anon, authenticated, service_role;
create trigger anomalias_livre_resolucao after insert on public.pagamentos_anomalias
  for each row when (new.motivo = 'livre_resolucao') execute function public.aviso_livre_resolucao();

-- Devolve 'ok', 'repetido', 'prazo', 'email' ou 'nao_existe'.
create function public.pedir_livre_resolucao(p_id text, p_email text) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare p public.pagamentos_referencia; v_email text := lower(btrim(coalesce(p_email, '')));
begin
  select * into p from public.pagamentos_referencia x where x.id = p_id and x.user_id = auth.uid() and x.estado = 'pago' for update;
  if not found then return 'nao_existe'; end if;
  if p.resolucao_em is not null then return 'repetido'; end if;
  if now() > public.fim_livre_resolucao(p.pago_em) then return 'prazo'; end if;
  if length(v_email) > 254 or v_email !~ '^[^@\s]{1,64}@[^@\s.]+(\.[^@\s.]+)*\.[a-z0-9-]{2,63}$' then return 'email'; end if;
  update public.pagamentos_referencia x set resolucao_em = now() where x.id = p_id;
  insert into public.pagamentos_anomalias (user_id, motivo, detalhe) values (p.user_id, 'livre_resolucao',
    jsonb_build_object('pedido', p.id, 'fornecedor', p.fornecedor, 'modo', p.modo, 'valor_cents', p.valor_cents, 'plano', p.plano,
      'periodo', p.periodo, 'email', v_email, 'devolver_ate', ((now() at time zone 'Europe/Lisbon')::date + 14)::text));
  return 'ok';
end $$;
revoke execute on function public.pedir_livre_resolucao(text, text) from public, anon;
grant execute on function public.pedir_livre_resolucao(text, text) to authenticated;

-- Tratado o caso, o e-mail já não é preciso.
create or replace function public.resolver_anomalia_pagamento(p_id bigint) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then raise exception 'sem permissão' using errcode = '42501'; end if;
  update public.pagamentos_anomalias set resolvida_em = now(), detalhe = detalhe - 'email' where id = p_id and resolvida_em is null;
  return found;
end $$;

-- Os pagamentos do piloto, agora com a livre resolução (até quando a pode pedir e quando a pediu).
drop function public.meus_pagamentos_referencia();
create function public.meus_pagamentos_referencia()
returns table (id text, plano text, periodo text, valor_cents integer, metodo text, modo text, estado text,
  entidade text, referencia text, expira_em timestamptz, criado_em timestamptz, pago_em timestamptz, fim timestamptz,
  resolucao_ate timestamptz, resolucao_em timestamptz)
language sql stable security definer set search_path = '' as $$
  select p.id, p.plano, p.periodo, p.valor_cents, p.metodo, p.modo, p.estado, p.entidade, p.referencia,
    p.expira_em, p.criado_em, p.pago_em, p.fim,
    case when p.estado = 'pago' and p.resolucao_em is null and now() <= public.fim_livre_resolucao(p.pago_em)
      then public.fim_livre_resolucao(p.pago_em) end,
    p.resolucao_em
  from public.pagamentos_referencia p
  where p.user_id = auth.uid()
  order by p.criado_em desc, p.id
  limit 10
$$;
revoke execute on function public.meus_pagamentos_referencia() from public, anon;
grant execute on function public.meus_pagamentos_referencia() to authenticated;

-- Igual à de 20261220043000, mais os dados das faturas por emitir.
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
  -- Pagamentos a sério com a fatura por emitir: guarda os dados que ela leva.
  update public.pagamentos_referencia p set fatura_dados = public.dados_fatura(p_user)
    where p.user_id = p_user and p.modo = 'real' and p.estado in ('pago', 'pago_sem_efeito') and p.fatura_numero is null;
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

-- ---------------------------------------------------------------------------------------
-- Telefone da empresa: a lei pede-o antes da compra (DL 24/2014, art. 4.º, n.º 1, alínea a).
-- p_telefone tem valor por omissão: o site ainda publicado chama a função sem ele e não o apaga.
alter table public.empresa add column telefone text not null default '' check (telefone ~ '^(\+?[0-9][0-9 ]{7,24})?$');
grant select (telefone) on public.empresa to anon, authenticated;

drop function public.definir_empresa(text, text, text, text, text, text);
create function public.definir_empresa(
  p_nome text, p_nif text, p_morada text, p_email text, p_email_privacidade text, p_ral text, p_telefone text default null
) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  -- Sem caracteres de controlo nem invisíveis (o texto vai para páginas públicas).
  if coalesce(p_nome, '') || coalesce(p_nif, '') || coalesce(p_morada, '') || coalesce(p_email, '')
     || coalesce(p_email_privacidade, '') || coalesce(p_ral, '') || coalesce(p_telefone, '') ~ '[\x00-\x1f\x7f\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]' then
    raise exception 'caracteres inválidos' using errcode = '22023';
  end if;
  insert into public.empresa as e (nome, nif, morada, email, email_privacidade, ral, telefone, atualizado_por)
  values (btrim(coalesce(p_nome, '')), btrim(coalesce(p_nif, '')), btrim(coalesce(p_morada, '')),
          lower(btrim(coalesce(p_email, ''))), lower(btrim(coalesce(p_email_privacidade, ''))),
          btrim(coalesce(p_ral, '')), btrim(coalesce(p_telefone, '')), (select auth.uid()))
  on conflict (id) do update set
    nome = excluded.nome, nif = excluded.nif, morada = excluded.morada, email = excluded.email,
    email_privacidade = excluded.email_privacidade, ral = excluded.ral,
    telefone = case when p_telefone is null then e.telefone else excluded.telefone end,
    atualizado_por = excluded.atualizado_por, atualizado_em = now();
end $$;
revoke execute on function public.definir_empresa(text, text, text, text, text, text, text) from public, anon;
grant execute on function public.definir_empresa(text, text, text, text, text, text, text) to authenticated;
