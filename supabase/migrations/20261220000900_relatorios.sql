-- Relatórios de erro (passo 13, parte 3): limites atómicos, gravação só pelo servidor e
-- limpeza automática (guardados 90 dias; skill supabase-dados).
create index on public.crash_reports (device_id, created_at);

-- Contadores dos limites (o cliente não escolhe a chave do teto global nem a do IP).
-- Chaves: 'pc:<id do PC>', 'ip:<hash do IP com sal diário>', 'global'. Sem dados pessoais:
-- o IP nunca chega aqui em claro.
create table public.crash_report_limits (
  chave text not null check (length(chave) <= 100),
  janela timestamptz not null,
  n int not null default 0,
  primary key (chave, janela)
);
alter table public.crash_report_limits enable row level security;
-- Sem políticas nem privilégios: só o servidor (via a função abaixo) lhe toca.
revoke all on public.crash_report_limits from public, anon, authenticated;

-- Grava um relatório se nenhum limite foi passado. Se algum foi, levanta o erro LR429 e a
-- transação inteira volta atrás: os contadores não sobem com tentativas recusadas.
-- Cada contador sobe com um upsert (atómico: pedidos ao mesmo tempo não passam o limite).
-- Limites: 10 por PC por dia, 30 por IP por dia, 2000 por hora no total e 50 MB por dia no
-- total (com 90 dias de retenção, nunca mais de ~4,5 GB).
create function public.guardar_relatorio(
  p_device text, p_limite_pc text, p_ip text, p_user uuid, p_versao text, p_relatorio jsonb
) returns void
language plpgsql security definer set search_path = '' as $$
declare
  dia timestamptz := date_trunc('day', now());
  hora timestamptz := date_trunc('hour', now());
  tamanho int := pg_column_size(p_relatorio);
begin
  if p_limite_pc !~ '^[0-9a-f]{32}$' or p_ip !~ '^[0-9a-f]{64}$' then
    raise exception 'chave de limite inválida' using errcode = '22023';
  end if;
  perform public.subir_contador('pc:' || p_limite_pc, dia, 1, 10);
  perform public.subir_contador('ip:' || p_ip, dia, 1, 30);
  perform public.subir_contador('global', hora, 1, 2000);
  perform public.subir_contador('bytes', dia, tamanho, 50 * 1024 * 1024);
  insert into public.crash_reports (device_id, user_id, versao, relatorio) values (
    p_device,
    -- Conta sem perfil (ainda) não falha o relatório: fica anónimo.
    (select p.id from public.profiles p where p.id = p_user),
    p_versao, p_relatorio
  );
end $$;
revoke execute on function public.guardar_relatorio(text, text, text, uuid, text, jsonb)
  from public, anon, authenticated;
grant execute on function public.guardar_relatorio(text, text, text, uuid, text, jsonb) to service_role;

-- Sobe um contador; passar o máximo levanta LR429 (e desfaz tudo o que a transação fez).
create function public.subir_contador(p_chave text, p_janela timestamptz, p_mais int, p_max bigint)
returns void
language plpgsql security definer set search_path = '' as $$
declare
  n int;
begin
  insert into public.crash_report_limits as l (chave, janela, n) values (p_chave, p_janela, p_mais)
    on conflict (chave, janela) do update set n = l.n + p_mais returning l.n into n;
  if n > p_max then
    raise exception 'limite de relatórios' using errcode = 'LR429';
  end if;
end $$;
revoke execute on function public.subir_contador(text, timestamptz, int, bigint)
  from public, anon, authenticated, service_role;

-- Apaga relatórios com mais de 90 dias e contadores com mais de 2 dias.
create function public.apagar_relatorios_antigos() returns int
language plpgsql security definer set search_path = '' as $$
declare
  n int;
begin
  delete from public.crash_reports where created_at < now() - interval '90 days';
  get diagnostics n = row_count;
  delete from public.crash_report_limits where janela < now() - interval '2 days';
  return n;
end $$;
revoke execute on function public.apagar_relatorios_antigos() from public, anon, authenticated;
grant execute on function public.apagar_relatorios_antigos() to service_role;

-- Corre todos os dias às 03:17 (UTC) com o pg_cron do Supabase. Onde não houver pg_cron
-- (Postgres dos testes locais), não se agenda: aí corre-se à mão.
do $$
begin
  if exists (select 1 from pg_available_extensions where name = 'pg_cron') then
    create extension if not exists pg_cron;
    execute $c$select cron.schedule('apagar-relatorios', '17 3 * * *',
      'select public.apagar_relatorios_antigos()')$c$;
  end if;
exception when others then
  -- pg_cron instalado mas não carregado (Postgres próprio): a migração não falha por isso.
  raise warning 'pg_cron indisponível: agendar apagar_relatorios_antigos() à mão';
end $$;

-- O Super Admin (com 2FA) lê os relatórios; mais ninguém além do servidor.
grant select on public.crash_reports to authenticated;
create policy "relatorios: super admin lê" on public.crash_reports for select to authenticated
  using ((select public.is_super_admin()));
