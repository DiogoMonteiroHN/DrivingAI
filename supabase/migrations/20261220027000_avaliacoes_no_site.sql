-- Avaliações no site (passo 4.10, PLANO §4.26). Não muda nenhuma função existente.
--
-- Regras (pedido da coordenadora, 21/12):
-- - Só aparecem avaliações com o consentimento à parte (avaliacoes.mostrar_no_site, com a
--   data em consentimento_em), nunca inventadas nem editadas: o site mostra exatamente as
--   estrelas, a frase e os números guardados, com o nome público atual do piloto.
-- - Antes de aparecer, o Super Admin revê (com 2FA). A revisão fica presa à versão que viu:
--   guarda-se a data do consentimento dessa versão, e o guardar_avaliacao renova essa data
--   sempre que o piloto muda o que autorizou (estrelas, frase ou números) ou volta a dar
--   autorização. Por isso qualquer mudança volta a "por rever" sozinha, e tirar a
--   autorização tira a avaliação do site na hora. O nome público também fica preso à
--   revisão: se o piloto o mudar, volta a "por rever" (o nome novo não aparece sem revisão).
-- - Os comentários da migração 20261220009200 que dizem "em preparação" e "a política ainda
--   não fala de avaliações" ficam desatualizados com esta migração.
-- - Critério da revisão (escrito no Super Admin e no site): recusa-se só por dados
--   pessoais, conteúdo ilegal ou ofensivo, ou números pouco plausíveis; nunca por ter poucas
--   estrelas. Recusar não apaga nada e não muda a média.
-- - A média publicada é de TODAS as avaliações (as negativas e as não publicadas também),
--   calculada aqui.
-- - Não se guarda quem reviu (só há um Super Admin; guardar o id obrigava a decidir o que
--   lhe acontece ao apagar a conta). Fica a data.

create table public.avaliacoes_revistas (
  user_id uuid primary key references public.avaliacoes (user_id) on delete cascade,
  -- A versão revista: igual a avaliacoes.consentimento_em quando foi revista.
  consentimento_em timestamptz not null,
  -- O nome público que o Super Admin viu.
  nome_publico text not null,
  publicar boolean not null,
  revista_em timestamptz not null default now()
);
alter table public.avaliacoes_revistas enable row level security;
-- Sem políticas nem grants: só pelas funções.

-- Estado no site de uma avaliação: 'nao' (sem autorização), 'por_rever', 'publicada' ou 'recusada'.
create function public.avaliacao_estado_site(a public.avaliacoes, r public.avaliacoes_revistas, nome text) returns text
language sql immutable set search_path = '' as $$
  select case
    when not a.mostrar_no_site or a.consentimento_em is null then 'nao'
    when r.user_id is null or r.consentimento_em is distinct from a.consentimento_em
         or r.nome_publico is distinct from nome then 'por_rever'
    when r.publicar then 'publicada'
    else 'recusada'
  end
$$;
revoke execute on function public.avaliacao_estado_site(public.avaliacoes, public.avaliacoes_revistas, text) from public, anon, authenticated;

-- Super Admin: as avaliações com autorização para o site, com o estado. As por rever primeiro.
create function public.avaliacoes_site_admin()
returns table (user_id uuid, nome_publico text, estrelas smallint, frase text, melhoria jsonb,
               consentimento_em timestamptz, estado text, revista_em timestamptz)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  select a.user_id, p.nome_publico, a.estrelas, a.frase, a.melhoria, a.consentimento_em,
         public.avaliacao_estado_site(a, r, p.nome_publico), r.revista_em
  from public.avaliacoes a
  join public.profiles p on p.id = a.user_id
  left join public.avaliacoes_revistas r on r.user_id = a.user_id
  where a.mostrar_no_site and a.consentimento_em is not null
  order by (public.avaliacao_estado_site(a, r, p.nome_publico) = 'por_rever') desc, a.consentimento_em desc
  limit 500;
end $$;
revoke execute on function public.avaliacoes_site_admin() from public, anon;
grant execute on function public.avaliacoes_site_admin() to authenticated;

