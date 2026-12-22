-- Vendus e Moloni: emitir as faturas-recibo dos pagamentos, configurado no Super Admin.
--
-- - Só um programa ligado de cada vez. As credenciais ficam no Vault e nunca se devolvem.
-- - Emite-se uma a uma, por ordem de um Super Admin com 2FA (função `faturacao`). Nada é automático.
-- - `faturas_emitidas` é a trava: uma linha por pagamento, reservada ANTES de pedir ao programa. Sem
--   resposta, fica 'incerta' e só se volta a tentar depois de procurar lá a fatura.
-- - Cartão: os dados do cliente leem-se no Stripe na hora; aqui só fica o número da fatura.

create table public.programas_faturacao (
  programa text primary key check (programa in ('vendus', 'moloni')),
  ligado boolean not null default false,
  -- normal: IVA a 23 % (continente); isento: artigo 53.º do CIVA (M10). Sem valor por defeito: decide quem fatura.
  iva text check (iva in ('normal', 'isento')),
  -- Escolhas feitas nas listas do programa (caixa, série, métodos de pagamento…): só números.
  opcoes jsonb not null default '{}' check (jsonb_typeof(opcoes) = 'object'),
  -- Última vez que o programa respondeu e o NIF da conta era o nosso.
  verificado_em timestamptz,
  atualizado_em timestamptz not null default now(),
  check (not ligado or (iva is not null and verificado_em is not null))
);
insert into public.programas_faturacao (programa) values ('vendus'), ('moloni');
create unique index programas_faturacao_um_ligado on public.programas_faturacao (ligado) where ligado;
alter table public.programas_faturacao enable row level security;
revoke all on public.programas_faturacao from public, anon, authenticated;
revoke truncate on public.programas_faturacao from service_role;
create trigger auditoria_programas_faturacao after insert or update or delete on public.programas_faturacao
  for each row execute function public.auditar_alteracao_admin('programas_faturacao', 'programa', '', '', '');

create table public.faturas_emitidas (
  -- Compra por referência (LM…) ou fatura do Stripe (in_…).
  id text primary key check (id ~ '^(LM[0-9A-F]{12}|in_[A-Za-z0-9]{1,250})$'),
  programa text not null check (programa in ('vendus', 'moloni', 'manual')),
  estado text not null check (estado in ('a_emitir', 'incerta', 'erro', 'emitida')),
  valor_cents integer check (valor_cents between 1 and 10000000),
  documento_id text check (documento_id ~ '^[0-9]{1,20}$'),
  numero text check (numero ~ '^[A-Za-z0-9 ./_-]{1,60}$'),
  erro text check (length(erro) <= 300),
  iniciada_em timestamptz not null default now(),
  emitida_em timestamptz,
  check ((estado = 'emitida') = (numero is not null and emitida_em is not null))
);
create unique index faturas_emitidas_numero on public.faturas_emitidas (upper(numero));
alter table public.faturas_emitidas enable row level security;
revoke all on public.faturas_emitidas from public, anon, authenticated;
revoke truncate, delete on public.faturas_emitidas from service_role;

create function public.segredo_faturacao(p_programa text, p_campo text) returns text
language sql immutable set search_path = '' as $$
  select case when (p_programa, p_campo) in (('vendus', 'api'), ('moloni', 'id'), ('moloni', 'segredo'), ('moloni', 'tokens'))
    then 'fat_' || p_programa || '_' || p_campo end
$$;
revoke execute on function public.segredo_faturacao(text, text) from public, anon, authenticated, service_role;

