-- Super Admin → Países e Utilizadores (PLANO §4.21 "Abrir países no Super Admin" e §7E
-- "Utilizadores e equipas"). Primeira versão segura.
--
-- Regras (docs/COMO-TRABALHAMOS.md, Segurança):
-- - Só o Super Admin com 2FA nesta sessão (is_super_admin(), que exige aal2). Tudo no servidor,
--   em funções security definer com search_path vazio; sem SQL montado com texto do utilizador.
-- - Limite de pedidos por admin (subir_limite): uma sessão roubada não despeja a base toda.
-- - Cada pesquisa, cada ficha aberta e cada mudança de notas fica em admin_auditoria (não se
--   muda nem se apaga). A mudança de estado de um país continua a ficar em country_changes
--   (já existia); passa também a ter limite de pedidos.
-- - Minimização (RGPD): a pesquisa devolve o mínimo; o e-mail completo só aparece quando o
--   admin escreveu o e-mail exato; nunca a morada (só o país), a data de nascimento, o nome
--   civil nem dados de pagamento além do estado da subscrição. Na ficha o e-mail também vem
--   mascarado; vê-se inteiro só a pedido, e isso fica registado à parte. O registo de auditoria
--   NÃO guarda o que se pesquisou (nem resumo: um sha256 de um e-mail adivinha-se); guarda o
--   tipo de pesquisa e os ids das contas que apareceram.
-- - Retenção: as linhas de admin_auditoria com mais de 2 anos podem ser apagadas (só essas);
--   antes disso não se mudam nem se apagam. Ao apagar uma conta, o id dela fica nas linhas de
--   auditoria até esse prazo (sem perfil, já não aponta para ninguém); pais_notas.atualizado_por
--   é o id de um admin.
-- - Os países nunca abrem sozinhos: só mudar_estado_pais, à mão.
-- Apagar/exportar dados: só existem para o próprio (preparar_apagar_conta, exportar_meus_dados).
-- Não há aqui "apagar pelo admin": fica para um passo próprio.

-- ---------------------------------------------------------------------------------------------
-- Registo de auditoria do Super Admin (genérico; country_changes fica para os estados).
create table public.admin_auditoria (
  id bigint generated always as identity primary key,
  -- Sem chave estrangeira: apagar a conta do admin não apaga o que ele fez.
  feito_por uuid not null,
  acao text not null check (acao in ('pesquisar_utilizadores', 'ver_utilizador', 'notas_pais')),
  -- pesquisa: 'email' / 'nome'; notas: código do país; ficha: null ou 'email' (e-mail mostrado).
  alvo text check (length(alvo) <= 40),
  -- Contas que apareceram (pesquisa) ou que se abriram (ficha): para responder "quem viu os
  -- meus dados?". Ids soltos, sem chave estrangeira.
  utilizadores uuid[] not null default '{}' check (cardinality(utilizadores) <= 50),
  feito_em timestamptz not null default now()
);
create index admin_auditoria_feito_em on public.admin_auditoria (feito_em desc);
create index admin_auditoria_utilizadores on public.admin_auditoria using gin (utilizadores);
alter table public.admin_auditoria enable row level security;
revoke all on public.admin_auditoria from public, anon, authenticated;
grant select on public.admin_auditoria to authenticated;
create policy "auditoria: super admin lê" on public.admin_auditoria for select to authenticated
  using ((select public.is_super_admin()));
-- Não se muda; só se apaga depois de 2 anos (retenção).
create function public.admin_auditoria_protegida() returns trigger
language plpgsql set search_path = '' as $$
begin
  if tg_op = 'DELETE' and old.feito_em < now() - interval '2 years' then
    return old;
  end if;
  raise exception 'o registo de auditoria não se muda nem se apaga antes de 2 anos' using errcode = 'insufficient_privilege';
end $$;
create trigger admin_auditoria_imutavel before update or delete on public.admin_auditoria
  for each row execute function public.admin_auditoria_protegida();

-- Notas fiscais por país (IVA, faturação). Tabela à parte: countries é pública.
create table public.pais_notas (
  code char(2) primary key references public.countries (code) on delete cascade,
  notas text not null check (length(notas) <= 2000 and public.texto_limpo(notas)),
  atualizado_por uuid,
  atualizado_em timestamptz not null default now()
);
alter table public.pais_notas enable row level security;
revoke all on public.pais_notas from public, anon, authenticated;

