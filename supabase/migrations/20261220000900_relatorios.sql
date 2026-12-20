-- Relatórios de erro (passo 13, parte 3): índice para o limite diário por PC e para
-- apagar os antigos (guardados 90 dias; skill supabase-dados).
create index on public.crash_reports (device_id, created_at);

-- Apaga relatórios com mais de 90 dias (o servidor corre isto todos os dias).
create function public.apagar_relatorios_antigos() returns int
language plpgsql security definer set search_path = '' as $$
declare
  n int;
begin
  delete from public.crash_reports where created_at < now() - interval '90 days';
  get diagnostics n = row_count;
  return n;
end $$;
revoke execute on function public.apagar_relatorios_antigos() from public, anon, authenticated;
grant execute on function public.apagar_relatorios_antigos() to service_role;

-- O Super Admin (com 2FA) lê os relatórios; mais ninguém além do servidor.
grant select on public.crash_reports to authenticated;
create policy "relatorios: super admin lê" on public.crash_reports for select to authenticated
  using ((select public.is_super_admin()));
