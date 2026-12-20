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

-- Limites (contados de forma atómica com subir_contador; erro LR429 se passar). Números
-- são PROPOSTA, para afinar com o custo real no beta:
--   - por piloto: 30 pedidos por minuto (todos, também os que vêm da cache);
--   - por piloto: 20 000 caracteres por dia gerados (só os que custam: fora da cache);
--   - todos: 300 000 caracteres por hora gerados (teto de custo).
create function public.pedir_voz(p_user uuid) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if p_user is null then
    raise exception 'sem piloto' using errcode = '22023';
  end if;
  perform public.subir_contador('voz:min:' || p_user::text, date_trunc('minute', now()), 1, 30);
end $$;

create function public.gastar_voz(p_user uuid, p_chars int) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if p_user is null or p_chars is null or p_chars < 1 or p_chars > 1000 then
    raise exception 'pedido inválido' using errcode = '22023';
  end if;
  perform public.subir_contador('voz:dia:' || p_user::text, date_trunc('day', now()), p_chars, 20000);
  perform public.subir_contador('voz:global', date_trunc('hour', now()), p_chars, 300000);
end $$;

revoke execute on function public.pedir_voz(uuid) from public, anon, authenticated;
revoke execute on function public.gastar_voz(uuid, int) from public, anon, authenticated;
grant execute on function public.pedir_voz(uuid) to service_role;
grant execute on function public.gastar_voz(uuid, int) to service_role;