-- Limite comum: lança LR429 (o mesmo código dos relatórios) quando passa.
create function public.admin_limite(p_tipo text, p_por_minuto int, p_por_hora int) returns void
language plpgsql security definer set search_path = '' as $$
declare quem text := (select auth.uid())::text;
begin
  if not public.subir_limite('admin-' || p_tipo || ':m:' || quem, interval '1 minute', p_por_minuto)
     or not public.subir_limite('admin-' || p_tipo || ':h:' || quem, interval '1 hour', p_por_hora) then
    raise exception 'limite de pedidos' using errcode = 'LR429';
  end if;
end $$;
revoke execute on function public.admin_limite(text, int, int) from public, anon, authenticated, service_role;

-- ---------------------------------------------------------------------------------------------
-- Países: tudo o que a página precisa numa chamada.
create function public.admin_paises()
returns table (
  code char(2), nome text, zona text, zona_nome text, ue boolean, estado text,
  lingua text, lingua_nome text, lingua_estado text, moeda char(3),
  a_espera bigint, por_avisar bigint, notas_fiscais text, aberto_em timestamptz
)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin (com 2FA)' using errcode = 'insufficient_privilege';
  end if;
  return query
  select c.code, c.nome, z.id, z.nome, c.ue, c.estado, c.lingua, l.nome, l.estado, c.moeda,
         coalesce(w.a_espera, 0), coalesce(w.por_avisar, 0), n.notas, c.aberto_em
    from public.countries c
    join public.zones z on z.id = c.zone_id
    left join public.linguas l on l.codigo = c.lingua
    left join public.pais_notas n on n.code = c.code
    left join (
      select x.country, count(*) as a_espera,
             count(*) filter (where x.avisar_em is not null and x.avisado_em is null) as por_avisar
        from public.country_waitlist x group by x.country
    ) w on w.country = c.code
   order by z.nome, c.nome;
end $$;
revoke execute on function public.admin_paises() from public, anon;
grant execute on function public.admin_paises() to authenticated;

-- Notas fiscais de um país (vazio apaga). Auditado.
create function public.admin_definir_notas_pais(p_code text, p_notas text) returns void
language plpgsql security definer set search_path = '' as $$
declare
  quem uuid := (select auth.uid());
  v_code char(2) := upper(btrim(coalesce(p_code, '')));
  v_notas text := btrim(coalesce(p_notas, ''));
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin (com 2FA)' using errcode = 'insufficient_privilege';
  end if;
  perform public.admin_limite('notas', 10, 100);
  if not exists (select 1 from public.countries c where c.code = v_code) then
    raise exception 'país desconhecido' using errcode = 'no_data_found';
  end if;
  if length(v_notas) > 2000 or not public.texto_limpo(v_notas) then
    raise exception 'notas inválidas' using errcode = 'check_violation';
  end if;
  if v_notas = '' then
    delete from public.pais_notas n where n.code = v_code;
  else
    insert into public.pais_notas (code, notas, atualizado_por, atualizado_em)
      values (v_code, v_notas, quem, now())
      on conflict (code) do update set notas = excluded.notas, atualizado_por = excluded.atualizado_por,
                                       atualizado_em = excluded.atualizado_em;
  end if;
  insert into public.admin_auditoria (feito_por, acao, alvo) values (quem, 'notas_pais', v_code);
end $$;
revoke execute on function public.admin_definir_notas_pais(text, text) from public, anon;
grant execute on function public.admin_definir_notas_pais(text, text) to authenticated;

-- Últimas mudanças de estado (quem, quando, o quê), para a página.
create function public.admin_paises_historico(p_limite int default 20)
returns table (alvo text, estado text, paises char(2)[], feito_em timestamptz, feito_por_nome text)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin (com 2FA)' using errcode = 'insufficient_privilege';
  end if;
  return query
  select h.alvo, h.estado, h.paises, h.feito_em, p.nome_publico
    from public.country_changes h
    left join public.profiles p on p.id = h.feito_por
   order by h.feito_em desc, h.id desc
   limit least(greatest(coalesce(p_limite, 20), 1), 100);
