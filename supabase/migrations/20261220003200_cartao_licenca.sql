-- Cartão da licença para partilhar (passo 2.4/4.3): a página pública /<língua>/piloto/<nome>/
-- licenca lê a licença pelo nome público, só se o piloto a tornou pública
-- (public_profile_settings.mostrar_licenca, desligado por defeito). Não revela nada de quem
-- não a tornou pública (nem se o nome existe). Sem a data da última atualização: diria quando
-- o piloto andou pela última vez (a mesma decisão de 20261220000500_licenca.sql).
create function public.cartao_licenca(p_nome text)
returns table (
  nome_publico text,
  nivel text,
  pontos int,
  seguranca smallint,
  ritmo smallint,
  consistencia smallint,
  corridas_limpas int
)
language sql stable security definer set search_path = '' as $$
  select p.nome_publico, l.nivel, l.pontos, l.seguranca, l.ritmo, l.consistencia,
    l.corridas_limpas
  from public.profiles p
  join public.licenses l on l.user_id = p.id
  join public.public_profile_settings s on s.user_id = p.id
  where p_nome is not null and length(p_nome) between 1 and 40
    and lower(p.nome_publico) = lower(p_nome)
    and s.mostrar_licenca
$$;
revoke execute on function public.cartao_licenca(text) from public;
grant execute on function public.cartao_licenca(text) to anon, authenticated;
