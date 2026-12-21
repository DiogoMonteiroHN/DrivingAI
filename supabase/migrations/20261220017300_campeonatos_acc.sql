-- Seguimento do passo 5.2: os campeonatos também aceitam o ACC (`acc`), como as sessões, os
-- setups públicos e os desafios semanais (migração 20261220017100). Faltou esta tabela,
-- que entrou no `main` à parte (20261220009100_campeonatos). O nome da restrição é o que o
-- Postgres dá à verificação escrita na coluna; o teste 290 confirma que a antiga saiu.

alter table public.campeonatos drop constraint campeonatos_jogo_check;
alter table public.campeonatos
  add constraint campeonatos_jogo_check check (jogo in ('f1-25', 'iracing', 'acc')) not valid;
alter table public.campeonatos validate constraint campeonatos_jogo_check;
