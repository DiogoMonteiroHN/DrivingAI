-- Lista do Super Admin: os mais recentes primeiro.
create index on public.crash_reports (created_at desc);
