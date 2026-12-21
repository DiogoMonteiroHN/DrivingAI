-- config_debrief_servidor e limite_link: só o servidor (service role) executa (20261220024200 e 20261220024300).
\set ON_ERROR_STOP on
do $$ begin
  assert not has_function_privilege('authenticated', 'public.config_debrief_servidor(text)', 'execute'), 'authenticated executa';
  -- Desde 20261220024300 só o servidor (service role) executa.
  assert not has_function_privilege('anon', 'public.config_debrief_servidor(text)', 'execute'), 'anon executa';
  assert has_function_privilege('service_role', 'public.config_debrief_servidor(text)', 'execute'), 'service_role não executa';
  assert not has_function_privilege('anon', 'public.limite_link(text, text, text)', 'execute'), 'anon executa limite_link';
  assert not has_function_privilege('authenticated', 'public.limite_link(text, text, text)', 'execute'), 'authenticated executa limite_link';
  assert has_function_privilege('service_role', 'public.limite_link(text, text, text)', 'execute'), 'service_role não executa limite_link';
end $$;
select 'ok: config_debrief_servidor e limite_link só para o servidor';
