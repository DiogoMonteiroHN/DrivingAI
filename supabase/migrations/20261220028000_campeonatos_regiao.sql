-- Campeonatos por região/distrito (passo 4.8, PLANO §4.22). Junta-se aos campeonatos por
-- país e entre países (20261220009100).
--
-- Decisões (as mais conservadoras; registadas em docs/ESTADO.md):
-- - A região da morada é texto livre (addresses.regiao, opcional). Só conta se bater com a
--   lista oficial abaixo (distritos e regiões autónomas de Portugal, províncias de Espanha e
--   estados do Brasil), sem maiúsculas, acentos nem "distrito de"; outros países ficam em
--   preparação. Uma região que não bate não entra em nenhum campeonato regional.
-- - O Super Admin cria o campeonato regional como os outros, com um país e uma região da
--   lista. Só entra quem tem a morada nesse país e nessa região (verificado aqui, nunca pelo
--   browser), e a região fica guardada ao entrar, como o país: quem mudar a morada para outra
--   região não pontua nas rondas abertas e não volta a entrar com outra região.
-- - Entrar é o consentimento explícito para aparecer nessa classificação com o nome público,
--   o país e (pelo campeonato) a região. Nunca a morada, a localidade, o código postal, a
--   idade, o e-mail ou o id da conta. Os campeonatos nacionais não mostram a região de
--   ninguém (sem consentimento à parte, não há classificação por região dentro deles).
-- - Região sem pilotos suficientes não aparece: enquanto um campeonato regional tiver menos
--   de 5 participantes (com a morada ainda na região), cada um só vê a sua própria linha (e o
--   total); os nomes dos outros não aparecem. A morada é só declarada: quem mantiver uma
--   região falsa, ou tiver várias contas, conta para os 5 (como no país). O Super Admin vê quantos pilotos há por região (só contagens, e "menos de 5"
--   quando são poucos) para decidir onde criar.
-- - Sem prémios (como nos outros campeonatos).

-- ---------------------------------------------------------------------------------------
-- Lista oficial de regiões
-- ---------------------------------------------------------------------------------------

create table public.regioes (
  pais char(2) not null references public.countries (code),
  codigo text not null check (codigo ~ '^[A-Z0-9]{1,3}$'),
  nome text not null check (length(nome) between 1 and 80),
  -- Outras formas de escrever (siglas, nomes noutra língua). Comparadas já normalizadas.
  sinonimos text[] not null default '{}',
  primary key (pais, codigo)
);
alter table public.regioes enable row level security;
grant select on public.regioes to authenticated;
create policy "regioes: com sessão" on public.regioes for select to authenticated using (true);

-- Minúsculas, sem acentos (também os escritos como letra + acento à parte: NFC primeiro) e
-- só letras e algarismos separados por um espaço.
create function public.normalizar_regiao(t text) returns text
language sql immutable set search_path = '' as $$
  select nullif(btrim(regexp_replace(lower(translate(normalize(coalesce(t, ''), NFC),
    'ÁÀÂÃÄáàâãäÉÈÊËéèêëÍÌÎÏíìîïÓÒÔÕÖóòôõöÚÙÛÜúùûüÇçÑñ',
    'AAAAAaaaaaEEEEeeeeIIIIiiiiOOOOOoooooUUUUuuuuCcNn')), '[^a-z0-9]+', ' ', 'g')), '')
$$;
revoke execute on function public.normalizar_regiao(text) from public, anon, authenticated;

-- Código da região oficial que bate com o texto escrito na morada (ou null). Aceita "Distrito
-- de Braga", "provincia de León" ou "Estado de São Paulo".
create function public.regiao_de(p_pais text, p_texto text) returns text
language sql stable security definer set search_path = '' as $$
  with t as (
    select public.normalizar_regiao(p_texto) as n,
           regexp_replace(public.normalizar_regiao(p_texto),
             '^(distrito|provincia|estado|regiao) (de |do |da |dos |das |del )?', '') as s
  )
  select r.codigo from public.regioes r, t
  where r.pais = upper(p_pais) and t.n is not null
    and (public.normalizar_regiao(r.nome) in (t.n, t.s)
         or exists (select 1 from unnest(r.sinonimos) x where public.normalizar_regiao(x) in (t.n, t.s)))
  order by r.codigo
  limit 1
$$;
revoke execute on function public.regiao_de(text, text) from public, anon, authenticated;

