-- Clips: dois momentos novos, 'ultrapassagem' e 'chegada' (a meta no fim da corrida). PLANO §4.27.
--
-- Só se aceitam mais dois nomes, na tabela e na reserva. Os três de antes continuam a valer: nenhuma linha
-- que já exista falha e a app antiga funciona sem mudanças.
-- Ordem: esta migração, depois a função `clips` e só no fim a app que grava estes momentos (sem elas, o
-- servidor recusa-lhe esses clips).
-- Pode correr outra vez sem estragar nada.

-- 1. A tabela. Se a regra não tiver este nome, falha aqui e não muda nada.
alter table public.clips drop constraint clips_momento_check;
alter table public.clips add constraint clips_momento_check
  check (momento in ('volta-recorde', 'melhor-curva', 'desafio-semanal', 'ultrapassagem', 'chegada'));

-- 2. A reserva: é a de 20261220020000, só com os dois nomes a mais.
-- Erros (SQLSTATE P0001, mensagem): 'cheio', 'grande' (> 10 MB), 'dados', 'muitos' (reservas sem ficheiro a
-- mais), 'limite' (reservas a mais hoje). Devolve o id e o caminho no bucket.
create or replace function public.reservar_clip_servidor(p_user uuid, p_momento text, p_tamanho bigint,
                                              p_duracao_ms int, p_gravado_em timestamptz)
returns table (id uuid, caminho text)
language plpgsql security definer set search_path = '' as $$
declare
  e record;
  novo public.clips;
  t uuid;
begin
  if p_user is null or not exists (select 1 from public.profiles where profiles.id = p_user) then
    raise exception 'dados';
  end if;
  if p_tamanho is null or p_tamanho < 1 then
    raise exception 'dados';
  end if;
  if p_tamanho > 10 * 1024 * 1024 then
    raise exception 'grande';
  end if;
  if p_momento is null or p_momento not in ('volta-recorde', 'melhor-curva', 'desafio-semanal',
                                            'ultrapassagem', 'chegada')
     or p_duracao_ms is null or p_duracao_ms not between 1 and 30000
     or p_gravado_em is null or p_gravado_em > now() + interval '1 day'
     or p_gravado_em < now() - interval '1 year' then
    raise exception 'dados';
  end if;
  -- Um de cada vez por equipa (por ordem, sem impasses) e por piloto.
  for t in select x from public.clips_equipas(p_user) x order by x loop
    perform pg_advisory_xact_lock(hashtextextended('clips:equipa:' || t::text, 0));
  end loop;
  perform pg_advisory_xact_lock(hashtextextended('clips:' || p_user::text, 0));
  -- Linhas com ficheiro por confirmar (a confirmação perdeu-se, ou um link chegou depois
  -- de apagar): ficam enviadas — visíveis e apagáveis no site — se o ficheiro cumprir as
  -- regras da confirmação. Os outros continuam a contar e aparecem no site como
  -- ficheiros por resolver (meus_ficheiros_por_resolver).
  update public.clips c set estado = 'enviado', enviado_em = now(),
    tamanho_bytes = (o.metadata ->> 'size')::bigint
  from storage.objects o
  where c.user_id = p_user and c.estado in ('reservado', 'apagado')
    and o.bucket_id = 'clips' and o.name = public.clip_caminho(c)
    and public.clip_ficheiro_ok(o.metadata)
    and o.created_at <= c.created_at + interval '2 hours 50 minutes';
  -- Linhas velhas sem ficheiro (reservas e apagados): saem (já nenhum link as pode usar).
  delete from public.clips c
  where c.user_id = p_user and c.estado in ('reservado', 'apagado')
    and c.created_at <= now() - public.clips_janela_reserva()
    and not exists (select 1 from storage.objects o
                    where o.bucket_id = 'clips' and o.name = public.clip_caminho(c));
  if (select count(*) from public.clips c where c.user_id = p_user and c.estado = 'reservado') >= 20 then
    raise exception 'muitos';
  end if;
  if (select count(*) from public.clips c
      where c.user_id = p_user and c.created_at > now() - interval '1 day') >= 300 then
    raise exception 'limite';
  end if;
  -- O clip novo conta 10 MB (o máximo) até ter ficheiro: no próprio e em cada equipa.
  select * into e from public.clips_espaco_de(p_user);
  if e.usado_bytes + 10 * 1024 * 1024 > e.limite_bytes then
    raise exception 'cheio';
  end if;
  for t in select public.clips_equipas(p_user) loop
    if exists (select 1 from public.clips_equipa_espaco(t) q
               where q.usado + 10 * 1024 * 1024 > q.limite) then
      raise exception 'cheio';
    end if;
  end loop;
  insert into public.clips (user_id, momento, tamanho_bytes, duracao_ms, gravado_em)
  values (p_user, p_momento, p_tamanho, p_duracao_ms, p_gravado_em)
  returning * into novo;
  id := novo.id;
  caminho := public.clip_caminho(novo);
  return next;
end $$;
revoke execute on function public.reservar_clip_servidor(uuid, text, bigint, int, timestamptz)
  from public, anon, authenticated;
grant execute on function public.reservar_clip_servidor(uuid, text, bigint, int, timestamptz)
  to service_role;
