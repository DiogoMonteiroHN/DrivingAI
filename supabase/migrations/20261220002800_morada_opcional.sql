-- Morada: o número da porta e a região passam a opcionais (pedido da Conta B, 20/12).
-- Moradas rurais sem número (ex.: Irlanda) e países sem região na morada (Luxemburgo,
-- Malta) ficavam sem saída. A rua, o código postal, a localidade e o país continuam
-- obrigatórios; quando há número ou região, os limites de tamanho mantêm-se.
alter table public.addresses alter column numero drop not null;
alter table public.addresses alter column regiao drop not null;

-- Marcar como validada compara também moradas sem número ou sem região.
create or replace function public.marcar_morada_validada(uid uuid, morada jsonb, fonte_ text) returns boolean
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
     and a.numero is not distinct from nullif(morada ->> 'numero', '')
     and a.complemento is not distinct from nullif(morada ->> 'complemento', '')
     and a.codigo_postal = morada ->> 'codigo_postal'
     and a.localidade = morada ->> 'localidade'
     and a.regiao is not distinct from nullif(morada ->> 'regiao', '')
     and a.pais = upper(morada ->> 'pais');
  get diagnostics n = row_count;
  return n = 1;
end $$;
revoke execute on function public.marcar_morada_validada(uuid, jsonb, text) from public, anon, authenticated;
grant execute on function public.marcar_morada_validada(uuid, jsonb, text) to service_role;

-- Registo: campos opcionais vazios ficam nulos (um "" não passava nos limites de tamanho).
create or replace function public.registar(perfil jsonb, morada jsonb) returns void
language plpgsql security invoker set search_path = '' as $$
begin
  insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico, lingua)
  values (
    (select auth.uid()),
    perfil ->> 'nome',
    perfil ->> 'apelido',
    (perfil ->> 'data_nascimento')::date,
    perfil ->> 'nome_publico',
    coalesce(perfil ->> 'lingua', 'pt-PT')
  );
  insert into public.addresses (user_id, rua, numero, complemento, codigo_postal, localidade, regiao, pais)
  values (
    (select auth.uid()),
    morada ->> 'rua',
    nullif(btrim(morada ->> 'numero'), ''),
    nullif(btrim(morada ->> 'complemento'), ''),
    morada ->> 'codigo_postal',
    morada ->> 'localidade',
    nullif(btrim(morada ->> 'regiao'), ''),
    upper(morada ->> 'pais')
  );
end $$;
revoke execute on function public.registar(jsonb, jsonb) from public, anon;
grant execute on function public.registar(jsonb, jsonb) to authenticated;