-- Super Admin: guarda uma credencial. Trocar uma desliga o programa e obriga a verificar outra vez.
create function public.definir_credencial_faturacao(p_programa text, p_campo text, p_valor text) returns void
language plpgsql volatile security definer set search_path = '' as $$
declare v_nome text := public.segredo_faturacao(p_programa, p_campo);
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  if v_nome is null or p_campo = 'tokens' or p_valor is null or p_valor !~ '^[A-Za-z0-9_.-]{3,200}$' then
    raise exception 'credencial inválida' using errcode = '22023';
  end if;
  perform public.guardar_segredo_debrief(v_nome, p_valor, 'Faturação: ' || p_programa || ' ' || p_campo);
  -- A sessão do Moloni é da aplicação antiga.
  if p_programa = 'moloni' then delete from vault.secrets s where s.name = 'fat_moloni_tokens'; end if;
  update public.programas_faturacao set ligado = false, verificado_em = null, opcoes = '{}', atualizado_em = now() where programa = p_programa;
end $$;
revoke execute on function public.definir_credencial_faturacao(text, text, text) from public, anon;
grant execute on function public.definir_credencial_faturacao(text, text, text) to authenticated;

-- Super Admin: IVA, escolhas e ligar/desligar. Ligar um desliga o outro.
create function public.definir_programa_faturacao(p_programa text, p_ligado boolean, p_iva text, p_opcoes jsonb) returns void
language plpgsql volatile security definer set search_path = '' as $$
declare p public.programas_faturacao; v_precisa text[];
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  perform 1 from public.programas_faturacao order by programa for update;
  select * into p from public.programas_faturacao x where x.programa = p_programa;
  if p.programa is null or p_ligado is null or p_iva is not null and p_iva not in ('normal', 'isento')
     or p_opcoes is null or jsonb_typeof(p_opcoes) <> 'object' or length(p_opcoes::text) > 1000
     or exists (select 1 from jsonb_each_text(p_opcoes) o where o.value is null or o.value !~ '^[0-9]{1,18}$'
       or o.key not in ('caixa', 'empresa', 'serie', 'imposto', 'unidade', 'prazo', 'pag_multibanco', 'pag_mbway', 'pag_cartao')) then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  if p_ligado then
    v_precisa := array['pag_multibanco', 'pag_mbway', 'pag_cartao'] || case p_programa when 'vendus' then array['caixa']
      else array['empresa', 'serie', 'unidade', 'prazo'] || case when p_iva = 'normal' then array['imposto'] else '{}'::text[] end end;
    if p.verificado_em is null then raise exception 'por verificar' using errcode = 'P0001'; end if;
    if p_iva is null or not p_opcoes ?& v_precisa then raise exception 'faltam escolhas' using errcode = 'P0001'; end if;
    update public.programas_faturacao x set ligado = false, atualizado_em = now() where x.programa <> p_programa and x.ligado;
  end if;
  update public.programas_faturacao x set ligado = p_ligado, iva = p_iva, opcoes = p_opcoes, atualizado_em = now() where x.programa = p_programa;
end $$;
revoke execute on function public.definir_programa_faturacao(text, boolean, text, jsonb) from public, anon;
grant execute on function public.definir_programa_faturacao(text, boolean, text, jsonb) to authenticated;

-- Super Admin: o estado. Das credenciais só se diz se existem.
create function public.admin_programas_faturacao()
returns table (programa text, ligado boolean, iva text, opcoes jsonb, verificado_em timestamptz, credenciais text[])
language sql stable security definer set search_path = '' as $$
  select p.programa, p.ligado, p.iva, p.opcoes, p.verificado_em,
    array(select c.campo from (values ('api'), ('id'), ('segredo'), ('tokens')) c (campo)
      join vault.secrets s on s.name = public.segredo_faturacao(p.programa, c.campo))
  from public.programas_faturacao p
  where public.is_super_admin()
  order by p.programa desc
$$;
revoke execute on function public.admin_programas_faturacao() from public, anon;
grant execute on function public.admin_programas_faturacao() to authenticated;

