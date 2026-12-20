-- Duelo com um colega de equipa, curva a curva (passo 3.12, PLANO §4.20).
--
-- Quem quer entrar no duelo liga "partilhar as minhas voltas no duelo" em cada equipa
-- (desligado por omissão). O duelo só mostra colegas que o ligaram, e só a quem também o
-- ligou (troca justa: para ver as voltas dos outros, partilhas as tuas).
-- Decisão conservadora (a sessão não tinha resposta do Diogo): mesmo que a RLS já deixe os
-- colegas ler as voltas feitas em equipa (como diz a Privacidade), o duelo pede este "sim".
--
-- De cada colega, só voltas válidas, com tempo oficial e com o ficheiro da telemetria, de
-- sessões feitas desde que os dois estão na equipa; as minhas podem ser de qualquer altura.
-- Os dois na mesma pista, carro, jogo e condição (PLANO §4.17: nunca seco contra chuva).

create table public.duelo_partilha (
  team_id uuid not null references public.teams (id) on delete cascade,
  user_id uuid not null references public.profiles (id) on delete cascade,
  -- O "sim" vale só para esta passagem pela equipa: quem sai e volta tem de o dar outra vez
  -- (as funções comparam com o joined_at, que o team_rejoin repõe ao voltar).
  criado_em timestamptz not null default clock_timestamp(),
  primary key (team_id, user_id)
);
alter table public.duelo_partilha enable row level security;
-- Sem acesso direto: só pelas funções abaixo (que verificam que é membro atual).
revoke all on public.duelo_partilha from anon, authenticated;

comment on table public.duelo_partilha is
  'Quem aceitou mostrar as suas voltas no duelo curva a curva, em cada equipa (passo 3.12).';

-- Estou a partilhar nesta equipa? (falso se não for membro atual)
create function public.duelo_partilho(team uuid) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (
    select 1 from public.duelo_partilha d
    join public.team_members m on m.team_id = d.team_id and m.user_id = d.user_id and m.left_at is null
    where d.team_id = team and d.user_id = (select auth.uid()) and d.criado_em >= m.joined_at
  )
$$;

-- Ligar ou desligar a partilha nesta equipa. Só um membro atual; devolve o estado final.
create function public.duelo_mudar_partilha(team uuid, partilhar boolean) returns boolean
language plpgsql volatile security definer set search_path = '' as $$
declare eu uuid := (select auth.uid());
begin
  if eu is null or partilhar is null or not exists (
    select 1 from public.team_members m where m.team_id = team and m.user_id = eu and m.left_at is null
  ) then
    raise exception 'não és membro desta equipa' using errcode = '42501';
  end if;
  if partilhar then
    insert into public.duelo_partilha (team_id, user_id) values (team, eu)
      on conflict (team_id, user_id) do update set criado_em = clock_timestamp();
  else
    delete from public.duelo_partilha where team_id = team and user_id = eu;
  end if;
  return partilhar;
end $$;

-- Os duelos possíveis: por pista, carro, jogo e condição (conhecida), a minha melhor volta e a melhor
-- de cada colega que partilha. Só ids de voltas e o nome público (nunca o nome real nem o
-- id do colega). Vazio se eu não partilhar ou não for membro atual.
create function public.duelo_opcoes(team uuid)
returns table (jogo text, pista text, carro text, condicao text, colega text,
               minha_volta uuid, meu_ms int, volta_colega uuid, colega_ms int)
language sql stable security definer set search_path = '' as $$
  with eu as (
    select m.joined_at from public.team_members m
    join public.duelo_partilha d on d.team_id = m.team_id and d.user_id = m.user_id and d.criado_em >= m.joined_at
    where m.team_id = team and m.user_id = (select auth.uid()) and m.left_at is null
  ),
  -- Os colegas atuais que partilham (o "sim" dado nesta passagem pela equipa).
  colegas as (
    select m.user_id, greatest(m.joined_at, eu.joined_at) as desde, p.nome_publico
    from eu
    join public.team_members m on m.team_id = team and m.left_at is null and m.user_id <> (select auth.uid())
    join public.duelo_partilha d on d.team_id = m.team_id and d.user_id = m.user_id and d.criado_em >= m.joined_at
    join public.profiles p on p.id = m.user_id
  ),
  -- Só as voltas de quem entra no duelo (nunca uma leitura de toda a tabela). Condição
  -- desconhecida fica de fora: podia ser seco contra chuva.
  voltas as not materialized (
    select s.user_id, s.jogo, s.pista, s.carro,
           left(coalesce(nullif(lower(s.condicoes ->> 'condicao'), ''), nullif(lower(s.condicoes ->> 'inicio'), '')), 30) as condicao,
           l.id, l.tempo_ms, s.created_at
    from public.sessions s
    join public.laps l on l.session_id = s.id
    where (s.user_id = (select auth.uid()) or s.user_id in (select c.user_id from colegas c))
      and exists (select 1 from eu)
      and l.valida and l.tempo_ms is not null and l.ficheiro_storage is not null
  ),
  minhas as (
    select distinct on (v.jogo, v.pista, v.carro, v.condicao) v.*
    from voltas v
    where v.user_id = (select auth.uid()) and v.condicao is not null
    order by v.jogo, v.pista, v.carro, v.condicao, v.tempo_ms, v.id
  ),
  delas as (
    select distinct on (c.user_id, v.jogo, v.pista, v.carro, v.condicao) v.*, c.nome_publico
    from colegas c
    join voltas v on v.user_id = c.user_id and v.created_at >= c.desde and v.condicao is not null
    order by c.user_id, v.jogo, v.pista, v.carro, v.condicao, v.tempo_ms, v.id
  )
  select a.jogo, a.pista, a.carro, a.condicao, b.nome_publico, a.id, a.tempo_ms, b.id, b.tempo_ms
  from minhas a
  join delas b on b.jogo = a.jogo and b.pista = a.pista and b.carro = a.carro and b.condicao = a.condicao
  order by a.pista, a.carro, a.condicao, b.tempo_ms, b.nome_publico
  limit 500
$$;

revoke execute on function public.duelo_partilho(uuid), public.duelo_mudar_partilha(uuid, boolean),
  public.duelo_opcoes(uuid) from public, anon;
grant execute on function public.duelo_partilho(uuid), public.duelo_mudar_partilha(uuid, boolean),
  public.duelo_opcoes(uuid) to authenticated;
