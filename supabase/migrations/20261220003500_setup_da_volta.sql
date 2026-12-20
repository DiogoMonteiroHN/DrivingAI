-- O setup com que cada volta foi feita (pacote Car Setups do jogo, passo 2.8): a app envia-o
-- com a volta; o piloto pode depois partilhá-lo na biblioteca (public_setups) a partir da
-- volta. Só números e sim/não com nomes curtos, até 2 níveis (a mesma regra dos setups
-- públicos, setup_valores_ok), e pequeno.
alter table public.laps add column setup jsonb
  constraint laps_setup_ok check (setup is null or (public.setup_valores_ok(setup) and pg_column_size(setup) < 8192));

comment on column public.laps.setup is
  'Setup do carro nesta volta (do jogo): {"asa_frente": 30, ..., "pneus_psi": {"te": 22.5, ...}}. Nulo se o jogo não o enviou.';

grant insert (setup) on public.laps to authenticated;