insert into public.regioes (pais, codigo, nome, sinonimos) values
  -- Portugal: os 18 distritos e as 2 regiões autónomas (ISO 3166-2:PT).
  ('PT', '01', 'Aveiro', '{}'), ('PT', '02', 'Beja', '{}'), ('PT', '03', 'Braga', '{}'),
  ('PT', '04', 'Bragança', '{}'), ('PT', '05', 'Castelo Branco', '{}'), ('PT', '06', 'Coimbra', '{}'),
  ('PT', '07', 'Évora', '{}'), ('PT', '08', 'Faro', '{Algarve}'), ('PT', '09', 'Guarda', '{}'),
  ('PT', '10', 'Leiria', '{}'), ('PT', '11', 'Lisboa', '{}'), ('PT', '12', 'Portalegre', '{}'),
  ('PT', '13', 'Porto', '{}'), ('PT', '14', 'Santarém', '{}'), ('PT', '15', 'Setúbal', '{}'),
  ('PT', '16', 'Viana do Castelo', '{}'), ('PT', '17', 'Vila Real', '{}'), ('PT', '18', 'Viseu', '{}'),
  ('PT', '20', 'Açores', '{"Região Autónoma dos Açores","RA Açores","Azores"}'),
  ('PT', '30', 'Madeira', '{"Região Autónoma da Madeira","RA Madeira"}'),
  -- Espanha: as 50 províncias e as cidades autónomas de Ceuta e Melilla (ISO 3166-2:ES).
  ('ES', 'C', 'A Coruña', '{"La Coruña",Coruña}'), ('ES', 'VI', 'Álava', '{Araba,"Araba/Álava"}'),
  ('ES', 'AB', 'Albacete', '{}'), ('ES', 'A', 'Alicante', '{Alacant,"Alicante/Alacant"}'),
  ('ES', 'AL', 'Almería', '{}'), ('ES', 'O', 'Asturias', '{"Principado de Asturias"}'),
  ('ES', 'AV', 'Ávila', '{}'), ('ES', 'BA', 'Badajoz', '{}'),
  ('ES', 'PM', 'Illes Balears', '{Baleares,"Islas Baleares"}'), ('ES', 'B', 'Barcelona', '{}'),
  ('ES', 'BI', 'Bizkaia', '{Vizcaya}'), ('ES', 'BU', 'Burgos', '{}'), ('ES', 'CC', 'Cáceres', '{}'),
  ('ES', 'CA', 'Cádiz', '{}'), ('ES', 'S', 'Cantabria', '{}'),
  ('ES', 'CS', 'Castellón', '{Castelló,"Castellón/Castelló"}'), ('ES', 'CR', 'Ciudad Real', '{}'),
  ('ES', 'CO', 'Córdoba', '{}'), ('ES', 'CU', 'Cuenca', '{}'), ('ES', 'SS', 'Gipuzkoa', '{Guipúzcoa}'),
  ('ES', 'GI', 'Girona', '{Gerona}'), ('ES', 'GR', 'Granada', '{}'), ('ES', 'GU', 'Guadalajara', '{}'),
  ('ES', 'H', 'Huelva', '{}'), ('ES', 'HU', 'Huesca', '{}'), ('ES', 'J', 'Jaén', '{}'),
  ('ES', 'LO', 'La Rioja', '{Rioja}'), ('ES', 'GC', 'Las Palmas', '{}'), ('ES', 'LE', 'León', '{}'),
  ('ES', 'L', 'Lleida', '{Lérida}'), ('ES', 'LU', 'Lugo', '{}'), ('ES', 'M', 'Madrid', '{"Comunidad de Madrid"}'),
  ('ES', 'MA', 'Málaga', '{}'), ('ES', 'MU', 'Murcia', '{"Región de Murcia"}'),
  ('ES', 'NA', 'Navarra', '{Nafarroa,"Comunidad Foral de Navarra"}'), ('ES', 'OR', 'Ourense', '{Orense}'),
  ('ES', 'P', 'Palencia', '{}'), ('ES', 'PO', 'Pontevedra', '{}'), ('ES', 'SA', 'Salamanca', '{}'),
  ('ES', 'TF', 'Santa Cruz de Tenerife', '{}'), ('ES', 'SG', 'Segovia', '{}'), ('ES', 'SE', 'Sevilla', '{}'),
  ('ES', 'SO', 'Soria', '{}'), ('ES', 'T', 'Tarragona', '{}'), ('ES', 'TE', 'Teruel', '{}'),
  ('ES', 'TO', 'Toledo', '{}'), ('ES', 'V', 'Valencia', '{València}'), ('ES', 'VA', 'Valladolid', '{}'),
  ('ES', 'ZA', 'Zamora', '{}'), ('ES', 'Z', 'Zaragoza', '{}'), ('ES', 'CE', 'Ceuta', '{}'),
  ('ES', 'ML', 'Melilla', '{}'),
  -- Brasil: os 26 estados e o Distrito Federal (a sigla, UF, também vale).
  ('BR', 'AC', 'Acre', '{AC}'), ('BR', 'AL', 'Alagoas', '{AL}'), ('BR', 'AP', 'Amapá', '{AP}'),
  ('BR', 'AM', 'Amazonas', '{AM}'), ('BR', 'BA', 'Bahia', '{BA}'), ('BR', 'CE', 'Ceará', '{CE}'),
  ('BR', 'DF', 'Distrito Federal', '{DF}'), ('BR', 'ES', 'Espírito Santo', '{ES}'), ('BR', 'GO', 'Goiás', '{GO}'),
  ('BR', 'MA', 'Maranhão', '{MA}'), ('BR', 'MT', 'Mato Grosso', '{MT}'), ('BR', 'MS', 'Mato Grosso do Sul', '{MS}'),
  ('BR', 'MG', 'Minas Gerais', '{MG}'), ('BR', 'PA', 'Pará', '{PA}'), ('BR', 'PB', 'Paraíba', '{PB}'),
  ('BR', 'PR', 'Paraná', '{PR}'), ('BR', 'PE', 'Pernambuco', '{PE}'), ('BR', 'PI', 'Piauí', '{PI}'),
  ('BR', 'RJ', 'Rio de Janeiro', '{RJ}'), ('BR', 'RN', 'Rio Grande do Norte', '{RN}'),
  ('BR', 'RS', 'Rio Grande do Sul', '{RS}'), ('BR', 'RO', 'Rondônia', '{RO}'), ('BR', 'RR', 'Roraima', '{RR}'),
  ('BR', 'SC', 'Santa Catarina', '{SC}'), ('BR', 'SP', 'São Paulo', '{SP}'), ('BR', 'SE', 'Sergipe', '{SE}'),
  ('BR', 'TO', 'Tocantins', '{TO}');

