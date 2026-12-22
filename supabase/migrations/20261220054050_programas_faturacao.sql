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
  nif_verificado text,
  -- Muda quando se troca de credencial ou de empresa: uma tentativa por esclarecer só se procura na conta onde foi feita.
  conta uuid not null default gen_random_uuid(),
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
  -- Onde se tentou emitir (null: nunca se tentou; o número foi escrito à mão).
  programa text check (programa in ('vendus', 'moloni')),
  conta uuid,
  -- Cada tentativa tem o seu código: uma que ficou para trás não fecha nem estraga a seguinte.
  tentativa uuid,
  estado text not null check (estado in ('a_emitir', 'incerta', 'erro', 'emitida')),
  -- Número escrito à mão. `estado_antes`: o da tentativa que havia, para repor se o número foi engano.
  manual boolean not null default false,
  estado_antes text check (estado_antes in ('incerta', 'erro')),
  valor_cents integer check (valor_cents between 1 and 10000000),
  -- O total no programa não é igual ao que foi pago (ou não se conseguiu ler).
  valor_difere boolean not null default false,
  documento_id text check (documento_id ~ '^[0-9]{1,20}$'),
  numero text check (numero ~ '^[A-Za-z0-9 ./_-]{1,60}$'),
  erro text check (length(erro) <= 300),
  iniciada_em timestamptz not null default now(),
  emitida_em timestamptz,
  check ((estado = 'emitida') = (numero is not null and emitida_em is not null)),
  check (manual or programa is not null),
  check (not manual or estado = 'emitida')
);
create unique index faturas_emitidas_numero on public.faturas_emitidas (upper(numero));
alter table public.faturas_emitidas enable row level security;
revoke all on public.faturas_emitidas from public, anon, authenticated;
revoke truncate, delete on public.faturas_emitidas from service_role;
-- Os números já escritos à mão passam a contar para a mesma trava.
insert into public.faturas_emitidas (id, manual, estado, valor_cents, numero, emitida_em)
  select p.id, true, 'emitida', p.valor_cents, p.fatura_numero, coalesce(p.fatura_em, now()) from public.pagamentos_referencia p where p.fatura_numero is not null;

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
  update public.programas_faturacao set ligado = false, verificado_em = null, nif_verificado = null, opcoes = '{}', conta = gen_random_uuid(), atualizado_em = now()
    where programa = p_programa;
end $$;
revoke execute on function public.definir_credencial_faturacao(text, text, text) from public, anon;
grant execute on function public.definir_credencial_faturacao(text, text, text) to authenticated;

-- NIF da empresa como os programas o dão (sem PT, espaços nem pontos).
create function public.nif_empresa() returns text
language sql stable security definer set search_path = '' as $$
  select regexp_replace(upper(e.nif), '^\s*PT|[\s.-]', '', 'g') from public.empresa e limit 1
$$;
revoke execute on function public.nif_empresa() from public, anon, authenticated, service_role;

-- Super Admin: IVA, escolhas e ligar/desligar. Ligar um desliga o outro. Devolve 'guardado' ou
-- 'escolher' (mudou de empresa no Moloni: as outras escolhas eram da antiga e saem).
create function public.definir_programa_faturacao(p_programa text, p_ligado boolean, p_iva text, p_opcoes jsonb) returns text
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
  if p.opcoes ->> 'empresa' <> coalesce(p_opcoes ->> 'empresa', '') then
    update public.programas_faturacao x set ligado = false, iva = p_iva, opcoes = jsonb_strip_nulls(jsonb_build_object('empresa', p_opcoes ->> 'empresa')),
      conta = gen_random_uuid(), atualizado_em = now() where x.programa = p_programa;
    return 'escolher';
  end if;
  if p_ligado then
    v_precisa := array['pag_multibanco', 'pag_mbway', 'pag_cartao'] || case p_programa when 'vendus' then array['caixa']
      else array['empresa', 'serie', 'unidade', 'prazo'] || case when p_iva = 'normal' then array['imposto'] else '{}'::text[] end end;
    if p.verificado_em is null or p.nif_verificado is distinct from public.nif_empresa() then raise exception 'por verificar' using errcode = 'P0001'; end if;
    if p_iva is null or not p_opcoes ?& v_precisa then raise exception 'faltam escolhas' using errcode = 'P0001'; end if;
    update public.programas_faturacao x set ligado = false, atualizado_em = now() where x.programa <> p_programa and x.ligado;
  end if;
  update public.programas_faturacao x set ligado = p_ligado, iva = p_iva, opcoes = p_opcoes, atualizado_em = now() where x.programa = p_programa;
  return 'guardado';
