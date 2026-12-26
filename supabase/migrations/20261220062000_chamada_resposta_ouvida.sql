-- Conversa por voz: fica registada a resposta que o piloto ouviu (docs/CHAMADA.md, 1.2 e [?19]).
--
-- A ElevenLabs faz às vezes dois pedidos para a mesma fala, o segundo já com as palavras corrigidas, e diz a resposta do
-- primeiro (visto a 26/12/2026). A base dava por dita a do último: o histórico que ia à IA, as decisões e o debrief ficavam
-- com uma resposta que ninguém ouviu, e o engenheiro repetia o que já tinha dito.
-- Agora guarda-se também a resposta de um pedido substituído, e o que a ElevenLabs diz que se ouviu decide qual delas vale.
-- As cinco funções da secção 2 são as de 20261220059000, só com essa parte a mais.

-- ---------------------------------------------------------------------------------------
-- 1. A peça nova (interna: ninguém a chama de fora)

-- Se o que se ouviu não é a resposta deste turno, mas é a de um pedido da mesma fala que ele substituiu, o turno fica com
-- ela. A fala do piloto continua a ser a mais recente, que é a corrigida.
create function public.chamada_troca_resposta(c public.debrief_chamadas, p_turno bigint, p_ouvido text) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  u public.chamada_turnos;  -- o turno que vale
  s public.chamada_turnos;  -- um pedido que ele substituiu, com a resposta que se ouviu
  v_fechada constant boolean := c.estado not in ('a_tocar', 'aberta');
begin
  select * into u from public.chamada_turnos x where x.id = p_turno;
  if not found or not coalesce(p_ouvido ~ '[[:alnum:]]', false) or public.frases_ouvidas(u.frases, p_ouvido) is not null then
    return false;
  end if;
  select * into s from public.chamada_turnos x
   where x.conversa_id = u.conversa_id and x.posicao = u.posicao and x.id <> u.id and x.estado = 'substituido'
     and x.frases <> '[]' and public.frases_ouvidas(x.frases, p_ouvido) is not null
   order by x.ordem desc limit 1;
  -- Se o piloto já apagou a conversa do debrief, não se lhe mexe mais.
  if not found or v_fechada and (u.lugares is null or c.session_id is null or public.chamada_apagada(c.id)) then
    return false;
  end if;
  if v_fechada then
    -- A resposta e as decisões que ele não ouviu já estão no debrief: saem.
    perform pg_advisory_xact_lock(hashtextextended('debrief:' || c.user_id::text, 0));
    delete from public.debrief_mensagens m
     where m.chamada_id = c.id and m.id in (select (f.j ->> 'mensagem')::bigint from jsonb_array_elements(u.frases) f (j));
    delete from public.debrief_decisoes d
     where d.id in (select max(x.id) from jsonb_array_elements(u.decisoes) with ordinality e (j, i)
                    join public.debrief_decisoes x on x.session_id = c.session_id and x.created_at >= c.criada_em
                                                  and x.tipo = e.j ->> 'tipo' and x.texto = e.j ->> 'texto'
                    group by e.i);
  end if;
  u.frases := s.frases;
  u.ouvidas := public.frases_ouvidas(s.frases, p_ouvido);
  if v_fechada then
    -- E entram as desta, nos mesmos lugares.
    u.frases := public.chamada_resposta_no_debrief(c, u);
    perform public.chamada_decisoes_no_debrief(c, s.decisoes);
  end if;
  update public.chamada_turnos x
     set tipo = s.tipo, frases = u.frases, ouvidas = u.ouvidas, decisoes = s.decisoes, fim = s.fim, ouvido = p_ouvido,
         pedido_em = s.pedido_em,
         feito_em = coalesce(x.feito_em, now()), estado = case x.estado when 'em_curso' then 'feito' else x.estado end
   where x.id = u.id;
  return true;
end $$;
revoke execute on function public.chamada_troca_resposta(public.debrief_chamadas, bigint, text)
  from public, anon, authenticated, service_role;

-- ---------------------------------------------------------------------------------------
-- 2. As funções que mudam