-- ---------------------------------------------------------------------------------------
-- Campeonatos regionais
-- ---------------------------------------------------------------------------------------

-- A região (código da lista) de um campeonato regional: um só país e uma região dele.
alter table public.campeonatos add column regiao text;
alter table public.campeonatos add column regiao_pais char(2)
  generated always as (case when regiao is not null then paises[1] end) stored;
alter table public.campeonatos add constraint campeonatos_regiao_um_pais
  check (regiao is null or cardinality(paises) = 1);
alter table public.campeonatos add constraint campeonatos_regiao_fk
  foreign key (regiao_pais, regiao) references public.regioes (pais, codigo);
grant select (regiao) on public.campeonatos to authenticated;

-- A região da morada quando entrou num campeonato regional (null nos outros).
alter table public.campeonato_participantes add column regiao text;

-- Menos do que isto num campeonato regional: os nomes dos outros não aparecem. Só contam os
-- participantes com a morada ainda no país e na região com que entraram (quem a mudou para
-- entrar e depois a repôs não conta para os 5).
create function public.campeonato_regional_visivel(p_id bigint) returns boolean
language sql stable security definer set search_path = '' as $$
  select c.regiao is null
      or (select count(*) from public.campeonato_participantes p
          join public.addresses a on a.user_id = p.user_id
          where p.campeonato_id = c.id and p.saiu_em is null
            and a.pais = p.pais and public.regiao_de(a.pais, a.regiao) = p.regiao) >= 5
  from public.campeonatos c where c.id = p_id
$$;
revoke execute on function public.campeonato_regional_visivel(bigint) from public, anon, authenticated;

-- A região da minha morada, se bater com a lista (para a página explicar porque não entra).
create function public.minha_regiao() returns table (pais text, codigo text, nome text)
language plpgsql stable security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  return query
  select a.pais::text, r.codigo, r.nome
  from public.addresses a
  join public.regioes r on r.pais = a.pais and r.codigo = public.regiao_de(a.pais, a.regiao)
  where a.user_id = u;
