-- Passo 5.2: o Assetto Corsa Competizione passa a ser um jogo aceite (`acc`), como o
-- F1 25 e o iRacing. Só alarga a lista nas três tabelas que a verificam; nada mais muda.
-- Os nomes das restrições são os que o Postgres dá às verificações escritas na coluna
-- (`<tabela>_jogo_check`); o teste `supabase/tests/287_jogo_acc.sql` confirma que a antiga
-- desapareceu (sem ela, inserir `acc` falharia).

alter table public.sessions drop constraint sessions_jogo_check;
alter table public.sessions
  add constraint sessions_jogo_check check (jogo in ('f1-25', 'iracing', 'acc'));

alter table public.public_setups drop constraint public_setups_jogo_check;
alter table public.public_setups
  add constraint public_setups_jogo_check check (jogo in ('f1-25', 'iracing', 'acc'));

alter table public.desafios_semanais drop constraint desafios_semanais_jogo_check;
alter table public.desafios_semanais
  add constraint desafios_semanais_jogo_check check (jogo in ('f1-25', 'iracing', 'acc'));
