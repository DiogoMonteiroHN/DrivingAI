-- Limites do envio do link de entrar e de criar conta (o site chama isto antes de pedir o
-- e-mail ao Auth). Contam por IP e por e-mail, partilhados por todas as instâncias do site.
-- Nunca em claro: o site manda o HMAC-SHA-256 do IP e do e-mail com IP_HASH_SECRET e sal
-- diário, por isso quem chama esta função diretamente (chave anon) não sabe calcular as
-- chaves de outra pessoa: só consegue gastar contadores que ninguém usa.
--
-- Valores (por IP: uma casa ou escritório partilha o IP; por e-mail: uma pessoa real raramente
-- pede mais de 2–3 links seguidos; o Auth já obriga a 60 s entre links ao mesmo e-mail):
--   IP:                 10 por hora e 30 por dia
--   e-mail + IP (par):   5 por hora e 10 por dia
--   e-mail (qualquer IP): 10 por hora, sem limite diário
-- O limite do e-mail sozinho é só contra inundações da caixa de alguém. Sem limite diário de
-- propósito: o contador sobe antes de o Auth conferir o CAPTCHA, por isso quem quiser bloquear
-- o e-mail de outra pessoa consegue-o no máximo até ao fim da hora (e o par só o gasta ele).
-- O IP conta primeiro: um IP no limite não gasta os limites do e-mail. A resposta é a mesma
-- exista a conta ou não (aqui não se sabe se existe).
create function public.limite_link(p_ip_hash text, p_par_hash text, p_email_hash text) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  if p_ip_hash is null or p_ip_hash !~ '^[0-9a-f]{64}$'
     or p_par_hash is null or p_par_hash !~ '^[0-9a-f]{64}$'
     or p_email_hash is null or p_email_hash !~ '^[0-9a-f]{64}$' then
    raise exception 'pedido inválido' using errcode = '22023';
  end if;
  -- Um "if" por contador: em SQL a ordem de avaliação de "or"/"and" não é garantida.
  if not public.subir_limite('link-ip-h:' || p_ip_hash, interval '1 hour', 10) then
    return false;
  end if;
  if not public.subir_limite('link-ip-d:' || p_ip_hash, interval '1 day', 30) then
    return false;
  end if;
  if not public.subir_limite('link-par-h:' || p_par_hash, interval '1 hour', 5) then
    return false;
  end if;
  if not public.subir_limite('link-par-d:' || p_par_hash, interval '1 day', 10) then
    return false;
  end if;
  return public.subir_limite('link-email-h:' || p_email_hash, interval '1 hour', 10);
end $$;
revoke all on function public.limite_link(text, text, text) from public, authenticated;
-- O site chama sem sessão (chave anon), como o envio do link. ⚠️ Quem tenha a chave anon pode
-- chamar isto com hashes inventados e encher a tabela (até à limpeza diária); passar a chamar
-- com uma credencial de servidor quando houver uma no site.
grant execute on function public.limite_link(text, text, text) to anon, service_role;

-- A limpeza de subir_limite apaga por janela: com índice, não varre a tabela toda.
create index if not exists limites_pedidos_janela on public.limites_pedidos (janela);
