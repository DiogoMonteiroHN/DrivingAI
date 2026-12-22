-- Dados para a fatura e livre resolução nos pagamentos por Multibanco e MB WAY.
--
-- - O piloto pode indicar o NIF português e o nome para a fatura (opcional). Sem isso, a fatura
--   sai em nome dele com a morada da conta. No cartão é o Stripe que recolhe esses dados.
-- - Super Admin: pagamentos a sério, com os dados para emitir a fatura no programa certificado e o
--   número da fatura emitida. Aqui não se emite nada nem se comunica à AT.
-- - Livre resolução (14 dias, sem motivo): o piloto pede no site; fica no pagamento e em
--   Super Admin → Pagamentos, com o e-mail para confirmar a receção e o prazo para devolver. O
--   plano só acaba quando o Super Admin o termina e devolve o dinheiro no fornecedor.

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

-- NIF vazio: apaga os dados de fatura. Devolve 'ok', 'apagado', 'nif' ou 'nome'.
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
  if v_nif = '' then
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
  add constraint pagamentos_referencia_fatura check ((fatura_numero is null) = (fatura_em is null));

-- Super Admin: pagamentos a sério, para emitir a fatura. Sem número primeiro.
create function public.admin_faturas()
returns table (id text, pago_em timestamptz, valor_cents integer, plano text, periodo text, metodo text, fornecedor text, estado text,
  nome text, nif text, morada text, email text, fatura_numero text, fatura_em timestamptz, resolucao_em timestamptz, inicio timestamptz, fim timestamptz)
language sql stable security definer set search_path = '' as $$
  select p.id, p.pago_em, p.valor_cents, p.plano, p.periodo, p.metodo, p.fornecedor, p.estado,
    coalesce(b.nome, btrim(pr.nome || ' ' || pr.apelido)), b.numero,
    concat_ws(', ', nullif(concat_ws(' ', a.rua, a.numero, a.complemento), ''), nullif(concat_ws(' ', a.codigo_postal, a.localidade), ''), c.nome),
    u.email::text, p.fatura_numero, p.fatura_em, p.resolucao_em, p.inicio, p.fim
  from public.pagamentos_referencia p
  left join public.profiles pr on pr.id = p.user_id
  left join public.billing_details b on b.user_id = p.user_id
  left join public.addresses a on a.user_id = p.user_id
  left join public.countries c on c.code = a.pais
  left join auth.users u on u.id = p.user_id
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
  update public.pagamentos_referencia p set fatura_numero = v_numero, fatura_em = case when v_numero is not null then now() end
    where p.id = p_id;
  insert into public.admin_auditoria (feito_por, acao, area, alvo, antes, depois)
    values ((select auth.uid()), 'mudar', 'pagamentos', p_id, jsonb_build_object('fatura', v_antes), jsonb_build_object('fatura', v_numero));
  return true;
end $$;
revoke execute on function public.marcar_fatura_referencia(text, text) from public, anon;
grant execute on function public.marcar_fatura_referencia(text, text) to authenticated;

-- ---------------------------------------------------------------------------------------
-- Livre resolução. O prazo acaba no fim do 14.º dia a seguir ao pagamento (hora de Lisboa); se
-- calhar ao fim de semana, passa para segunda. Um feriado no último dia trata-se por e-mail.
create function public.fim_livre_resolucao(p_pago timestamptz) returns timestamptz
language sql stable set search_path = '' as $$
  select (d.dia + case extract(isodow from d.dia) when 6 then 3 when 7 then 2 else 1 end - interval '1 second') at time zone 'Europe/Lisbon'
  from (select ((p_pago at time zone 'Europe/Lisbon')::date + 14) as dia) d
$$;
revoke execute on function public.fim_livre_resolucao(timestamptz) from public, anon, authenticated, service_role;

alter table public.pagamentos_anomalias drop constraint pagamentos_anomalias_motivo_check,
  add constraint pagamentos_anomalias_motivo_check check (motivo in ('duas_subscricoes', 'cliente_de_outra_conta', 'sem_conta',
    'pais_nao_vendavel', 'preco_desconhecido', 'subscricao_sem_conta', 'cliente_diferente',
    'pais_cartao', 'reembolso', 'disputa', 'referencia_sem_efeito',
    'referencia_por_verificar', 'livre_resolucao'));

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