create or replace function public.turno_chamada(p_conversa text, p_posicao int, p_chave text, p_piloto text, p_ouvido text) returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  c public.debrief_chamadas;
  v public.chamada_conversas;
  t public.chamada_turnos;
  cfg public.chamada_config;
  v_acao text;
  v_motivo text;
  v_repetir boolean;
  v_na_chamada int;
  v_na_conversa int;
  v_falhas int;
  v_silencios int := 0;
  v_resta int;
  v_avisar boolean;
  v_historico jsonb;
begin
  if p_posicao is null or p_posicao not between 0 and 10000 or p_chave is null or p_chave !~ '^[0-9a-f]{64}$'
     or length(p_piloto) not between 1 and 1000 then
    raise exception 'turno inválido' using errcode = '22023';
  end if;
  select * into c from public.debrief_chamadas x
   where x.id = (select y.chamada_id from public.chamada_conversas y where y.conversa_id = p_conversa) for update;
  if not found then
    return jsonb_build_object('acao', 'fim', 'motivo', 'desconhecida');
  end if;
  select * into v from public.chamada_conversas x where x.conversa_id = p_conversa;

  -- Uma resposta que ninguém acabou caduca em 20 s: se a voltarem a pedir, faz-se outra (mais abaixo, na mesma
  -- posição). O turno fica, para não se perder o que o piloto disse nele ou depois dele.
  select * into t from public.chamada_turnos x
   where x.conversa_id = p_conversa and x.posicao = p_posicao and x.chave = p_chave
     and (x.estado = 'feito' or x.estado = 'em_curso' and x.pedido_em > now() - interval '20 seconds');
  if t.estado = 'em_curso' then
    return jsonb_build_object('acao', 'esperar');
  end if;
  v_repetir := found;
  if not v_repetir then
    if v.estado = 'substituida' then
      return jsonb_build_object('acao', 'fim', 'motivo', 'substituida');
    elsif v.estado = 'liquidada' or c.estado not in ('a_tocar', 'aberta') then
      return jsonb_build_object('acao', 'fim', 'motivo', 'terminada');
    end if;
    -- Posição menor do que a do último turno: uma fala que já cá esteve é um pedido atrasado e
    -- repete esse último; outra é nova (a ElevenLabs encurtou o histórico) e fica a seguir a ele.
    select * into t from public.chamada_turnos x
     where x.conversa_id = p_conversa and x.estado <> 'substituido'
       and (x.estado = 'feito' or x.piloto is not null or x.pedido_em > now() - interval '20 seconds') order by x.ordem desc limit 1;
    if p_posicao < t.posicao then
      v_repetir := t.chave = p_chave or exists (
        select 1 from public.chamada_turnos x where x.conversa_id = p_conversa and x.posicao = p_posicao and x.chave = p_chave);
      if v_repetir and t.estado = 'em_curso' then
        return jsonb_build_object('acao', 'esperar');
      end if;
      p_posicao := t.posicao + 1;
    elsif p_piloto is not null and exists (
        select 1 from public.chamada_turnos x where x.conversa_id = p_conversa and x.posicao = p_posicao - 1 and x.estado <> 'substituido'
           and x.ordem = (select max(y.ordem) from public.chamada_turnos y where y.conversa_id = p_conversa and y.posicao < p_posicao)) then
      -- Entre o turno de antes (em que o piloto estava calado) e esta fala, o pedido não traz resposta nenhuma:
      -- ele falou por cima dela antes de a ouvir.
      p_ouvido := '';
    end if;
  end if;
  if v_repetir then
    -- A ligação tinha caído a meio da última resposta: agora o piloto ouve-a toda, e uma despedida já vale.
    if v.estado = 'ativa' and not exists (select 1 from public.chamada_turnos x
         where x.conversa_id = p_conversa and x.ordem > t.ordem and x.estado <> 'substituido') then
      update public.chamada_turnos x set ouvidas = null where x.id = t.id;
      if t.fim is not null then
        perform public.fechar_chamada(c.id, t.fim);
      end if;
    end if;
    return jsonb_build_object('acao', 'repetir', 'fim', t.fim,
      'frases', (select jsonb_agg(f.j - 'mensagem' order by f.i) from jsonb_array_elements(t.frases) with ordinality f (j, i)));
  end if;

  update public.chamada_conversas x set estado = 'ativa', primeira_em = coalesce(x.primeira_em, now()), ultima_em = now()
   where x.conversa_id = p_conversa;
  if c.estado = 'a_tocar' then
    c.estado := 'aberta';
    c.aberta_em := now();
    c.prazo := now() + make_interval(secs => c.segundos_reservados);
  end if;
  -- O piloto continuou a falar: a resposta anterior a esta posição deixa de valer.
  update public.chamada_turnos x set estado = 'substituido'
   where x.conversa_id = p_conversa and x.posicao = p_posicao and x.estado <> 'substituido';
  -- O que o piloto ouviu é da resposta anterior, também se ela ainda estiver a ser feita: nunca da que veio antes dela.
  if p_ouvido is not null then
    p_ouvido := left(p_ouvido, 20000);
    select * into t from public.chamada_turnos x
     where x.conversa_id = p_conversa and x.posicao < p_posicao order by x.ordem desc limit 1;
    perform public.chamada_troca_resposta(c, t.id, p_ouvido);
    update public.chamada_turnos x set ouvido = p_ouvido, ouvidas = coalesce(public.frases_ouvidas(x.frases, p_ouvido), x.ouvidas)
     where x.estado <> 'substituido' and x.id = t.id;
  end if;

  select count(*), count(*) filter (where x.conversa_id = p_conversa), count(*) filter (where x.tipo = 'falha' and x.ouvidas is distinct from 0)
    into v_na_chamada, v_na_conversa, v_falhas
    from public.chamada_turnos x where x.chamada_id = c.id and x.estado <> 'substituido'
     -- Se a conversa caiu antes de se ouvir alguma coisa, a nova ainda recebe a abertura.
     and (x.estado = 'feito' or x.piloto is not null or x.ouvido ~ '[[:alnum:]]' or x.pedido_em > now() - interval '20 seconds');
  if p_piloto is null then
    select 1 + count(*) into v_silencios from public.chamada_turnos x
     where x.chamada_id = c.id and x.estado = 'feito' and x.tipo = 'silencio'
       and x.ordem > coalesce((select max(y.ordem) from public.chamada_turnos y
                               where y.chamada_id = c.id and y.estado = 'feito' and y.tipo <> 'silencio'), 0);
  end if;
  v_resta := greatest(0, floor(extract(epoch from c.prazo - now())))::int;
  select * into cfg from public.chamada_config;
  v_motivo := case
    when c.prazo <= now() then 'prazo'
    when not cfg.ligada then 'interruptor'
    when v_na_conversa = 0 then null
    when p_piloto is null then case when v_silencios >= 3 then 'silencio' end
    when c.respostas + 1 >= cfg.max_respostas then 'respostas' end;
  v_acao := case
    when v_motivo is not null then 'despedir'
    when v_na_chamada = 0 then 'abertura'
    when v_na_conversa = 0 then 'retomar'
    when p_piloto is null then 'silencio'
    else 'responder' end;
  -- O aviso do último minuto: uma vez, contando só as respostas que valeram. Se a que o levava foi
  -- substituída (o piloto continuou a falar), vai na seguinte.
  v_avisar := v_acao in ('responder', 'silencio') and v_resta <= 60 and not exists (
    select 1 from public.chamada_turnos x
    where x.chamada_id = c.id and x.estado = 'feito' and x.tipo in ('resposta', 'silencio', 'falha')
      and x.pedido_em > c.prazo - interval '61 seconds');
  update public.debrief_chamadas x
     set estado = c.estado, aberta_em = c.aberta_em, prazo = c.prazo,
         respostas = x.respostas + (v_acao = 'responder')::int
   where x.id = c.id;

  -- Com as falas do piloto a que ninguém respondeu: resposta largada a meio, ou ligação que caiu.
  select coalesce(jsonb_agg(jsonb_build_object('tipo', coalesce(h.tipo, 'resposta'), 'piloto', h.piloto, 'decisoes', h.decisoes,
           'frases', (select coalesce(jsonb_agg(f.j order by f.i), '[]') from jsonb_array_elements(h.frases) with ordinality f (j, i)
                      where h.ouvidas is null or f.i <= h.ouvidas)) order by h.ordem, h.i), '[]')
    into v_historico
    from (select x.ordem, y.* from public.chamada_turnos x
          cross join lateral (values (0, x.tipo, x.piloto, x.frases, x.ouvidas, x.decisoes),
                                     (1, null, x.depois, '[]', null, '[]')) y (i, tipo, piloto, frases, ouvidas, decisoes)
          where x.chamada_id = c.id and x.estado <> 'substituido' and (y.piloto is not null or y.frases <> '[]')
          order by x.ordem desc, y.i desc limit 30) h;
  insert into public.chamada_turnos (chamada_id, conversa_id, ordem, posicao, chave, piloto)
  values (c.id, p_conversa, (select coalesce(max(x.ordem), 0) + 1 from public.chamada_turnos x where x.chamada_id = c.id),
          p_posicao, p_chave, p_piloto)
  returning * into t;
  return jsonb_build_object('acao', v_acao, 'turno', t.id, 'ordem', t.ordem, 'motivo', v_motivo, 'lingua', c.lingua,
    'resta_s', v_resta, 'avisar_fim', v_avisar, 'falhas', v_falhas, 'silencios', v_silencios,
    'participantes', c.participantes, 'valores', c.valores, 'notas', c.notas, 'abertura', c.abertura, 'historico', v_historico);
