-- Setups em ficheiro .json (passo 2.8): exportar um setup (da biblioteca ou de uma volta do
-- próprio) para um ficheiro do LapsMate e importar um ficheiro para comparar ou partilhar.
-- Formato documentado em docs/formatos/setup-json.md (versão 1).
--
-- O F1 25 NÃO lê ficheiros de setup externos: o ficheiro serve para guardar, partilhar e ver
-- lado a lado; o piloto mete os valores à mão no jogo. O .sto do iRacing fica para depois
-- (formato binário e do iRacing).
--
-- Um ficheiro vem de fora: o servidor confere TUDO e recusa o resto (falha fechada):
--   SF001  formato inválido: não é um objeto, chave que o formato não tem, chave obrigatória
--          em falta, formato/versão errados, texto ou número fora do que as tabelas aceitam,
--          ficheiro grande demais;
--   SF002  jogo sem regras do LapsMate (hoje só o F1 25 tem): não se importa;
--   SR001  valores fora das regras do jogo (rules/, setup_conferir): parâmetro que o jogo
--          não tem, repetido, que não é número, absurdo ou fora dos limites medidos.
-- Partilhar um ficheiro é inserir em public_setups como qualquer partilha: a RLS (o autor é
-- quem tem sessão), o limite de 10 setups novos em 24 h (SL001), as regras do jogo (SR001) e
-- a temperatura "indicada pelo piloto". Sem volta ligada: nunca há tempo (nada de tempos
-- escritos num ficheiro).

-- Lê e confere um ficheiro de setup. Devolve os campos já normalizados e a marca das regras
-- ('regras' ou 'sem_limites'). Só com sessão iniciada (importar exige conta).
create function public.setup_ficheiro_ler(p jsonb)
returns table (
  jogo text, carro text, pista text, condicao text, tipo text, temperatura_pista smallint,
  valores jsonb, verificacao text
)
language plpgsql stable security definer set search_path = '' as $$
declare
  k text;
  permitidas constant text[] := array['formato', 'versao', 'jogo', 'carro', 'pista', 'condicao',
                                      'tipo', 'temperatura_pista', 'valores'];
  obrigatorias constant text[] := array['formato', 'versao', 'jogo', 'carro', 'pista', 'condicao',
                                        'valores'];
  t numeric;
