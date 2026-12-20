-- Id de uma volta já registada (para a app reenviar as medidas por curva se a primeira
-- tentativa falhou depois de a volta ficar na cloud). Corre com as permissões de quem
-- chama: a RLS de `laps` decide (cada um só vê as suas e as que a equipa pode ver; a app
-- só pergunta pelas suas).
create function public.id_da_volta(p_session uuid, p_numero int) returns uuid
language sql stable security invoker set search_path = '' as $$
  select l.id from public.laps l
  where l.session_id = p_session and l.numero = p_numero and l.user_id = (select auth.uid())
$$;
revoke execute on function public.id_da_volta(uuid, int) from public, anon;
grant execute on function public.id_da_volta(uuid, int) to authenticated;