end $$;
revoke execute on function public.minha_regiao() from public, anon;
grant execute on function public.minha_regiao() to authenticated;

-- Substitui a de 20261220009100 (mesma assinatura). Novo motivo: 'regiao' (a região da
-- morada não é a do campeonato regional, ou não bate com a lista).
create or replace function public.entrar_campeonato(p_id bigint) returns text
language plpgsql security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
  c public.campeonatos;
  meu_pais char(2);
  minha_reg text;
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
  select a.pais, public.regiao_de(a.pais, a.regiao) into meu_pais, minha_reg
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
  if c.nivel is not null and not exists (select 1 from public.licenses l where l.user_id = u and l.nivel = c.nivel) then
    return 'nivel';
  end if;
  insert into public.campeonato_participantes (campeonato_id, user_id, pais, regiao)
  values (p_id, u, meu_pais, case when c.regiao is not null then minha_reg end);
  return 'ok';
end $$;

-- Substitui a de 20261220009100 (mesma assinatura): num campeonato regional, a morada
-- noutra região também deixa de fora ('morada').
create or replace function public.campeonato_elegiveis(p_id bigint)
returns table (user_id uuid, pais char(2), nome_publico text, entrou_em timestamptz, fora text)
language sql stable security definer set search_path = '' as $$
  select p.user_id, p.pais, pr.nome_publico, p.entrou_em,
         case
           when c.seguranca_minima is not null and l.seguranca is not null and l.seguranca < c.seguranca_minima then 'seguranca'
           when a.pais is distinct from p.pais then 'morada'
           when c.regiao is not null and public.regiao_de(a.pais, a.regiao) is distinct from p.regiao then 'morada'
         end
  from public.campeonato_participantes p
  join public.campeonatos c on c.id = p.campeonato_id
  join public.profiles pr on pr.id = p.user_id
  left join public.licenses l on l.user_id = p.user_id
  left join public.addresses a on a.user_id = p.user_id
  where p.campeonato_id = p_id and p.saiu_em is null
$$;

-- Substitui a de 20261220009100 (mesma assinatura): num campeonato regional com menos de 5
-- participantes, só a linha de quem pergunta (a posição e o total continuam certos).
create or replace function public.classificacao_campeonato(p_id bigint)
returns table (
  posicao int, nome_publico text, pais text, pontos int, rondas int, vitorias int,
  eu boolean, fora text, total int
)
language plpgsql stable security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
  todos boolean;
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  todos := coalesce(public.campeonato_regional_visivel(p_id), false);
  return query
  with e as (select * from public.campeonato_elegiveis(p_id)),
  r as (select * from public.campeonato_resultados(p_id)),
  soma as (
    select e.user_id, e.nome_publico, e.pais, e.fora, e.entrou_em,
           coalesce(sum(r.pontos), 0)::int as pts, count(r.numero)::int as n,
           count(*) filter (where r.posicao = 1)::int as vit
    from e left join r on r.user_id = e.user_id
    group by e.user_id, e.nome_publico, e.pais, e.fora, e.entrou_em
  ),
  ord as (
    select s.*, (row_number() over (order by s.pts desc, s.vit desc, s.entrou_em, s.user_id))::int as pos,
           (count(*) over ())::int as tot
    from soma s
  )
  select o.pos, o.nome_publico, o.pais::text, o.pts, o.n, o.vit, o.user_id = u,
         case when o.user_id = u then o.fora end, o.tot
  from ord o where (todos and o.pos <= 200) or o.user_id = u
  order by o.pos;
end $$;

-- Substitui a de 20261220009100 (mesma assinatura): a mesma regra dos 5 participantes.
create or replace function public.resultado_ronda_campeonato(p_id bigint, p_numero int)
returns table (posicao int, nome_publico text, pais text, melhor_ms int, pontos int, eu boolean)
language plpgsql stable security definer set search_path = '' as $$
declare
  u uuid := (select auth.uid());
  todos boolean;
begin
  if u is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  todos := coalesce(public.campeonato_regional_visivel(p_id), false);
  return query
  select r.posicao, e.nome_publico, e.pais::text, r.melhor_ms, r.pontos, r.user_id = u
  from public.campeonato_resultados(p_id) r
  join public.campeonato_elegiveis(p_id) e on e.user_id = r.user_id
  where r.numero = p_numero and ((todos and r.posicao <= 200) or r.user_id = u)
  order by r.posicao;