end $$;
revoke execute on function public.admin_paises_historico(int) from public, anon;
grant execute on function public.admin_paises_historico(int) to authenticated;

-- mudar_estado_pais: igual à de 20261220000700, com limite de pedidos (10/min, 60/h).
create or replace function public.mudar_estado_pais(alvo text, novo text) returns char(2)[]
language plpgsql security definer set search_path = '' as $$
declare
  quem uuid := (select auth.uid());
  alvo_ text;
  lista char(2)[];
  ue_total int;
  ue_na_lista int;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin (com 2FA)' using errcode = 'insufficient_privilege';
  end if;
  perform public.admin_limite('paises', 10, 60);
  if novo is null or novo not in ('fechado', 'espera', 'aberto') then
    raise exception 'estado inválido' using errcode = 'check_violation';
  end if;
  if exists (select 1 from public.zones z where z.id = alvo) then
    alvo_ := alvo;
    select array_agg(c.code order by c.code) into lista from public.countries c where c.zone_id = alvo;
  elsif exists (select 1 from public.countries c where c.code = upper(alvo)) then
    alvo_ := upper(alvo);
    lista := array[upper(alvo)::char(2)];
  else
    raise exception 'país ou zona desconhecido' using errcode = 'no_data_found';
  end if;
  if lista is null then
    return '{}';
  end if;
  -- A UE só muda inteira: uma lista com alguns países da UE mas não todos é recusada.
  select count(*) filter (where c.ue), (select count(*) from public.countries x where x.ue)
    into ue_na_lista, ue_total
    from public.countries c where c.code = any (lista);
  if ue_na_lista > 0 and ue_na_lista < ue_total then
    raise exception 'a União Europeia abre e fecha inteira' using errcode = 'check_violation';
  end if;

  update public.countries c
     set estado = novo,
         aberto_por = case when novo = 'aberto' then quem else c.aberto_por end,
         aberto_em = case when novo = 'aberto' then now() else c.aberto_em end
   where c.code = any (lista);
  insert into public.country_changes (feito_por, alvo, estado, paises) values (quem, alvo_, novo, lista);
  if novo = 'aberto' then
    update public.country_waitlist w set avisar_em = now()
     where w.country = any (lista) and w.avisar_em is null and w.avisado_em is null;
  else
    -- Fechou antes do envio: ninguém recebe "já abrimos".
    update public.country_waitlist w set avisar_em = null
     where w.country = any (lista) and w.avisado_em is null;
  end if;
  return lista;
end $$;
revoke execute on function public.mudar_estado_pais(text, text) from public, anon;
grant execute on function public.mudar_estado_pais(text, text) to authenticated;

-- ---------------------------------------------------------------------------------------------
-- Utilizadores: e-mail mascarado (d***@e***.pt): 1.ª letra, 1.ª letra do domínio e o fim.
create function public.mascarar_email(p text) returns text
language sql immutable set search_path = '' as $$
  select case
    when p is null or position('@' in p) = 0 then null
    else left(split_part(p, '@', 1), 1) || '***@' || left(split_part(p, '@', 2), 1) || '***'
         || coalesce(substring(split_part(p, '@', 2) from '\.[^.]+$'), '')
  end
$$;
revoke execute on function public.mascarar_email(text) from public, anon, authenticated;

-- Pesquisa por e-mail ou nome público: exata ou pelo início (prefixo), 3 a 254 caracteres,
-- no máximo 20 resultados. Com '@' procura só no e-mail; sem '@', no nome público e no início
-- do e-mail. Sem LIKE (starts_with): '%' e '_' não são curingas.
create function public.admin_pesquisar_utilizadores(p_termo text)
returns table (id uuid, nome_publico text, email text, plano text, criado_em timestamptz)
language plpgsql volatile security definer set search_path = '' as $$
declare
  quem uuid := (select auth.uid());
  t text := lower(btrim(coalesce(p_termo, '')));
  por_email boolean;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin (com 2FA)' using errcode = 'insufficient_privilege';
  end if;
  perform public.admin_limite('pesquisa', 20, 200);
  if length(t) not between 3 and 254 or not public.texto_limpo(t) then
    raise exception 'pesquisa inválida' using errcode = '22023';
  end if;
  por_email := position('@' in t) > 0;

  -- O registo de auditoria escreve-se no mesmo comando (um CTE que escreve corre sempre).
  return query
  with r as (
    select p.id, p.nome_publico,
           -- E-mail completo só quando é exatamente o que se escreveu.
           case when lower(u.email) = t then u.email else public.mascarar_email(u.email) end as email,
           p.plano, p.created_at,
           case when lower(u.email) = t or lower(p.nome_publico) = t then 0 else 1 end as ordem
      from public.profiles p
      join auth.users u on u.id = p.id
     where starts_with(lower(u.email), t)
        or (not por_email and starts_with(lower(p.nome_publico), t))
     order by 6, p.nome_publico
     limit 20
  ), registo as (
    insert into public.admin_auditoria (feito_por, acao, alvo, utilizadores)
    select quem, 'pesquisar_utilizadores', case when por_email then 'email' else 'nome' end,
           coalesce(array_agg(r.id), '{}')
      from r
  )
  select r.id, r.nome_publico, r.email, r.plano, r.created_at from r order by r.ordem, r.nome_publico;