begin
  if (select auth.uid()) is null then
    raise exception 'só com sessão iniciada' using errcode = '42501';
  end if;
  -- Tamanho primeiro (o site já recusa ficheiros com mais de 16 KB antes de os ler).
  if p is null or octet_length(p::text) > 16384 then
    raise exception 'ficheiro grande demais ou vazio' using errcode = 'SF001';
  end if;
  if jsonb_typeof(p) <> 'object' then
    raise exception 'o ficheiro não é um objeto' using errcode = 'SF001';
  end if;
  for k in select jsonb_object_keys(p) loop
    if not (k = any (permitidas)) then
      raise exception 'chave que o formato não tem: %', left(k, 40) using errcode = 'SF001';
    end if;
  end loop;
  foreach k in array obrigatorias loop
    if not (p ? k) then
      raise exception 'chave em falta: %', k using errcode = 'SF001';
    end if;
  end loop;
  if p -> 'formato' is distinct from '"lapsmate-setup"'::jsonb then
    raise exception 'não é um ficheiro de setup do LapsMate' using errcode = 'SF001';
  end if;
  if p -> 'versao' is distinct from '1'::jsonb then
    raise exception 'versão do formato desconhecida' using errcode = 'SF001';
  end if;

  -- Jogo, carro, pista e condição: as mesmas regras da tabela public_setups.
  if jsonb_typeof(p -> 'jogo') <> 'string' or (p ->> 'jogo') not in ('f1-25', 'iracing', 'acc') then
    raise exception 'jogo inválido' using errcode = 'SF001';
  end if;
  jogo := p ->> 'jogo';
  if not exists (select 1 from public.regras_parametros r where r.jogo = setup_ficheiro_ler.jogo) then
    raise exception 'ainda não há regras para este jogo' using errcode = 'SF002';
  end if;
  if jsonb_typeof(p -> 'carro') <> 'string' or (p ->> 'carro') !~ '^[[:alnum:] .''()-]{1,60}$' then
    raise exception 'carro inválido' using errcode = 'SF001';
  end if;
  carro := p ->> 'carro';
  if jsonb_typeof(p -> 'pista') <> 'string' or (p ->> 'pista') !~ '^[[:alnum:] .''():-]{1,60}$' then
    raise exception 'pista inválida' using errcode = 'SF001';
  end if;
  pista := p ->> 'pista';
  -- No F1 25 a pista é o id do jogo, como nas sessões ("pista:5"), e o carro é sempre "f1"
  -- (o que a app envia): nada de texto livre a aparecer na biblioteca.
  if jogo = 'f1-25' and pista !~ '^pista:(0|[1-9][0-9]{0,2})$' then
    raise exception 'pista do F1 25 inválida' using errcode = 'SF001';
  end if;
  if jogo = 'f1-25' and carro <> 'f1' then
    raise exception 'carro do F1 25 inválido' using errcode = 'SF001';
  end if;
  if jsonb_typeof(p -> 'condicao') <> 'string'
     or (p ->> 'condicao') not in ('seco', 'chuva-fraca', 'chuva-forte') then
    raise exception 'condição inválida' using errcode = 'SF001';
  end if;
  condicao := p ->> 'condicao';

  -- Opcionais: tipo (null ou ausente) e temperatura da pista (inteiro de -10 a 70).
  if jsonb_typeof(p -> 'tipo') = 'string' and (p ->> 'tipo') in ('qualificacao', 'corrida') then
    tipo := p ->> 'tipo';
  elsif p -> 'tipo' is null or jsonb_typeof(p -> 'tipo') = 'null' then
    tipo := null;
  else
    raise exception 'tipo inválido' using errcode = 'SF001';
  end if;
  if p -> 'temperatura_pista' is null or jsonb_typeof(p -> 'temperatura_pista') = 'null' then
    temperatura_pista := null;
  elsif jsonb_typeof(p -> 'temperatura_pista') = 'number' then
    t := (p ->> 'temperatura_pista')::numeric;
    if t < -10 or t > 70 or t <> trunc(t) then
      raise exception 'temperatura da pista inválida' using errcode = 'SF001';
    end if;
    temperatura_pista := t::smallint;
  else
    raise exception 'temperatura da pista inválida' using errcode = 'SF001';
  end if;

  -- Valores: as mesmas regras de lap_setups e public_setups, e depois as do jogo.
  valores := p -> 'valores';
  if not coalesce(public.setup_valores_ok(valores), false) or pg_column_size(valores) >= 8192 then
    raise exception 'valores inválidos' using errcode = 'SF001';
  end if;
  verificacao := public.setup_conferir(jogo, valores);  -- SR001 se não couber nas regras.
  return next;
end $$;
revoke execute on function public.setup_ficheiro_ler(jsonb) from public, anon;
grant execute on function public.setup_ficheiro_ler(jsonb) to authenticated;

-- Partilhar na biblioteca um setup que veio num ficheiro. Com os direitos de quem chama
-- (security invoker): a RLS e os gatilhos de public_setups aplicam-se como em qualquer
-- partilha. O tipo vem do ficheiro ou, se lá não estiver, do pedido (o piloto escolhe).
create function public.partilhar_setup_ficheiro(p jsonb, p_tipo text default null)
returns uuid
language plpgsql security invoker set search_path = '' as $$
declare
  f record;
  novo uuid;
begin
  select * into strict f from public.setup_ficheiro_ler(p);
  if f.tipo is null then
    if p_tipo is null or p_tipo not in ('qualificacao', 'corrida') then
      raise exception 'falta o tipo (qualificação ou corrida)' using errcode = 'SF001';
    end if;
    f.tipo := p_tipo;
  end if;
  insert into public.public_setups (jogo, carro, pista, condicao, temperatura_pista, tipo, valores)
  values (f.jogo, f.carro, f.pista, f.condicao, f.temperatura_pista, f.tipo, f.valores)
  returning id into novo;
  return novo;
end $$;
revoke execute on function public.partilhar_setup_ficheiro(jsonb, text) from public, anon;
grant execute on function public.partilhar_setup_ficheiro(jsonb, text) to authenticated;