end $$;

create or replace function public.guardar_turno(p_turno bigint, p_tipo text, p_frases jsonb, p_decisoes jsonb, p_uso jsonb, p_fim text, p_ouvidas int default null)
returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  c public.debrief_chamadas;
  t public.chamada_turnos;
  v_frases jsonb;
  v_decisoes jsonb;
  v_ok boolean;
begin
  if p_tipo is null or p_tipo not in ('abertura', 'retomar', 'resposta', 'silencio', 'falha', 'fim')
     or p_fim not in ('despedida', 'prazo', 'respostas', 'interruptor', 'falhas', 'silencio') or p_ouvidas < 0
     or coalesce(jsonb_typeof(p_frases), '') <> 'array' or jsonb_typeof(p_decisoes) not in ('array', 'null')
     or not coalesce(p_uso ?& array['entrada', 'escrita', 'leitura', 'saida'] and public.extras_campos_ok(p_uso,
       '{"entrada": ["n", 0, 10000000, true], "escrita": ["n", 0, 10000000, true], "leitura": ["n", 0, 10000000, true], "saida": ["n", 0, 10000000, true]}'), false) then
    raise exception 'turno inválido' using errcode = '22023';
  end if;
  select jsonb_agg(jsonb_build_object('fonte', x.f ->> 'fonte', 'texto', x.f ->> 'texto', 'falado', x.f ->> 'falado',
                                      'especialista', x.f ->> 'especialista') order by x.i),
         count(*) between 1 and 10 and sum(length(x.f ->> 'texto')) <= 2000 and bool_and(coalesce(
           jsonb_typeof(x.f -> 'fonte') = 'string' and length(x.f ->> 'fonte') between 1 and 1200
           and jsonb_typeof(x.f -> 'texto') = 'string' and length(x.f ->> 'texto') between 1 and 1200
           and jsonb_typeof(x.f -> 'falado') = 'string' and length(x.f ->> 'falado') between 1 and 1200, false))
    into v_frases, v_ok
    from jsonb_array_elements(p_frases) with ordinality x (f, i);
  if v_ok is not true then
    raise exception 'frases inválidas' using errcode = '22023';
  end if;
  select coalesce(jsonb_agg(jsonb_build_object('tipo', x.d ->> 'tipo', 'texto', x.d ->> 'texto') order by x.i), '[]'),
         count(*) <= 3 and coalesce(bool_and(coalesce(
           x.d ->> 'tipo' in ('setup', 'treino', 'alvo', 'nota')
           and jsonb_typeof(x.d -> 'texto') = 'string' and length(x.d ->> 'texto') between 1 and 300, false)), true)
    into v_decisoes, v_ok
    from jsonb_array_elements(case when jsonb_typeof(p_decisoes) = 'array' then p_decisoes else '[]' end) with ordinality x (d, i);
  if not v_ok then
    raise exception 'decisões inválidas' using errcode = '22023';
  end if;

  select * into c from public.debrief_chamadas x
   where x.id = (select y.chamada_id from public.chamada_turnos y where y.id = p_turno) for update;
  select * into t from public.chamada_turnos x where x.id = p_turno;
  if not found then
    return jsonb_build_object('guardado', false, 'motivo', 'desconhecido');
  end if;
  if exists (select 1 from jsonb_array_elements(v_frases) x (f)
             where x.f ->> 'especialista' is not null and not c.participantes ? (x.f ->> 'especialista')) then
    raise exception 'especialista inválido' using errcode = '22023';
  end if;
  update public.debrief_chamadas x
     set tokens = (select jsonb_object_agg(u.key, u.value::bigint + (p_uso ->> u.key)::bigint) from jsonb_each_text(x.tokens) u)
   where x.id = c.id;
  if t.estado = 'substituido' and t.lugares is null and t.feito_em is null then
    -- Guarda-se à parte: a ElevenLabs pode ter dito esta, e não a que a substituiu (chamada_troca_resposta).
    update public.chamada_turnos x
       set feito_em = now(), tipo = p_tipo, frases = v_frases, decisoes = v_decisoes, fim = p_fim where x.id = t.id;
    -- Se já se sabe o que ele ouviu, pode ter sido esta.
    perform public.chamada_troca_resposta(c, x.id, x.ouvido) from public.chamada_turnos x
     where x.conversa_id = t.conversa_id and x.posicao = t.posicao and (x.estado <> 'substituido' or x.lugares is not null);
  end if;
  if c.estado not in ('a_tocar', 'aberta') then
    if t.lugares is not null and t.feito_em is null then
      if c.session_id is not null and not public.chamada_apagada(c.id) then
        t.frases := v_frases;
        t.ouvidas := coalesce(public.frases_ouvidas(v_frases, t.ouvido), 0);
        -- O trinco do debrief escrito, por causa do limite das decisões.
        perform pg_advisory_xact_lock(hashtextextended('debrief:' || c.user_id::text, 0));
        t.frases := public.chamada_resposta_no_debrief(c, t);
        perform public.chamada_decisoes_no_debrief(c, v_decisoes);
      end if;
      update public.chamada_turnos x set feito_em = now(), tipo = p_tipo, frases = t.frases, ouvidas = t.ouvidas, decisoes = v_decisoes where x.id = t.id;
    end if;
    -- Se já só se esperava por ela, acerta-se agora, para a reserva não ficar presa até à ronda. Sem esperar pelo
    -- trinco: quem o tem pode estar à espera desta linha (e então, se for o aviso do fim, acerta ele).
    if pg_try_advisory_xact_lock(hashtextextended('chamada', 0)) then
      perform public.acertar_chamada(c.id);
    end if;
    return jsonb_build_object('guardado', false, 'motivo', 'terminada');
  elsif t.estado <> 'em_curso' then
    return jsonb_build_object('guardado', false, 'motivo', case t.estado when 'feito' then 'repetido' else 'substituido' end);
  end if;
  p_ouvidas := coalesce(public.frases_ouvidas(v_frases, t.ouvido), p_ouvidas);
  update public.chamada_turnos x
     set estado = 'feito', feito_em = now(), tipo = p_tipo, frases = v_frases, decisoes = v_decisoes, fim = p_fim, ouvidas = p_ouvidas
   where x.id = t.id;
  if p_fim is not null and p_ouvidas is null then
    perform public.fechar_chamada(c.id, p_fim);
  end if;
  return jsonb_build_object('guardado', true);
