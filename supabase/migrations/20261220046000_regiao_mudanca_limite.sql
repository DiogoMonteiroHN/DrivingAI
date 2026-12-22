-- Corrigir a morada no perfil com limite às mudanças de região (4.8, campeonatos regionais).
--
-- A morada já se corrige em Conta → Perfil pela função corrigir-morada (#358): as mesmas
-- validações do registo (Photon; ViaCEP no Brasil), gravadas com a sessão do piloto. O PAÍS
-- continua fechado (decisão do Diogo, 20261220025100). Esta migração impede que alguém troque
-- de região só para ganhar campeonatos regionais.
--
-- Regras (as mais conservadoras que encaixam no que os campeonatos já fazem, 20261220028000):
-- 1. A região "que conta" é o código da lista oficial (public.regiao_de). Mudar só a forma de
--    escrever ("Braga" → "Distrito de Braga") ou um texto que não bate com a lista por outro
--    que também não bate não é uma mudança de região.
-- 2. Com a sessão do piloto (papéis authenticated/anon), a região só muda UMA VEZ A CADA 30
--    DIAS. A primeira mudança depois do registo é livre (corrigir um engano no registo); a
--    partir daí, 30 dias. Mudanças pelo servidor/suporte (service_role ou postgres, depois de
--    um pedido por e-mail com prova) não contam nem ficam limitadas.
-- 3. Quem já está num campeonato regional continua com a região com que entrou (já era assim:
--    campeonato_participantes.regiao). Se mudar de região, deixa de pontuar nas rondas abertas
--    desse campeonato e não volta a entrar com outra região (sem mudança aqui).
-- 4. NOVO: quem mudou a região depois de começar a 1.ª ronda de um campeonato regional não
--    entra nele ('regiao_recente'). Assim ninguém muda de região a meio para entrar num
--    campeonato já a decorrer.
--
-- Funções que esta migração muda (guardar antes; a reposição é o ficheiro indicado):
--   entrar_campeonato(bigint) → 20261220028000 (mesma assinatura e permissões; novo motivo
--                                'regiao_recente')
-- Novo: coluna addresses.regiao_mudada_em, função limitar_mudanca_regiao() e o trigger
-- addresses_limitar_regiao. Reposição: drop trigger addresses_limitar_regiao on
-- public.addresses; drop function public.limitar_mudanca_regiao(); alter table
-- public.addresses drop column regiao_mudada_em; e entrar_campeonato de 20261220028000.

-- Quando o piloto mudou a região (código da lista) pela última vez. null = nunca mudou desde o
-- registo. Os pilotos leem-na (select da tabela) mas não a escrevem (sem grant de coluna).
alter table public.addresses add column regiao_mudada_em timestamptz;

create function public.limitar_mudanca_regiao() returns trigger
language plpgsql security definer set search_path = '' as $$
declare
  antes text := public.regiao_de(old.pais, old.regiao);
  depois text := public.regiao_de(new.pais, new.regiao);
  -- O papel do pedido (PostgREST faz "set local role"); um security definer não o muda.
  piloto boolean := coalesce(current_setting('role', true), '') in ('authenticated', 'anon');
begin
  if piloto then
    -- Só este trigger a muda quando é o piloto.
    new.regiao_mudada_em := old.regiao_mudada_em;
  end if;
  if antes is not distinct from depois or not piloto then
    return new;
  end if;
  if old.regiao_mudada_em is not null and old.regiao_mudada_em > now() - interval '30 days' then
    raise exception 'regiao_recente: a região só muda uma vez a cada 30 dias'
      using errcode = 'check_violation';
  end if;
  new.regiao_mudada_em := now();
  return new;
end $$;
revoke execute on function public.limitar_mudanca_regiao() from public, anon, authenticated;

create trigger addresses_limitar_regiao
  before update on public.addresses
  for each row execute function public.limitar_mudanca_regiao();

-- Substitui a de 20261220028000 (mesma assinatura). Novo motivo: 'regiao_recente' (a região
-- da morada mudou depois de começar a 1.ª ronda deste campeonato regional).
create or replace function public.entrar_campeonato(p_id bigint) returns text
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
  c public.campeonatos;
  meu_pais char(2);
  minha_reg text;
  mudada timestamptz;
  antes public.campeonato_participantes;
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  select * into c from public.campeonatos where id = p_id;
  if not found or not exists (
    select 1 from public.campeonato_rondas r where r.campeonato_id = p_id and r.fim > now()
  ) then
    return 'fechado';
  end if;
  if not exists (select 1 from public.profiles p where p.id = u) then
    return 'perfil';
  end if;
  select a.pais, public.regiao_de(a.pais, a.regiao), a.regiao_mudada_em into meu_pais, minha_reg, mudada
  from public.addresses a where a.user_id = u;
  select * into antes from public.campeonato_participantes x where x.campeonato_id = p_id and x.user_id = u;
  if found then
    if meu_pais is distinct from antes.pais then
      return 'pais';
    end if;
    if c.regiao is not null and minha_reg is distinct from antes.regiao then
      return 'regiao';
    end if;
    update public.campeonato_participantes x set saiu_em = null where x.campeonato_id = p_id and x.user_id = u;
    return 'ok';
  end if;
  if meu_pais is null or not (meu_pais = any (c.paises)) then
    return 'pais';
  end if;
  if c.regiao is not null and minha_reg is distinct from c.regiao then
    return 'regiao';
  end if;
  if c.regiao is not null and mudada is not null
     and mudada > (select min(r.inicio) from public.campeonato_rondas r where r.campeonato_id = p_id) then
    return 'regiao_recente';
  end if;
  if c.nivel is not null and not exists (select 1 from public.licenses l where l.user_id = u and l.nivel = c.nivel) then
    return 'nivel';
  end if;
  insert into public.campeonato_participantes (campeonato_id, user_id, pais, regiao)
  values (p_id, u, meu_pais, case when c.regiao is not null then minha_reg end);
  return 'ok';
end $$;
