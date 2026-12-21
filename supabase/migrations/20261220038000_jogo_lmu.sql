-- Passo 5.3: o Le Mans Ultimate passa a ser um jogo aceite (`lmu`), como o F1 25, o iRacing
-- e o ACC. Só alarga a lista nas quatro tabelas que a verificam (as mesmas das migrações
-- 20261220017100 e 20261220017300); nada mais muda. O teste `supabase/tests/510_jogo_lmu.sql`
-- confirma que a restrição antiga desapareceu. As novas entram `not valid` e validam-se a
-- seguir: os dados antigos já cumprem a lista antiga (mais curta).

alter table public.sessions drop constraint sessions_jogo_check;
alter table public.sessions
  add constraint sessions_jogo_check check (jogo in ('f1-25', 'iracing', 'acc', 'lmu')) not valid;
alter table public.sessions validate constraint sessions_jogo_check;

alter table public.public_setups drop constraint public_setups_jogo_check;
alter table public.public_setups
  add constraint public_setups_jogo_check check (jogo in ('f1-25', 'iracing', 'acc', 'lmu')) not valid;
alter table public.public_setups validate constraint public_setups_jogo_check;

alter table public.desafios_semanais drop constraint desafios_semanais_jogo_check;
alter table public.desafios_semanais
  add constraint desafios_semanais_jogo_check check (jogo in ('f1-25', 'iracing', 'acc', 'lmu')) not valid;
alter table public.desafios_semanais validate constraint desafios_semanais_jogo_check;

alter table public.campeonatos drop constraint campeonatos_jogo_check;
alter table public.campeonatos
  add constraint campeonatos_jogo_check check (jogo in ('f1-25', 'iracing', 'acc', 'lmu')) not valid;
alter table public.campeonatos validate constraint campeonatos_jogo_check;