end $$;

create or replace function public.fechar_chamada(p_chamada uuid, p_motivo text) returns void
language plpgsql security definer set search_path = '' as $$
declare
  c public.debrief_chamadas;
  t public.chamada_turnos;
  m bigint;
begin
  update public.debrief_chamadas x set estado = 'terminada', fim = now(), motivo_fim = p_motivo
   where x.id = p_chamada and x.estado in ('a_tocar', 'aberta') returning * into c;
  if not found then
    return;
  end if;
  if c.session_id is not null then
    -- O mesmo trinco do debrief escrito: as duas conversas não se misturam.
    perform pg_advisory_xact_lock(hashtextextended('debrief:' || c.user_id::text, 0));
    for t in select * from public.chamada_turnos x where x.chamada_id = c.id and x.estado <> 'substituido' order by x.ordem loop
      if t.piloto is not null then
        insert into public.debrief_mensagens (session_id, user_id, papel, texto, origem, chamada_id)
        values (c.session_id, c.user_id, 'piloto', t.piloto, 'voz', c.id) returning id into t.mensagem;
      end if;
      -- O que ainda falta chega depois de a chamada acabar, e o piloto pode já ter escrito mais no debrief: guardam-se
      -- os lugares, para não mudar a ordem. Os da resposta que se está a escrever (guardar_turno) ou que se pode vir a
      -- trocar por outra (chamada_troca_resposta), e o da última fala.
      if t.estado = 'em_curso' or exists (select 1 from public.chamada_turnos x
           where x.conversa_id = t.conversa_id and x.posicao = t.posicao and x.id <> t.id) then
        t.lugares := array(select nextval(pg_get_serial_sequence('public.debrief_mensagens', 'id')) from generate_series(1, 10));
      end if;
      if t.estado <> 'em_curso' then
        t.frases := public.chamada_resposta_no_debrief(c, t);
      end if;
      if t.depois is not null then
        insert into public.debrief_mensagens (session_id, user_id, papel, texto, origem, chamada_id)
        values (c.session_id, c.user_id, 'piloto', t.depois, 'voz', c.id) returning id into m;
        t.mensagem := coalesce(t.mensagem, m);
      else
        t.lugar := nextval(pg_get_serial_sequence('public.debrief_mensagens', 'id'));
      end if;
      update public.chamada_turnos x set frases = t.frases, mensagem = t.mensagem, lugares = t.lugares, lugar = t.lugar where x.id = t.id;
      perform public.chamada_decisoes_no_debrief(c, t.decisoes);
    end loop;
  end if;
  update public.chamada_turnos x set estado = 'substituido' where x.chamada_id = c.id and x.estado = 'em_curso';