end $$;
revoke execute on function public.definir_programa_faturacao(text, boolean, text, jsonb) from public, anon;
grant execute on function public.definir_programa_faturacao(text, boolean, text, jsonb) to authenticated;

-- Super Admin: o estado. Das credenciais só se diz se existem.
create function public.admin_programas_faturacao()
returns table (programa text, ligado boolean, iva text, opcoes jsonb, verificado_em timestamptz, credenciais text[])
language sql stable security definer set search_path = '' as $$
  select p.programa, p.ligado, p.iva, p.opcoes, case when p.nif_verificado = public.nif_empresa() then p.verificado_em end,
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
  select jsonb_build_object('programa', p.programa, 'ligado', p.ligado, 'iva', p.iva, 'opcoes', p.opcoes, 'verificado', coalesce(p.verificado_em is not null and p.nif_verificado = public.nif_empresa(), false),
    'nif', public.nif_empresa(),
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
-- O programa respondeu: a conta é do NIF pedido, que é o nosso (true), ou de outro (false, desliga).
create function public.marcar_programa_faturacao(p_programa text, p_nosso boolean, p_nif text) returns void
language sql volatile security definer set search_path = '' as $$
  update public.programas_faturacao set verificado_em = case when p_nosso then now() end, nif_verificado = case when p_nosso then p_nif end,
    ligado = ligado and p_nosso, atualizado_em = now()
  where programa = p_programa and p_nosso is not null and p_nif is not null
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

-- Reserva a emissão e devolve {resultado, tentativa}. 'ok': pode pedir ao programa; 'emitida': já tem
-- número; 'espera': há menos de 2 minutos; 'procurar': houve uma tentativa sem resposta (procurar lá
-- primeiro); 'outro_programa': essa tentativa foi no outro programa, ou noutra conta.
-- As três funções seguintes trancam sempre primeiro o pagamento e depois a fatura.
create function public.reservar_fatura(p_id text, p_programa text, p_valor integer) returns jsonb
language plpgsql volatile security definer set search_path = '' as $$
declare f public.faturas_emitidas; v_numero text; v_conta uuid; v_tentativa uuid := gen_random_uuid();
begin
  select p.conta into v_conta from public.programas_faturacao p where p.programa = p_programa and p.ligado;
  if not found or p_valor is null then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  if p_id like 'LM%' then
    select p.fatura_numero into v_numero from public.pagamentos_referencia p
      where p.id = p_id and p.modo = 'real' and p.estado = 'pago' and p.valor_cents = p_valor for update;
    if not found then raise exception 'compra' using errcode = 'P0001'; end if;
    if v_numero is not null then return jsonb_build_object('resultado', 'emitida'); end if;
  end if;
  insert into public.faturas_emitidas (id, programa, conta, tentativa, estado, valor_cents) values (p_id, p_programa, v_conta, v_tentativa, 'a_emitir', p_valor)
    on conflict (id) do nothing;
  if found then return jsonb_build_object('resultado', 'ok', 'tentativa', v_tentativa); end if;
  select * into f from public.faturas_emitidas x where x.id = p_id for update;
  if f.estado = 'emitida' then return jsonb_build_object('resultado', 'emitida'); end if;
  if f.estado in ('a_emitir', 'incerta') then
    if f.iniciada_em > now() - interval '2 minutes' then return jsonb_build_object('resultado', 'espera'); end if;
    if f.programa <> p_programa or f.conta is distinct from v_conta then return jsonb_build_object('resultado', 'outro_programa'); end if;
  end if;
  update public.faturas_emitidas x set estado = 'a_emitir', programa = p_programa, conta = v_conta, tentativa = v_tentativa, valor_cents = p_valor, erro = null,
    iniciada_em = now() where x.id = p_id;
  return jsonb_build_object('resultado', case when f.estado = 'erro' then 'ok' else 'procurar' end, 'tentativa', v_tentativa);
end $$;

-- Mesmo antes do pedido que já não tem volta: a reserva ainda é desta tentativa? Os 2 minutos
-- recomeçam aqui, para outra tentativa só poder procurar depois de este pedido ter acabado.
create function public.confirmar_reserva_fatura(p_id text, p_tentativa uuid) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  if p_id like 'LM%' then
    perform 1 from public.pagamentos_referencia p where p.id = p_id and p.modo = 'real' and p.estado = 'pago' and p.fatura_numero is null for update;
    if not found then return false; end if;
  end if;
  update public.faturas_emitidas f set iniciada_em = now() where f.id = p_id and f.tentativa = p_tentativa and f.estado = 'a_emitir';
  return found;
end $$;

-- Fecha a tentativa. false: já não é a que está em curso (nada muda).
create function public.fechar_fatura(p_id text, p_tentativa uuid, p_admin uuid, p_estado text, p_documento text default null, p_numero text default null,
  p_erro text default null, p_valor_difere boolean default false) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
declare v_programa text;
begin
  if p_estado is null or p_estado not in ('emitida', 'incerta', 'erro') then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  if p_id like 'LM%' then perform 1 from public.pagamentos_referencia p where p.id = p_id for update; end if;
  update public.faturas_emitidas f set estado = p_estado, documento_id = coalesce(p_documento, f.documento_id), numero = p_numero, erro = left(p_erro, 300),
      valor_difere = coalesce(p_valor_difere, false), emitida_em = case when p_estado = 'emitida' then now() end
    where f.id = p_id and f.tentativa = p_tentativa and f.estado = 'a_emitir' returning f.programa into v_programa;
  if not found then return false; end if;
  if p_estado = 'emitida' then
    if p_id like 'LM%' then
      update public.pagamentos_referencia p set fatura_numero = p_numero, fatura_em = now(), fatura_dados = null where p.id = p_id and p.fatura_numero is null;
      if not found then raise exception 'já tem outro número' using errcode = 'P0001'; end if;
    end if;
    insert into public.admin_auditoria (feito_por, acao, area, alvo, antes, depois)
      values (p_admin, 'mudar', 'pagamentos', left(p_id, 40), null, jsonb_build_object('fatura', p_numero, 'programa', v_programa));
  end if;
  return true;
end $$;

create function public.estado_faturas(p_ids text[]) returns jsonb
language sql stable security definer set search_path = '' as $$
  select coalesce(jsonb_object_agg(f.id, jsonb_build_object('estado', f.estado, 'numero', f.numero, 'erro', f.erro, 'programa', f.programa, 'manual', f.manual,
    'valor_difere', f.valor_difere)), '{}')
  from public.faturas_emitidas f where f.id = any (p_ids)
$$;
do $$ declare f text; begin
  foreach f in array array['programa_faturacao(text)', 'guardar_tokens_moloni(text)', 'marcar_programa_faturacao(text, boolean, text)', 'compra_a_faturar(text)',
      'reservar_fatura(text, text, integer)', 'confirmar_reserva_fatura(text, uuid)', 'fechar_fatura(text, uuid, uuid, text, text, text, text, boolean)', 'estado_faturas(text[])'] loop
    execute format('revoke execute on function public.%s from public, anon, authenticated', f);
    execute format('grant execute on function public.%s to service_role', f);
  end loop;
end $$;

-- Número escrito à mão, por referência ou cartão (vazio: tira-o e repõe a tentativa que havia).
-- false: a fatura foi emitida pelo programa, ou há um pedido com menos de 2 minutos.
create function public.numero_fatura_manual(p_id text, p_numero text, p_valor integer) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
begin
  if p_numero is null then
    delete from public.faturas_emitidas f where f.id = p_id and f.manual and f.programa is null;
    if found then return true; end if;
    update public.faturas_emitidas f set manual = false, estado = coalesce(f.estado_antes, 'incerta'), estado_antes = null, numero = null, emitida_em = null
      where f.id = p_id and f.manual;
    return found;
  end if;
  insert into public.faturas_emitidas as f (id, manual, estado, valor_cents, numero, emitida_em) values (p_id, true, 'emitida', p_valor, p_numero, now())
  on conflict (id) do update set manual = true, estado = 'emitida', numero = excluded.numero, emitida_em = now(),
      estado_antes = case when f.manual then f.estado_antes when f.estado = 'erro' then 'erro' else 'incerta' end
    where f.manual or f.estado = 'erro' or (f.estado in ('a_emitir', 'incerta') and f.iniciada_em < now() - interval '2 minutes');
  return found;
end $$;
revoke execute on function public.numero_fatura_manual(text, text, integer) from public, anon, authenticated, service_role;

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
  if v_antes is not distinct from v_numero then return true; end if;
  if not public.numero_fatura_manual(p_id, v_numero, null) then return false; end if;
  insert into public.admin_auditoria (feito_por, acao, area, alvo, antes, depois)
    values ((select auth.uid()), 'mudar', 'pagamentos', left(p_id, 40), jsonb_build_object('fatura', v_antes), jsonb_build_object('fatura', v_numero));
  return true;
end $$;
revoke execute on function public.marcar_fatura_cartao(text, text) from public, anon;
grant execute on function public.marcar_fatura_cartao(text, text) to authenticated;

-- Multibanco e MB WAY: as mesmas regras (reposição: a de 20261220052050).
create or replace function public.marcar_fatura_referencia(p_id text, p_numero text) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
declare v_numero text := nullif(btrim(coalesce(p_numero, '')), ''); v_antes text; v_valor integer;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  select p.fatura_numero, p.valor_cents into v_antes, v_valor from public.pagamentos_referencia p
    where p.id = p_id and p.modo = 'real' and p.estado in ('pago', 'pago_sem_efeito') for update;
  if not found then return false; end if;
  -- O mesmo número outra vez: a data não muda.
  if v_antes is not distinct from v_numero then return true; end if;
  if not public.numero_fatura_manual(p_id, v_numero, v_valor) then return false; end if;
  update public.pagamentos_referencia p set fatura_numero = v_numero, fatura_em = case when v_numero is not null then now() end,
      fatura_dados = case when v_numero is null then p.fatura_dados end
    where p.id = p_id;
  insert into public.admin_auditoria (feito_por, acao, area, alvo, antes, depois)
    values ((select auth.uid()), 'mudar', 'pagamentos', p_id, jsonb_build_object('fatura', v_antes), jsonb_build_object('fatura', v_numero));
  return true;
end $$;

-- Emitida daqui e depois anulada no programa: escreve-se o número da nova, emitida lá. O antigo fica
-- na auditoria. Não volta a poder emitir-se daqui: a procura encontra a anulada e pára.
create function public.substituir_fatura_anulada(p_id text, p_numero text) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
declare v_numero text := btrim(coalesce(p_numero, '')); v_antes text;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin' using errcode = '42501';
  end if;
  if v_numero = '' then
    raise exception 'valores inválidos' using errcode = '22023';
  end if;
  if p_id like 'LM%' then perform 1 from public.pagamentos_referencia p where p.id = p_id for update; end if;
  select f.numero into v_antes from public.faturas_emitidas f where f.id = p_id and f.estado = 'emitida' and not f.manual for update;
  if not found or upper(v_antes) = upper(v_numero) then return false; end if;
  update public.faturas_emitidas f set manual = true, estado_antes = 'incerta', numero = v_numero, valor_difere = false, erro = left('anulada no programa: ' || v_antes, 300), emitida_em = now()
    where f.id = p_id;
  update public.pagamentos_referencia p set fatura_numero = v_numero, fatura_em = now() where p.id = p_id;
  insert into public.admin_auditoria (feito_por, acao, area, alvo, antes, depois)
    values ((select auth.uid()), 'mudar', 'pagamentos', left(p_id, 40), jsonb_build_object('fatura', v_antes), jsonb_build_object('fatura', v_numero, 'anulada', v_antes));
  return true;
end $$;
revoke execute on function public.substituir_fatura_anulada(text, text) from public, anon;
grant execute on function public.substituir_fatura_anulada(text, text) to authenticated;

-- A lista passa a dizer o que se passou com cada emissão (reposição: a de 20261220052050).
drop function public.admin_faturas();
create function public.admin_faturas()
returns table (id text, pago_em timestamptz, valor_cents integer, plano text, periodo text, metodo text, fornecedor text, estado text,
  nome text, nif text, morada text, email text, fatura_numero text, fatura_em timestamptz, resolucao_em timestamptz, inicio timestamptz, fim timestamptz, conta_apagada boolean,
  emissao jsonb)
language sql stable security definer set search_path = '' as $$
  select p.id, p.pago_em, p.valor_cents, p.plano, p.periodo, p.metodo, p.fornecedor, p.estado,
    d.x ->> 'nome', d.x ->> 'nif', d.x ->> 'morada', d.x ->> 'email', p.fatura_numero, p.fatura_em, p.resolucao_em, p.inicio, p.fim, p.user_id is null,
    public.estado_faturas(array[p.id]) -> p.id
  from public.pagamentos_referencia p
  cross join lateral (select coalesce(public.dados_fatura(p.user_id), p.fatura_dados) as x) d
  where public.is_super_admin() and p.modo = 'real' and p.estado in ('pago', 'pago_sem_efeito')
  order by (p.fatura_numero is null) desc, p.pago_em desc, p.id
  limit 200
$$;
revoke execute on function public.admin_faturas() from public, anon;
grant execute on function public.admin_faturas() to authenticated;
