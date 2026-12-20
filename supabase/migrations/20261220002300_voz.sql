-- Voz da ElevenLabs para o que não é tempo real (PLANO §6, regra da voz de 20/12/2026):
-- conversa, debrief, briefing e resumo do fim da sessão. A app pede à função `voz`; só o
-- servidor fala com a ElevenLabs (a chave nunca sai do servidor).
--
-- Cache partilhada: a mesma frase, na mesma voz, não se paga duas vezes. Privada: só o
-- servidor (service_role) lê e escreve; nenhuma política para pilotos.
insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types) values
  ('voz-cache', 'voz-cache', false, 4 * 1024 * 1024, array['application/octet-stream'])
on conflict (id) do update set
  public = false,
  file_size_limit = excluded.file_size_limit,
  allowed_mime_types = excluded.allowed_mime_types;

-- Só os planos pagos têm a voz da ElevenLabs (decisão do Diogo, 20/12/2026): o plano
-- grátis fica com as frases gravadas e a voz do Windows. Pago = subscrição Pro ou Equipa
-- ativa ou em teste, ou ser membro atual de uma equipa cujo dono tem o plano Equipa ativo.
create function public.tem_plano_pago(p_user uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1 from public.subscriptions s
    where s.user_id = p_user and s.estado in ('ativa', 'teste')
  ) or exists (
    -- Só os primeiros `lugares` membros atuais de cada equipa (por ordem de entrada)
    -- contam: os lugares pagos, nunca mais.
    select 1
    from public.teams t
    join public.subscriptions s on s.user_id = t.owner_id
    join lateral (
      select m.user_id from public.team_members m
      where m.team_id = t.id and m.left_at is null
      order by m.joined_at, m.user_id
      limit t.lugares
    ) pagos on pagos.user_id = p_user
    where s.plano = 'equipa' and s.estado in ('ativa', 'teste')
  )
$$;
revoke execute on function public.tem_plano_pago(uuid) from public, anon, authenticated;
grant execute on function public.tem_plano_pago(uuid) to service_role;

-- Limites (contados de forma atómica com subir_contador; erro LR429 se passar). Números
-- são PROPOSTA, para afinar com o custo real no beta:
--   - por piloto: 30 pedidos por minuto (todos, também os que vêm da cache);
--   - por piloto: 10 000 caracteres por dia gerados (só os que custam: fora da cache). Um
--     piloto que joga todos os dias usa ≈ 6 000–9 000 (resumos, briefings, perguntas e
--     debrief; estimativa, sem dados reais ainda);
--   - todos: 300 000 caracteres por hora gerados (teto de custo).
-- Devolve 'ok', ou 'plano' sem plano pago (sem erro: um erro desfazia a contagem do
-- pedido e quem não tem plano ficava sem limite por minuto). Limite passado: erro LR429.
create function public.pedir_voz(p_user uuid) returns text
language plpgsql security definer set search_path = '' as $$
begin
  if p_user is null then
    raise exception 'sem piloto' using errcode = '22023';
  end if;
  -- Primeiro o limite por minuto (também para quem não tem plano), depois o plano.
  perform public.subir_contador('voz:min:' || p_user::text, date_trunc('minute', now()), 1, 30);
  if not public.tem_plano_pago(p_user) then
    return 'plano';
  end if;
  return 'ok';
end $$;

create function public.gastar_voz(p_user uuid, p_chars int) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if p_user is null or p_chars is null or p_chars < 1 or p_chars > 1000 then
    raise exception 'pedido inválido' using errcode = '22023';
  end if;
  perform public.subir_contador('voz:dia:' || p_user::text, date_trunc('day', now()), p_chars, 10000);
  perform public.subir_contador('voz:global', date_trunc('hour', now()), p_chars, 300000);
end $$;

revoke execute on function public.pedir_voz(uuid) from public, anon, authenticated;
-- (tem_plano_pago já tem as permissões acima.)
revoke execute on function public.gastar_voz(uuid, int) from public, anon, authenticated;
grant execute on function public.pedir_voz(uuid) to service_role;
grant execute on function public.gastar_voz(uuid, int) to service_role;