-- ---------------------------------------------------------------------------------------
-- Função `faturacao` (service role), que já confirmou o Super Admin com o JWT dele.
create function public.programa_faturacao(p_programa text default null) returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object('programa', p.programa, 'ligado', p.ligado, 'iva', p.iva, 'opcoes', p.opcoes, 'verificado', p.verificado_em is not null,
    'nif', (select regexp_replace(upper(e.nif), '^\s*PT|[\s.-]', '', 'g') from public.empresa e limit 1),
    'credenciais', (select coalesce(jsonb_object_agg(c.campo, s.decrypted_secret), '{}')
      from (values ('api'), ('id'), ('segredo'), ('tokens')) c (campo)
      join vault.decrypted_secrets s on s.name = public.segredo_faturacao(p.programa, c.campo)))
  from public.programas_faturacao p
  where case when p_programa is null then p.ligado else p.programa = p_programa end
$$;
create function public.guardar_tokens_moloni(p_tokens text) returns void
language plpgsql volatile security definer set search_path = '' as $$
begin
  if p_tokens is null or length(p_tokens) > 2000 or jsonb_typeof(p_tokens::jsonb) <> 'object' then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  perform public.guardar_segredo_debrief('fat_moloni_tokens', p_tokens, 'Faturação: moloni sessão');
end $$;
-- O programa respondeu: a conta é a nossa (true) ou de outro NIF (false, desliga).
create function public.marcar_programa_faturacao(p_programa text, p_nosso boolean) returns void
language sql volatile security definer set search_path = '' as $$
  update public.programas_faturacao set verificado_em = case when p_nosso then now() end, ligado = ligado and p_nosso, atualizado_em = now()
  where programa = p_programa and (p_nosso is not null)
$$;

-- O que é preciso para a fatura de uma compra por referência (null: não existe ou não é para faturar).
create function public.compra_a_faturar(p_id text) returns jsonb
language sql stable security definer set search_path = '' as $$
  select jsonb_build_object('id', p.id, 'valor_cents', p.valor_cents, 'plano', p.plano, 'periodo', p.periodo, 'metodo', p.metodo, 'pago_em', p.pago_em,
    'conta', p.user_id is not null, 'pais', a.pais, 'codigo_postal', a.codigo_postal, 'localidade', a.localidade,
    'rua', concat_ws(' ', a.rua, a.numero, a.complemento), 'nif', b.numero,
    'nome', coalesce(b.nome, btrim(pr.nome || ' ' || pr.apelido)))
  from public.pagamentos_referencia p
  left join public.profiles pr on pr.id = p.user_id
  left join public.addresses a on a.user_id = p.user_id
  left join public.billing_details b on b.user_id = p.user_id
  where p.id = p_id and p.modo = 'real' and p.estado = 'pago'
$$;

-- Reserva a emissão. 'ok': pode pedir ao programa; 'emitida': já tem número; 'espera': pedida há
-- menos de 2 minutos; 'procurar': houve uma tentativa sem resposta (procurar lá primeiro);
-- 'outro_programa': essa tentativa foi feita no outro programa.
create function public.reservar_fatura(p_id text, p_programa text, p_valor integer) returns text
language plpgsql volatile security definer set search_path = '' as $$
declare f public.faturas_emitidas; v_numero text;
begin
  if p_programa is null or p_programa not in ('vendus', 'moloni') or p_valor is null then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  if p_id like 'LM%' then
    select p.fatura_numero into v_numero from public.pagamentos_referencia p
      where p.id = p_id and p.modo = 'real' and p.estado = 'pago' and p.valor_cents = p_valor for update;
    if not found then raise exception 'compra' using errcode = 'P0001'; end if;
    if v_numero is not null then return 'emitida'; end if;
  end if;
  insert into public.faturas_emitidas (id, programa, estado, valor_cents) values (p_id, p_programa, 'a_emitir', p_valor) on conflict (id) do nothing;
  if found then return 'ok'; end if;
  select * into f from public.faturas_emitidas x where x.id = p_id for update;
  if f.estado = 'emitida' then return 'emitida'; end if;
  if f.estado in ('a_emitir', 'incerta') then
    if f.iniciada_em > now() - interval '2 minutes' then return 'espera'; end if;
    if f.programa <> p_programa then return 'outro_programa'; end if;
  end if;
  update public.faturas_emitidas x set estado = 'a_emitir', programa = p_programa, valor_cents = p_valor, erro = null, iniciada_em = now() where x.id = p_id;
  return case when f.estado = 'erro' then 'ok' else 'procurar' end;
