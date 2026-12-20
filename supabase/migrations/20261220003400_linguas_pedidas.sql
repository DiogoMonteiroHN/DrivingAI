-- Pedir uma língua nova (PLANO §4.32, passo 6.7). O piloto pede no painel (língua e país,
-- comentário opcional; um voto por língua e país, pela chave única de language_requests);
-- o Super Admin vê a lista ordenada por pedidos, com quantos são de planos pagos.

-- No máximo 20 pedidos por piloto (não deixa encher a tabela).
create function public.limite_pedidos_lingua() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  -- Um pedido de cada vez por piloto (dois ao mesmo tempo não passam os dois do limite).
  perform pg_advisory_xact_lock(hashtext('linguas:' || new.user_id::text));
  if (select count(*) from public.language_requests where user_id = new.user_id) >= 20 then
    raise exception 'pedidos a mais' using errcode = 'check_violation';
  end if;
  return new;
end $$;
revoke execute on function public.limite_pedidos_lingua() from public, anon, authenticated;
create trigger language_requests_limite before insert on public.language_requests
  for each row execute function public.limite_pedidos_lingua();

-- As que já existem não se pedem (também pela API direta).
alter table public.language_requests add constraint language_requests_nova
  check ((lingua || '-' || pais) not in ('pt-PT', 'pt-BR', 'es-ES', 'en-GB')) not valid;

-- Super Admin (2FA): pedidos por língua e país, os mais pedidos primeiro. Mostra os últimos
-- comentários (texto dos pilotos, sem quem os escreveu).
create function public.linguas_pedidas()
returns table (lingua text, pais char(2), pedidos int, pagos int, ultimo timestamptz, comentarios text[])
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin com 2FA' using errcode = '42501';
  end if;
  return query
  select r.lingua, r.pais, count(*)::int,
    count(*) filter (where public.tem_plano_pago(r.user_id))::int,
    max(r.created_at),
    (array_agg(r.comentario order by r.created_at desc) filter (where r.comentario is not null))[1:5]
  from public.language_requests r
  group by r.lingua, r.pais
  order by count(*) desc, max(r.created_at) desc
  limit 200;
end $$;
revoke execute on function public.linguas_pedidas() from public, anon;
grant execute on function public.linguas_pedidas() to authenticated;
