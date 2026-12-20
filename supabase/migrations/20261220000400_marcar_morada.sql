-- Marcar a morada como validada, sem corrida entre passos (revisão do registo).
--
-- A função de registo valida a morada A e grava-a; entre isso e marcar "validada", o
-- piloto podia mudar a morada para B (PATCH em addresses). Um UPDATE só por user_id
-- marcaria B como validada. Aqui marca-se só se a linha ainda for EXATAMENTE a morada
-- validada e ainda não estiver validada, numa só instrução. Só o servidor a chama.

create function public.marcar_morada_validada(uid uuid, morada jsonb, fonte_ text) returns boolean
language plpgsql security definer set search_path = '' as $$
declare
  n int;
begin
  if fonte_ not in ('photon', 'viacep') then
    raise exception 'fonte inválida' using errcode = 'check_violation';
  end if;
  update public.addresses a
     set validada_em = now(), fonte = fonte_
   where a.user_id = uid
     and a.validada_em is null
     and a.rua = morada ->> 'rua'
     and a.numero = morada ->> 'numero'
     and a.complemento is not distinct from nullif(morada ->> 'complemento', '')
     and a.codigo_postal = morada ->> 'codigo_postal'
     and a.localidade = morada ->> 'localidade'
     and a.regiao = morada ->> 'regiao'
     and a.pais = upper(morada ->> 'pais');
  get diagnostics n = row_count;
  return n = 1;
end $$;

revoke execute on function public.marcar_morada_validada(uuid, jsonb, text) from public, anon, authenticated;
grant execute on function public.marcar_morada_validada(uuid, jsonb, text) to service_role;
