-- Passo 5.2: o Assetto Corsa Competizione passa a ser um jogo aceite (`acc`), como o
-- F1 25 e o iRacing. Só alarga a lista nas três tabelas que a verificam; nada mais muda.
-- Os nomes das restrições são os que o Postgres dá às verificações escritas na coluna
-- (`<tabela>_jogo_check`); o teste `supabase/tests/290_jogo_acc.sql` confirma que a antiga
-- desapareceu (sem ela, inserir `acc` falharia). As novas entram `not valid` e validam-se a
-- seguir: os dados antigos já cumprem a lista antiga (mais curta), e assim a validação não
-- bloqueia as escritas na tabela enquanto lê.

alter table public.sessions drop constraint sessions_jogo_check;
alter table public.sessions
  add constraint sessions_jogo_check check (jogo in ('f1-25', 'iracing', 'acc')) not valid;
alter table public.sessions validate constraint sessions_jogo_check;

alter table public.public_setups drop constraint public_setups_jogo_check;
alter table public.public_setups
  add constraint public_setups_jogo_check check (jogo in ('f1-25', 'iracing', 'acc')) not valid;
alter table public.public_setups validate constraint public_setups_jogo_check;

alter table public.desafios_semanais drop constraint desafios_semanais_jogo_check;
alter table public.desafios_semanais
  add constraint desafios_semanais_jogo_check check (jogo in ('f1-25', 'iracing', 'acc')) not valid;
alter table public.desafios_semanais validate constraint desafios_semanais_jogo_check;