end $$;
revoke execute on function public.admin_pesquisar_utilizadores(text) from public, anon;
grant execute on function public.admin_pesquisar_utilizadores(text) to authenticated;

-- Ficha de uma conta (para suporte): plano e estado da subscrição, equipas e lugares, licença,
-- beta, datas. Sem morada (só o país), sem data de nascimento, sem nome civil, sem ids do Stripe.
-- E-mail mascarado; inteiro só com p_mostrar_email (fica registado com alvo 'email').
create function public.admin_ver_utilizador(p_id uuid, p_mostrar_email boolean default false) returns jsonb
language plpgsql volatile security definer set search_path = '' as $$
declare
  quem uuid := (select auth.uid());
  r jsonb;
begin
  if not public.is_super_admin() then
    raise exception 'só o Super Admin (com 2FA)' using errcode = 'insufficient_privilege';
  end if;
  perform public.admin_limite('ficha', 30, 300);
  select jsonb_build_object(
      'id', p.id,
      'nome_publico', p.nome_publico,
      'email', case when p_mostrar_email then u.email else public.mascarar_email(u.email) end,
      'email_completo', coalesce(p_mostrar_email, false),
      'lingua', p.lingua,
      'pais', a.pais,
      'plano', p.plano,
      'plano_pago', public.tem_plano_pago(p.id),
      'criado_em', p.created_at,
      'ultimo_acesso', u.last_sign_in_at,
      'dois_fatores', exists (select 1 from auth.mfa_factors f where f.user_id = p.id and f.status = 'verified'),
      'subscricao', (select jsonb_build_object('estado', s.estado, 'plano', s.plano, 'periodo', s.periodo,
                                              'renova_em', s.renova_em, 'cancelar_no_fim', s.cancelar_no_fim,
                                              'lugares', s.lugares)
                       from public.subscriptions s where s.user_id = p.id),
      'licenca', (select jsonb_build_object('nivel', l.nivel, 'pontos', l.pontos)
                    from public.licenses l where l.user_id = p.id),
      'beta', (select jsonb_build_object('estado', b.estado, 'acesso_ate', b.acesso_ate)
                 from public.beta_inscricoes b where b.user_id = p.id),
      'equipas', coalesce((
        select jsonb_agg(jsonb_build_object(
                 'nome', t.nome, 'papel', m.papel, 'lugares', t.lugares,
                 'membros', (select count(*) from public.team_members x where x.team_id = t.id and x.left_at is null),
                 'desde', m.joined_at) order by m.joined_at)
          from public.team_members m join public.teams t on t.id = m.team_id
         where m.user_id = p.id and m.left_at is null), '[]'::jsonb)
    )
    into r
    from public.profiles p
    join auth.users u on u.id = p.id
    left join public.addresses a on a.user_id = p.id
   where p.id = p_id;

  -- Também se regista quando a conta não existe (alguém a tentar ids ao acaso).
  insert into public.admin_auditoria (feito_por, acao, alvo, utilizadores)
    values (quem, 'ver_utilizador', case when p_mostrar_email then 'email' end,
            case when p_id is null then '{}' else array[p_id] end);
  return r;
end $$;
revoke execute on function public.admin_ver_utilizador(uuid, boolean) from public, anon;
grant execute on function public.admin_ver_utilizador(uuid, boolean) to authenticated;