-- Super Admin: publicar ou recusar a versão que viu (p_consentimento = a data e p_nome = o
-- nome público que a lista mostrou). Se o piloto mudou entretanto a avaliação ou o nome, ou
-- tirou a autorização, não faz nada e devolve false.
create function public.rever_avaliacao(p_user uuid, p_consentimento timestamptz, p_nome text, p_publicar boolean) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  if p_user is null or p_consentimento is null or p_nome is null or p_publicar is null then
    raise exception 'revisao_invalida' using errcode = 'check_violation';
  end if;
  -- Trava as linhas: o piloto não muda a avaliação nem o nome a meio da revisão.
  perform 1 from public.avaliacoes a join public.profiles p on p.id = a.user_id
  where a.user_id = p_user and a.mostrar_no_site and a.consentimento_em = p_consentimento
    and p.nome_publico = p_nome
  for update;
  if not found then
    return false;
  end if;
  insert into public.avaliacoes_revistas as r (user_id, consentimento_em, nome_publico, publicar)
  values (p_user, p_consentimento, p_nome, p_publicar)
  on conflict (user_id) do update set
    consentimento_em = excluded.consentimento_em, nome_publico = excluded.nome_publico,
    publicar = excluded.publicar, revista_em = now();
  return true;
end $$;
revoke execute on function public.rever_avaliacao(uuid, timestamptz, text, boolean) from public, anon;
grant execute on function public.rever_avaliacao(uuid, timestamptz, text, boolean) to authenticated;

-- Público (mesmo sem conta): só as publicadas. Só o nome público, as estrelas, a frase, os
-- números da melhoria (pista, condição e os dois tempos) e o mês do consentimento.
create function public.avaliacoes_publicas()
returns table (nome_publico text, estrelas smallint, frase text, melhoria jsonb, mes date)
language sql stable security definer set search_path = '' as $$
  select p.nome_publico, a.estrelas, a.frase,
         case when a.melhoria is not null then jsonb_build_object(
           'pista', a.melhoria -> 'pista', 'condicao', a.melhoria -> 'condicao',
           'antes_ms', a.melhoria -> 'antes_ms', 'agora_ms', a.melhoria -> 'agora_ms')
         end,
         date_trunc('month', a.consentimento_em at time zone 'UTC')::date
  from public.avaliacoes a
  join public.avaliacoes_revistas r on r.user_id = a.user_id
  join public.profiles p on p.id = a.user_id
  where public.avaliacao_estado_site(a, r, p.nome_publico) = 'publicada'
  order by a.consentimento_em desc
  limit 60
$$;
revoke execute on function public.avaliacoes_publicas() from public;
grant execute on function public.avaliacoes_publicas() to anon, authenticated;

-- Público: a média de TODAS as avaliações (as negativas e as não publicadas também).
create function public.avaliacoes_resumo()
returns table (total bigint, media numeric, publicadas bigint)
language sql stable security definer set search_path = '' as $$
  select count(*), round(avg(a.estrelas), 1),
         count(*) filter (where public.avaliacao_estado_site(a, r, p.nome_publico) = 'publicada')
  from public.avaliacoes a
  join public.profiles p on p.id = a.user_id
  left join public.avaliacoes_revistas r on r.user_id = a.user_id
$$;
revoke execute on function public.avaliacoes_resumo() from public;
grant execute on function public.avaliacoes_resumo() to anon, authenticated;

-- O piloto: o estado da sua avaliação no site.
create function public.minha_avaliacao_site() returns text
language sql stable security definer set search_path = '' as $$
  select public.avaliacao_estado_site(a, r, p.nome_publico)
  from public.avaliacoes a
  join public.profiles p on p.id = a.user_id
  left join public.avaliacoes_revistas r on r.user_id = a.user_id
  where a.user_id = (select auth.uid())
$$;
revoke execute on function public.minha_avaliacao_site() from public, anon;
grant execute on function public.minha_avaliacao_site() to authenticated;