end $$;

-- Fecha a tentativa. Só mexe numa reserva em curso.
create function public.fechar_fatura(p_id text, p_admin uuid, p_estado text, p_documento text default null, p_numero text default null, p_erro text default null) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  if p_estado is null or p_estado not in ('emitida', 'incerta', 'erro') then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  update public.faturas_emitidas f set estado = p_estado, documento_id = coalesce(p_documento, f.documento_id), numero = p_numero, erro = left(p_erro, 300),
      emitida_em = case when p_estado = 'emitida' then now() end
    where f.id = p_id and f.estado = 'a_emitir';
  if not found then return false; end if;
  if p_estado = 'emitida' then
    update public.pagamentos_referencia p set fatura_numero = p_numero, fatura_em = now(), fatura_dados = null where p.id = p_id and p.fatura_numero is null;
    insert into public.admin_auditoria (feito_por, acao, area, alvo, antes, depois)
      values (p_admin, 'mudar', 'pagamentos', left(p_id, 40), null, jsonb_build_object('fatura', p_numero, 'programa', (select f.programa from public.faturas_emitidas f where f.id = p_id)));
  end if;
  return true;
end $$;

create function public.estado_faturas(p_ids text[]) returns jsonb
language sql stable security definer set search_path = '' as $$
  select coalesce(jsonb_object_agg(f.id, jsonb_build_object('estado', f.estado, 'numero', f.numero, 'erro', f.erro, 'programa', f.programa)), '{}')
  from public.faturas_emitidas f where f.id = any (p_ids)
$$;
do $$ declare f text; begin
  foreach f in array array['programa_faturacao(text)', 'guardar_tokens_moloni(text)', 'marcar_programa_faturacao(text, boolean)', 'compra_a_faturar(text)',
      'reservar_fatura(text, text, integer)', 'fechar_fatura(text, uuid, text, text, text, text)', 'estado_faturas(text[])'] loop
    execute format('revoke execute on function public.%s from public, anon, authenticated', f);
    execute format('grant execute on function public.%s to service_role', f);
  end loop;
end $$;

-- Super Admin: número de uma fatura de cartão emitida à mão. Vazio: tira-o (só se foi escrito à mão).
create function public.marcar_fatura_cartao(p_id text, p_numero text) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
declare v_numero text := nullif(btrim(coalesce(p_numero, '')), ''); v_antes text;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  if p_id is null or p_id !~ '^in_[A-Za-z0-9]{1,250}$' then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  select f.numero into v_antes from public.faturas_emitidas f where f.id = p_id for update;
  if v_numero is null then
    delete from public.faturas_emitidas f where f.id = p_id and f.programa = 'manual';
    if not found then return false; end if;
  else
    insert into public.faturas_emitidas as f (id, programa, estado, numero, emitida_em) values (p_id, 'manual', 'emitida', v_numero, now())
    on conflict (id) do update set programa = 'manual', estado = 'emitida', numero = excluded.numero, emitida_em = now(), erro = null
      -- Nunca por cima de uma emitida pelo programa, nem de um pedido a meio.
      where f.programa = 'manual' or f.estado = 'erro' or (f.estado in ('a_emitir', 'incerta') and f.iniciada_em < now() - interval '2 minutes');
    if not found then return false; end if;
  end if;
  insert into public.admin_auditoria (feito_por, acao, area, alvo, antes, depois)
    values ((select auth.uid()), 'mudar', 'pagamentos', left(p_id, 40), jsonb_build_object('fatura', v_antes), jsonb_build_object('fatura', v_numero));
  return true;
end $$;
revoke execute on function public.marcar_fatura_cartao(text, text) from public, anon;
grant execute on function public.marcar_fatura_cartao(text, text) to authenticated;