end $$;

create or replace function public.fim_da_conversa(c public.debrief_chamadas, p_conversa text, p_ouvido text, p_fala text, p_antes text) returns void
language plpgsql security definer set search_path = '' as $$
declare
  u public.chamada_turnos;  -- o último turno
  a public.chamada_turnos;  -- o anterior a que pertence a última resposta da transcrição, se não é a do último
  v_resposta text := left(coalesce(p_ouvido, p_antes), 20000);
  v_tem_letras constant boolean := coalesce(v_resposta ~ '[[:alnum:]]', false);
  v_nova text := case when p_fala ~ '[[:alnum:]]' then public.palavras_chamada(p_fala) end;
  v_havia text;
  v_outras text;
  v_ouviu int;
  v_ouvidas int;
  v_mesma boolean;
  v_depois boolean;
  -- Vê-se antes de tirar do debrief o que ele não ouviu.
  v_apagada constant boolean := public.chamada_apagada(c.id);
  g record;
begin
  select * into u from public.chamada_turnos x
   where x.conversa_id = p_conversa and (x.estado <> 'substituido' or x.lugar is not null) order by x.ordem desc limit 1;
  if not found then
    return;
  end if;
  v_havia := public.palavras_chamada(u.piloto);
  v_ouvidas := public.frases_ouvidas(u.frases, v_resposta);
  -- O último turno, antes desse, de que ele ouviu alguma coisa. Se falou mais vezes desde aí, a transcrição pode trazer
  -- as falas todas juntas: as de trás já cá estão, e só interessa da do último turno em diante.
  select coalesce(max(x.ordem), 0) into v_ouviu from public.chamada_turnos x
   where x.conversa_id = p_conversa and x.ordem < u.ordem
     and (x.ouvido ~ '[[:alnum:]]' or x.estado = 'feito' and x.ouvidas is distinct from 0);
  select public.palavras_chamada(string_agg(x.piloto, ' ' order by x.ordem)) into v_outras from public.chamada_turnos x
   where x.conversa_id = p_conversa and x.ordem > v_ouviu and x.ordem < u.ordem and (x.estado <> 'substituido' or x.lugar is not null);
  if starts_with(v_nova, v_outras || substr(v_havia, 2)) then
    p_fala := substr(p_fala, regexp_instr(p_fala, '[[:alnum:]]+', 1, regexp_count(v_outras, '[[:alnum:]]+') + 1));
    v_nova := public.palavras_chamada(p_fala);
  end if;

  -- A fala é a do último turno, ou começa por ela. De uma muito comprida só se guarda o fim: aí contam as últimas letras.
  v_mesma := coalesce(starts_with(v_nova, v_havia) or length(v_havia) > 200 and strpos(v_nova, right(v_havia, 200)) > 0, false);
  -- Então a resposta que vem antes dela é a de um turno anterior, e a do último ele não a chegou a ouvir. O mesmo se a
  -- resposta não é a que lá está. (Se foi interrompida e a do último ainda se está a escrever, pode ser essa.)
  if v_tem_letras and (v_mesma or v_ouvidas is null and (u.piloto is null or p_ouvido is null or u.frases <> '[]')) then
    -- Se um pedido já disse o que ele ouviu de uma delas, `igual`: 1 é isso mesmo; 0 é só o princípio, e então só é essa
    -- se a fala que vem a seguir é a do último turno.
    select x.* into a from public.chamada_turnos x
      cross join lateral (select public.frases_ouvidas(jsonb_build_array(jsonb_build_object('falado', x.ouvido)), v_resposta)) o (igual)
     where x.conversa_id = p_conversa and x.ordem between v_ouviu and u.ordem - 1 and (x.estado <> 'substituido' or x.lugar is not null)
       and (o.igual = 1 or (v_mesma or o.igual is null) and public.frases_ouvidas(x.frases, v_resposta) is not null)
     order by x.ordem desc limit 1;
  end if;
  -- Não é a de nenhum: pode ser a de um pedido que o último substituiu.
  if a.id is null and v_tem_letras and v_ouvidas is null and public.chamada_troca_resposta(c, u.id, v_resposta) then
    select * into u from public.chamada_turnos x where x.id = u.id;
    v_ouvidas := public.frases_ouvidas(u.frases, v_resposta);
  end if;
  -- Ouviu alguma coisa da última (a que está cá, ou a que ainda se está a escrever): o que disse a seguir é outra fala,
  -- mesmo com as mesmas palavras.
  v_depois := a.id is null and v_tem_letras and (v_ouvidas is not null or u.frases = '[]');
  update public.chamada_turnos x set ouvido = o.ouvido, ouvidas = coalesce(public.frases_ouvidas(x.frases, o.ouvido), x.ouvidas)
    from (values (u.id, case when a.id is not null then '' when p_ouvido is not null or v_depois then v_resposta end),
                 -- Se podia ser das duas, a anterior fica como estava: já a corrigiu o pedido seguinte.
                 (a.id, case when v_ouvidas is null then p_ouvido end)) o (id, ouvido)
   where x.id = o.id and o.ouvido is not null;
  -- E se a transcrição não traz resposta nenhuma, não ouviu nenhuma, a não ser que um pedido já tenha dito que sim.
  update public.chamada_turnos x set ouvido = '', ouvidas = 0
   where x.conversa_id = p_conversa and p_ouvido is null and p_antes is not null and not v_tem_letras
     and not exists (select 1 from public.chamada_turnos y where y.conversa_id = p_conversa and y.ouvido ~ '[[:alnum:]]');

  if v_nova is null or not v_depois and right(v_havia, length(v_nova)) = v_nova then
    null;  -- Já cá está, ou é o fim da que cá está (o pedido pode trazer também o que ele disse antes).
  elsif not v_depois and v_mesma then
    -- Só cá estava o princípio.
    update public.chamada_turnos x set piloto = p_fala where x.id = u.id;
    update public.debrief_mensagens m set texto = p_fala where m.id = u.mensagem and m.chamada_id = c.id;
  elsif u.lugar is null then
    update public.chamada_turnos x set depois = p_fala where x.id = u.id;
  elsif c.session_id is not null and not v_apagada then
    -- Já está tudo no debrief, e o piloto não o apagou entretanto.
    insert into public.debrief_mensagens (id, session_id, user_id, papel, texto, created_at, origem, chamada_id)
    overriding system value values (u.lugar, c.session_id, c.user_id, 'piloto', p_fala, c.fim, 'voz', c.id);
    update public.chamada_turnos x set mensagem = coalesce(x.mensagem, x.lugar) where x.id = u.id;
  end if;

  -- No debrief fica só o que ele ouviu.
  for g in select x.id as turno, (f.j ->> 'mensagem')::bigint as id,
                  left(string_agg(f.j ->> 'texto', ' ' order by f.i) filter (where f.i <= x.ouvidas), 2000) as texto
             from public.chamada_turnos x cross join lateral jsonb_array_elements(x.frases) with ordinality f (j, i)
            where x.conversa_id = p_conversa and x.ouvidas is not null and f.j ? 'mensagem' group by 1, 2 loop
    if g.texto is not null then
      update public.debrief_mensagens m set texto = g.texto where m.id = g.id and m.chamada_id = c.id;
      continue;
    end if;
    delete from public.debrief_mensagens m where m.id = g.id and m.chamada_id = c.id;
    if found then
      update public.chamada_turnos x
         set frases = (select jsonb_agg(case when f.j -> 'mensagem' = to_jsonb(g.id) then f.j - 'mensagem' else f.j end order by f.i)
                         from jsonb_array_elements(x.frases) with ordinality f (j, i))
       where x.id = g.turno;
    end if;
  end loop;
  -- E entra o que ele ouviu de uma resposta que se acabou de escrever depois de ele terminar.
  if c.session_id is not null and not v_apagada then
    update public.chamada_turnos x set frases = public.chamada_resposta_no_debrief(c, x)
     where x.conversa_id = p_conversa and x.lugares is not null and x.ouvidas > 0 and not x.frases @? '$[*].mensagem';
  end if;
