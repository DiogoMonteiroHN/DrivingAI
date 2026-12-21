-- config_debrief_servidor: authenticated já não executa; anon (o servidor) continua (20261220024200).
\set ON_ERROR_STOP on
do $$ begin
  assert not has_function_privilege('authenticated', 'public.config_debrief_servidor(text)', 'execute'), 'authenticated executa';
  assert has_function_privilege('anon', 'public.config_debrief_servidor(text)', 'execute'), 'anon deixou de executar';
end $$;
select 'ok: config_debrief_servidor sem authenticated';