end $$;

-- Substitui a de 20261220009100 (mesma assinatura): num campeonato regional com menos de 5
-- participantes não devolve nada (com 2, cada um deduzia os pontos do outro).
create or replace function public.classificacao_campeonato_paises(p_id bigint)
returns table (posicao int, pais text, pontos int, pilotos int)
language plpgsql stable security definer set search_path = '' as $$
begin
  if (select auth.uid()) is null then
    raise exception 'sem sessão' using errcode = '42501';
  end if;
  if not coalesce(public.campeonato_regional_visivel(p_id), false) then
    return;
  end if;
  return query
  with e as (select * from public.campeonato_elegiveis(p_id)),
  -- Rondas abertas: ao vivo. Rondas fechadas: os pontos guardados no fecho.
  r as (
    select v.numero, e.pais, v.pontos,
           row_number() over (partition by v.numero, e.pais order by v.pontos desc, v.posicao) as k
    from public.campeonato_resultados_vivos(p_id) v join e on e.user_id = v.user_id
  ),
  n as (select c.pilotos_por_pais from public.campeonatos c where c.id = p_id),
  soma as (
    select c.p as pais,
           (coalesce((select sum(r.pontos) from r where r.pais = c.p and r.k <= (select pilotos_por_pais from n)), 0)
            + coalesce((select sum(f.pontos) from public.campeonato_selecoes_fechadas f where f.campeonato_id = p_id and f.pais = c.p), 0))::int as pts,
           (select count(*) from e where e.pais = c.p)::int as pil
    from public.campeonatos x, unnest(x.paises) as c (p)
    where x.id = p_id
  )
  select (rank() over (order by s.pts desc))::int, s.pais::text, s.pts, s.pil
  from soma s
  order by 1, 2;
end $$;

-- ---------------------------------------------------------------------------------------
-- Super Admin
-- ---------------------------------------------------------------------------------------

-- Cria um campeonato regional: um país e uma região da lista (código, ex.: PT 03 = Braga).
create function public.criar_campeonato_regional(
  p_nome text, p_jogo text, p_carro text, p_pais text, p_regiao text, p_nivel text,
  p_seguranca_minima int, p_pontos int[]
) returns bigint
language plpgsql security definer set search_path = '' as $$
declare
  novo bigint;
  ps char(2) := upper(p_pais);
  rg text := upper(p_regiao);
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  if ps is null or rg is null or not exists (select 1 from public.regioes r where r.pais = ps and r.codigo = rg) then
    raise exception 'regiao_invalida' using errcode = 'check_violation';
  end if;
  insert into public.campeonatos (nome, jogo, carro, paises, regiao, nivel, seguranca_minima, pontos, pilotos_por_pais, criado_por)
  values (p_nome, p_jogo, p_carro, array[ps], rg, p_nivel, p_seguranca_minima,
          coalesce(p_pontos, '{25,18,15,12,10,8,6,4,2,1}'), 3, (select auth.uid()))
  returning id into novo;
  return novo;
end $$;
revoke execute on function public.criar_campeonato_regional(text, text, text, text, text, text, int, int[]) from public, anon;
grant execute on function public.criar_campeonato_regional(text, text, text, text, text, text, int, int[]) to authenticated;

-- Quantos pilotos têm a morada em cada região do país (para decidir onde criar). Só
-- contagens; abaixo de 5 devolve null ("menos de 5").
create function public.regioes_pilotos(p_pais text)
returns table (codigo text, nome text, pilotos int)
language plpgsql stable security definer set search_path = '' as $$
begin
  if not public.is_super_admin() then
    raise exception 'só o super admin' using errcode = '42501';
  end if;
  return query
  with n as (
    select public.regiao_de(a.pais, a.regiao) as codigo, count(*)::int as k
    from public.addresses a where a.pais = upper(p_pais)
    group by 1
  )
  select r.codigo, r.nome, case when coalesce(n.k, 0) >= 5 then n.k end
  from public.regioes r left join n on n.codigo = r.codigo
  where r.pais = upper(p_pais)
  order by r.nome;
end $$;
revoke execute on function public.regioes_pilotos(text) from public, anon;
grant execute on function public.regioes_pilotos(text) to authenticated;