end $$;

create or replace function public.liquidar_conversa(p_conversa text, p_segundos int, p_custo_usd numeric, p_ouvido text,
  p_fala text default null, p_antes text default null) returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  c public.debrief_chamadas;
  v public.chamada_conversas;
begin
  if p_segundos is null or p_segundos not between 0 and 3600 or p_custo_usd not between 0 and 50
     or length(p_fala) > 1000 then
    raise exception 'acerto inválido' using errcode = '22023';
  end if;
  perform pg_advisory_xact_lock(hashtextextended('chamada', 0));
  select * into c from public.debrief_chamadas x
   where x.id = (select y.chamada_id from public.chamada_conversas y where y.conversa_id = p_conversa) for update;
  if not found then
    return jsonb_build_object('ok', false, 'motivo', 'desconhecida');
  end if;
  select * into v from public.chamada_conversas x where x.conversa_id = p_conversa;
  if v.estado = 'liquidada' then
    return jsonb_build_object('ok', true, 'repetida', true, 'estado', public.acertar_chamada(c.id));
  end if;
  update public.chamada_conversas x
     set estado = 'liquidada', segundos = p_segundos,
         -- Sem custo da ElevenLabs, calcula-se (nunca fica nulo: isso é a falta de resposta em 24 h).
         custo_usd = coalesce(p_custo_usd, p_segundos / 60.0 * (select p.eur_por_minuto_chamada from public.custos_precos p)
                                           * (select k.usd_por_eur from public.chamada_config k))
   where x.conversa_id = p_conversa;
  if p_custo_usd is null then
    update public.debrief_chamadas x set estimado = true where x.id = c.id;
  end if;

  perform public.fim_da_conversa(c, p_conversa, p_ouvido, p_fala, p_antes);

  -- Se a última coisa que ele ouviu, inteira, foi uma despedida que ainda não tinha fechado a chamada (era a de um pedido
  -- substituído, ou a ligação caiu a meio dela), fecha-a agora. Só na conversa que está viva: a outra já foi retomada.
  if v.estado = 'ativa' then
    perform public.fechar_chamada(c.id, x.fim) from (select y.* from public.chamada_turnos y
      where y.conversa_id = p_conversa and y.estado <> 'substituido' order by y.ordem desc limit 1) x
     where x.fim is not null and x.ouvidas = jsonb_array_length(x.frases);
  end if;
  -- Ainda aberta: se houve pedidos há pouco, o piloto pode estar a retomar.
  if (select max(coalesce(x.ultima_em, x.criada_em)) from public.chamada_conversas x where x.chamada_id = c.id)
     <= now() - interval '2 minutes' then
    perform public.fechar_chamada(c.id, 'caiu');
  end if;
  return jsonb_build_object('ok', true, 'repetida', false, 'estado', public.acertar_chamada(c.id));
end $$;
